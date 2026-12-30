//! The frame's head/body, open state and placement (ADR 0089).
//!
//! A frame with no `head`, no `open` and `place: inline` is the plain frame path in `frame.rs`.
//! Everything else is here: a headed always-open inline frame (the field shell), a disclosure
//! (inline + `open`), a popup (`anchor` + `open`) and a modal/drawer (`viewport` + `open`).
//! Visibility comes from the explicit `open` state, never from whether the body slot is empty.

use crate::Ctx;
use crate::class::component_class;
use crate::components::frame::render_body;
use crate::ctx::render_accrete;
use crate::hooks::extract;
use crate::rough;
use crate::top_layer::{next_anchor_name, top_layer_hide, top_layer_show};
use accrete::{AccreteOps, Frame, FrameAttr, Open, Place, Source, Spot, SpotH, SpotV};
use leptos::ev::{click, keydown};
use leptos::html::*;
use leptos::leptos_dom::helpers::window_event_listener;
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::JsCast;

const HIDDEN: &str = "display: none;";

const LAYER_STYLE: &str = "position: fixed; inset: 0; height: 100vh; z-index: 100; \
                           display: flex; align-items: center; justify-content: center;";

/// Classes and inline style a frame root carries in the area paths: the same class/grid/style
/// vocabulary as the plain frame, without the drag/drop attrs (overlays and headed shells keep
/// the plain frame's drag inside their own body instead).
fn frame_classes(attrs: &FrameAttr, id: &str) -> (String, String, String) {
    let own = ["frame".to_string(), id.to_string()];
    let mut traits: Vec<String> = Vec::new();
    let mut style = String::new();
    let mut grid = false;
    if let Some(g) = &attrs.grid {
        grid = true;
        traits.push("grid".to_string());
        style = g
            .as_map()
            .unwrap_or(&[])
            .iter()
            .map(|(k, v)| format!("{}: {};", k, v.as_str().unwrap_or("")))
            .collect::<Vec<String>>()
            .join("\n");
    }
    if !grid {
        traits.push("flex".to_string());
    }
    if attrs.horizontal != Some(true) {
        traits.push("col".to_string());
    }
    if let Some(s) = &attrs.style {
        for (k, v) in s {
            style.push_str(&format!("{k}: {v};\n"));
        }
    }
    (own.join(" "), traits.join(" "), style)
}

fn frame_attrs(accrete: &Frame) -> FrameAttr {
    accrete.attrs.clone().unwrap_or_default()
}

fn head_view(accrete: &Frame, ctx: &Ctx) -> AnyView {
    match &accrete.head {
        Some(h) => render_accrete(ctx, h),
        None => ().into_any(),
    }
}

/// `shown` → (local slot name, data slot name, inline default, path), the same `scope` rule as
/// everywhere else (ADR 0031 §1).
fn bind_slot(
    bind: &Source,
) -> (
    Option<String>,
    Option<String>,
    Option<Value>,
    Option<accrete::Value>,
) {
    match &bind.slot {
        Some(slot) if bind.scope.local() => (
            Some(slot.clone()),
            bind.scope.remote().then(|| slot.clone()),
            None,
            bind.path.clone(),
        ),
        Some(slot) => (None, Some(slot.clone()), None, bind.path.clone()),
        None => (
            None,
            None,
            bind.default.as_ref().map(accrete::json::to_value),
            None,
        ),
    }
}

fn read_payload(
    ctx: &Ctx,
    local: &Option<String>,
    source: &Option<String>,
    inline: &Option<Value>,
    path: &Option<accrete::Value>,
    tracked: bool,
) -> Value {
    if let Some(slot) = local {
        let sig = ctx.slot_for_value(slot);
        let value = if tracked {
            sig.get()
        } else {
            sig.get_untracked()
        };
        if let Some(v) = value {
            return extract(v.clone(), path.as_ref()).unwrap_or(v);
        }
    }
    if let Some(src) = source {
        let sig = ctx.slot_for_data(src);
        let value = if tracked {
            sig.get()
        } else {
            sig.get_untracked()
        };
        return match value.map(|a| (*a).clone()) {
            Some(node) => {
                let out = node
                    .value_source()
                    .and_then(|v| v.default)
                    .map(|d| accrete::json::to_value(&d))
                    .unwrap_or_else(|| serde_json::to_value(&node).unwrap_or(Value::Null));
                extract(out.clone(), path.as_ref()).unwrap_or(out)
            }
            None => Value::Null,
        };
    }
    inline.clone().unwrap_or(Value::Null)
}

fn open_bool(
    ctx: &Ctx,
    state: &(
        Option<String>,
        Option<String>,
        Option<Value>,
        Option<accrete::Value>,
    ),
    tracked: bool,
) -> bool {
    read_payload(ctx, &state.0, &state.1, &state.2, &state.3, tracked)
        .as_bool()
        .unwrap_or(false)
}

fn clear_open(
    ctx: &Ctx,
    state: &(
        Option<String>,
        Option<String>,
        Option<Value>,
        Option<accrete::Value>,
    ),
) {
    if let Some(slot) = &state.0 {
        ctx.slot_for_value(slot).set(None);
    } else if let Some(src) = &state.1 {
        ctx.slot_for_data(src).set(None);
    }
}

pub fn frame_area(accrete: Frame, ctx: &Ctx, id: String) -> AnyView {
    let attrs = frame_attrs(&accrete);
    match attrs.place {
        Place::Inline => inline_area(accrete, ctx, id, attrs),
        Place::Anchor => anchor_area(accrete, ctx, id, attrs),
        Place::Viewport => match accrete.open_state() {
            Some(Open::Toggle(t)) => drawer_area(accrete, ctx, id, attrs, t.toggle),
            Some(Open::Bound(src)) => modal_area(accrete, ctx, id, attrs, src),
            _ => {
                tracing::warn!("frame {id}: viewport requires open: {{slot: …}} or {{toggle: …}}");
                ().into_any()
            }
        },
    }
}

/// Inline: plain headed frame when open is absent/fixed; a disclosure when open is a local toggle
/// or a bound slot. The body stays mounted; closing only hides it.
fn inline_area(accrete: Frame, ctx: &Ctx, id: String, attrs: FrameAttr) -> AnyView {
    let (own, traits, style) = frame_classes(&attrs, &id);
    let base = component_class(
        "frame",
        &own,
        &traits,
        &attrs.class.clone().unwrap_or_default(),
    );
    let body = render_body(ctx, &accrete);
    let head = accrete.head.clone();
    let sketch = rough::border_layer(ctx, attrs.class.as_ref(), accrete.id.as_deref());
    let plain = matches!(accrete.open_state(), None | Some(Open::Fixed(_)));
    if attrs.head_pos.is_some() && !plain {
        tracing::warn!("frame {id}: head_pos applies to inline frames without open only");
    }
    let head_pos = attrs.head_pos.filter(|_| plain && accrete.head.is_some());
    let head_token = head_pos.map(Spot::key);
    let plain_head = |accrete: &Frame, ctx: &Ctx| -> AnyView {
        if head_pos.is_some() {
            div()
                .class("frame-head")
                .child(head_view(accrete, ctx))
                .into_any()
        } else {
            head_view(accrete, ctx)
        }
    };

    // Always shown / fixed shown: head and body are ordinary children of the frame, unless
    // `head_pos` attaches the head to the frame border (ADR 0097).
    match accrete.open_state() {
        None | Some(Open::Fixed(true)) => {
            let view = div()
                .id(id)
                .attr("class", base)
                .style(style)
                .attr("data-head-pos", head_token)
                .child(plain_head(&accrete, ctx))
                .child(body)
                .child(sketch);
            return view.into_any();
        }
        Some(Open::Fixed(false)) => {
            let view = div()
                .id(id)
                .attr("class", base)
                .style(style)
                .attr("data-head-pos", head_token)
                .child(plain_head(&accrete, ctx))
                .child(div().style(HIDDEN).child(body))
                .child(sketch);
            return view.into_any();
        }
        _ => {}
    }

    // Local toggle or bound slot: head stays visible, body is hidden by style.
    let toggle = match accrete.open_state() {
        Some(Open::Toggle(t)) => Some(RwSignal::new(t.toggle)),
        _ => None,
    };
    let bound = match accrete.open_state() {
        Some(Open::Bound(src)) => Some(bind_slot(&src)),
        _ => None,
    };
    if toggle.is_none() && head.is_none() {
        tracing::warn!("frame {id}: inline open without head has nothing to toggle it");
    }
    let initial = toggle
        .map(|s| s.get_untracked())
        .or_else(|| bound.as_ref().map(|b| open_bool(ctx, b, false)))
        .unwrap_or(false);
    let _ = initial;
    let body_ctx = ctx.clone();
    let body_bound = bound.clone();
    let body_style = move || {
        let open = toggle
            .map(|s| s.get())
            .or_else(|| body_bound.as_ref().map(|b| open_bool(&body_ctx, b, true)))
            .unwrap_or(false);
        if open { "" } else { HIDDEN }
    };
    let body_ref = NodeRef::<Div>::new();
    let head_wrap = {
        let ctx = ctx.clone();
        let head = head.clone();
        move || -> AnyView {
            let Some(h) = &head else {
                return ().into_any();
            };
            let view = div()
                .class(if toggle.is_some() {
                    "frame-head is-pointer"
                } else {
                    "frame-head"
                })
                .child(render_accrete(&ctx, h));
            match toggle {
                Some(sig) => view.on(click, move |_| sig.update(|v| *v = !*v)).into_any(),
                None => view.into_any(),
            }
        }
    };
    div()
        .id(id)
        .attr("class", base)
        .style(style)
        .child(head_wrap())
        .child(
            div()
                .class("frame-body")
                .style(body_style)
                .node_ref(body_ref)
                .child(body),
        )
        .child(sketch)
        .into_any()
}

/// Anchor: the head stays in flow, the body floats beside it in the top layer. `open` is a local
/// toggle or a bound boolean slot; a bound slot closes by clearing it, and opening is the producer's.
fn anchor_area(accrete: Frame, ctx: &Ctx, id: String, attrs: FrameAttr) -> AnyView {
    let Some(head) = accrete.head.clone() else {
        tracing::warn!("frame {id}: anchor requires head");
        return ().into_any();
    };
    let (base0, traits0, style0) = frame_classes(&attrs, &id);
    let external = attrs.class.clone().unwrap_or_default();
    let own0 = format!("{base0} popup");
    let base = component_class("frame", &own0, &traits0, &external);
    let anchor = next_anchor_name("frame");
    let mut style = style0;
    if !style.is_empty() && !style.ends_with(' ') && !style.ends_with("\n") {
        // keep declarations separable; the anchor name is appended as its own declaration
        if !style.trim_end().ends_with(';') {
            style.push(';');
        }
        style.push(' ');
    }
    style.push_str(&format!("anchor-name: {anchor};"));
    let spot = attrs.direction.unwrap_or(Spot::ANCHOR_DEFAULT);
    let direction = spot.key();
    let dismiss = attrs.dismiss.unwrap_or(true);

    let toggle = match accrete.open_state() {
        Some(Open::Toggle(t)) => Some(RwSignal::new(t.toggle)),
        _ => None,
    };
    let bound = match accrete.open_state() {
        Some(Open::Bound(src)) => Some(bind_slot(&src)),
        _ => None,
    };
    if toggle.is_none() && bound.is_none() {
        tracing::warn!("frame {id}: anchor requires open: {{slot: …}} or {{toggle: …}}");
        return ().into_any();
    }
    let initial = toggle
        .map(|s| s.get_untracked())
        .or_else(|| bound.as_ref().map(|b| open_bool(ctx, b, false)))
        .unwrap_or(false);
    let is_open = {
        let ctx = ctx.clone();
        let bound = bound.clone();
        move || {
            toggle
                .map(|s| s.get())
                .or_else(|| bound.as_ref().map(|b| open_bool(&ctx, b, true)))
                .unwrap_or(false)
        }
    };
    let close = {
        let ctx = ctx.clone();
        let bound = bound.clone();
        move || {
            if let Some(sig) = toggle {
                sig.set(false);
            } else if let Some(b) = &bound {
                clear_open(&ctx, b);
            }
        }
    };

    let root = NodeRef::<Div>::new();
    {
        let key_close = close.clone();
        let key_open = is_open.clone();
        let on_key = window_event_listener(keydown, move |ev| {
            if ev.key() == "Escape" && key_open() {
                key_close();
            }
        });
        let click_close = close.clone();
        let click_open = is_open.clone();
        let on_click = window_event_listener(click, move |ev| {
            if !dismiss || !click_open() {
                return;
            }
            let inside = root
                .get_untracked()
                .zip(ev.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()))
                .map(|(el, target)| el.contains(Some(&target)))
                .unwrap_or(false);
            if !inside {
                click_close();
            }
        });
        on_cleanup(move || {
            on_key.remove();
            on_click.remove();
        });
    }

    let body_ref = NodeRef::<Div>::new();
    let shown_style = format!("position-anchor: {anchor}; display: flex;");
    let hidden_style = format!("position-anchor: {anchor}; display: none;");
    let press = {
        let bound = bound.clone();
        let ctx = ctx.clone();
        let is_open = is_open.clone();
        move |ev: web_sys::MouseEvent| {
            if let Some(sig) = toggle {
                sig.update(|v| *v = !*v);
                return;
            }
            // Bound: opening is the producer's write; a press on an open head closes, unless the
            // press landed in a field being edited (autocomplete trigger).
            let editing = ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .map(|el| {
                    let tag = el.tag_name();
                    tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT"
                })
                .unwrap_or(false);
            if !editing && is_open()
                && let Some(b) = &bound {
                    clear_open(&ctx, b);
                }
        }
    };
    let body_view = div()
        .class("flex body")
        .attr("popover", "manual")
        .style(if initial {
            shown_style.clone()
        } else {
            hidden_style.clone()
        })
        .node_ref(body_ref)
        .child(render_body(ctx, &accrete));

    {
        let open_class = format!("{base} open");
        let closed_class = base.clone();
        let is_open = is_open.clone();
        let shown_style = shown_style.clone();
        let hidden_style = hidden_style.clone();
        Effect::new(move |_| {
            let open = is_open();
            if let Some(root_el) = root.get_untracked() {
                let _ =
                    root_el.set_attribute("class", if open { &open_class } else { &closed_class });
            }
            if let Some(el) = body_ref.get() {
                if open {
                    let _ = el.set_attribute("style", &shown_style);
                    top_layer_show(&el);
                } else {
                    top_layer_hide(&el);
                    let _ = el.set_attribute("style", &hidden_style);
                }
            }
        });
    }

    div()
        .id(id)
        .attr("data-pos", direction)
        .class({
            let own0 = own0.clone();
            let traits0 = traits0.clone();
            let external = external.clone();
            let base = base.clone();
            move || {
                if is_open() {
                    let mut own = own0.clone();
                    own.push_str(" open");
                    component_class("frame", &own, &traits0, &external)
                } else {
                    base.clone()
                }
            }
        })
        .style(style)
        .node_ref(root)
        .child(
            div()
                .class("flex trigger")
                .on(click, press)
                .child(render_accrete(ctx, &head)),
        )
        .child(body_view)
        .into_any()
}

/// Viewport bound: a modal whose existence follows a boolean slot. Dismiss clears the slot.
fn modal_area(accrete: Frame, ctx: &Ctx, id: String, attrs: FrameAttr, src: Source) -> AnyView {
    let dismiss = attrs.dismiss.unwrap_or(false);
    let css = component_class(
        "frame",
        "frame layer",
        "flex",
        &attrs.class.clone().unwrap_or_default(),
    );
    let state = bind_slot(&src);
    let open_style = attrs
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
    let initial = open_bool(ctx, &state, false);
    let style_now = if initial {
        open_style.clone()
    } else {
        HIDDEN.to_string()
    };
    let nr = NodeRef::<Div>::new();
    {
        let ctx = ctx.clone();
        let state = state.clone();
        let open_style = open_style.clone();
        Effect::new(move |_| {
            let open = open_bool(&ctx, &state, true);
            if let Some(el) = nr.get() {
                if open {
                    let _ = el.set_attribute("style", &open_style);
                    top_layer_show(&el);
                } else {
                    top_layer_hide(&el);
                    let _ = el.set_attribute("style", HIDDEN);
                }
            }
        });
    }
    let onclick = {
        let ctx = ctx.clone();
        let state = state.clone();
        move |ev: web_sys::MouseEvent| {
            if !dismiss {
                return;
            }
            let same = match (ev.target(), ev.current_target()) {
                (Some(t), Some(c)) => {
                    let tv: &wasm_bindgen::JsValue = t.as_ref();
                    let cv: &wasm_bindgen::JsValue = c.as_ref();
                    tv == cv
                }
                _ => false,
            };
            if same {
                clear_open(&ctx, &state);
            }
        }
    };
    let layer = rough::border_layer(
        ctx,
        accrete.attrs.as_ref().and_then(|a| a.class.as_ref()),
        Some(&id),
    );
    let overlay = div()
        .attr("popover", "manual")
        .class(css.as_str())
        .style(style_now)
        .on(click, onclick)
        .child(render_body(ctx, &accrete))
        .child(layer)
        .node_ref(nr);
    // A modal usually has no head; if one is supplied it stays in flow, inert, beside the layer.
    let head = accrete.head.clone();
    let head_nodes: Vec<AnyView> = head
        .into_iter()
        .map(|h| {
            div()
                .class("panel-trigger flex")
                .child(render_accrete(ctx, &h))
                .into_any()
        })
        .collect();
    div()
        .attr("class", "panel flex col")
        .attr("id", id)
        .child(head_nodes)
        .child(overlay)
        .into_any()
}

/// Viewport local toggle: the drawer. Head is the trigger; the body stays mounted in the top layer
/// while open and is hidden (not unmounted) when closed.
fn drawer_area(accrete: Frame, ctx: &Ctx, id: String, attrs: FrameAttr, initial: bool) -> AnyView {
    let Some(head) = accrete.head.clone() else {
        tracing::warn!("frame {id}: viewport toggle requires head");
        return ().into_any();
    };
    let show = RwSignal::new(initial);
    let dismiss = attrs.dismiss.unwrap_or(true);
    let spot = attrs.direction.unwrap_or(Spot::DRAWER_DEFAULT);
    let (vertical, align) = match (spot.h, spot.v) {
        (SpotH::Left, SpotV::Center) => (false, "justify-content: flex-start;"),
        (SpotH::Right, SpotV::Center) => (false, "justify-content: flex-end;"),
        (SpotH::Center, SpotV::Top) => (true, "align-items: flex-start;"),
        (SpotH::Center, SpotV::Bottom) => (true, "align-items: flex-end;"),
        _ => {
            tracing::warn!(
                "frame {id}: drawer direction must name one edge, got {}",
                spot.key()
            );
            (false, "justify-content: flex-start;")
        }
    };
    let size = attrs.width.clone().unwrap_or_else(|| {
        if vertical {
            "min(60vh, 100%)".to_string()
        } else {
            "min(34rem, 92vw)".to_string()
        }
    });
    let esc = window_event_listener(keydown, move |ev| {
        if ev.key() == "Escape" {
            show.set(false);
        }
    });
    on_cleanup(move || esc.remove());

    let body_style = if vertical {
        format!("height: {size}; width: 100%;")
    } else {
        format!("width: {size}; height: 100%;")
    };
    let viewport_ref = NodeRef::<Div>::new();
    let open_style = drawer_viewport_style(vertical, align);
    let closed_style = format!("{open_style} display: none;");
    let style_now = if initial {
        open_style.clone()
    } else {
        closed_style.clone()
    };
    let panel_style = format!(
        "position: relative; {body_style} background: var(--bg, Canvas); box-shadow: 0 0 2rem rgba(0,0,0,.25); overflow: auto;"
    );
    {
        let open_style = open_style.clone();
        let closed_style = closed_style.clone();
        Effect::new(move |_| {
            let open = show.get();
            if let Some(el) = viewport_ref.get() {
                if open {
                    let _ = el.set_attribute("style", &open_style);
                    top_layer_show(&el);
                } else {
                    top_layer_hide(&el);
                    let _ = el.set_attribute("style", &closed_style);
                }
            }
        });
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
    let class = component_class(
        "frame",
        "frame panel",
        "flex col",
        &attrs.class.clone().unwrap_or_default(),
    );
    div()
        .attr("id", id)
        .class(class)
        .child(
            div()
                .class("panel-trigger flex")
                .on(click, move |ev: web_sys::MouseEvent| {
                    ev.stop_propagation();
                    show.update(|v| *v = !*v);
                })
                .child(render_accrete(ctx, &head)),
        )
        .child(
            div()
                .class("panel-viewport")
                .attr("popover", "manual")
                .attr("style", style_now)
                .node_ref(viewport_ref)
                .child(mask)
                .child(
                    div()
                        .class("panel-body flex col")
                        .attr("style", panel_style)
                        .on(click, move |ev: web_sys::MouseEvent| ev.stop_propagation())
                        .child(render_body(ctx, &accrete)),
                ),
        )
        .into_any()
}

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
