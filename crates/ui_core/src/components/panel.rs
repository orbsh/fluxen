//! Panel: a "content area that appears/disappears" (`accrete::Panel`).
//!
//! The frame has one name only, `panel`, and two axes say what it is (ADR 0030):
//!
//! ```text
//!   place: inline                         takes layout, pushes the content below down (formerly fold)
//!   place: anchor                         floats beside the trigger, a local switch (formerly popup)
//!   place: anchor + shown                 floats beside the trigger, follows that slot (autocomplete)
//!   place: viewport + shown               covers the viewport, follows that slot (formerly layer)
//!   place: viewport                       covers the viewport, a local switch (drawer)
//! ```
//!
//! This used to be three files (`fold.rs` / `popup.rs` / `layer.rs`), each shape with its own geometry and state machine,
//! and a rewrite measured no gain. So the three implementations moved into this file as they were, as private functions beside `drawer_`:
//!
//! ```text
//!   inline_       place: inline            —— one grid row: icon + header + body
//!   anchor_       place: anchor            —— relatively positioned trigger + absolutely positioned float
//!   anchor_shown_ place: anchor + shown    —— the same float, a non-empty slot means open
//!   overlay_      place: viewport + shown  —— inline geometry + "a non-empty slot means shown"
//!   drawer_       place: viewport          —— edge-flush sidebar + mask click / Esc
//! ```
//!
//! Function names take the words of the axes (inline / anchor / overlay), not the retired node names (fold / popup / layer):
//! in this file one word means one thing only, and `place` says precisely where it sits. CSS class names (`.popup`, `.layer`,
//! `.panel-trigger` …) are unchanged: those are words of the page stylesheet, not words of the model.
//!
//! The child convention splits by `place`: an `inline` panel's `children` are all body (the whole row is the switch); in the other three cells
//! `children[0]` is the trigger and `children[1]` is the body (a `shown` panel may omit the trigger, since shown/hidden
//! is decided by the slot). A missing body is a frame error, not "half a panel can be rendered".

use crate::Ctx;
use crate::components::addon::{HIDDEN_STYLE, payload_is_empty};
use crate::ctx::{render_accrete, render_children};
use crate::hooks::{extract, use_common_css};
use crate::rough;
use accrete::{AccreteOps, Direction, Panel, PanelAttr, PanelPlace, Source};
use leptos::ev::{click, keydown};
use leptos::html::*;
use leptos::leptos_dom::helpers::window_event_listener;
use leptos::prelude::*;
use serde_json::Value;
use std::cell::Cell;
use wasm_bindgen::JsCast;

thread_local! {
    /// One anchor-name per anchor panel: the name lives in the document's anchor registry, so two
    /// panels sharing one would make each other's float land on the wrong trigger. Monotonic and
    /// renderer-internal — never on the wire.
    static NEXT_ANCHOR: Cell<u64> = const { Cell::new(1) };
}

fn next_anchor_name() -> String {
    NEXT_ANCHOR.with(|n| {
        let id = n.get();
        n.set(id + 1);
        format!("--fx-panel-{id}")
    })
}

/// The direction word for CSS (`[data-dir]`): absent behaves as `D`, the historical default
/// (`.popup > .body` used to sit at `top: 100%`).
fn dir_key(direction: Option<&Direction>) -> &'static str {
    match direction {
        Some(Direction::U) => "u",
        Some(Direction::R) => "r",
        Some(Direction::L) => "l",
        _ => "d",
    }
}

/// A floating cell draws in the top layer (the Popover API), not in the page's stacking order:
/// a panel inside a tile row (`.tiles > *` carries `translate`, which makes a stacking context
/// and a fixed containing block) or inside any ancestor that creates one was painted under the
/// following siblings and clipped by scroll containers — the z-index never left that context.
/// Top layer is the browser's own "above every stacking context" surface, whatever the ancestors do.
fn top_layer_show(el: &web_sys::HtmlElement) {
    if el.matches(":popover-open").unwrap_or(false) {
        return;
    }
    if let Err(err) = el.show_popover() {
        tracing::warn!("panel: showPopover failed: {err:?}");
    }
}

fn top_layer_hide(el: &web_sys::HtmlElement) {
    if !el.matches(":popover-open").unwrap_or(false) {
        return;
    }
    if let Err(err) = el.hide_popover() {
        tracing::warn!("panel: hidePopover failed: {err:?}");
    }
}

pub fn panel_(accrete: Panel, ctx: &Ctx, id: String) -> AnyView {
    let attrs = accrete.attrs.clone().unwrap_or_default();
    // The second axis is the channel's presence, not a separate enum (ADR 0030 §5): a panel that
    // declares `shown` follows that slot; without it, a local switch decides. `inline` reads only
    // `shown.default` (its initial open state) — it is always in the flow, so there is no state to
    // follow; the other two places read the slot.
    match (attrs.place, accrete.shown.is_some()) {
        (PanelPlace::Inline, _) => inline_(accrete, ctx, id, attrs),
        (PanelPlace::Anchor, true) => anchor_shown_(accrete, ctx, id, attrs),
        (PanelPlace::Anchor, false) => anchor_(accrete, ctx, id, attrs),
        (PanelPlace::Viewport, true) => overlay_(accrete, ctx, id, attrs),
        (PanelPlace::Viewport, false) => drawer_(accrete, ctx, id, attrs),
    }
}

/// `place: inline`: a collapsible area that takes layout (always a local switch).
///
/// One grid row (icon / header / body in columns 3/4), the whole row clickable. The `children` are all body — this cell has no trigger
/// and body split, so opening is just putting the body into the grid. The initial open state reads the boolean of `shown.default`
/// (there is no state to follow: the row is in the flow either way).
fn inline_(accrete: Panel, ctx: &Ctx, id: String, _attrs: PanelAttr) -> AnyView {
    let ctx = ctx.clone();
    let mut css = vec!["grid"];
    css.push(id.as_str());
    use_common_css(&mut css, &accrete);
    let css = css.join(" ");

    let show = RwSignal::new(
        accrete
            .shown
            .as_ref()
            .and_then(|b| b.default.clone())
            .and_then(|x| x.as_bool())
            .unwrap_or_default(),
    );
    let children = accrete.children.clone().unwrap_or_default();

    (move || -> AnyView {
        let s = show.get();
        let onclick = move |_: web_sys::MouseEvent| {
            show.set(!show.get());
        };

        let b: AnyView = if s {
            div().child(render_children(&ctx, &children)).into_any()
        } else {
            div().into_any()
        };

        let icon_class = if s { "icon open" } else { "icon close " };
        div()
            .id(id.as_str())
            .class(css.as_str())
            .style("grid-template-columns: auto 1fr;".to_string())
            .on(click, onclick)
            .child(
                div()
                    .class(icon_class)
                    .style("height: 100%; aspect-ratio: 1 / 1;".to_string()),
            )
            .child(div())
            .child(div())
            .child(b)
            .into_any()
    })
    .into_any()
}

/// `place: anchor`: a float hugging the trigger, always a local switch (ADR 0026).
///
/// Showing/hiding used to be CSS `:hover` (`.popup:hover > .body` in `core.css`) — a state only pointer
/// devices have: a touch screen has no hover, so the float simply would not open. Now the state is the local signal `show`: a trigger click
/// toggles it, Esc and a click outside close it. `sub[0]` is the trigger, `sub[1]` is the float content; missing one draws nothing.
fn anchor_(accrete: Panel, ctx: &Ctx, id: String, attrs: PanelAttr) -> AnyView {
    let ctx = ctx.clone();
    let mut css = vec!["popup", "flex"];
    use_common_css(&mut css, &accrete);
    let base = css.join(" ");
    // The float body lives in the top layer and is placed by CSS anchor positioning against
    // this root (the trigger's box): the name is per-instance, the direction word is data-dir.
    let anchor = next_anchor_name();
    let mut style = attrs.direction_style();
    if !style.is_empty() {
        style.push_str("; ");
    }
    style.push_str(&format!("anchor-name: {anchor};"));
    let direction = dir_key(attrs.direction.as_ref());

    let subs = accrete.children.clone().unwrap_or_default();
    let trigger = subs.first().cloned();
    let body = subs.get(1).cloned();
    // A click outside closes it, as a float should — unless the panel says it must not (a float that
    // holds unsent work is one). Esc stays: the keyboard is not "outside", it is a way out.
    let dismiss = attrs.dismiss.unwrap_or(true);

    let show = RwSignal::new(false);
    let root = NodeRef::<Div>::new();

    // The two legs of closing: Esc, and "a click outside the float". Both hang on window — the float is an overlay, so a click may
    // land anywhere outside it, and listening inside the container alone would miss it. The listeners die with the component's scope (the handle is
    // removed in cleanup), otherwise every rebuild would add one.
    {
        let on_key = window_event_listener(keydown, move |ev| {
            if ev.key() == "Escape" {
                show.set(false);
            }
        });
        let on_click = window_event_listener(click, move |ev| {
            if !dismiss || !show.get_untracked() {
                return;
            }
            // A click inside its own subtree (trigger included) does not count as outside; the trigger itself flips the state.
            let inside = root
                .get_untracked()
                .zip(ev.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()))
                .map(|(el, target)| el.contains(Some(&target)))
                .unwrap_or(false);
            if !inside {
                show.set(false);
            }
        });
        on_cleanup(move || {
            on_key.remove();
            on_click.remove();
        });
    }

    let trigger_view = {
        let ctx = ctx.clone();
        move || match &trigger {
            Some(t) => render_accrete(&ctx, t),
            None => ().into_any(),
        }
    };
    let body_ref = NodeRef::<Div>::new();
    let body_view = {
        let ctx = ctx.clone();
        let anchor = anchor.clone();
        move || -> AnyView {
            if !show.get() {
                return ().into_any();
            }
            match &body {
                Some(b) => {
                    let ctx = ctx.clone();
                    div()
                        .class("flex body")
                        .attr("popover", "manual")
                        .style(format!("position-anchor: {anchor}; display: flex;"))
                        .node_ref(body_ref)
                        .child(render_accrete(&ctx, b))
                        .into_any()
                }
                None => ().into_any(),
            }
        }
    };

    // The body enters the top layer when it exists; removing the node while closed also drops it
    // from the top layer, so the hide leg is only a cheap guard.
    {
        Effect::new(move |_| {
            let open = show.get();
            let el = body_ref.get();
            if let Some(el) = el {
                if open {
                    top_layer_show(&el);
                } else {
                    top_layer_hide(&el);
                }
            }
        });
    }

    div()
        // Identity: a panel must be findable (`portal` points into it, other selectors point at it, debugging can see it).
        .id(id)
        .attr("data-dir", direction)
        .class(move || {
            if show.get() {
                format!("{base} open")
            } else {
                base.clone()
            }
        })
        .style(style)
        .node_ref(root)
        .child(
            div()
                .class("flex trigger")
                .on(click, move |_| show.update(|s| *s = !*s))
                .child(trigger_view),
        )
        .child(body_view)
        .into_any()
}

/// Clear the slot that decides a panel's existence: the local assignment, or the node in a data slot.
/// One function because "closing is emptying" is one rule for every `shown` cell (ADR 0012).
fn clear_shown(ctx: &Ctx, local: &Option<String>, data: &Option<String>) {
    if let Some(slot) = local {
        ctx.slot_for_value(slot).set(None);
    } else if let Some(src) = data {
        ctx.slot_for_data(src).set(None);
    }
}

/// Is the panel's area there? One rule, read from whichever plane the channel names.
fn shown_now(
    ctx: &Ctx,
    local: &Option<String>,
    data: &Option<String>,
    inline: &Option<Value>,
    path: &Option<String>,
) -> bool {
    !payload_is_empty(&read_payload(ctx, local, data, inline, path))
}

/// `place: anchor` with `shown`: the float whose existence follows a slot — the autocomplete popup.
///
/// The geometry is `anchor_`'s (the trigger stays in the flow, the body is absolutely positioned beside
/// it, and `.open` on the root is the only switch `core.css` reads). What changes is who holds the
/// switch: a non-empty bound slot means the float is there, so **opening is a write** (the producer's, or
/// a sink in the page) and **closing clears the slot** — Esc, a click outside, or a press on the trigger.
/// Clearing rather than hiding keeps ADR 0012's one state: with the slot empty the next write is
/// necessarily a new value, so a same-value short circuit cannot block a reopen. A press on the trigger
/// closes an open float — unless it lands in something being edited, since this cell's usual trigger is
/// the text box the suggestions are for. A press while the float is closed does nothing on purpose: the
/// page cannot conjure a value out of an empty slot, and a local "open anyway" bit is the second state
/// this cell exists to avoid.
///
/// The body stays mounted while hidden (a closed manual popover with inline `display: none`), so a
/// suggestion list keeps its rows and its scroll between openings instead of rebuilding on each one.
/// While open it draws in the top layer, placed by anchor positioning beside the trigger.
fn anchor_shown_(accrete: Panel, ctx: &Ctx, id: String, attrs: PanelAttr) -> AnyView {
    let ctx = ctx.clone();
    let mut css = vec!["popup", "flex"];
    use_common_css(&mut css, &accrete);
    let base = css.join(" ");
    let anchor = next_anchor_name();
    let mut style = attrs.direction_style();
    if !style.is_empty() {
        style.push_str("; ");
    }
    style.push_str(&format!("anchor-name: {anchor};"));
    let direction = dir_key(attrs.direction.as_ref());
    let dismiss = attrs.dismiss.unwrap_or(true);

    let (local_slot, data_source, inline, path) = bind_slot(accrete.shown.as_ref());
    let subs = accrete.children.clone().unwrap_or_default();
    let trigger = subs.first().cloned();
    let body = subs.get(1).cloned();
    let root = NodeRef::<Div>::new();

    // The two legs of closing, hung on window for the same reason `anchor_` hangs them there: the float
    // is an overlay, so a click may land anywhere outside it. Both clear the slot; the trigger's own
    // press closes too, and a press inside the subtree does not count as "outside".
    {
        let (c, l, d, i, p) = (
            ctx.clone(),
            local_slot.clone(),
            data_source.clone(),
            inline.clone(),
            path.clone(),
        );
        let on_key = window_event_listener(keydown, move |ev| {
            if ev.key() == "Escape" && shown_now(&c, &l, &d, &i, &p) {
                clear_shown(&c, &l, &d);
            }
        });
        let (c, l, d, i, p) = (
            ctx.clone(),
            local_slot.clone(),
            data_source.clone(),
            inline.clone(),
            path.clone(),
        );
        let on_click = window_event_listener(click, move |ev| {
            if !dismiss || !shown_now(&c, &l, &d, &i, &p) {
                return;
            }
            let inside = root
                .get_untracked()
                .zip(ev.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()))
                .map(|(el, target)| el.contains(Some(&target)))
                .unwrap_or(false);
            if !inside {
                clear_shown(&c, &l, &d);
            }
        });
        on_cleanup(move || {
            on_key.remove();
            on_click.remove();
        });
    }

    let trigger_view = {
        let ctx = ctx.clone();
        move || match &trigger {
            Some(t) => render_accrete(&ctx, t),
            None => ().into_any(),
        }
    };
    let body_ref = NodeRef::<Div>::new();
    let shown_style = format!("position-anchor: {anchor}; display: flex;");
    let hidden_style = format!("position-anchor: {anchor}; display: none;");
    let style_now = if shown_now(&ctx, &local_slot, &data_source, &inline, &path) {
        shown_style.clone()
    } else {
        hidden_style.clone()
    };
    let body_view = {
        let ctx = ctx.clone();
        let style_now = style_now.clone();
        move || match &body {
            Some(b) => div()
                .class("flex body")
                .attr("popover", "manual")
                .style(style_now.clone())
                .node_ref(body_ref)
                .child(render_accrete(&ctx, b))
                .into_any(),
            None => ().into_any(),
        }
    };

    // The same switch that paints `.open` puts the body in or out of the top layer; `display` is
    // written inline because the `.flex` rule would otherwise beat the UA's closed-popover `none`.
    {
        let (c, l, d, i, p) = (
            ctx.clone(),
            local_slot.clone(),
            data_source.clone(),
            inline.clone(),
            path.clone(),
        );
        let (shown_style, hidden_style) = (shown_style.clone(), hidden_style.clone());
        Effect::new(move |_| {
            let open = shown_now(&c, &l, &d, &i, &p);
            let el = body_ref.get();
            if let Some(el) = el {
                if open {
                    el.set_attribute("style", &shown_style).ok();
                    top_layer_show(&el);
                } else {
                    top_layer_hide(&el);
                    el.set_attribute("style", &hidden_style).ok();
                }
            }
        });
    }

    // The switch, read from the slot: `.open` on the root is all `core.css` needs. A press on the trigger
    // closes an open float and does nothing to a closed one (opening is a write, and only the page can).
    let open_class = {
        let (c, l, d, i, p) = (
            ctx.clone(),
            local_slot.clone(),
            data_source.clone(),
            inline.clone(),
            path.clone(),
        );
        move || {
            if shown_now(&c, &l, &d, &i, &p) {
                format!("{base} open")
            } else {
                base.clone()
            }
        }
    };
    let press = {
        let (c, l, d, i, p) = (ctx, local_slot, data_source, inline, path);
        move |ev: web_sys::MouseEvent| {
            // A press that lands in something being edited is aiming the caret, not closing the float:
            // this cell's usual trigger is the text box whose suggestions the float exists for.
            let editing = ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .map(|el| {
                    let tag = el.tag_name();
                    tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT"
                })
                .unwrap_or(false);
            if !editing && shown_now(&c, &l, &d, &i, &p) {
                clear_shown(&c, &l, &d);
            }
        }
    };

    div()
        .id(id)
        .attr("data-dir", direction)
        .class(open_class)
        .style(style)
        .node_ref(root)
        .child(
            div()
                .class("flex trigger")
                .on(click, press)
                .child(trigger_view),
        )
        .child(body_view)
        .into_any()
}

/// `place: viewport` with `shown`: the modal layer (ADR 0014).
///
/// Shown/hidden has one rule only: **a non-empty bound slot means shown** (ADR 0012's "empty means absent"). When `dismiss` clicks the layer itself
/// (the blurred area, not the modal content) it **clears the bound slot** — clearing is closing, and no second masked state is invented; with the slot empty,
/// the next write is necessarily a new value, and the same-value short circuit cannot wrongly block a reopen. So dismiss needs a slot binding: a layer with an inline
/// default has no slot to clear and only warns.
///
/// The geometry must be inline, two measured lessons: (1) the ordering defect of the custom layer loses to the
/// element layer until core.css's layer order declaration is put back (PLAN §19), while inline has no cascade ambiguity at all, the same as ADR 0012's inline display; (2) on this machine's
/// headless chromium the height of `position: fixed` + `inset: 0` does not fill (a clean div measured 20px),
/// so `height` must be given explicitly. The mask (blur/tint) comes from `.layer::before` in custom.css.
/// The host is a top-layer popover: the page behind is covered whatever stacking context the
/// panel's ancestors create (a modal declared inside a list row must still cover the page).
fn overlay_(accrete: Panel, ctx: &Ctx, id: String, attrs: PanelAttr) -> AnyView {
    let dismiss = attrs.dismiss.unwrap_or(false);
    let mut css = vec!["layer", "flex"];
    use_common_css(&mut css, &accrete);
    let css = css.join(" ");

    let (local_slot, data_source, inline, path) = bind_slot(accrete.shown.as_ref());
    // Position: given `right`/`top` or the like it hugs that corner of the page (the former `float` was this), with nothing given it fills
    // the viewport and centers — both are "layers", only the geometry differs. `pos` is a flattened
    // `Option<PositionAttr>` whose members are all optional, so serde hands back `Some(default)`
    // even when the attrs carried no corner at all; an empty position is absent, not a hug of nowhere.
    let shown_style = attrs
        .pos
        .as_ref()
        .filter(|p| p.h.is_some() || p.v.is_some())
        .map(|p| {
            format!(
                "position: fixed; {} z-index: 100; display: flex;",
                p.into_style()
            )
        })
        .unwrap_or_else(|| LAYER_STYLE.to_string());
    // The value at construction time (before the first Effect): same as the canvas host, left to the Effect below to sync
    let style_now = if payload_is_empty(&read_payload(
        ctx,
        &local_slot,
        &data_source,
        &inline,
        &path,
    )) {
        HIDDEN_STYLE.to_string()
    } else {
        shown_style.clone()
    };

    let nr = NodeRef::<Div>::new();
    {
        let ctx = ctx.clone();
        let (l, s, i, p) = (
            local_slot.clone(),
            data_source.clone(),
            inline.clone(),
            path.clone(),
        );
        let shown = shown_style.clone();
        Effect::new(move |_| {
            let open = !payload_is_empty(&read_payload(&ctx, &l, &s, &i, &p));
            let want = if open {
                shown.clone()
            } else {
                HIDDEN_STYLE.to_string()
            };
            let el = nr.get();
            if let Some(el) = el {
                if open {
                    el.set_attribute("style", &want).ok();
                    top_layer_show(&el);
                } else {
                    top_layer_hide(&el);
                    el.set_attribute("style", &want).ok();
                }
            }
        });
    }

    // The closure needs 'static: both Ctx and id must be cloned into scope first (ctx is an Rc, clone just bumps the count)
    let onclick = {
        let ctx = ctx.clone();
        let id = id.clone();
        move |ev: web_sys::MouseEvent| {
            if !dismiss {
                return;
            }
            // e.target === e.currentTarget: the click is on the layer's own blank area (the blurred surface), not on the modal content —
            // the event also arrives here along the bubbling path, and the equality test rules the content out.
            let same = match (ev.target(), ev.current_target()) {
                (Some(t), Some(c)) => {
                    // Ask explicitly for the JsValue view: EventTarget's AsRef has three impls, and without an annotation it hits E0283
                    let tv: &wasm_bindgen::JsValue = t.as_ref();
                    let cv: &wasm_bindgen::JsValue = c.as_ref();
                    tv == cv
                }
                _ => false,
            };
            if !same {
                return;
            }
            if let Some(slot) = &local_slot {
                ctx.slot_for_value(slot).set(None);
            } else if let Some(src) = &data_source {
                ctx.slot_for_data(src).set(None);
            } else {
                tracing::warn!(
                    "panel {id}: dismiss 需要槽绑定（清空槽 = 关），inline default 无槽可清"
                );
            }
        }
    };

    let children = accrete
        .children
        .as_deref()
        .map(|s| render_children(ctx, s))
        .unwrap_or_default();

    // The sketch skin (ADR 0038 §4): the layer exists only for a node that asked for a border.
    let layer = rough::border_layer(
        ctx,
        accrete.attrs.as_ref().and_then(|a| a.class.as_ref()),
        Some(&id),
    );
    div()
        .id(id)
        .attr("popover", "manual")
        .class(css.as_str())
        .style(style_now)
        .on(click, onclick)
        .child(children)
        .child(layer)
        .node_ref(nr)
        .into_any()
}

/// Flush to the viewport, no `shown`: the drawer (a local switch).
///
/// `children[0]` is the trigger, `children[1]` is the sidebar body (missing one draws nothing). The body flushes to the edge
/// `direction` names (default L), and the width comes from `attrs.width` or the class. There are two ways to close it, the same set of
/// terms as the other two cells: clicking the mask (`dismiss`, on by default) and Esc.
///
/// Animation is not the framework's to give: once the body is mounted it carries the class, and sliding in is CSS's job (the same division as rack's enter).
fn drawer_(accrete: Panel, ctx: &Ctx, id: String, attrs: PanelAttr) -> AnyView {
    let subs = accrete.children.clone().unwrap_or_default();
    let Some(trigger) = subs.first().cloned() else {
        tracing::warn!("panel {id}: 抽屉缺触发器（children[0]），不画");
        return ().into_any();
    };
    let Some(body) = subs.get(1).cloned() else {
        tracing::warn!("panel {id}: 抽屉缺内容（children[1]），不画");
        return ().into_any();
    };

    let show = RwSignal::new(false);
    let dismiss = attrs.dismiss.unwrap_or(true);
    let edge = attrs.direction.unwrap_or(Direction::L);
    let vertical = matches!(edge, Direction::U | Direction::D);
    let size = attrs.width.clone().unwrap_or_else(|| {
        if vertical {
            "min(60vh, 100%)".to_string()
        } else {
            "min(34rem, 92vw)".to_string()
        }
    });

    // Esc closes. The same policy as anchor: a panel's shown/hidden state is local, and the keyboard is just another hand.
    let esc = window_event_listener(keydown, move |ev| {
        if ev.key() == "Escape" {
            show.set(false);
        }
    });
    on_cleanup(move || esc.remove());

    let align = match edge {
        Direction::L => "justify-content: flex-start;",
        Direction::R => "justify-content: flex-end;",
        Direction::U => "align-items: flex-start;",
        Direction::D => "align-items: flex-end;",
    };
    let body_style = if vertical {
        format!("height: {size}; width: 100%;")
    } else {
        format!("width: {size}; height: 100%;")
    };

    let trigger_ctx = ctx.clone();
    let body_ctx = ctx.clone();
    let viewport_ref = NodeRef::<Div>::new();
    let viewport_style = drawer_viewport_style(vertical, align);
    let panel_style = format!(
        "position: relative; {body_style} background: var(--bg, Canvas); box-shadow: 0 0 2rem rgba(0,0,0,.25); overflow: auto;"
    );
    // The viewport is the drawer's top-layer surface: it exists only while open, and its mount
    // puts it above everything (a drawer declared inside a list row or a stacked ancestor too).
    Effect::new(move |_| {
        let open = show.get();
        let el = viewport_ref.get();
        if let Some(el) = el {
            if open {
                top_layer_show(&el);
            } else {
                top_layer_hide(&el);
            }
        }
    });

    div()
        .attr("id", id)
        .class("panel flex col")
        .child(
            div()
                .class("panel-trigger flex")
                .on(click, move |ev: web_sys::MouseEvent| {
                    ev.stop_propagation();
                    show.update(|v| *v = !*v);
                })
                .child(render_accrete(&trigger_ctx, &trigger)),
        )
        .child(move || {
            if !show.get() {
                return ().into_any();
            }
            let mask = dismiss.then(|| {
                div()
                    .class("panel-mask")
                    .attr(
                        "style",
                        "position: absolute; inset: 0; background: rgba(0, 0, 0, 0.28);",
                    )
                    .on(click, move |_| show.set(false))
            });
            div()
                .class("panel-viewport")
                .attr("popover", "manual")
                .attr("style", viewport_style.clone())
                .node_ref(viewport_ref)
                .child(mask)
                .child(
                    div()
                        .class("panel-body flex col")
                        .attr("style", panel_style.clone())
                        .on(click, move |ev: web_sys::MouseEvent| ev.stop_propagation())
                        .child(render_accrete(&body_ctx, &body)),
                )
                .into_any()
        })
        .into_any()
}

/// Layer geometry: fill the viewport + center the modal content. z-index above ordinary floats.
const LAYER_STYLE: &str = "position: fixed; inset: 0; height: 100vh; z-index: 100; \
                           display: flex; align-items: center; justify-content: center;";

/// `shown` → (local slot name, data slot name, inline default), decided by `scope` (ADR 0031 §1).
/// `both` gives both addresses: the local assignment wins while it exists, the far side is
/// the fallback.
fn bind_slot(
    bind: Option<&Source>,
) -> (
    Option<String>,
    Option<String>,
    Option<Value>,
    Option<String>,
) {
    match bind {
        Some(b) => match &b.slot {
            Some(slot) if b.scope.local() => (
                Some(slot.clone()),
                b.scope.remote().then(|| slot.clone()),
                None,
                b.path.clone(),
            ),
            Some(slot) => (None, Some(slot.clone()), None, b.path.clone()),
            None => (None, None, b.default.clone(), None),
        },
        None => (None, None, None, None),
    }
}

/// Current payload: the bare value of the local slot / the node in the data slot (its `source.default` first, otherwise the whole-node JSON) / the literal
/// default. A slot never written = Null = empty (for the "empty means absent" criterion see payload_is_empty).
fn read_payload(
    ctx: &Ctx,
    local: &Option<String>,
    source: &Option<String>,
    inline: &Option<Value>,
    path: &Option<String>,
) -> Value {
    // `scope: both`: the local assignment is the draft, the remote slot the fallback — an
    // empty `vals` table must not hide a value that did arrive.
    if let Some(slot) = local
        && let Some(v) = ctx.slot_for_value(slot).get()
    {
        return extract(v.clone(), path.as_ref()).unwrap_or(v);
    }
    if let Some(src) = source {
        return match ctx.slot_for_data(src).get().map(|a| (*a).clone()) {
            Some(node) => {
                let out = node
                    .get_source()
                    .and_then(|v| v.default.clone())
                    .unwrap_or_else(|| serde_json::to_value(&node).unwrap_or(Value::Null));
                extract(out.clone(), path.as_ref()).unwrap_or(out)
            }
            None => Value::Null,
        };
    }
    inline.clone().unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::bind_slot;

    #[test]
    fn bind_slot_carries_the_path() {
        let b: accrete::Source = serde_json::from_value(serde_json::json!({
            "slot": "s",
            "path": "/spec"
        }))
        .unwrap();
        let (_local, _source, _inline, path) = bind_slot(Some(&b));
        assert_eq!(path.as_deref(), Some("/spec"), "the path is not dropped");
    }
}

/// The drawer viewport's flex style. A vertical edge positions the body on the cross axis (`align-items`), and a
/// trailing `stretch` would override it — with a definite cross size stretch behaves as `flex-start`, which put a
/// bottom drawer at the top. A horizontal edge positions on the main axis (`justify-content`) and keeps the
/// stretch, so the drawer fills the height.
fn drawer_viewport_style(vertical: bool, align: &str) -> String {
    if vertical {
        format!("position: fixed; inset: 0; height: 100vh; z-index: 100; display: flex; {align}")
    } else {
        format!(
            "position: fixed; inset: 0; height: 100vh; z-index: 100; display: flex; {align} align-items: stretch;"
        )
    }
}

#[cfg(test)]
mod drawer_style_tests {
    use super::drawer_viewport_style;

    #[test]
    fn a_bottom_drawer_is_not_overridden_by_stretch() {
        let s = drawer_viewport_style(true, "align-items: flex-end;");
        assert!(
            !s.contains("stretch"),
            "a vertical edge keeps its align, no trailing stretch: {s}"
        );
        assert!(
            s.trim_end().ends_with("align-items: flex-end;"),
            "the last declaration is the edge: {s}"
        );
    }

    #[test]
    fn a_top_drawer_keeps_flex_start() {
        let s = drawer_viewport_style(true, "align-items: flex-start;");
        assert!(!s.contains("stretch"), "{s}");
        assert!(s.trim_end().ends_with("align-items: flex-start;"), "{s}");
    }

    #[test]
    fn a_left_drawer_stretches_vertically() {
        let s = drawer_viewport_style(false, "justify-content: flex-start;");
        assert!(
            s.contains("align-items: stretch;"),
            "a horizontal edge fills the height: {s}"
        );
    }
}
