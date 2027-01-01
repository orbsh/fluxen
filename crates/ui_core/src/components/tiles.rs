//! `tiles` — one container for a list of items, cut into blocks (ADR 0031 §4).
//!
//! The items come from `children` (the drawing's own default items) or from a `source` (a list
//! slot); `items` are the row templates (ADR 0020). The default draws until the world writes the
//! slot, and from that write on the slot's rows are the list — one owner, no merge policy (ADR 0067).
//!
//! Two axes, not two components: `window` says how many items are on stage at once (absent lays
//! every one out, `{size: 1}` gives the area to a single item, `{size: N}` is a moving window of N
//! consecutive items), and `step` says what advances it (a clock the node owns, or a slot the world
//! writes). `rack` and `pages` were this node with different steppers, so the machinery below is
//! theirs: the keyed list, the position index, the rotation, the follow-the-tail scroll.
//!
//! One rule runs through all of it: **every item has a key**, read once when the item arrives
//! (ADR 0031 §4, "Every item has a key"). Selection, removal and replacement address items by
//! that key, never by a position recomputed from the current list.

use crate::Ctx;
use crate::class::{common_traits, component_class, external_classes};
use crate::components::tiles_query::query_indices;
use crate::ctx::render_accrete;
use crate::hooks::{self, use_source_id};
use crate::row_template::{RowHost, RowLayout, apply_row_template};
use accrete::classify::Classify;
use accrete::{
    Accrete, AccreteOps, Align, Dir, Field, Header, HeaderSide, Indicator, Overflow, Rule, Scope,
    SlotBind, Step, TileCompare, TileOrder, TilePredicate, TileSortKey, TileView, Tiles, TreeView,
    TreeViewAttr,
};
use leptos::html::*;
use leptos::leptos_dom::helpers::set_interval_with_handle;
use leptos::prelude::*;
use leptos::tachys::reactive_graph::OwnedView;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use wasm_bindgen::JsCast;

/// One row of the query projection: its stable key and the item node.
type TileRow = (String, Arc<Accrete>);

/// Link state carried in the same local slot as the view: chart and table share selection/hover.
#[derive(Clone, Default, PartialEq)]
struct TableLink {
    selection: Vec<String>,
    hover: Option<String>,
}

/// Header sort callback: cycles the generic `tiles.attrs.view` sort for one field.
type SortClick = Arc<dyn Fn(&str) + Send + Sync>;

/// A drill-down into a nested 2D table: the node drawn enlarged, a label for its back control, and
/// the source cell's viewport rectangle for the zoom transition. Browser state only.
#[derive(Clone, PartialEq)]
struct DrillFrame {
    node: Accrete,
    label: String,
    origin: (f64, f64, f64, f64),
}

/// Push a drill frame (node, label, source-rect) onto the tiles instance's drill stack.
type DrillPush = Arc<dyn Fn(Accrete, String, (f64, f64, f64, f64)) + Send + Sync>;

/// What a row needs to open its children as a drilled-down table.
#[derive(Clone)]
struct RowDrill {
    node: Accrete,
    label: String,
    push: DrillPush,
}

fn event_rect(target: Option<web_sys::EventTarget>) -> Option<(f64, f64, f64, f64)> {
    let el = target?.dyn_into::<web_sys::Element>().ok()?;
    let r = el.get_bounding_client_rect();
    Some((r.left(), r.top(), r.width(), r.height()))
}

/// Play the FLIP-style zoom for one drill layer (`leaving = false` grows it out of the source
/// cell; `leaving = true` shrinks it back). Transform-only so the grid never reflows.
fn animate_drill_layer(token: &str, index: usize, origin: (f64, f64, f64, f64), leaving: bool) {
    let (x, y, w, h) = origin;
    let layer_id = format!("{token}-layer-{index}");
    let layer = format!("{layer_id:?}");
    if leaving {
        crate::dom::eval(&format!(
            r#"(function(){{
                var e = document.getElementById({layer});
                if (!e) return;
                if (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
                var t = e.getBoundingClientRect();
                if (t.width <= 0 || t.height <= 0 || {w} <= 0 || {h} <= 0) return;
                var sx = {w} / t.width, sy = {h} / t.height;
                var dx = {x} - t.left, dy = {y} - t.top;
                e.style.transformOrigin = '0 0';
                e.animate([
                    {{ transform: 'none', opacity: 1 }},
                    {{ transform: 'translate(' + dx + 'px,' + dy + 'px) scale(' + sx + ',' + sy + ')', opacity: 0.85 }}
                ], {{ duration: 160, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)', fill: 'both' }});
            }})();"#
        ));
    } else {
        crate::dom::eval(&format!(
            r#"(function(){{
                setTimeout(function(){{
                    var e = document.getElementById({layer});
                    if (!e) return;
                    if (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
                    var t = e.getBoundingClientRect();
                    if (t.width <= 0 || t.height <= 0 || {w} <= 0 || {h} <= 0) return;
                    var sx = {w} / t.width, sy = {h} / t.height;
                    var dx = {x} - t.left, dy = {y} - t.top;
                    e.style.transformOrigin = '0 0';
                    e.animate([
                        {{ transform: 'translate(' + dx + 'px,' + dy + 'px) scale(' + sx + ',' + sy + ')', opacity: 0.85 }},
                        {{ transform: 'none', opacity: 1 }}
                    ], {{ duration: 200, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)' }});
                }}, 0);
            }})();"#
        ));
    }
}

/// The key of every item, in list order (ADR 0031 §4).
///
/// An item that carries an `id` is addressed by it. One that does not borrows the position it had
/// when it entered, and `born` is what makes "when it entered" a fact instead of a guess: the
/// position is recorded the first time the item is seen and NEVER recomputed — recomputing it is
/// what makes removing the first item rename every item behind it, so the thing on stage silently
/// becomes a different thing.
///
/// An item without an id is addressed by the object itself (its address), because that is all the
/// slot gives us: rows are shared by pointer, so an item keeps its address while it sits in the
/// list. Rows that left are forgotten on the same pass, so a recycled address cannot inherit a
/// dead key.
fn tile_keys(rows: &[Arc<Accrete>], born: &mut HashMap<usize, String>) -> Vec<String> {
    let mut live = HashSet::with_capacity(rows.len());
    let keys: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(idx, row)| {
            let at = Arc::as_ptr(row) as usize;
            live.insert(at);
            row.get_id()
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| born.entry(at).or_insert_with(|| format!("#{idx}")).clone())
        })
        .collect();
    born.retain(|at, _| live.contains(at));
    keys
}

/// Key → where that item sits now. Rebuilt whenever the list changes; this is the one thing a
/// position is still good for, and it is never the item's identity.
fn positions(keys: &[String]) -> HashMap<String, usize> {
    let mut pos = HashMap::with_capacity(keys.len());
    for (idx, k) in keys.iter().enumerate() {
        // Duplicate keys take the first hit, the same rule a linear `find` had.
        pos.entry(k.clone()).or_insert(idx);
    }
    pos
}

/// What a step slot says is on stage: a string is the key, and an emit wrapper (`{dest, id, data}`
/// — the one shape a local write takes, ADR 0010) is asked for its payload. Anything else names no
/// item, so nothing gets the stage rather than something arbitrary.
fn staged_key(v: Option<Value>) -> Option<String> {
    match v? {
        Value::String(k) => Some(k),
        Value::Object(m) => m.get("data")?.as_str().map(String::from),
        _ => None,
    }
}

/// Is position `at` inside the window that starts at `start` and is `width` items wide? The one
/// rule a window has: N CONSECUTIVE items, from the cursor. Past the end of the list the window is
/// simply shorter — there is nothing to pad it with.
fn in_window(at: usize, start: usize, width: usize) -> bool {
    at >= start && at < start.saturating_add(width)
}

/// The child a field projects: the entry's child whose `role` is the key. This is ADR 0020's
/// rule reused — a role already names a child among its siblings, and an entry's fields are
/// exactly that, so a field can address one without the vocabulary growing a second key.
///
/// The first hit wins, the same rule `positions` follows: two fields with one name are one field, and
/// the first is the one the frame wrote first.
fn child_by_key<'a>(entry: &'a Accrete, key: &str) -> Option<&'a Accrete> {
    entry
        .borrow_children()?
        .iter()
        .find(|c| c.get_role().as_deref() == Some(key))
}

/// The entries a field holds, when the field holds a LIST of them (ADR 0031 §4, "Spans are not a
/// feature; hierarchy is"). All children must be entries: a mix of entries and values is a frame
/// mistake, and drawing it as the plain cell it also is keeps the mistake visible instead of
/// silently swallowing the values.
fn child_entries(field: &Accrete) -> Vec<&Accrete> {
    let Some(children) = field.borrow_children() else {
        return Vec::new();
    };
    if !children.is_empty() && children.iter().all(|c| matches!(c, Accrete::entry(_))) {
        children.iter().collect()
    } else {
        Vec::new()
    }
}

/// A field key's two halves for a two-row header: `price/retail` → (`price`, `retail`). A key with
/// no `/` is its own group, which is how a field with no parent reads in a real header too.
fn key_parts(key: &str) -> (&str, &str) {
    match key.rfind('/') {
        Some(at) => (&key[..at], &key[at + 1..]),
        None => (key, key),
    }
}

/// The group row of a two-row header: contiguous runs of fields sharing a group, and how many
/// fields each covers. Runs rather than a map, because the header has to read in the order the
/// fields are written — the same order the cells under it sit in.
fn head_groups(fields: &[Field]) -> Vec<(String, usize)> {
    let mut groups: Vec<(String, usize)> = Vec::new();
    for field in fields {
        let (group, _) = key_parts(&field.key);
        match groups.last_mut() {
            Some((last, span)) if last == group => *span += 1,
            _ => groups.push((group.to_string(), 1)),
        }
    }
    groups
}

/// One cell: the field's hooks (its `selectors`), the projection's key for CSS to reach, and the
/// value drawn inside as it is. No value = an empty cell, because a missing value is a hole in the
/// entry and drawing nothing is what a hole looks like.
/// The alignment word as a class token (`align-end`, `valign-center`, ADR 0094). The cell box
/// always fills its track; the words move the content inside it, so a rule never depends on how
/// wide a value happens to be.
fn align_token(kind: &str, align: Align) -> String {
    let word = match align {
        Align::Start => "start",
        Align::Center => "center",
        Align::End => "end",
    };
    format!("{kind}-{word}")
}

/// One cell: the field's hooks (its `selectors`), the projection's key for CSS to reach, the
/// alignment tokens, and the value drawn inside as it is. No value = an empty cell, because a
/// missing value is a hole in the entry and drawing nothing is what a hole looks like.
fn cell_view(ctx: &Ctx, value: Option<&Accrete>, field: &Field) -> AnyView {
    let mut class = String::from("tiles-cell");
    for role in field.selectors.iter().flatten() {
        class.push(' ');
        class.push_str(role);
    }
    class.push(' ');
    class.push_str(&align_token("align", field.align.unwrap_or_default()));
    class.push(' ');
    class.push_str(&align_token(
        "valign",
        field.valign.unwrap_or(Align::Center),
    ));
    let body = match value {
        Some(f) => render_accrete(ctx, f),
        None => ().into_any(),
    };
    div()
        .class(class)
        .attr("data-key", field.key.clone())
        .child(body)
        .into_any()
}

/// A row: the cells of one entry. `state` is the stage (`active` / `off`) when one item holds the
/// area, and `depth` is how far down the child rows this one sits — the indentation is CSS on
/// `.tiles-child`, the model never says how deep anything looks.
fn row_view(
    ctx: &Ctx,
    cells: Vec<AnyView>,
    state: &str,
    depth: usize,
    extra: &str,
    link: Option<(&str, &str)>,
    drill: Option<RowDrill>,
) -> AnyView {
    let mut class = String::from("tiles-row");
    if drill.is_some() {
        class.push_str(" has-children");
    }
    if depth > 0 {
        class.push_str(" tiles-child");
    }
    if !state.is_empty() {
        class.push(' ');
        class.push_str(state);
    }
    if !extra.is_empty() {
        class.push(' ');
        class.push_str(extra);
    }
    // The level travels as a number, not as markup: CSS decides what a level looks like.
    let style = if depth > 0 {
        format!("--depth: {depth};")
    } else {
        String::new()
    };
    let mut kids: Vec<AnyView> = cells;
    if let Some(drill) = drill {
        let RowDrill { node, label, push } = drill;
        kids.push(
            button()
                .attr("type", "button")
                .class("tiles-row-drill")
                .attr("aria-label", "Open children")
                .attr("title", "Open children")
                .on(leptos::ev::click, move |ev: web_sys::MouseEvent| {
                    ev.stop_propagation();
                    ev.prevent_default();
                    if let Some(rect) = event_rect(ev.current_target()) {
                        push(node.clone(), label.clone(), rect);
                    }
                })
                .child("▸")
                .into_any(),
        );
    }
    let row = div().class(class).style(style).child(kids);
    if let Some((slot, id)) = link {
        let click_ctx = ctx.clone();
        let click_slot = slot.to_string();
        let click_id = id.to_string();
        let enter_ctx = ctx.clone();
        let enter_slot = slot.to_string();
        let enter_id = id.to_string();
        let leave_ctx = ctx.clone();
        let leave_slot = slot.to_string();
        row.on(leptos::ev::click, move |_| {
            click_ctx.merge_local(
                &click_slot,
                serde_json::json!({"selection": [click_id.clone()]}),
            );
        })
        .on(leptos::ev::pointerenter, move |_| {
            enter_ctx.merge_local(&enter_slot, serde_json::json!({"hover": enter_id.clone()}));
        })
        .on(leptos::ev::pointerleave, move |_| {
            leave_ctx.merge_local(&leave_slot, serde_json::json!({"hover": null}));
        })
        .into_any()
    } else {
        row.into_any()
    }
}

/// The children of a row as a standalone grid of the same table: same fields/header/rules and
/// row templates, default children replaced by these rows, no slot source, no DOM id (the outer
/// table already owns its id).
fn child_table(shell: &Tiles, children: &[&Accrete]) -> Accrete {
    let mut sub = shell.clone();
    sub.id = None;
    sub.slot = None;
    sub.children = Some(children.iter().map(|c| (*c).clone()).collect());
    Accrete::tiles(sub)
}

/// An entry as rows: its own row, then the rows of every field that holds entries, recursively
/// (ADR 0031 §4). The child rows are siblings of their parent, not children of it — a grid row
/// cannot contain a grid row without inventing the nested field set a span would have faked.
fn entry_rows(
    ctx: &Ctx,
    entry: &Accrete,
    fields: &[Field],
    state: &str,
    depth: usize,
    link: &TableLink,
    link_slot: Option<&str>,
    drill: Option<&DrillPush>,
    table: Option<&Tiles>,
) -> Vec<AnyView> {
    let mut nested: Vec<&Accrete> = Vec::new();
    let cells: Vec<AnyView> = fields
        .iter()
        .map(|field| {
            let found = child_by_key(entry, &field.key);
            match found.map(child_entries) {
                Some(children) if !children.is_empty() => {
                    nested.extend(children);
                    cell_view(ctx, None, field)
                }
                _ => cell_view(ctx, found, field),
            }
        })
        .collect();
    let id = entry.get_id().clone().unwrap_or_default();
    let mut extra = String::new();
    if !id.is_empty() {
        if link.selection.iter().any(|selected| selected == &id) {
            extra.push_str("selected");
        }
        if link.hover.as_deref() == Some(id.as_str()) {
            if !extra.is_empty() {
                extra.push(' ');
            }
            extra.push_str("hovered");
        }
    }
    let row_link = link_slot
        .filter(|_| !id.is_empty())
        .map(|slot| (slot, id.as_str()));
    // Rows with child entries show their own fields and a has-children glyph; the glyph opens
    // the children as a table of its own in the drill overlay. The children are not drawn inline
    // as indented rows here.
    let row_drill = match (table, drill, nested.is_empty()) {
        (Some(shell), Some(push), false) => Some(RowDrill {
            node: child_table(shell, &nested),
            label: if id.is_empty() {
                "children".to_string()
            } else {
                id.clone()
            },
            push: push.clone(),
        }),
        _ => None,
    };
    vec![row_view(
        ctx, cells, state, depth, &extra, row_link, row_drill,
    )]
}

/// The rule word as its own class token on the tiles root (ADR 0094): the token keeps the wire
/// word, so the DOM and the frame say the same four words.
fn rule_token(rule: Rule) -> &'static str {
    match rule {
        Rule::OuterHorizontal => "rules-outer-horizontal",
        Rule::OuterVertical => "rules-outer-vertical",
        Rule::InnerHorizontal => "rules-inner-horizontal",
        Rule::InnerVertical => "rules-inner-vertical",
    }
}

/// The direction as the grid mode's own token (ADR 0035, ADR 0093): with `fields` present the
/// items flow inside a grid and the direction decides which axis the field tracks sit on, which
/// no flex trait can say, so the token is the component's own word with `component.css` rules.
fn direction_token(dir: Dir) -> &'static str {
    match dir {
        Dir::Row => "dir-row",
        Dir::RowReverse => "dir-row-reverse",
        Dir::Col => "dir-col",
        Dir::ColReverse => "dir-col-reverse",
    }
}

/// The direction as flex traits (ADR 0093): without `fields` the items flow in a flex container,
/// so the direction is the shared trait vocabulary (`col`, `rev`, `col rev`) — no own token, the
/// trait itself already says the axis.
fn direction_traits(dir: Dir) -> &'static [&'static str] {
    match dir {
        Dir::Row => &[],
        Dir::RowReverse => &["rev"],
        Dir::Col => &["col"],
        Dir::ColReverse => &["col", "rev"],
    }
}

/// The header: one layer of cells when `layers` is 1, a group layer over a leaf layer when it is 2.
/// Every cell carries `header.role` — that is the whole mechanism, since a header cell is not an
/// element a frame can name (ADR 0031 §4).
///
/// A layer is a line along the FIELD axis, so the group layer's spans and the leaf layer's
/// placement follow `dir` (ADR 0035): with `dir: row*` the items flow across the area, the fields
/// run DOWN the grid's row axis, and the header's layers are columns; with `dir: col*` the items
/// flow down, the fields run along the grid's column axis, and the layers are rows. The leaf layer
/// is placed rather than auto-flowed so the groups cannot push it into an implicit track of its own.
fn head_view(
    header: &Header,
    fields: &[Field],
    dir: Dir,
    sort: &[TileSortKey],
    on_sort: Option<SortClick>,
) -> AnyView {
    // The fields sit on the grid's row axis when the items flow on the horizontal one.
    let field_rows = matches!(dir, Dir::Row | Dir::RowReverse);
    // Each layer is one line of header cells along the field axis, wrapped in its own box
    // (`tiles-hlayer`, ADR 0094): a rule between two layers is continuous across the column gaps
    // only when it lives on the box that spans them, not on the cells inside it.
    let mut layers: Vec<AnyView> = Vec::new();
    if header.layers >= 2 {
        let mut cells: Vec<AnyView> = Vec::new();
        for (group, span) in head_groups(fields) {
            // A group covering several fields is one cell that covers them: the grid placement is
            // the renderer expressing the hierarchy the keys already have, not a span the frame can
            // ask for.
            let style = if span > 1 {
                if field_rows {
                    format!("grid-row: span {span};")
                } else {
                    format!("grid-column: span {span};")
                }
            } else {
                String::new()
            };
            cells.push(
                div()
                    .class(format!("tiles-hcell group {}", header.role))
                    .style(style)
                    .attr("data-group", group.clone())
                    .child(group)
                    .into_any(),
            );
        }
        layers.push(div().class("tiles-hlayer group").child(cells).into_any());
    }
    let mut leaves: Vec<AnyView> = Vec::new();
    for field in fields {
        let (_, leaf) = key_parts(&field.key);
        let title = field.title.clone().unwrap_or_else(|| leaf.to_string());
        let align = align_token("align", field.align.unwrap_or_default());
        let valign = align_token("valign", field.valign.unwrap_or(Align::Center));
        let order = sort
            .iter()
            .find(|key| key.field == field.key)
            .map(|key| key.order);
        let mut class = format!("tiles-hcell leaf {} {align} {valign}", header.role);
        if on_sort.is_some() {
            class.push_str(" sortable");
        }
        if let Some(order) = order {
            class.push_str(match order {
                TileOrder::Asc => " sort-asc",
                TileOrder::Desc => " sort-desc",
            });
        }
        let base = div().class(class).attr("data-key", field.key.clone());
        if let Some(callback) = on_sort.clone() {
            let key = field.key.clone();
            let aria_sort = match order {
                Some(TileOrder::Asc) => "ascending",
                Some(TileOrder::Desc) => "descending",
                None => "none",
            };
            leaves.push(
                base.attr("aria-sort", aria_sort)
                    .attr("data-sortable", "true")
                    .on(leptos::ev::click, move |_| callback(&key))
                    .child(title)
                    .into_any(),
            );
        } else {
            leaves.push(base.child(title).into_any());
        }
    }
    layers.push(div().class("tiles-hlayer leaf").child(leaves).into_any());
    div().class("tiles-head").child(layers).into_any()
}

/// Parse a `tiles.attrs.view` value into the query state; a malformed value warns and falls back
/// to the identity view rather than silently dropping rows (ADR 0108). A shared local link slot
/// also carries `selection` / `hover`; those members are ignored by the view query.
fn parse_view(value: &Value) -> TileView {
    let filtered = match value.as_object() {
        Some(map) => {
            let mut object = serde_json::Map::new();
            for key in ["sort", "filter", "page", "page_size"] {
                if let Some(member) = map.get(key) {
                    object.insert(key.to_string(), member.clone());
                }
            }
            Some(Value::Object(object))
        }
        None => None,
    };
    match filtered.map(serde_json::from_value) {
        Some(Ok(view)) => view,
        Some(Err(error)) => {
            tracing::warn!("tiles: invalid attrs.view: {error}");
            TileView::default()
        }
        None => TileView::default(),
    }
}

fn parse_link(value: &Value) -> TableLink {
    let Some(map) = value.as_object() else {
        return TableLink::default();
    };
    let selection = map
        .get("selection")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let hover = map
        .get("hover")
        .and_then(|value| value.as_str())
        .map(str::to_string);
    TableLink { selection, hover }
}

/// A slot's items, cut into blocks (ADR 0031 §4).
///
/// No `window` lays every item out. `window: {size: 1}` gives the area to a single item, chosen by
/// `step` — a slot that names its key, or a clock that rotates; with no stepper the newest item
/// holds the area, because a frame that asks for "one at a time" must not show nothing for want of
/// a cursor. `window: {size: N}` is the same rule with N consecutive items starting at the cursor:
/// the marquee, the page, and a page of rows are one thing.
pub fn tiles_(accrete: Tiles, ctx: &Ctx, id: String) -> AnyView {
    // Tree mode (ADR 0115): the same data container, drawn by the tree renderer over path-id
    // rows. All tree attributes/sink come from the tiles node; `items` stays the row templates.
    if accrete.attrs.as_ref().is_some_and(|a| a.tree) {
        let a = accrete.attrs.clone().unwrap_or_default();
        let tree = TreeView {
            id: accrete.id.clone(),
            attrs: Some(TreeViewAttr {
                class: a.class.clone(),
                role: a.role.clone(),
                indent: a.indent.clone(),
                guides: a.guides,
                draggable: a.draggable,
                deletable: a.deletable,
                check: a.check.clone(),
                collapsed: a.collapsed.clone(),
            }),
            slot: accrete.slot.clone(),
            dest: accrete.dest.clone(),
            children: accrete.children.clone(),
            roles: accrete.roles.clone(),
        };
        return crate::components::tree::tree_(tree, ctx, id);
    }
    let ctx = ctx.clone();
    // Rows get their owner from here: the subscriptions of a row outlive the render pass that
    // built it, so the node's own scope (not the caller's) is what they hang on.
    #[allow(clippy::expect_used)]
    let parent_owner = Owner::current().expect("tiles_ requires a reactive owner");

    // The window is the number of items on stage at once; absent = all of them. A stepper only
    // exists to move a window, so a `step` with no `window` is refused at load (stage/proto.rs).
    let window = accrete
        .attrs
        .as_ref()
        .and_then(|a| a.window)
        .map(|w| w.size);
    let step = accrete.attrs.as_ref().and_then(|a| a.step.clone());
    // The built-in indicator (ADR 0100): a windowed `tiles` always has one, bottom by default;
    // `attrs.indicator` only moves it. A frame that writes one without a window is refused at
    // load; a direct frame gets the warning and no indicator.
    let indicator_requested = accrete.attrs.as_ref().and_then(|a| a.indicator);
    let indicator = if window.is_some() {
        Some(indicator_requested.unwrap_or(Indicator::Bottom))
    } else {
        if indicator_requested.is_some() {
            tracing::warn!("tiles: attrs.indicator is ignored when attrs.window is absent");
        }
        None
    };
    // `fields` decides the data shape (ADR 0031 §4): present means each item is an ENTRY and the
    // node is a grid; absent means each item is drawn as it is. An empty list of fields says
    // nothing, so it is the same as absent — a grid with no fields has no cells to place.
    let fields = accrete
        .attrs
        .as_ref()
        .and_then(|a| a.fields.clone())
        .filter(|f| !f.is_empty());
    let header = accrete.attrs.as_ref().and_then(|a| a.header.clone());
    let view_source = accrete.view_source();
    let view_writable_slot = view_source.as_ref().and_then(|bind| {
        if bind.scope.local() {
            bind.slot.clone()
        } else {
            None
        }
    });
    let has_view = view_source.is_some();
    let override_enabled = view_writable_slot.is_none();
    // Geometry overflow (ADR 0099): `wrap` / `wrap-reverse` / `grow` / `stack`. Absent defaults to
    // `grow` for both shapes.
    let min_column = accrete
        .attrs
        .as_ref()
        .and_then(|a| a.min_column.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    // The axis (ADR 0035): absent is `col` — a list of items is what an unlabelled `tiles` means,
    // so every frame that never named a direction keeps the shape it had.
    let dir = accrete
        .attrs
        .as_ref()
        .and_then(|a| a.dir)
        .unwrap_or_default();
    let grid_mode = fields.is_some();
    let overflow_requested = accrete.attrs.as_ref().and_then(|a| a.overflow);
    let mut overflow = overflow_requested.unwrap_or(Overflow::Grow);
    if grid_mode && overflow != Overflow::Grow {
        tracing::warn!(
            "tiles: attrs.overflow {overflow:?} is ignored on a 2D grid (fields present); using grow"
        );
        overflow = Overflow::Grow;
    }
    if !grid_mode && overflow == Overflow::Stack && !matches!(dir, Dir::Row | Dir::RowReverse) {
        tracing::warn!("tiles: attrs.overflow: stack needs dir: row or row-reverse; using wrap");
        overflow = Overflow::Wrap;
    }
    let wall_mode = !grid_mode && min_column.is_some() && overflow == Overflow::Wrap;
    if !grid_mode && min_column.is_some() && overflow != Overflow::Wrap {
        tracing::warn!("tiles: attrs.min_column is a parameter of overflow: wrap; ignoring it");
    }
    if wall_mode {
        if let Some(attrs) = accrete.attrs.as_ref()
            && matches!(attrs.dir, Some(d) if d != Dir::Row)
        {
            tracing::warn!("tiles: attrs.min_column flows items row-major; ignoring attrs.dir");
        }
    } else if grid_mode
        && accrete
            .attrs
            .as_ref()
            .is_some_and(|a| a.min_column.is_some())
    {
        tracing::warn!("tiles: attrs.min_column is ignored when attrs.fields is present");
    }
    let mut own: Vec<String> = vec![
        "tiles".into(),
        if grid_mode { "d2".into() } else { "d1".into() },
    ];
    if wall_mode {
        own.push("wall".into());
    }
    if !grid_mode && overflow == Overflow::Stack {
        own.push("stack".into());
    }
    let header_side_end = grid_mode
        && header
            .as_ref()
            .and_then(|h| h.side)
            .is_some_and(|side| side == HeaderSide::End);
    if header_side_end {
        own.push("head-end".into());
    }
    if window.is_some() {
        // One class says the container is a stage, one custom property says how wide it is: a
        // size-N hook rather than a class per answer, because N is a number and CSS cannot count
        // items. `size: 1` keeps the stack (`rot`) for the non-grid case — one item in the area,
        // the others behind it — which is what "one at a time" always looked like.
        own.push("window".into());
        if window == Some(1) && !grid_mode {
            own.push("rot".into());
        }
    }
    if grid_mode {
        own.push(direction_token(dir).into());
    }
    // Rule tokens in declaration order (ADR 0094): the four words are a set, so the class list
    // reads the same whatever order the frame wrote them in.
    if let Some(rules) = accrete.attrs.as_ref().and_then(|a| a.rules.as_ref()) {
        for rule in [
            Rule::OuterHorizontal,
            Rule::OuterVertical,
            Rule::InnerHorizontal,
            Rule::InnerVertical,
        ] {
            if rules.contains(&rule) {
                own.push(rule_token(rule).into());
            }
        }
    }
    let mut traits: Vec<String> = Vec::new();
    if grid_mode || wall_mode {
        traits.push("grid".into());
    } else {
        traits.push("flex".into());
        traits.extend(direction_traits(dir).iter().map(|s| (*s).to_string()));
    }
    if !grid_mode && !wall_mode && overflow != Overflow::Grow && overflow != Overflow::Stack {
        match overflow {
            Overflow::Wrap => traits.push("wrap".into()),
            Overflow::WrapReverse => traits.push("wrap-reverse".into()),
            Overflow::Grow | Overflow::Stack => {}
        }
    }
    common_traits(&accrete, &mut traits);
    let css = component_class(
        "tiles",
        &own.join(" "),
        &traits.join(" "),
        &external_classes(&accrete),
    );

    // Every entry of a grid is its own track list, all read from one custom property: the header and
    // the body cannot drift apart, and a frame still overrides any of it with CSS. The property is
    // named for FIELDS, not columns, because with `dir: row*` it is the row track list (ADR 0035).
    let mut decls: Vec<String> = Vec::new();
    if let Some(size) = window {
        decls.push(format!("--tile-window: {size};"));
    }
    if let Some(fields) = fields.as_ref() {
        let tracks: Vec<String> = fields
            .iter()
            .map(|c| c.width.clone().unwrap_or_else(|| "minmax(0, 1fr)".into()))
            .collect();
        decls.push(format!("--tile-fields: {};", tracks.join(" ")));
    }
    if wall_mode && let Some(min) = min_column {
        decls.push(format!("--tile-min-column: {min};"));
    }
    let style = if decls.is_empty() {
        None
    } else {
        Some(decls.join(" "))
    };

    // Templates come from `items`; `children` are the default items (ADR 0020, ADR 0067). With no
    // source they are the list, so a table written once still has rows. With a source the drawing
    // casts them into the slot at this first draw — ahead of any rows that arrived first — and from
    // then on the slot is the list, `[]` included.
    let layout: RowLayout = accrete.roles.clone().unwrap_or_default().into();
    let source = use_source_id(&accrete);
    let default_items: Arc<Vec<Arc<Accrete>>> = Arc::new(
        accrete
            .children
            .clone()
            .unwrap_or_default()
            .into_iter()
            .map(Arc::new)
            .collect(),
    );
    // The area is cast at this point — the container's first draw — so the slot holds the drawing's
    // default items as its head rows from now on, and `append` extends them instead of replacing
    // them (ADR 0067). Before the cast the memo would show the defaults; after it, showing the
    // slot's rows *is* showing the defaults, because they are the same rows.
    let slot = source
        .as_deref()
        .map(|name| ctx.cast_list(name, || (*default_items).clone()));
    let items: Memo<Arc<Vec<Arc<Accrete>>>> = {
        let default_items = Arc::clone(&default_items);
        Memo::new(move |_| match &slot {
            Some(slot) => slot.get().rows,
            None => Arc::clone(&default_items),
        })
    };

    // Generic view query (ADR 0108): read the view state through the ordinary SlotBind rules, then
    // apply filter -> stable sort -> page to the list. The raw keys are minted for every row; the
    // shown keys/rows are the query's projection, so a filtered-out row stays in the slot and
    // keeps its identity when it comes back.
    let view_default: TileView = view_source
        .as_ref()
        .and_then(|bind| bind.default.as_ref())
        .map(|value| parse_view(&accrete::json::to_value(value)))
        .unwrap_or_default();
    let view_ctx = ctx.clone();
    let view_raw: Memo<Option<Value>> = Memo::new(move |_| {
        let bind = view_source.as_ref()?;
        let source = bind.as_bind();
        hooks::value_of(&view_ctx, Some(&source), true)
    });
    let view_base: Memo<TileView> = Memo::new(move |_| {
        let default_view = view_default.clone();
        let Some(value) = view_raw.get() else {
            return default_view;
        };
        let has_view_fields = value.as_object().is_some_and(|map| {
            ["sort", "filter", "page", "page_size"]
                .iter()
                .any(|key| map.contains_key(*key))
        });
        if has_view_fields {
            parse_view(&value)
        } else {
            // A shared link slot may only carry selection/hover so far; keep the declared view.
            default_view
        }
    });
    let link_state: Memo<TableLink> = Memo::new(move |_| {
        view_raw
            .get()
            .map(|value| parse_link(&value))
            .unwrap_or_default()
    });
    let view_override = RwSignal::new(None::<TileView>);
    let view_state: Memo<TileView> = Memo::new(move |_| {
        if override_enabled && let Some(view) = view_override.get() {
            return view;
        }
        view_base.get()
    });
    let publish_view: Arc<dyn Fn(TileView) + Send + Sync> = {
        let slot = view_writable_slot.clone();
        let ctx = ctx.clone();
        Arc::new(move |next: TileView| {
            if let Some(slot) = &slot {
                if let Ok(mut payload) = serde_json::to_value(&next) {
                    if let Some(object) = payload.as_object_mut() {
                        object.insert(
                            "filter".into(),
                            serde_json::to_value(&next.filter)
                                .unwrap_or_else(|_| serde_json::Value::Null),
                        );
                        object.insert(
                            "page".into(),
                            serde_json::to_value(next.page)
                                .unwrap_or_else(|_| serde_json::Value::Null),
                        );
                        object.insert(
                            "page_size".into(),
                            serde_json::to_value(next.page_size)
                                .unwrap_or_else(|_| serde_json::Value::Null),
                        );
                    }
                    ctx.merge_local(slot, payload);
                }
            } else {
                view_override.set(Some(next));
            }
        }) as Arc<dyn Fn(TileView) + Send + Sync>
    };
    let filter_text = RwSignal::new(String::new());
    let total_pages: Memo<usize> = Memo::new(move |_| {
        let rows = items.get();
        let view = view_state.get();
        if view.page_size == 0 {
            return 1;
        }
        let mut all = view.clone();
        all.page = 0;
        all.page_size = 0;
        let count = query_indices(&rows[..], &all).len();
        count.div_ceil(view.page_size).max(1)
    });
    let sort_ctx = ctx.clone();
    let on_sort: Option<SortClick> = has_view.then(|| {
        let slot = view_writable_slot.clone();
        Arc::new(move |field: &str| {
            let current = view_state.get_untracked();
            let first_order = current
                .sort
                .first()
                .filter(|key| key.field == field)
                .map(|key| key.order);
            let sort = match first_order {
                Some(TileOrder::Asc) => vec![TileSortKey {
                    field: field.to_string(),
                    order: TileOrder::Desc,
                }],
                Some(TileOrder::Desc) => Vec::new(),
                None => vec![TileSortKey {
                    field: field.to_string(),
                    order: TileOrder::Asc,
                }],
            };
            let mut next = current;
            next.sort = sort;
            if let Some(slot) = &slot {
                if let Ok(mut payload) = serde_json::to_value(&next) {
                    if let Some(object) = payload.as_object_mut() {
                        object.insert(
                            "sort".into(),
                            serde_json::to_value(&next.sort)
                                .unwrap_or_else(|_| Value::Array(Vec::new())),
                        );
                    }
                    sort_ctx.merge_local(slot, payload);
                }
            } else {
                view_override.set(Some(next));
            }
        }) as Arc<dyn Fn(&str) + Send + Sync>
    });
    // Where the arrival positions live. A storage, not a signal: who minted which key is not
    // something anything subscribes to, and it has to outlive every render pass that reads it.
    let born = StoredValue::new(HashMap::<usize, String>::new());
    let raw_keys: Memo<Arc<Vec<String>>> = Memo::new(move |_| {
        let rows = items.get();
        let mut ks = Vec::new();
        born.update_value(|m| ks = tile_keys(&rows[..], m));
        Arc::new(ks)
    });
    let projected: Memo<Arc<Vec<TileRow>>> = Memo::new(move |_| {
        let rows = items.get();
        let raw = raw_keys.get();
        let view = view_state.get();
        let indices = query_indices(&rows[..], &view);
        Arc::new(
            indices
                .into_iter()
                .filter_map(|index| {
                    let key = raw.get(index)?.clone();
                    let row = rows.get(index)?.clone();
                    Some((key, row))
                })
                .collect(),
        )
    });
    let keys: Memo<Arc<Vec<String>>> =
        Memo::new(move |_| Arc::new(projected.get().iter().map(|(key, _)| key.clone()).collect()));
    let index: Memo<Arc<HashMap<String, usize>>> =
        Memo::new(move |_| Arc::new(positions(&keys.get()[..])));

    // The cursor is a KEY, never a position: an item removed ahead of it must not slide the window
    // onto its neighbour. It names the FIRST item of the window; with `size: 1` that is the whole
    // window, so this is the single-item stage in the only case that ever existed.
    let on = RwSignal::new(None::<String>);
    // The window's first key, as the render pass asks it. A slot names it (`step: {slot}`), a
    // clock names the next one (`step: {timer}`), and with no stepper the window follows the tail
    // — the last N items, which for `size: 1` is the newest one that used to hold the area.
    let stepped = step.is_some() && window.is_some();
    let width = window.unwrap_or(0);
    let first: Memo<Option<String>> = Memo::new(move |_| {
        if stepped {
            return on.get();
        }
        let ks = keys.get();
        ks.get(ks.len().saturating_sub(width)).cloned()
    });
    // The window as positions: `start .. start + width`. Empty while a step slot has named no key
    // yet — a page before the first click shows nothing, not something arbitrary.
    let start: Memo<Option<usize>> = Memo::new(move |_| {
        let key = first.get()?;
        index.get().get(&key).copied()
    });
    // Is this key inside the window? No window at all = everything is drawn, so the answer is
    // yes; a window whose start names no item = nothing is.
    let in_stage = move |key: &str| -> bool {
        match (start.get(), window) {
            (Some(s), Some(n)) => index.get().get(key).is_some_and(|at| in_window(*at, s, n)),
            (None, Some(_)) => false,
            (_, None) => true,
        }
    };

    // A slot the world writes: that is what `pages` was — a selection driven from outside (a nav
    // click, a route, another component). No clock.
    if let Some(Step::Slot { slot: name }) = &step {
        // Read the way every other channel is read (ADR 0031 §1): a local assignment wins, and the
        // far side's slot is what is left when there is none.
        let bind = SlotBind {
            name: Some(name.clone()),
            scope: Some(Scope::Both),
            ..SlotBind::default()
        };
        let ctx2 = ctx.clone();
        Effect::new(
            move |_| match staged_key(hooks::value_of(&ctx2, Some(&bind), true)) {
                Some(k) => on.set(Some(k)),
                // Nothing written yet: nothing on stage, which is a page area before the first click.
                None => on.set(None),
            },
        );
    }

    // A clock the node owns, in ms. The floor of 200 is the renderer's: a slower turn is a policy,
    // a zero-length one is a spin. One interval per node, cleared when the node goes away.
    let every = step.as_ref().and_then(|s| match s {
        Step::Timer { timer } => Some(timer.max(&200).to_owned()),
        Step::Slot { .. } => None,
    });
    let rotating = every.is_some() && window.is_some();

    // How many items have had their turn. Rotation walks the queue in the order it was said — an
    // item arriving while another is being read waits behind it, which is what a queue is for.
    let shown = RwSignal::new(0usize);
    if rotating {
        let every = every.unwrap_or(4000);
        let tick_keys = keys;
        // The timer must die with the node: without a handle to clear, an unmounted `tiles` keeps a
        // live callback ticking against signals that no longer exist (a wasm trap, not a leak).
        let tick = set_interval_with_handle(
            move || {
                let ks = tick_keys.get_untracked();
                if ks.is_empty() {
                    on.set(None);
                    return;
                }
                // The item after the one on stage; nobody on stage means the next item that has
                // not had a turn. A key that is gone reads the same as nobody — its item left.
                let next = match on
                    .get_untracked()
                    .and_then(|k| ks.iter().position(|x| *x == k))
                {
                    Some(pos) => pos + 1,
                    None => shown.get_untracked(),
                };
                if next + width <= ks.len() {
                    shown.set(next + 1);
                    on.set(Some(ks[next].clone()));
                } else {
                    // The turn ends with nobody, never by wrapping back to the first item: a
                    // sentence already said should not return every so often.
                    shown.set(ks.len());
                    on.set(None);
                }
            },
            Duration::from_millis(every),
        );
        match tick {
            // `on_cleanup` wants a `Send` closure; the handle is thread-local (a JS timer), so it
            // rides a `SendWrapper` — cleanup runs on the main thread in CSR, where it is the same
            // thing.
            Ok(handle) => {
                let handle = send_wrapper::SendWrapper::new(handle);
                on_cleanup(move || handle.take().clear());
            }
            Err(e) => tracing::warn!("tiles: could not start the rotation timer: {e:?}"),
        }
        // An empty area shows the next unread item at once, so a refusal never waits for a turn
        // that has nothing to wait behind.
        let watch = keys;
        let last_len = RwSignal::new(0usize);
        Effect::new(move |_| {
            let ks = watch.get();
            let before = last_len.get_untracked();
            last_len.set(ks.len());
            if ks.len() < before {
                // A removal addresses items by key (ADR 0031 §4): everything behind the one that
                // left keeps its key and its turn. Only a stage whose item is gone goes blank.
                if on.get_untracked().is_some_and(|k| !ks.contains(&k)) {
                    on.set(None);
                }
                let seen = shown.get_untracked().min(ks.len());
                shown.set(seen);
                return;
            }
            if ks.len() > before && on.get_untracked().is_none() {
                let next = shown.get_untracked();
                if next + width <= ks.len() {
                    shown.set(next + 1);
                    on.set(Some(ks[next].clone()));
                }
            }
        });
    }

    // Many items in one area follow the tail. Which area has a tail is the frame's business (its
    // CSS decides whether it scrolls); following is what "no window" means when it does. ADR 0099:
    // the automatic policy is explicit via `attrs.follow` (absent = true), not tied to geometry.
    let follows = window.is_none()
        && accrete
            .attrs
            .as_ref()
            .and_then(|a| a.follow)
            .unwrap_or(true);

    let link_slot = view_writable_slot.clone();

    // Nested 2D table drill-down (browser state only): a stack of nodes drawn enlarged inside
    // this tiles' own box. Opening zooms the layer out of the source cell; Esc / the back glyph
    // pops one level and zooms it back. No wire field and no slot: the nested table is already a
    // `tiles` node sitting in a cell.
    static DRILL_TOKEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let drill_token = format!(
        "tiles-drill-{}",
        DRILL_TOKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let drills: RwSignal<Vec<DrillFrame>> = RwSignal::new(Vec::new());
    let drill_leaving = RwSignal::new(false);
    let drill_push: Arc<dyn Fn(Accrete, String, (f64, f64, f64, f64)) + Send + Sync> = {
        let drills = drills;
        let token = drill_token.clone();
        Arc::new(move |node, label, origin| {
            let mut stack = drills.get_untracked();
            stack.push(DrillFrame {
                node,
                label,
                origin,
            });
            let index = stack.len() - 1;
            drills.set(stack);
            animate_drill_layer(&token, index, origin, false);
            crate::dom::eval(&format!(
                "setTimeout(function(){{var e=document.getElementById({id:?});if(e)e.focus();}},0);",
                id = token
            ));
        })
    };
    let drill_pop_now: Arc<dyn Fn() + Send + Sync> = {
        let drills = drills;
        let token = drill_token.clone();
        Arc::new(move || {
            let mut stack = drills.get_untracked();
            if stack.pop().is_some() {
                let more = !stack.is_empty();
                drills.set(stack);
                if more {
                    crate::dom::eval(&format!(
                        "setTimeout(function(){{var e=document.getElementById({id:?});if(e)e.focus();}},0);",
                        id = token
                    ));
                } else {
                    crate::dom::eval(
                        "setTimeout(function(){var o=document.querySelector('.tiles-drill');if(o)o.focus();},0);",
                    );
                }
            }
        })
    };
    let drill_pop: Arc<dyn Fn() + Send + Sync> = {
        let drills = drills;
        let leaving = drill_leaving;
        let token = drill_token.clone();
        let pop_now = drill_pop_now.clone();
        Arc::new(move || {
            let stack = drills.get_untracked();
            let Some(frame) = stack.last() else {
                return;
            };
            if leaving.get_untracked() {
                return;
            }
            leaving.set(true);
            let index = stack.len() - 1;
            animate_drill_layer(&token, index, frame.origin, true);
            let pop_now = pop_now.clone();
            let _ = leptos::leptos_dom::helpers::set_timeout_with_handle(
                move || {
                    pop_now();
                    leaving.set(false);
                },
                Duration::from_millis(160),
            );
        })
    };
    let esc = leptos::leptos_dom::helpers::window_event_listener(leptos::ev::keydown, {
        let drills = drills;
        let pop = drill_pop.clone();
        let token = drill_token.clone();
        move |ev: web_sys::KeyboardEvent| {
            if ev.key() != "Escape" || drills.get_untracked().is_empty() {
                return;
            }
            // Only the innermost open overlay answers Esc: focus sits on the overlay (or inside
            // it), so the closest `.tiles-drill` names the instance that owns this level.
            let owner = ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .and_then(|el| el.closest(".tiles-drill").ok().flatten())
                .and_then(|el| el.id().into());
            if owner.is_some_and(|id| id == token) {
                ev.stop_immediate_propagation();
                ev.prevent_default();
                pop();
            }
        }
    });
    on_cleanup(move || esc.remove());
    let drill_ctx: Option<DrillPush> = grid_mode.then(|| drill_push.clone());
    let drill_overlay = {
        let ctx_o = ctx.clone();
        let token = drill_token.clone();
        let pop = drill_pop.clone();
        move || -> AnyView {
            let stack = drills.get();
            if stack.is_empty() {
                return ().into_any();
            }
            let top = stack.len() - 1;
            let layers: Vec<AnyView> = stack
                .iter()
                .enumerate()
                .map(|(i, frame)| {
                    let mut cls = String::from("tiles-drill-layer");
                    if i == top {
                        cls.push_str(" top");
                    }
                    div()
                        .id(format!("{token}-layer-{i}"))
                        .class(cls)
                        .child(render_accrete(&ctx_o, &frame.node))
                        .into_any()
                })
                .collect();
            let label = stack.last().map(|f| f.label.clone()).unwrap_or_default();
            let pop_label = pop.clone();
            div()
                .id(token.clone())
                .class("tiles-drill")
                .attr("role", "group")
                .attr("aria-label", "Nested table")
                .attr("tabindex", "-1")
                .child(
                    button()
                        .attr("type", "button")
                        .class("tiles-drill-back")
                        .attr("aria-label", "Back to the outer table")
                        .attr("title", "Back (Esc)")
                        .on(leptos::ev::click, move |ev: web_sys::MouseEvent| {
                            ev.stop_propagation();
                            pop_label();
                        })
                        .child("‹"),
                )
                .child(span().class("tiles-drill-title").child(label))
                .child(layers)
                .into_any()
        }
    };

    let table_shell = Arc::new(accrete.clone());
    (move || -> AnyView {
        // Subscribing to the item channel and the query projection: a static table subscribes to
        // nothing and renders once.
        let _rows = items.get();
        let _projected = projected.get();
        let current_view = view_state.get();
        let pages = total_pages.get();
        let _filter_text = filter_text.get();
        let link_slot = link_slot.clone();
        let ks = keys.get();
        // Every item stays in the list; the window only decides which of them are ON it, so a
        // paged table keeps the state of the pages around it (that is why `pages` kept every row
        // mounted rather than swapping one in).
        let visible: Vec<String> = ks.iter().cloned().collect();
        let lcx = ctx.clone();
        let layout2 = layout.clone();
        let fields2 = fields.clone();
        let po = parent_owner.clone();
        let drill3 = drill_ctx.clone();
        let table3 = table_shell.clone();
        // Keyed list: the key set is diffed on every slot write, so a new item builds one node and
        // the items above it keep theirs. A row's content is a reactive closure in its own right,
        // so a merge updates that row in place.
        let children = leptos::tachys::view::keyed::keyed(
            visible,
            |k: &String| k.clone(),
            move |_index: usize, key: String| {
                // One owner per tile, under the container's: the keyed diff does not dispose the
                // owners of items that did not change, so their memos outlive an outer re-run.
                let owner = po.with(Owner::new);
                let view = owner.with(|| {
                    let layout = layout2.clone();
                    let fields = fields2.clone();
                    let drill_row = drill3.clone();
                    let table_row = table3.clone();
                    let k2 = key.clone();
                    // Per-row memo: a slot write recomputes the row this key names, and nothing
                    // else. The lookup is a table read (key → position), not a scan.
                    let memo = Memo::new(move |_| {
                        let pos = *index.get().get(&k2)?;
                        projected.get().get(pos).map(|(_, row)| Arc::clone(row))
                    });
                    let rctx = lcx.clone();
                    let name = key;
                    let link_for_row = link_state;
                    let link_slot = link_slot.clone();
                    (move || -> AnyView {
                        let Some(child) = memo.get() else {
                            return div().into_any();
                        };
                        let link = link_for_row.get();
                        // A grid projects each item's fields into cells; the key the item arrived
                        // with stays the identity of ALL of its rows, so stepping and selection
                        // address the same thing they addressed before `columns` existed.
                        if let Some(fields) = &fields {
                            let state = if in_stage(&name) { "" } else { "off" };
                            return entry_rows(
                                &rctx,
                                child.as_ref(),
                                fields,
                                state,
                                0,
                                &link,
                                link_slot.as_deref(),
                                drill_row.as_ref(),
                                Some(table_row.as_ref()),
                            )
                            .into_any();
                        }
                        let inner = match layout.select(child.as_ref()) {
                            Some(template) => match apply_row_template(
                                &template,
                                child.as_ref(),
                                RowHost::Tiles,
                            ) {
                                // ADR 0090: the template may carry a hole (`{type: tiles}`) or
                                // append the item after its own children.
                                Some(shell) => render_accrete(&rctx, &shell),
                                None => render_accrete(&rctx, child.as_ref()),
                            },
                            None => render_accrete(&rctx, child.as_ref()),
                        };
                        if window.is_none() {
                            return inner;
                        }
                        // On stage: the tile needs a handle that can be switched. Which one is
                        // current is a class; what "current" looks like is CSS. Size 1 stacks
                        // them and fades (`.rot`); a wider window just hides the others.
                        let n = name.clone();
                        let cls = move || {
                            if in_stage(&n) {
                                "slide active"
                            } else {
                                "slide off"
                            }
                        };
                        div().class(cls).child(inner).into_any()
                    })
                    .into_any()
                });
                (
                    move |_index: usize| {},
                    OwnedView::new_with_owner(view, owner),
                )
            },
        );

        if follows {
            let id_ = id.clone();
            leptos::task::spawn_local(async move {
                // Following the tail = "open AND at the bottom" (PLAN §17): the old test — "within a
                // screen of the bottom" — dragged a reader who scrolled up a little straight back
                // down. The flag is kept by a scroll listener installed once (our own scrolls keep
                // it true); scrolling up stops the follow, returning to the bottom resumes it.
                //
                // Two triggers, both needed: ① this closure re-runs when the slot is written (an
                // appended item); ② the container or a child changes size — a growing message, a
                // module host expanding (ADR 0012), a chart band rendering — and none of those
                // write the slot. So ② comes from a ResizeObserver plus a subtree MutationObserver,
                // and the test is the same "only follow from the bottom".
                //
                // Growth arrives over several frames, so a single jump stops at an intermediate
                // value (measured 20–480px short). A triggered follow therefore re-pins each tick
                // until the extent holds for three ticks or the reader leaves.
                crate::dom::eval(&format!(
                    r#"
                    var e = document.getElementById("{id_extra}");
                    if (e) {{
                        if (!e.dataset.tailInit) {{
                            e.dataset.tailInit = "1";
                            // Last position we pinned: it tells "this scroll was ours" from "the
                            // reader moved" — growth often arrives after the scroll event, so
                            // reading the live value would count our own pin as a leave.
                            var expect = -1;
                            var chasing = false;
                            var maxOf = function () {{ return e.scrollHeight - e.clientHeight; }};
                            var pin = function () {{
                                if (e.dataset.atTail === "0") {{ return; }}
                                var max = maxOf();
                                expect = max;
                                e.scrollTop = max;
                            }};
                            // setTimeout, not rAF: on slow machines rAF was measured at second
                            // scale and the chase fell behind.
                            var chase = function () {{
                                pin();
                                if (chasing) {{ return; }}
                                chasing = true;
                                var last = -1, stable = 0, t0 = Date.now();
                                var tick = function () {{
                                    pin();
                                    var now = maxOf();
                                    stable = (now === last) ? stable + 1 : 0;
                                    last = now;
                                    if (e.dataset.atTail === "0" || stable >= 3 ||
                                        Date.now() - t0 > 2000) {{
                                        chasing = false;
                                        return;
                                    }}
                                    setTimeout(tick, 40);
                                }};
                                setTimeout(tick, 40);
                            }};
                            var atTail = function () {{
                                // At the end, or back at the position we pinned, still counts as
                                // following (a reader who scrolls to the end lands in the first
                                // case); only a clear move away from both means they left.
                                var max = maxOf();
                                if (Math.abs(e.scrollTop - max) <= 2 ||
                                    (expect >= 0 && Math.abs(e.scrollTop - expect) <= 2)) {{
                                    e.dataset.atTail = "1";
                                    return;
                                }}
                                e.dataset.atTail = "0";
                            }};
                            var ro = new ResizeObserver(chase);
                            var observeChildren = function () {{
                                ro.disconnect();
                                ro.observe(e);
                                for (var i = 0; i < e.children.length; i++) {{
                                    ro.observe(e.children[i]);
                                }}
                            }};
                            new MutationObserver(function (recs) {{
                                for (var i = 0; i < recs.length; i++) {{
                                    if (recs[i].type === "childList") {{ observeChildren(); break; }}
                                }}
                                chase();
                            }}).observe(e, {{ childList: true, subtree: true,
                                              characterData: true, attributes: true }});
                            observeChildren();
                            e.addEventListener("scroll", atTail, {{ passive: true }});
                            // A freshly mounted viewport opens at the tail: switching to a list
                            // whose rows are already present must not start at scrollTop 0.
                            e.dataset.atTail = "1";
                        }}
                        chase();
                    }}
                    "#,
                    id_extra = id_,
                ));
            });
        }

        // The header sits at the start of the item flow and outside the keyed list: it is one line
        // for the whole grid, not one per item, so it must not be rebuilt when an item arrives.
        // `header.side: end` moves it to the other end (ADR 0099) — the line axis IS the fields axis.
        let head = header
            .as_ref()
            .zip(fields.as_ref())
            .map(|(h, f)| head_view(h, f, dir, &current_view.sort, on_sort.clone()));

        // Table toolbar for `tiles` with a view query (ADR 0108): a filter input and pagination
        // controls. Filtering matches string fields with `like` and numeric terms with equality;
        // the page cursor and page size are view-local unless a writable view slot is bound.
        let toolbar = if has_view && grid_mode && fields.is_some() {
            let keys: Vec<String> = fields
                .as_ref()
                .map(|fields| fields.iter().map(|field| field.key.clone()).collect())
                .unwrap_or_default();
            let apply_filter = Arc::clone(&publish_view);
            let apply_filter_term: Arc<dyn Fn(String) + Send + Sync> = {
                let keys = keys.clone();
                let apply_filter = Arc::clone(&apply_filter);
                Arc::new(move |raw: String| {
                    let term = raw.trim().to_string();
                    filter_text.set(term.clone());
                    let mut next = view_state.get_untracked();
                    if term.is_empty() {
                        next.filter = None;
                    } else {
                        let mut clauses: Vec<TilePredicate> = Vec::new();
                        for field in &keys {
                            clauses.push(TilePredicate::Like {
                                field: field.clone(),
                                pattern: format!("*{term}*"),
                                ignore_case: true,
                            });
                            if let Ok(number) = term.parse::<f64>() {
                                clauses.push(TilePredicate::Compare {
                                    field: field.clone(),
                                    cmp: TileCompare::Eq,
                                    value: accrete::Value::Float(number),
                                });
                            }
                        }
                        next.filter = Some(TilePredicate::Or { clauses });
                    }
                    next.page = 0;
                    apply_filter(next);
                })
            };
            let filter_change = Arc::clone(&apply_filter_term);
            let filter_key = Arc::clone(&apply_filter_term);
            let filter_input = input()
                .attr("type", "text")
                .attr("placeholder", "Filter… (Enter)")
                .attr("aria-label", "Filter table rows")
                .class("tiles-filter")
                .prop("value", filter_text.get())
                .on(leptos::ev::change, move |ev| {
                    let term = ev
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                        .map(|input| input.value())
                        .unwrap_or_default();
                    filter_change(term);
                })
                .on(leptos::ev::keydown, move |ev| {
                    if ev.key() == "Enter" {
                        ev.prevent_default();
                        let term = ev
                            .target()
                            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                            .map(|input| input.value())
                            .unwrap_or_default();
                        filter_key(term);
                    }
                })
                .into_any();
            let page = current_view.page.min(pages.saturating_sub(1));
            let apply_prev = Arc::clone(&publish_view);
            let prev = button()
                .attr("type", "button")
                .class("tiles-page-btn")
                .prop("disabled", page == 0)
                .on(leptos::ev::click, move |_| {
                    let mut next = view_state.get_untracked();
                    next.page = next.page.saturating_sub(1);
                    apply_prev(next);
                })
                .child("‹")
                .into_any();
            let apply_next = Arc::clone(&publish_view);
            let next_button = button()
                .attr("type", "button")
                .class("tiles-page-btn")
                .prop("disabled", page + 1 >= pages)
                .on(leptos::ev::click, move |_| {
                    let mut next = view_state.get_untracked();
                    next.page = next.page.saturating_add(1);
                    apply_next(next);
                })
                .child("›")
                .into_any();
            let page_info = span()
                .class("tiles-page-info")
                .child(format!("{} / {}", page + 1, pages))
                .into_any();
            let mut size_buttons: Vec<AnyView> = vec![
                span().class("tiles-page-label").child("Rows").into_any(),
            ];
            for size in [5usize, 10, 20, 0] {
                let apply_size = Arc::clone(&publish_view);
                let selected = current_view.page_size == size;
                let label = if size == 0 {
                    "All".to_string()
                } else {
                    size.to_string()
                };
                size_buttons.push(
                    button()
                        .attr("type", "button")
                        .class(if selected {
                            "tiles-page-size selected"
                        } else {
                            "tiles-page-size"
                        })
                        .on(leptos::ev::click, move |_| {
                            let mut next = view_state.get_untracked();
                            next.page_size = size;
                            next.page = 0;
                            apply_size(next);
                        })
                        .child(label)
                        .into_any(),
                );
            }
            Some(
                div()
                    .class("tiles-toolbar")
                    .child(vec![
                        filter_input,
                        prev,
                        page_info,
                        next_button,
                        div().class("tiles-page-sizes").child(size_buttons).into_any(),
                    ])
                    .into_any(),
            )
        } else {
            None
        };

        // The built-in pager bars (ADR 0100): one bar per item/position, the window's first item
        // highlighted. It is state display only — no click, no slot write, no protocol; control
        // remains `step` (timer or slot). Reactive on `start` so a clock tick or slot write moves
        // the active bar without rebuilding the tiles.
        let bars = indicator.map(|side| {
            let side = match side {
                Indicator::Top => "top",
                Indicator::Bottom => "bottom",
                Indicator::Left => "left",
                Indicator::Right => "right",
            };
            let ks = keys;
            let st = start;
            move || -> AnyView {
                let keys_now = ks.get();
                let at = st.get();
                let bars: Vec<AnyView> = keys_now
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        span()
                            .class(if at == Some(i) {
                                "tiles-bar active"
                            } else {
                                "tiles-bar"
                            })
                            .into_any()
                    })
                    .collect();
                div()
                    .class("tiles-indicator")
                    .attr("data-side", side)
                    .attr("aria-hidden", "true")
                    .child(bars)
                    .into_any()
            }
        });

        div()
            .id(id.as_str())
            .class(css.as_str())
            .style(style.clone().unwrap_or_default())
            .child(toolbar)
            .child(head)
            .child(children)
            .child(bars)
            .child(drill_overlay())
            .into_any()
    })
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(id: Option<&str>) -> Arc<Accrete> {
        let mut v = json!({
            "type": "text",
            "slot": {"value": { "default": "x" }}
        });
        if let Some(i) = id {
            v.as_object_mut().unwrap().insert("id".into(), i.into());
        }
        Arc::new(serde_json::from_value(v).unwrap())
    }

    fn node(v: Value) -> Accrete {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn children_of_a_row_become_a_standalone_grid_of_the_same_shape() {
        let shell: Tiles = serde_json::from_value(json!({
            "type": "tiles",
            "id": "outer",
            "attrs": {"fields": [{"key": "name", "title": "Name"}]},
            "slot": {"value": {"name": "orders"}},
            "children": [{"type": "entry", "id": "p"}]
        }))
        .unwrap();
        let kid = node(json!({"type": "entry", "id": "c", "children": []}));
        let sub = child_table(&shell, &[&kid]);
        match sub {
            Accrete::tiles(t) => {
                assert!(t.id.is_none(), "the outer table owns its DOM id");
                assert!(
                    t.slot.is_none(),
                    "children are static rows, not the outer slot"
                );
                assert_eq!(t.children.as_ref().map(Vec::len), Some(1));
                assert_eq!(
                    t.attrs
                        .as_ref()
                        .and_then(|a| a.fields.as_ref())
                        .map(Vec::len),
                    Some(1)
                );
            }
            _ => panic!("expected a tiles node"),
        }
    }

    #[test]
    fn empty_string_ids_are_positional_not_a_shared_key() {
        // The append boundary treats id:"" as no identity (positional, repeatable);
        // the render key must agree, or two such rows collide on "" and keyed() drops one.
        let rows = vec![row(Some("")), row(Some(""))];
        let mut born = HashMap::new();
        let keys = tile_keys(&rows, &mut born);
        assert_ne!(keys[0], keys[1], "two anonymous rows must not share a key");
        assert!(
            keys.iter().all(|k| !k.is_empty()),
            "no render key is the empty string"
        );
    }

    /// An entry is a list of named fields: the name is the child's `role`, so a field projects
    /// by name and reordering the children cannot move a value into another field. A field whose
    /// children are ALL entries holds a list of them (the nested rows); a field that mixes entries
    /// and values stays a plain cell, because drawing half of it as hierarchy would hide the
    /// frame's mistake.
    #[test]
    fn a_field_holds_a_value_or_a_list_of_entries() {
        let entry = node(json!({
            "type": "entry",
            "children": [
                {"type": "text", "attrs": {"role": "name"},
                 "slot": {"value": {"default": "x"}}},
                {"type": "frame", "attrs": {"role": "options"},
                 "children": [
                    {"type": "entry", "id": "a"},
                    {"type": "entry", "id": "b"}
                 ]},
                {"type": "frame", "attrs": {"role": "mixed"},
                 "children": [
                    {"type": "entry", "id": "c"},
                    {"type": "text", "attrs": {"role": "name"}}
                 ]}
            ]
        }));

        // A field with a value: the cell it lands in is that node, and it nests nothing.
        let name = child_by_key(&entry, "name").expect("name");
        assert!(child_entries(name).is_empty());

        // All entries = a list: those become the child rows under this row.
        let options = child_by_key(&entry, "options").expect("options");
        assert_eq!(child_entries(options).len(), 2);

        // Entries and values together = not a hierarchy.
        let mixed = child_by_key(&entry, "mixed").expect("mixed");
        assert!(
            child_entries(mixed).is_empty(),
            "a mix is not a list of entries"
        );

        // A key no field answers is a hole in the entry, not an error.
        assert!(child_by_key(&entry, "price").is_none());

        // Two fields with one name are one field, and the first is the one the frame wrote first
        // (the same rule `positions` follows).
        let dup = node(json!({
            "type": "entry",
            "children": [
                {"type": "text", "attrs": {"role": "n"}, "slot": {"value": {"default": "first"}}},
                {"type": "text", "attrs": {"role": "n"}, "slot": {"value": {"default": "second"}}}
            ]
        }));
        assert_eq!(
            child_by_key(&dup, "n")
                .and_then(|f| f.value_source())
                .and_then(|b| b.default)
                .map(|v| accrete::json::to_value(&v)),
            Some(json!("first"))
        );

        // An empty field is not a list either: `is_empty` would otherwise say "all entries" of
        // nothing and the row would vanish.
        let empty = node(json!({"type": "frame", "attrs": {"role": "e"}, "children": []}));
        assert!(child_entries(&empty).is_empty());
    }

    /// An entry is the item, so the key a grid addresses it by is the entry's OWN id — never one
    /// of its fields' selectors, and never the position it happens to sit at.
    #[test]
    fn an_entry_is_keyed_by_its_own_id() {
        let named = |id: &str| Arc::new(node(json!({"type": "entry", "id": id, "children": []})));
        let anon = || Arc::new(node(json!({"type": "entry", "children": []})));
        let (a, b) = (named("853736"), named("56459"));

        let mut born = HashMap::new();
        assert_eq!(
            tile_keys(&[a.clone(), b.clone()], &mut born),
            vec!["853736", "56459"]
        );

        // Removing the head renames nothing behind it.
        assert_eq!(
            tile_keys(std::slice::from_ref(&b), &mut born),
            vec!["56459"]
        );

        // An entry that names nothing borrows its arrival position, once.
        let x = anon();
        assert_eq!(tile_keys(std::slice::from_ref(&x), &mut born), vec!["#0"]);
        assert_eq!(tile_keys(&[b], &mut born), vec!["56459"]);
    }

    /// A two-row header reads its groups off the field keys: split on `/`, everything before the
    /// last one is the group, the rest is the leaf. A key with no `/` is its own group. Runs are
    /// contiguous because the header has to read in the order the fields are written.
    #[test]
    fn a_two_row_header_groups_fields_by_key_prefix() {
        let fld = |key: &str| Field {
            key: key.into(),
            ..Field::default()
        };
        let fields = [
            fld("qty"),
            fld("price/retail"),
            fld("price/wholesale"),
            fld("name"),
        ];
        assert_eq!(
            head_groups(&fields[..]),
            vec![
                ("qty".to_string(), 1),
                ("price".to_string(), 2),
                ("name".to_string(), 1),
            ]
        );

        // Only the last slash splits, so a deeper path groups under its parent path — and the leaf
        // is what the cell title falls back to.
        assert_eq!(key_parts("price"), ("price", "price"));
        assert_eq!(key_parts("price/retail"), ("price", "retail"));
        assert_eq!(key_parts("price/retail/list"), ("price/retail", "list"));
    }

    #[test]
    fn an_item_with_an_id_is_addressed_by_it() {
        let rows = [row(Some("a")), row(Some("b"))];
        let mut born = HashMap::new();
        assert_eq!(tile_keys(&rows, &mut born), vec!["a", "b"]);
    }

    /// ADR 0035 / ADR 0093: the direction is the way the ITEMS flow. In the grid mode (`fields`
    /// present) it is the component's own token (`dir-*`, component.css rules — the direction decides
    /// which axis the field tracks sit on); in the list mode it is the shared flex traits
    /// (`col` / `rev`); geometry overflow is the separate `Overflow` axis (ADR 0099).
    #[test]
    fn the_four_directions_become_classes() {
        assert_eq!(direction_token(Dir::Row), "dir-row");
        assert_eq!(direction_token(Dir::RowReverse), "dir-row-reverse");
        assert_eq!(direction_token(Dir::Col), "dir-col");
        assert_eq!(direction_token(Dir::ColReverse), "dir-col-reverse");
        assert!(direction_traits(Dir::Row).is_empty());
        assert_eq!(direction_traits(Dir::RowReverse), &["rev"]);
        assert_eq!(direction_traits(Dir::Col), &["col"]);
        assert_eq!(direction_traits(Dir::ColReverse), &["col", "rev"]);
    }

    /// The default is `col`, not flex's `row`: a `tiles` is a list of items, so a `tiles` that names
    /// no direction is a vertical list. It is the one place this vocabulary deliberately differs
    /// from flex, and it is pinned here so it cannot flip silently again.
    #[test]
    fn a_tiles_with_no_dir_is_a_vertical_list() {
        assert_eq!(Dir::default(), Dir::Col);
        assert_eq!(direction_traits(Dir::default()), &["col"]);
        assert_eq!(direction_token(Dir::default()), "dir-col");
    }

    /// The rule the whole file follows: an item without a key borrows the position it had when it
    /// arrived, and that number is never recomputed. Removing the head must not rename the rest.
    #[test]
    fn a_positional_key_is_read_once_at_insertion() {
        let a = row(None);
        let b = row(None);
        let c = row(None);
        let mut born = HashMap::new();

        assert_eq!(
            tile_keys(&[a.clone(), b.clone()], &mut born),
            vec!["#0", "#1"]
        );

        // `a` is removed: `b` is now first in the list, but it is still the item that arrived
        // second, and it keeps the key it was given.
        assert_eq!(tile_keys(std::slice::from_ref(&b), &mut born), vec!["#1"]);

        // A new item entering at the front is read at the front, once.
        assert_eq!(
            tile_keys(&[c.clone(), b.clone()], &mut born),
            vec!["#0", "#1"],
            "the newcomer arrived at 0; `b` keeps its own key"
        );
        assert_eq!(tile_keys(std::slice::from_ref(&b), &mut born), vec!["#1"]);
    }

    /// A key must not outlive its item: a later item that happens to land in the same allocation
    /// would otherwise inherit a dead key and look like the item that left.
    #[test]
    fn a_departed_item_is_forgotten() {
        let a = row(None);
        let mut born = HashMap::new();
        assert_eq!(tile_keys(std::slice::from_ref(&a), &mut born), vec!["#0"]);
        drop(a);
        assert!(tile_keys(&[], &mut born).is_empty());
        assert!(born.is_empty(), "the map holds no dead arrivals");
    }

    #[test]
    fn positions_follow_the_list_not_the_key() {
        let pos = positions(&["b".to_string(), "a".to_string()]);
        assert_eq!(pos["b"], 0);
        assert_eq!(pos["a"], 1);
    }

    #[test]
    fn duplicate_keys_keep_the_first_hit() {
        // Two rows with one id: the first wins, as a linear `find` did.
        assert_eq!(positions(&["dup".into(), "dup".into()])["dup"], 0);
    }

    /// A window is N consecutive positions from the cursor — one is a page, forty is a paged table,
    /// and there is no second rule. Past the end it is simply shorter.
    #[test]
    fn a_window_is_n_consecutive_positions() {
        // `size: 1`: only the cursor's item is on stage — the old `stage: one`, unchanged.
        assert!(in_window(3, 3, 1));
        assert!(!in_window(2, 3, 1));
        assert!(!in_window(4, 3, 1));

        // `size: 3`: the cursor and the two behind it, and nothing before the cursor.
        let on: Vec<usize> = (0..6).filter(|at| in_window(*at, 2, 3)).collect();
        assert_eq!(on, vec![2, 3, 4]);

        // A cursor near the tail gives a shorter window rather than wrapping to the head.
        assert!(in_window(5, 4, 3));
        assert!(!in_window(1, 4, 3));
    }

    #[test]
    fn a_step_slot_names_a_key() {
        assert_eq!(staged_key(Some(json!("home"))), Some("home".into()));
        // The emit wrapper every local write takes (ADR 0010): the payload is the key.
        assert_eq!(
            staged_key(Some(
                json!({ "dest": "page", "id": "tabs", "data": "docs" })
            )),
            Some("docs".into())
        );
        // Anything else names nothing rather than something arbitrary.
        assert_eq!(staged_key(Some(json!({ "dest": "page" }))), None);
        assert_eq!(staged_key(Some(json!(2))), None);
        assert_eq!(staged_key(None), None);
    }
}
