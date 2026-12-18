//! `tree` — a node editor over a list slot (ADR 0063).
//!
//! Rows come from `children` (a static tree: a row's `id` is its path) or from a `source` (a list
//! slot); `items` are the row templates. The default draws until the world writes the slot, and from
//! that write on the slot's rows are the tree — one owner, no merge policy (ADR 0067).
//!
//! Rows are the items of the list plane. A row's `id` is its path (`a/b`), so nesting is the path
//! prefix and the list order is the sibling order: the tree derives structure and never stores it.
//! Every structural gesture (drag, delete, check) leaves as one uplink on `sink`
//! (`{op: "move" | "delete" | "check", ...}`); expansion is browser state and never goes on the
//! wire. The frame cargo session (ADR 0034) is deliberately not reused: that cargo is a subtree
//! crossing containers, while a row is a path moving inside one data set.

use crate::Ctx;
use crate::ctx::render_accrete;
use crate::gesture::{self, DragSignal, PressDrag};
use crate::hooks::{use_common_css, use_source_id};
use accrete::classify::Classify;
use accrete::{Accrete, AccreteOps, Sink, Tree};
use leptos::html::*;
use leptos::prelude::*;
use leptos::tachys::reactive_graph::OwnedView;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use wasm_bindgen::JsCast;

/// One visible row: the node, its path, and how deep it sits.
#[derive(Clone, PartialEq)]
struct Row {
    node: Arc<Accrete>,
    path: String,
    depth: usize,
    has_children: bool,
    /// Is the row's subtree on screen? Read from the container's `collapsed` set rather than from the
    /// data, so a row is redrawn when its own twisty is clicked and not when a neighbour's is.
    open: bool,
    /// What the row's checkbox shows. Filled from the table's states; `F` where there is no `check`.
    state: Check,
}

/// One pass over the nodes: the rows in drawing order, the same rows by path, and the check states.
/// A slot write rebuilds it; a fold does not — a fold only decides which of these rows are drawn.
#[derive(PartialEq)]
struct Table {
    items: Vec<Row>,
    by_path: HashMap<String, Row>,
    states: HashMap<String, Check>,
}

/// The list's items in list order, nested by path. A row without an id cannot be placed and is
/// dropped; the first row with a given path wins (identity is the data's, as everywhere else).
fn rows(nodes: &[Arc<Accrete>]) -> Vec<Row> {
    let mut paths: Vec<(String, Arc<Accrete>)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for node in nodes {
        let Some(id) = node.get_id().as_deref() else {
            continue;
        };
        let path = id.trim_matches('/');
        if path.is_empty() || !seen.insert(path.to_string()) {
            continue;
        }
        paths.push((path.to_string(), node.clone()));
    }
    let all: HashSet<String> = paths.iter().map(|(path, _)| path.clone()).collect();
    paths
        .iter()
        .map(|(path, node)| Row {
            node: node.clone(),
            path: path.clone(),
            depth: path.matches('/').count(),
            has_children: all.iter().any(|other| {
                other.len() > path.len()
                    && other.starts_with(path.as_str())
                    && other.as_bytes()[path.len()] == b'/'
            }),
            // Filled in where the row is drawn: openness belongs to the container, not the data.
            open: true,
            state: Check::F,
        })
        .collect()
}

/// A row is hidden when any of its ancestors is closed.
fn hidden(path: &str, closed: &HashSet<String>) -> bool {
    if closed.is_empty() {
        return false;
    }
    let mut end = 0;
    for segment in path.split('/') {
        end += segment.len();
        // A closed node hides what is under it, never itself: `end < path.len()` is what keeps the
        // twisty's own row on screen after it is clicked.
        if end < path.len() && closed.contains(&path[..end]) {
            return true;
        }
        end += 1;
    }
    false
}

/// Which child template draws a row: `selector` picks one, an untagged template is the fallback.
fn select<'a>(templates: &'a [Accrete], node: &Accrete) -> Option<&'a Accrete> {
    let selector = node.get_selector();
    let mut fallback = None;
    for template in templates {
        match (template.get_selector(), selector) {
            (Some(want), Some(have)) if want == have => return Some(template),
            (Some(_), _) => {}
            (None, _) => fallback = Some(template),
        }
    }
    fallback
}

/// Three-valued selection: `F` none, `H` some, `T` all (ADR 0063).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Check {
    F,
    H,
    T,
}

/// How two selections combine: equal inputs keep their value, disagreement is `H`. A lookup table,
/// because there are nine answers and no rule to derive them from.
const CONSENSUS: [[Check; 3]; 3] = [
    [Check::F, Check::H, Check::H],
    [Check::H, Check::H, Check::H],
    [Check::H, Check::H, Check::T],
];

impl Check {
    fn index(self) -> usize {
        match self {
            Check::F => 0,
            Check::H => 1,
            Check::T => 2,
        }
    }

    fn combine(self, other: Check) -> Check {
        CONSENSUS[self.index()][other.index()]
    }

    fn wire(self) -> &'static str {
        match self {
            Check::F => "F",
            Check::H => "H",
            Check::T => "T",
        }
    }

    fn from_checked(on: bool) -> Check {
        if on { Check::T } else { Check::F }
    }
}

/// A row's own value at the pointer; absent or non-boolean is `F`.
fn own_state(node: &Accrete, pointer: &str) -> Check {
    match node.get_at(pointer) {
        Ok(Value::Bool(true)) => Check::T,
        _ => Check::F,
    }
}

fn parent_path(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(parent, _)| parent)
}

/// Every row's shown state: a leaf shows its own value, a row with children shows the fold of its
/// descendants. The fold runs depth-descending, so a child is final before its parent adds it.
fn show_states(rows: &[Row], pointer: &str) -> HashMap<String, Check> {
    let own: HashMap<String, Check> = rows
        .iter()
        .map(|row| (row.path.clone(), own_state(row.node.as_ref(), pointer)))
        .collect();
    let mut derived: HashMap<String, Check> = HashMap::new();
    let mut by_depth: Vec<&Row> = rows.iter().collect();
    by_depth.sort_by_key(|row| std::cmp::Reverse(row.depth));
    for row in by_depth {
        let shown = derived.get(&row.path).copied().unwrap_or(own[&row.path]);
        let Some(parent) = parent_path(&row.path) else {
            continue;
        };
        if !own.contains_key(parent) {
            continue;
        }
        let acc = derived.get(parent).copied().unwrap_or(shown);
        derived.insert(parent.to_string(), acc.combine(shown));
    }
    own.into_iter()
        .map(|(path, value)| {
            let shown = derived.get(&path).copied().unwrap_or(value);
            (path, shown)
        })
        .collect()
}

/// The new path when `from` is dropped on `target` (empty target = the root). `None` when the drop
/// would be a no-op or would put a node inside its own subtree.
fn re_parent(from: &str, target: &str) -> Option<String> {
    if !target.is_empty() && (target == from || target.starts_with(&format!("{from}/"))) {
        return None;
    }
    let leaf = from.rsplit('/').next().unwrap_or(from);
    let to = if target.is_empty() {
        leaf.to_string()
    } else {
        format!("{target}/{leaf}")
    };
    (to != from).then_some(to)
}

/// The drop target of a tree-row drag under a viewport point: a row's path, `""` for the tree's
/// empty area (re-parent to the root), or `None` when the point is not inside this tree.
fn tree_drop_target(token: &str, x: f64, y: f64) -> Option<String> {
    let doc = web_sys::window()?.document()?;
    let hit = doc.element_from_point(x as f32, y as f32)?;
    let tree = hit.closest("[data-tree-token]").ok().flatten()?;
    if tree.get_attribute("data-tree-token").as_deref() != Some(token) {
        return None;
    }
    if let Some(row) = hit.closest("[data-tree-row]").ok().flatten() {
        return row.get_attribute("data-tree-path");
    }
    Some(String::new())
}

pub fn tree_(accrete: Tree, ctx: &Ctx, id: String) -> AnyView {
    let ctx = ctx.clone();
    let attrs = accrete.attrs.clone().unwrap_or_default();
    let mut css: Vec<&str> = vec!["tree"];
    use_common_css(&mut css, &accrete);
    let class = css.join(" ");

    let source = use_source_id(&accrete).cloned();
    // Templates come from `items`; `children` are the default roots, written as the tree they are
    // (a row's `id` is its path). With a source the drawing casts them into the slot at this first
    // draw, ahead of roots that arrived first; from then on the slot's roots are the tree (ADR 0067).
    let templates: Vec<Accrete> = accrete.items.clone().unwrap_or_default();
    let default_roots: Arc<Vec<Arc<Accrete>>> = Arc::new(
        accrete
            .children
            .clone()
            .unwrap_or_default()
            .into_iter()
            .map(Arc::new)
            .collect(),
    );
    let slot = source
        .as_deref()
        .map(|name| ctx.cast_list(name, || (*default_roots).clone()));
    let roots: Memo<Arc<Vec<Arc<Accrete>>>> = {
        let slot = slot.clone();
        let default_roots = Arc::clone(&default_roots);
        Memo::new(move |_| match &slot {
            // Cast at setup (ADR 0067): the slot's rows are the tree, the drawing's roots its head.
            Some(slot) => slot.get().rows,
            None => Arc::clone(&default_roots),
        })
    };
    let sink: Option<Sink> = accrete.sink.clone();
    let tree_id = id.clone();
    // The tree's `id` addresses it in CSS as a class token; the same string is its DOM id, so a
    // reserved id is reachable with `getElementById` (frame, tiles and panel already do this).
    let dom_id = (!tree_id.is_empty()).then(|| tree_id.clone());

    let collapsed: RwSignal<HashSet<String>> = ctx.owner.with(|| {
        RwSignal::new(
            attrs
                .collapsed
                .clone()
                .unwrap_or_default()
                .into_iter()
                .collect(),
        )
    });
    let dragging: RwSignal<Option<String>> = ctx.owner.with(|| RwSignal::new(None));
    let tree_token = gesture::next_token().to_string();

    let indent = attrs.indent.clone().unwrap_or_else(|| "var(--indent, 1rem)".to_string());
    let check = attrs.check.clone();
    let draggable = attrs.draggable.unwrap_or(false);
    let deletable = attrs.deletable.unwrap_or(false);
    let guides = attrs.guides.unwrap_or(true);

    let emit = {
        let ctx = ctx.clone();
        let sink = sink.clone();
        let tree_id = tree_id.clone();
        move |payload: Value| {
            if let Some(sink) = sink.as_ref() {
                ctx.emit(sink, Some(tree_id.clone()), payload);
            }
        }
    };

    let toggle = move |path: String| {
        collapsed.update(|set| {
            if !set.remove(&path) {
                set.insert(path);
            }
        });
    };

    // The tree as a table: the rows in drawing order, the same rows keyed by path, and the check
    // states one pass over them gives. A slot write rebuilds this; folding does not — it only
    // decides which of these rows are on screen.
    let check_slot = check.clone();
    let table: Memo<Arc<Table>> = Memo::new(move |_| {
        let nodes = roots.get();
        let items = rows(nodes.as_slice());
        let states = check_slot
            .as_deref()
            .map(|pointer| show_states(&items, pointer))
            .unwrap_or_default();
        let by_path: HashMap<String, Row> = items
            .iter()
            .map(|row| (row.path.clone(), row.clone()))
            .collect();
        Arc::new(Table {
            items,
            by_path,
            states,
        })
    });

    // One row, drawn. Everything the drawing contributes — the twisty, the checkbox, the drag and
    // the delete button — is decided here, so the keyed list can ask for exactly one row.
    let build_token = tree_token.clone();
    let build_row: Arc<dyn Fn(Row) -> AnyView + Send + Sync> = {
        let ctx = ctx.clone();
        let templates = templates.clone();
        let check = check.clone();
        let toggle = toggle.clone();
        let emit = emit.clone();
        Arc::new(move |row: Row| -> AnyView {
            let open = row.open;
            // The indent is a spacer, not padding: guide lines are drawn per level across it,
            // the way an IDE file tree draws them. Spacing is the row's own padding, so the
            // lines run unbroken from one row to the next.
            let mut indent_css = vec!["tree-indent"];
            if guides {
                indent_css.push("tree-guides");
            }
            let spacer = div()
                .class(indent_css.join(" "))
                .style(format!("width: calc(var(--tree-indent) * {})", row.depth));
            let row_view = div()
                .class(if draggable {
                    "tree-row drag-source"
                } else {
                    "tree-row"
                })
                .attr("role", "treeitem")
                .attr("data-tree-row", "")
                .attr("data-tree-path", row.path.clone())
                .attr("tabindex", "0")
                .attr("aria-level", (row.depth + 1).to_string())
                .attr(
                    "aria-expanded",
                    row.has_children
                        .then_some(if open { "true" } else { "false" }),
                )
                .child(spacer);

            let key_handler = {
                let path = row.path.clone();
                leptos::ev::on(
                    leptos::ev::keydown,
                    move |ev: web_sys::KeyboardEvent| match ev.key().as_str() {
                        "Enter" | " " => {
                            ev.prevent_default();
                            collapsed.update(|set| {
                                if !set.remove(&path) {
                                    set.insert(path.clone());
                                }
                            });
                        }
                        "ArrowRight" => {
                            let path = path.clone();
                            collapsed.update(|set| {
                                set.remove(&path);
                            });
                        }
                        "ArrowLeft" => {
                            let path = path.clone();
                            collapsed.update(|set| {
                                set.insert(path);
                            });
                        }
                        "ArrowDown" => move_focus(&ev, true),
                        "ArrowUp" => move_focus(&ev, false),
                        _ => {}
                    },
                )
            };
            let row_view = row_view.add_any_attr(key_handler.into_any_attr());

            // Disclosure: the one control the container itself draws on the left.
            let twisty: AnyView = if row.has_children {
                let path = row.path.clone();
                let toggle = toggle.clone();
                button()
                    .attr("type", "button")
                    .class("tree-twisty")
                    .attr("aria-label", if open { "收起" } else { "展开" })
                    .add_any_attr(
                        leptos::ev::on(leptos::ev::click, move |ev: leptos::ev::MouseEvent| {
                            ev.stop_propagation();
                            toggle(path.clone());
                        })
                        .into_any_attr(),
                    )
                    .child(if open { "▾" } else { "▸" })
                    .into_any()
            } else {
                span().class("tree-twisty tree-twisty-empty").into_any()
            };
            let row_view = row_view.child(twisty);

            // A checkbox is a projection of the row's own value (ADR 0063).
            let checkbox = check.as_ref().map(|_| {
                let emit = emit.clone();
                let path = row.path.clone();
                let state = row.state;
                input()
                    .attr("type", "checkbox")
                    .class("tree-check")
                    .prop("checked", state == Check::T)
                    .prop("indeterminate", state == Check::H)
                    .add_any_attr(
                        leptos::ev::on(leptos::ev::change, move |ev: leptos::ev::Event| {
                            ev.stop_propagation();
                            let on = ev
                                .target()
                                .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
                                .map(|el| el.checked())
                                .unwrap_or(false);
                            let state = Check::from_checked(on);
                            emit(json!({"op": "check", "path": path, "state": state.wire()}));
                        })
                        .into_any_attr(),
                    )
                    .into_any()
            });
            let row_view = row_view.child(checkbox);

            // The row itself: the template is a shell whose children are replaced by the node.
            let content = match select(&templates, row.node.as_ref()) {
                Some(template) => {
                    let mut shell = template.clone();
                    shell.set_children(vec![row.node.as_ref().clone()]);
                    render_accrete(&ctx, &shell)
                }
                None => render_accrete(&ctx, row.node.as_ref()),
            };
            let row_view = row_view.child(div().class("tree-label").child(content));

            let delete = deletable.then(|| {
                let emit = emit.clone();
                let path = row.path.clone();
                button()
                    .attr("type", "button")
                    .class("tree-delete")
                    .attr("aria-label", "删除")
                    .add_any_attr(
                        leptos::ev::on(leptos::ev::click, move |ev: leptos::ev::MouseEvent| {
                            ev.stop_propagation();
                            emit(json!({"op": "delete", "path": path}));
                        })
                        .into_any_attr(),
                    )
                    .child("×")
                    .into_any()
            });
            let row_view = row_view.child(delete);

            // Drag: a row is a path, not a subtree — hence a local session, not `ctx.drag`. Pointer
            // drag (ADR 0078) replaces HTML5 DnD so a long-press drag works on touch; mouse starts
            // at the slop like before, and the drop target is found by hit-testing the tree under
            // the release point.
            let drag_attrs = {
                let press = gesture::new_press_slot();
                let token = build_token.clone();
                let path = row.path.clone();
                let emit_for_up = emit.clone();
                let none = (
                    ().into_any_attr(),
                    ().into_any_attr(),
                    ().into_any_attr(),
                    ().into_any_attr(),
                    ().into_any_attr(),
                    ().into_any_attr(),
                );
                if !draggable {
                    none
                } else {
                    let on_down = {
                        let press = press.clone();
                        leptos::ev::on(
                            leptos::ev::pointerdown,
                            move |ev: web_sys::PointerEvent| {
                                ev.stop_propagation();
                                if ev.pointer_type() == "mouse" && ev.button() != 0 {
                                    return;
                                }
                                if gesture::interactive_target(&ev) {
                                    return;
                                }
                                let Some(el) = ev
                                    .current_target()
                                    .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
                                else {
                                    return;
                                };
                                let _ = el.set_pointer_capture(ev.pointer_id());
                                *press.borrow_mut() = Some(PressDrag::new(
                                    gesture::is_touch(&ev),
                                    ev.pointer_id(),
                                    ev.client_x() as f64,
                                    ev.client_y() as f64,
                                    gesture::now_ms(),
                                ));
                            },
                        )
                    };
                    let on_move = {
                        let (press, path) = (press.clone(), path.clone());
                        leptos::ev::on(
                            leptos::ev::pointermove,
                            move |ev: web_sys::PointerEvent| {
                                ev.stop_propagation();
                                let mut guard = press.borrow_mut();
                                // Decided once on pointerdown; later events read the press's flag.
                                let touch = guard.as_ref().is_some_and(|st| st.touch);
                                let signal = {
                                    let Some(st) = guard.as_mut() else {
                                        return;
                                    };
                                    if st.pointer_id != ev.pointer_id() {
                                        return;
                                    }
                                    st.moved(
                                        ev.client_x() as f64,
                                        ev.client_y() as f64,
                                        gesture::now_ms(),
                                    )
                                };
                                match signal {
                                    DragSignal::Start => {
                                        dragging.set(Some(path.clone()));
                                        if let Some(el) = ev.current_target().and_then(|t| {
                                            t.dyn_into::<web_sys::HtmlElement>().ok()
                                        }) {
                                            gesture::drag_ghost_begin(
                                                &el,
                                                ev.client_x() as f64,
                                                ev.client_y() as f64,
                                                touch,
                                            );
                                        }
                                    }
                                    DragSignal::Move(_, _) => {
                                        gesture::drag_ghost_move(
                                            ev.client_x() as f64,
                                            ev.client_y() as f64,
                                        );
                                    }
                                    DragSignal::Cancel => {
                                        *guard = None;
                                        dragging.set(None);
                                        gesture::drag_ghost_end();
                                    }
                                    DragSignal::None => {}
                                }
                            },
                        )
                    };
                    let on_up = {
                        let (press, token, emit) = (press.clone(), token.clone(), emit_for_up);
                        leptos::ev::on(
                            leptos::ev::pointerup,
                            move |ev: web_sys::PointerEvent| {
                                ev.stop_propagation();
                                let Some(mut st) = press.borrow_mut().take() else {
                                    return;
                                };
                                if st.pointer_id != ev.pointer_id() {
                                    *press.borrow_mut() = Some(st);
                                    return;
                                }
                                let pointer_id = st.pointer_id;
                                let dragging_now = st.release();
                                gesture::drag_ghost_end();
                                if dragging_now {
                                    let from = dragging.get_untracked();
                                    let tgt = tree_drop_target(
                                        &token,
                                        ev.client_x() as f64,
                                        ev.client_y() as f64,
                                    );
                                    dragging.set(None);
                                    if let Some(from) = from
                                        && let Some(to_path) = tgt
                                        && let Some(to) = re_parent(&from, &to_path)
                                    {
                                        emit(json!({"op": "move", "from": from, "to": to}));
                                    }
                                }
                                if let Some(el) = ev
                                    .current_target()
                                    .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
                                {
                                    let _ = el.release_pointer_capture(pointer_id);
                                }
                            },
                        )
                    };
                    let on_cancel = {
                        let press = press.clone();
                        leptos::ev::on(
                            leptos::ev::pointercancel,
                            move |ev: web_sys::PointerEvent| {
                                ev.stop_propagation();
                                let Some(st) = press.borrow_mut().take() else {
                                    return;
                                };
                                if st.pointer_id != ev.pointer_id() {
                                    return;
                                }
                                dragging.set(None);
                                gesture::drag_ghost_end();
                            },
                        )
                    };
                    let on_touch = {
                        let press = press.clone();
                        leptos::ev::on(
                            leptos::ev::touchmove,
                            move |ev: web_sys::TouchEvent| {
                                if press
                                    .borrow()
                                    .as_ref()
                                    .is_some_and(|st| st.is_dragging())
                                {
                                    ev.prevent_default();
                                }
                            },
                        )
                    };
                    let on_menu = {
                        let press = press.clone();
                        leptos::ev::on(
                            leptos::ev::contextmenu,
                            move |ev: web_sys::MouseEvent| {
                                if press.borrow().is_some() {
                                    ev.prevent_default();
                                }
                            },
                        )
                    };
                    (
                        on_down.into_any_attr(),
                        on_move.into_any_attr(),
                        on_up.into_any_attr(),
                        on_cancel.into_any_attr(),
                        on_touch.into_any_attr(),
                        on_menu.into_any_attr(),
                    )
                }
            };
            let row_view = row_view.add_any_attr(drag_attrs);

            row_view.into_any()
        })
    };

    let rows_view = {
        let table = table.clone();
        let build = Arc::clone(&build_row);
        let parent_owner = ctx.owner.clone();
        move || -> AnyView {
            // Cloned per pass: the keyed closure owns these, and a closure that hands its captures
            // to an inner one can only run once.
            let parent = parent_owner.clone();
            let table_now = table.clone();
            let build_now = Arc::clone(&build);
            let t = table.get();
            let closed = collapsed.get();
            if t.items.is_empty() {
                return div()
                    .class("tree-rows tree-empty")
                    .attr("role", "tree")
                    .child("（没有节点）")
                    .into_any();
            }
            let visible: Vec<String> = t
                .items
                .iter()
                .filter(|row| !hidden(&row.path, &closed))
                .map(|row| row.path.clone())
                .collect();
            // Keyed: folding inserts and removes rows and the rest keep the nodes they had — with
            // their focus and the scroll position. A row whose content changed is redrawn by its
            // own memo, under the same key (ADR 0068).
            let children = leptos::tachys::view::keyed::keyed(
                visible,
                |path: &String| path.clone(),
                move |_index: usize, path: String| {
                    let owner = parent.with(Owner::new);
                    let table = table_now.clone();
                    let build = Arc::clone(&build_now);
                    let view = owner.with(|| {
                        let key = path.clone();
                        let memo = Memo::new(move |_| {
                            let t = table.get();
                            let mut row = t.by_path.get(&key)?.clone();
                            row.open = !collapsed.get().contains(&key);
                            row.state = t.states.get(&key).copied().unwrap_or(Check::F);
                            Some(row)
                        });
                        (move || -> AnyView {
                            match memo.get() {
                                Some(row) => build(row),
                                None => div().into_any(),
                            }
                        })
                        .into_any()
                    });
                    (
                        move |_index: usize| {},
                        OwnedView::new_with_owner(view, owner),
                    )
                },
            );
            let container = div()
                .class("tree-rows")
                .attr("role", "tree")
                .child(children);
            container.into_any()
        }
    };

    let view = div()
        .class(class)
        .attr("data-tree", tree_id)
        .attr("data-tree-token", tree_token)
        .attr("style", format!("--tree-indent: {indent}"))
        // The closure, not its result: `rows_view()` would draw once and never read `roots` or
        // `collapsed` again, which is a tree that cannot fold and never shows a written slot.
        .child(rows_view);
    match dom_id {
        Some(id) => view.id(id).into_any(),
        None => view.into_any(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn rows_of(items: &[(&str, bool)]) -> Vec<Row> {
        let nodes: Vec<Arc<Accrete>> = items
            .iter()
            .map(|(path, on)| {
                let wire = json!({
                    "type": "text",
                    "id": path,
                    "source": { "default": on }
                });
                Arc::new(serde_json::from_value(wire).unwrap())
            })
            .collect();
        rows(&nodes)
    }

    #[test]
    fn the_table_is_the_one_written_down() {
        use Check::{F, H, T};
        let expected = [[F, H, H], [H, H, H], [H, H, T]];
        for (index, row) in expected.iter().enumerate() {
            for (other, want) in row.iter().enumerate() {
                let left = [F, H, T][index];
                let right = [F, H, T][other];
                assert_eq!(left.combine(right), *want);
                assert_eq!(right.combine(left), *want, "the table is symmetric");
            }
        }
    }

    #[test]
    fn a_parent_shows_the_fold_of_its_children() {
        let all = show_states(
            &rows_of(&[("x", false), ("x/a", true), ("x/b", true)]),
            "/source/default",
        );
        assert_eq!(all["x"], Check::T);

        let mixed = show_states(
            &rows_of(&[("x", false), ("x/a", true), ("x/b", false)]),
            "/source/default",
        );
        assert_eq!(mixed["x"], Check::H);

        let none = show_states(
            &rows_of(&[("x", true), ("x/a", false), ("x/b", false)]),
            "/source/default",
        );
        // The parent's own value does not participate: its box is what the subtree looks like.
        assert_eq!(none["x"], Check::F);
    }

    #[test]
    fn a_partial_child_makes_the_grandparent_partial() {
        let states = show_states(
            &rows_of(&[
                ("x", false),
                ("x/a", false),
                ("x/a/1", true),
                ("x/a/2", false),
                ("x/b", true),
            ]),
            "/source/default",
        );
        assert_eq!(states["x/a"], Check::H);
        assert_eq!(states["x"], Check::H);
    }

    #[test]
    fn a_leaf_keeps_its_own_value() {
        let states = show_states(&rows_of(&[("x/a", true)]), "/source/default");
        assert_eq!(states["x/a"], Check::T);
    }

    #[test]
    fn a_closed_row_hides_its_children_and_not_itself() {
        let closed: HashSet<String> = ["x".to_string()].into_iter().collect();
        assert!(
            !hidden("x", &closed),
            "the row whose twisty was clicked stays"
        );
        assert!(hidden("x/a", &closed), "what is under it goes");
        assert!(hidden("x/a/1", &closed), "and what is under that");
        assert!(!hidden("y", &closed), "a sibling is untouched");
        assert!(
            !hidden("xa", &closed),
            "a prefix that is not a path segment does not match"
        );
    }

    #[test]
    fn dropping_a_row_on_its_own_subtree_is_refused() {
        assert_eq!(re_parent("a/b", "a"), None);
        assert_eq!(re_parent("a/b", "a/b/c"), None);
        assert_eq!(re_parent("a/b", "a/b"), None);
        assert_eq!(re_parent("a/b", "d").as_deref(), Some("d/b"));
        assert_eq!(re_parent("a/b", "").as_deref(), Some("b"));
    }
}

/// Arrow navigation over the rows that are on screen: DOM order is the visible order.
fn move_focus(ev: &web_sys::KeyboardEvent, down: bool) {
    let Some(target) = ev.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()) else {
        return;
    };
    let Some(element) = target.clone().dyn_into::<web_sys::Element>().ok() else {
        return;
    };
    let Some(container) = element.closest(".tree-rows").ok().flatten() else {
        return;
    };
    let Ok(rows) = container.query_selector_all("[data-tree-row]") else {
        return;
    };
    let mut current = None;
    for index in 0..rows.length() {
        if let Some(item) = rows.item(index)
            && item.is_same_node(Some(&target))
        {
            current = Some(index as i32);
            break;
        }
    }
    let Some(index) = current else {
        return;
    };
    let next = if down { index + 1 } else { index - 1 };
    if next < 0 || next >= rows.length() as i32 {
        return;
    }
    if let Some(item) = rows.item(next as u32)
        && let Ok(element) = item.dyn_into::<web_sys::HtmlElement>()
    {
        let _ = element.focus();
        ev.prevent_default();
    }
}
