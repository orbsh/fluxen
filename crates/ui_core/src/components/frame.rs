//! Frame: the structural container, and the only shape of a data area (ADR 0027).
//!
//! There used to be two components here — `case` (draws children) and `placeholder` (when bound to a `SlotBind` it
//! draws the tree in the slot, otherwise draws children). They are not two things: the implementation of `placeholder` is
//! a superset of `case`, and the only difference is "whether a bound source reads the slot". Splitting them into two components amounts to asking
//! the author to predict, while writing the layout, whether this block will later be filled with data — and static today, dynamic tomorrow, the type would have to
//! change with it. A binding can be added later; a type cannot.
//!
//! So only `frame` is left:
//!
//!   bind.value.slot   slot has a value → draw the tree in the slot (with one fade in and out),
//!                     slot has none → draw children (the default content)
//!   no source         draw children
//!
//! One owner, no merge policy (ADR 0067): the world's first write takes the area, and only `drop`
//! on that slot hands it back to the default.
//!
//! ADR 0034 pulls both ends of dragging in here too: `attrs.draggable` is the source, `attrs.accept` + `sink`
//! is the drop target. There is only one reason — the cargo is a subtree, and an attribute cannot hold a subtree; the emit must happen on the
//! box the cargo lands in, and that box is here. The three types `group`/`grab`/`dock` disappeared with it.
//!
//! Gestures and flight state come from `Ctx.drag`: a page-level session, only one copy (source and drop target sit apart with other nodes between them, and a local
//! signal cannot reach across). Each frame keeping its own copy is the opposite of this design.
//!
//! Both routes, `attrs.grid` and `attrs.class`, are kept: with grid only `grid` goes in, otherwise only `flex`,
//! because within one layer `.flex` and `.grid` let whichever comes later win, and having both at once suppresses `display:grid`
//! (`attrs.grid` has never taken effect since birth, and it was only left unhit because nobody used grid).

use crate::Ctx;
use crate::ctx::{render_accrete, render_children};
use crate::gesture::{self, DragSignal, PressDrag, PressSlot};
use crate::class::{common_traits, component_class, external_classes};
use crate::rough;
use accrete::{Accept, Accrete, AccreteOps, Frame, Scope, DestBind};
use leptos::attr::any_attribute::AnyAttribute;
use leptos::html::*;
use leptos::prelude::*;
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;

/// The slot name and its scope (`bind.value.slot`/`bind.value.scope`), `None` when there is no binding.
fn source_of(accrete: &Frame) -> Option<(Scope, String)> {
    accrete
        .value_source()
        .and_then(|b| b.name.clone().map(|s| (b.scope.unwrap_or_default(), s)))
}

/// The tree a bound frame mirrors (ADR 0031 §1): `local`/`both` read the `vals` table and
/// deserialize it; `remote`/`both`-fallback read the `data` table's node. A local value that is not a
/// tree warns and falls through to the far side (for `both`) or to the children.
fn resolve_frame_source(
    scope: Scope,
    local: Option<Value>,
    data: Option<std::sync::Arc<Accrete>>,
) -> Option<Accrete> {
    if scope.local()
        && let Some(v) = local
    {
        match serde_json::from_value::<Accrete>(v) {
            Ok(tree) => return Some(tree),
            Err(e) => tracing::warn!("frame source: the local value is not a tree: {e}"),
        }
    }
    if scope.remote() {
        return data.map(|a| (*a).clone());
    }
    None
}

/// The cargo's label: the `draggable.tag` the source frame declares itself. What the session holds is that frame node, so the label
/// exists only once and cannot be parted from the cargo (ADR 0034).
fn cargo_tag(cargo: &Accrete) -> Option<&str> {
    match cargo {
        Accrete::frame(f) => f.attrs.as_ref()?.draggable.as_ref()?.tag.as_deref(),
        _ => None,
    }
}

/// Whether this drop target takes this cargo: no tag in `accept` = take all; a tag makes it a closed-set comparison, and cargo
/// with no tag matches no target that declares one (a mismatch is a mismatch: no emit, no highlight).
fn accepts(accept: &Accept, cargo: &Accrete) -> bool {
    match &accept.tag {
        None => true,
        Some(want) => cargo_tag(cargo) == Some(want.as_str()),
    }
}

/// What should come comes, what should not takes a placeholder (`()` produces no DOM attribute at all).
/// SlotBind and drop target are independent: a frame may only drag, only take, or be both.
///
/// Pointer drag replaces HTML5 DnD for both mouse and touch (ADR 0078): one PressDrag recognizer
/// drives the drag, pointer capture keeps the stream on the source, and the drop target under the
/// pointer is found by `elementFromPoint` in `gesture` (registered with `data-drop-token`).
fn drag_attrs(
    ctx: &Ctx,
    cargo: &Accrete,
    draggable: &Option<accrete::Draggable>,
    press: PressSlot,
) -> (
    AnyAttribute,
    AnyAttribute,
    AnyAttribute,
    AnyAttribute,
    AnyAttribute,
    AnyAttribute,
) {
    let none = || {
        (
            ().into_any_attr(),
            ().into_any_attr(),
            ().into_any_attr(),
            ().into_any_attr(),
            ().into_any_attr(),
            ().into_any_attr(),
        )
    };
    if draggable.is_none() {
        return none();
    }

    let on_down = {
        let press = press.clone();
        leptos::ev::on(leptos::ev::pointerdown, move |ev: web_sys::PointerEvent| {
            // Only the primary mouse button starts a drag; touch/pen have button 0.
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
        })
    };
    let on_move = {
        let (ctx, cargo, press) = (ctx.clone(), cargo.clone(), press.clone());
        leptos::ev::on(leptos::ev::pointermove, move |ev: web_sys::PointerEvent| {
            let mut guard = press.borrow_mut();
            let (x, y) = (ev.client_x() as f64, ev.client_y() as f64);
            // Decided once on pointerdown; later events read the press's flag.
            let touch = guard.as_ref().is_some_and(|st| st.touch);
            let signal = {
                let Some(st) = guard.as_mut() else {
                    return;
                };
                if st.pointer_id != ev.pointer_id() {
                    return;
                }
                st.moved(x, y, gesture::now_ms())
            };
            match signal {
                DragSignal::None => {}
                DragSignal::Start => {
                    ctx.drag.set(Some(cargo.clone()));
                    if let Some(el) = ev
                        .current_target()
                        .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
                    {
                        gesture::drag_ghost_begin(&el, x, y, touch);
                    }
                    gesture::drag_hover(x, y, &cargo);
                }
                DragSignal::Move(_, _) => {
                    gesture::drag_ghost_move(x, y);
                    gesture::drag_hover(x, y, &cargo);
                }
                DragSignal::Cancel => {
                    *guard = None;
                    drop(guard);
                    gesture::drag_ghost_end();
                    gesture::clear_hover();
                    ctx.drag.set(None);
                    if let Some(el) = ev
                        .current_target()
                        .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
                    {
                        let _ = el.release_pointer_capture(ev.pointer_id());
                    }
                }
            }
        })
    };
    let on_up = {
        let (ctx, cargo, press) = (ctx.clone(), cargo.clone(), press.clone());
        leptos::ev::on(leptos::ev::pointerup, move |ev: web_sys::PointerEvent| {
            let Some(mut st) = press.borrow_mut().take() else {
                return;
            };
            if st.pointer_id != ev.pointer_id() {
                *press.borrow_mut() = Some(st);
                return;
            }
            let pointer_id = st.pointer_id;
            let dragging = st.release();
            gesture::drag_ghost_end();
            if dragging {
                let _ = gesture::drag_release(ev.client_x() as f64, ev.client_y() as f64, &cargo);
                ctx.drag.set(None);
            } else {
                gesture::clear_hover();
            }
            if let Some(el) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            {
                let _ = el.release_pointer_capture(pointer_id);
            }
        })
    };
    let on_cancel = {
        let (ctx, press) = (ctx.clone(), press.clone());
        leptos::ev::on(
            leptos::ev::pointercancel,
            move |ev: web_sys::PointerEvent| {
                let Some(st) = press.borrow_mut().take() else {
                    return;
                };
                if st.pointer_id != ev.pointer_id() {
                    return;
                }
                gesture::drag_ghost_end();
                gesture::clear_hover();
                ctx.drag.set(None);
            },
        )
    };
    // A finger that is dragging must not scroll the page underneath it; before the long-press
    // the browser keeps the gesture (a normal swipe scrolls the list).
    let on_touch = {
        let press = press.clone();
        leptos::ev::on(leptos::ev::touchmove, move |ev: web_sys::TouchEvent| {
            if press.borrow().as_ref().is_some_and(|st| st.is_dragging()) {
                ev.prevent_default();
            }
        })
    };
    // The OS/WebView long-press context menu (also WeChat's) would interrupt the hold before the
    // drag starts; suppress it while a press is on the source.
    let on_menu = {
        let press = press.clone();
        leptos::ev::on(leptos::ev::contextmenu, move |ev: web_sys::MouseEvent| {
            if press.borrow().is_some() {
                ev.prevent_default();
            }
        })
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

/// Destination for a pointer drag landing on a frame target: the same emit the HTML5 drop sent.
fn frame_drop_emit(
    ctx: &Ctx,
    accept: &Option<Accept>,
    sink: &Option<DestBind>,
    id: &str,
    cargo: &Accrete,
) {
    if !accept.as_ref().is_some_and(|a| accepts(a, cargo)) {
        return;
    }
    if let Some(sink) = sink {
        let data = gesture::cargo_payload(cargo, |c| cargo_tag(c).map(str::to_string));
        ctx.emit(sink, Some(id.to_string()), data);
    }
}

/// The frame's body, without a root wrapper: the bound `source` tree when the slot holds one,
/// otherwise its `children` (ADR 0067). Shared by the plain frame path and the disclosure/overlay
/// paths in `area.rs`, so a body is drawn by one rule wherever the frame sits.
pub(crate) fn render_body(ctx: &Ctx, accrete: &Frame) -> AnyView {
    let children = accrete.children.clone().unwrap_or_default();
    let Some((scope, source)) = source_of(accrete) else {
        return render_children(ctx, &children)
            .into_iter()
            .collect_view()
            .into_any();
    };
    let inner_ctx = ctx.clone();
    (move || -> AnyView {
        let local = if scope.local() {
            inner_ctx.slot_for_value(&source).get()
        } else {
            None
        };
        let data = if scope.remote() {
            inner_ctx.slot_for_data(&source).get()
        } else {
            None
        };
        match resolve_frame_source(scope, local, data) {
            Some(data) => render_accrete(&inner_ctx, &data),
            None => render_children(&inner_ctx, &children)
                .into_iter()
                .collect_view()
                .into_any(),
        }
    })
    .into_any()
}

/// One drag of a frame's resize edge (ADR 0113). Browser-only: the starting box and pointer
/// position live here; no frame is emitted while the pointer moves.
#[derive(Clone)]
struct ResizeDrag {
    pointer_id: i32,
    start_x: f64,
    start_y: f64,
    width: f64,
    height: f64,
    edge: accrete::ResizeEdge,
    min: f64,
    max: f64,
}

/// The invisible edge hit zone that owns browser-local frame resizing (ADR 0113).
fn resize_handle(cfg: &accrete::FrameResize) -> AnyView {
    let edge = cfg.edge;
    let min = cfg.min.unwrap_or(24.0).max(1.0);
    let max = cfg.max.unwrap_or(f64::INFINITY).max(min);
    let drag: Rc<RefCell<Option<ResizeDrag>>> = Rc::new(RefCell::new(None));

    let on_down = {
        let drag = drag.clone();
        move |ev: web_sys::PointerEvent| {
            if ev.pointer_type() == "mouse" && ev.button() != 0 {
                return;
            }
            ev.stop_propagation();
            ev.prevent_default();
            let Some(handle) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            else {
                return;
            };
            let Some(root) = handle
                .parent_element()
                .and_then(|p| p.dyn_into::<web_sys::HtmlElement>().ok())
            else {
                return;
            };
            let _ = handle.set_pointer_capture(ev.pointer_id());
            let rect = root.get_bounding_client_rect();
            *drag.borrow_mut() = Some(ResizeDrag {
                pointer_id: ev.pointer_id(),
                start_x: ev.client_x() as f64,
                start_y: ev.client_y() as f64,
                width: rect.width().max(1.0),
                height: rect.height().max(1.0),
                edge,
                min,
                max,
            });
        }
    };

    let on_move = {
        let drag = drag.clone();
        move |ev: web_sys::PointerEvent| {
            let Some(st) = drag.borrow().clone() else {
                return;
            };
            if st.pointer_id != ev.pointer_id() {
                return;
            }
            ev.prevent_default();
            let (dx, dy) = (
                ev.client_x() as f64 - st.start_x,
                ev.client_y() as f64 - st.start_y,
            );
            let next_width = match st.edge {
                accrete::ResizeEdge::Left => (st.width - dx).clamp(st.min, st.max),
                accrete::ResizeEdge::Right => (st.width + dx).clamp(st.min, st.max),
                _ => st.width,
            };
            let next_height = match st.edge {
                accrete::ResizeEdge::Top => (st.height - dy).clamp(st.min, st.max),
                accrete::ResizeEdge::Bottom => (st.height + dy).clamp(st.min, st.max),
                _ => st.height,
            };
            let Some(handle) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            else {
                return;
            };
            let Some(root) = handle
                .parent_element()
                .and_then(|p| p.dyn_into::<web_sys::HtmlElement>().ok())
            else {
                return;
            };
            let style = root.style();
            if st.edge.vertical() {
                let _ = style.set_property("height", &format!("{next_height:.2}px"));
            } else {
                let _ = style.set_property("width", &format!("{next_width:.2}px"));
            }
        }
    };

    let finish: Rc<dyn Fn(web_sys::PointerEvent)> = {
        let drag = drag.clone();
        Rc::new(move |ev: web_sys::PointerEvent| {
            let Some(st) = drag.borrow_mut().take() else {
                return;
            };
            if st.pointer_id != ev.pointer_id() {
                *drag.borrow_mut() = Some(st);
                return;
            }
            if let Some(handle) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            {
                let _ = handle.release_pointer_capture(st.pointer_id);
            }
        })
    };
    let up = finish.clone();
    let cancel = finish.clone();

    div()
        .class(format!("frame-resize-handle edge-{}", edge.key()))
        .attr("data-resize-edge", edge.key())
        .on(leptos::ev::pointerdown, on_down)
        .on(leptos::ev::pointermove, on_move)
        .on(leptos::ev::pointerup, move |ev: web_sys::PointerEvent| up(ev))
        .on(leptos::ev::pointercancel, move |ev: web_sys::PointerEvent| cancel(ev))
        .into_any()
}


pub fn frame_(accrete: Frame, ctx: &Ctx, id: String) -> AnyView {
    let ctx = ctx.clone();
    let attrs = accrete.attrs.clone().unwrap_or_default();
    let resize_cfg = attrs.resize.clone();
    if accrete.head.is_some()
        || accrete.open_state().is_some()
        || attrs.place != accrete::Place::Inline
    {
        return crate::components::area::frame_area(accrete, &ctx, id);
    }
    let mut own: Vec<String> = vec!["frame".into()];
    if let Some(id) = &accrete.id {
        own.push(id.clone());
    }

    let mut style = String::new();
    let mut use_grid = false;
    let mut traits: Vec<String> = Vec::new();
    if let Some(g) = &attrs.grid {
        use_grid = true;
        traits.push("grid".into());
        style = g
            .as_map()
            .unwrap_or(&[])
            .iter()
            .map(|(k, v)| format!("{}: {};", k, v.as_str().unwrap_or("")))
            .collect::<Vec<String>>()
            .join("\n");
    }
    if !use_grid {
        traits.push("flex".into());
    }
    // The inline style of `group`: written into style as it stands, coexisting with the grid track declaration (the latter written first).
    if let Some(s) = &attrs.style {
        for (k, v) in s {
            style.push_str(&format!("{k}: {v};\n"));
        }
    }
    let is_target = attrs.accept.is_some() && accrete.value_sink().is_some();
    if is_target {
        traits.push("drop".into());
    }
    if attrs.draggable.is_some() {
        traits.push("drag-source".into());
    }
    common_traits(&accrete, &mut traits);
    let own_base = own.join(" ");
    let traits_base = traits.join(" ");
    let external = external_classes(&accrete);
    let mut fade_traits = traits_base.clone();
    fade_traits.push_str(" is-fade-in-and-out");
    let fade_base = component_class("frame", &own_base, &fade_traits, &external);

    let over = RwSignal::new(false);
    // Only a drop target subscribes to the session: the class closure of a non-target does not even evaluate `ctx.drag.get()`, so it does not subscribe
    // (short-circuit evaluation: when `watch` is false that signal is in nobody's dependencies).
    let class = {
        let (ctx, own_base, traits_base, external) =
            (ctx.clone(), own_base.clone(), traits_base.clone(), external.clone());
        move || {
            let mut cls = traits_base.clone();
            if is_target && ctx.drag.get().is_some() {
                cls.push_str(" drop-armed");
            }
            if over.get() {
                cls.push_str(" drop-over");
            }
            component_class("frame", &own_base, &cls, &external)
        }
    };

    let cargo = Accrete::frame(accrete.clone());
    // All three channel declarations move into the closure: attributes must be rebuilt on every rebuild (a closure cannot be cloned), and the frame itself
    // is gone after the return.
    let sink = accrete.value_sink();
    let draggable = attrs.draggable.clone();
    let accept = attrs.accept.clone();
    let press = gesture::new_press_slot();
    let drag = {
        let (press, draggable, cargo) = (press.clone(), draggable.clone(), cargo.clone());
        move |ctx: &Ctx| drag_attrs(ctx, &cargo, &draggable, press.clone())
    };
    let drop_token = if is_target {
        let (drop_ctx, drop_accept, drop_sink, drop_id) =
            (ctx.clone(), accept.clone(), sink.clone(), id.clone());
        let token = gesture::register_drop(
            {
                let accept = accept.clone();
                Rc::new(move |c: &Accrete| accept.as_ref().is_some_and(|a| accepts(a, c)))
            },
            over,
            Rc::new(move |c: &Accrete| {
                frame_drop_emit(&drop_ctx, &drop_accept, &drop_sink, &drop_id, c)
            }),
        );
        on_cleanup(move || gesture::unregister_drop(token));
        Some(token)
    } else {
        None
    };
    let drop_attr = drop_token.map(|t| t.to_string());

    let children = accrete.children.clone().unwrap_or_default();
    // The whole area has one owner (ADR 0067): the bound tree when the slot holds a node, the
    // children otherwise. There is no merge policy to consult.
    // The DOM id is the marker contract: a reserved-id node (`reflux:path` and
    // friends) is read back with `getElementById`, and `placeholder` carried the
    // id before the merge (ADR 0027 keeps its behaviour). The class token above
    // stays — it is what CSS addressed — but a class is not addressable by id.
    let dom_id = accrete.id.clone();
    // The sketch skin (ADR 0038 §4): only a frame that asked for a border has this layer,
    // and only while `config.skin = sketch` — in normal mode there is no element and no
    // observer.
    let sketch = {
        let class = attrs.class.clone();
        let id = accrete.id.clone();
        move |c: &Ctx| rough::border_layer(c, class.as_ref(), id.as_deref())
    };
    let Some((scope, source)) = source_of(&accrete) else {
        let mut items: Vec<AnyView> = render_children(&ctx, &children);
        if let Some(cfg) = resize_cfg.as_ref() {
            items.push(resize_handle(cfg));
        }
        items.push(sketch(&ctx));
        let view = div()
            .attr("class", class)
            .attr("data-drop-token", drop_attr.clone())
            .style(style)
            .add_any_attr(drag(&ctx))
            .child(items);
        return match dom_id {
            Some(id) => view.id(id).into_any(),
            None => view.into_any(),
        };
    };

    // Data area: the whole container is a mirror of the slot. `is-fade-in-and-out` is a one-shot
    // animation in trait.css — the element is rebuilt with the slot value, the animation replays itself, and no JS adds or removes classes.
    let inner_ctx = ctx.clone();
    (move || -> AnyView {
        // ADR 0031 §1: `local`/`both` read the `vals` table (a tree, deserialized); `remote`/`both`-fallback read the `data` table's node.
        let local = if scope.local() {
            inner_ctx.slot_for_value(&source).get()
        } else {
            None
        };
        let data = if scope.remote() {
            inner_ctx.slot_for_data(&source).get()
        } else {
            None
        };
        match resolve_frame_source(scope, local, data) {
            Some(data) => {
                // The bound tree owns the area (ADR 0067): one owner, so the children take no part.
                let mut items: Vec<AnyView> = vec![render_accrete(&inner_ctx, &data)];
                if let Some(cfg) = resize_cfg.as_ref() {
                    items.push(resize_handle(cfg));
                }
                items.push(sketch(&inner_ctx));
                let view = div()
                    .attr("class", fade_base.clone())
                    .attr("data-drop-token", drop_attr.clone())
                    .style(style.clone())
                    .add_any_attr(drag(&inner_ctx))
                    .child(items);
                match dom_id.clone() {
                    Some(id) => view.id(id).into_any(),
                    None => view.into_any(),
                }
            }
            None => {
                let mut items: Vec<AnyView> = render_children(&inner_ctx, &children);
                if let Some(cfg) = resize_cfg.as_ref() {
                    items.push(resize_handle(cfg));
                }
                items.push(sketch(&inner_ctx));
                let view = div()
                    .attr("class", class.clone())
                    .attr("data-drop-token", drop_attr.clone())
                    .style(style.clone())
                    .add_any_attr(drag(&inner_ctx))
                    .child(items);
                match dom_id.clone() {
                    Some(id) => view.id(id).into_any(),
                    None => view.into_any(),
                }
            }
        }
    })
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::resolve_frame_source;
    use accrete::{Accrete, Scope};
    use serde_json::json;

    fn tree(who: &str) -> serde_json::Value {
        json!({"type": "text", "slot": {"value": {"default": who}}})
    }

    #[test]
    fn a_local_frame_reads_the_value_plane() {
        let t = resolve_frame_source(Scope::Local, Some(tree("draft")), None).unwrap();
        assert!(
            matches!(t, Accrete::text(_)),
            "the local value became a tree"
        );
    }

    #[test]
    fn a_local_frame_without_a_value_has_no_tree() {
        assert!(resolve_frame_source(Scope::Local, None, None).is_none());
    }

    #[test]
    fn a_remote_frame_ignores_the_value_plane() {
        // The `vals` table has a value but `remote` must not read it.
        let got = resolve_frame_source(Scope::Remote, Some(tree("draft")), None);
        assert!(got.is_none(), "remote reads only the data plane");
    }

    #[test]
    fn a_remote_frame_reads_the_data_plane() {
        let data: Accrete = serde_json::from_value(tree("far")).unwrap();
        let got =
            resolve_frame_source(Scope::Remote, None, Some(std::sync::Arc::new(data))).unwrap();
        assert!(matches!(got, Accrete::text(_)));
    }

    #[test]
    fn both_prefers_the_local_tree() {
        let data: Accrete = serde_json::from_value(tree("far")).unwrap();
        let got = resolve_frame_source(
            Scope::Both,
            Some(tree("draft")),
            Some(std::sync::Arc::new(data)),
        )
        .unwrap();
        assert!(matches!(got, Accrete::text(_)));
    }

    #[test]
    fn a_local_value_that_is_not_a_tree_falls_back_to_the_far_side() {
        let data: Accrete = serde_json::from_value(tree("far")).unwrap();
        let got = resolve_frame_source(
            Scope::Both,
            Some(json!({"no_such_type": true})),
            Some(std::sync::Arc::new(data)),
        );
        assert!(
            got.is_some(),
            "the malformed local value did not hide the data plane"
        );
    }
}
