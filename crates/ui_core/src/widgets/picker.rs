use crate::Ctx;
use crate::class::{common_traits, component_class, external_classes};
use crate::ctx::render_accrete;
use crate::hooks::{bind_list, field_changed, locked, value_of};
use crate::rough;
use crate::row_template::{RowHost, RowLayout, apply_row_template};
use crate::top_layer::{next_anchor_name, top_layer_hide, top_layer_show};
use crate::touch::{self, TouchHooks, TouchState};
use crate::widgets::autocomplete::{self, Autocomplete, PickerDriver};
use crate::widgets::color::color_;
use accrete::{
    Accrete, AccreteOps, Dir, Picker, PickerKind, PickerStated, Spot, SpotH, SpotV,
    classify::Classify,
};
use leptos::ev;
use leptos::html::*;
use leptos::prelude::*;
use serde_json::{Value, to_value};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use wasm_bindgen::JsCast;

type NotchGetter = Arc<dyn Fn() -> Option<f64> + Send + Sync>;
type Notch = Arc<dyn Fn(NotchGetter, bool) -> AnyView + Send + Sync>;

/// A picker's menu (ADR 0031 §2): the rows come from a list plane, the current choice from `source`, and the choice
/// goes out through the enclosing `loom` (ADR 0032) when there is a `tag`.
///
/// ADR 0049 gives it three shapes, all from `attrs` and all off by default:
///
/// - `expand` — the rows fold behind the current choice and open on a click. Open and closed is this file's
///   own state: it is a gesture, not a value, so it never travels.
/// - `dir` — the rows run `row` (a row of buttons) or `col` (the default list).
/// - `multiple` — several keys may be chosen; the field then packs the list of them instead of one.
/// The menu picker's colour-like display state: no choice, the default reference key, or a custom key.
fn picker_display_state(chosen: &[String], default_key: Option<&str>) -> &'static str {
    if chosen.is_empty() {
        "unset"
    } else if default_key.is_some_and(|default| chosen.len() == 1 && chosen[0] == default) {
        "default"
    } else {
        "custom"
    }
}

fn picker_state_class(state: &str) -> &'static str {
    match state {
        "unset" => "is-unset",
        "default" => "is-default",
        _ => "is-custom",
    }
}

/// The read-only default/preview key supplied through `slot.placeholder` (absent = none).
fn picker_placeholder_key(ctx: &Ctx, accrete: &Picker) -> Option<String> {
    value_of(ctx, accrete.placeholder_source().as_ref(), false)
        .and_then(|value| value.as_str().map(str::to_string))
        .filter(|key| !key.is_empty())
}

pub fn picker_(accrete: Picker, ctx: &Ctx) -> AnyView {
    // ADR 0050 §three: `kind` names the COMPONENT, not a form of one. A switch is not a menu with two
    // rows and a slider is not a menu of numbers, so neither goes through the row machinery below.
    match accrete.kind().cloned() {
        // An interval is one component with two faces, and the frame says which by saying whether a
        // step has a sign: with a `unit` the interval is drawn as its notches, without one it is a
        // slider. Nothing else decides — a page that gives five stars gets five stars.
        Some(PickerKind::Stated(PickerStated::Number {
            min,
            max,
            step,
            unit,
            tint,
            quick,
        })) => {
            return match unit {
                Some(unit) if !unit.trim().is_empty() => {
                    interval_(accrete, ctx, min, max, step, unit, tint, quick)
                }
                // A slider has no head to click, so the quick toggle has nothing to hang on.
                _ => slider_(accrete, ctx, min, max, step),
            };
        }
        Some(PickerKind::Stated(PickerStated::Color { .. })) => return color_(accrete, ctx),
        Some(PickerKind::Stated(PickerStated::DateTime {
            lang,
            range,
            precision,
        })) => {
            return crate::widgets::datetime::datetime_(accrete, ctx, lang, range, precision);
        }
        // `kind: bool` and `kind: {type: bool, labels: [...]}` are the same component — the map only
        // says which of the two values is which, so the labels ride in as a parameter, not a node.
        Some(kind) if kind.is_bool() => return switch_(accrete, ctx),
        // Absent is a menu, and so is a `text` kind (ADR 0049's three shapes are about how a menu is
        // laid out, not about which component it is).
        _ => {}
    }

    let ctx = ctx.clone();
    // ADR 0117: channels ride the `slot` map (`value`, `options`).
    let value_source = accrete.value_source();
    // ADR 0115: `children` are the default option rows, the same one-owner rule as tiles: cast
    // them into the options slot at setup, so a write replaces them and an unwritten slot shows them.
    if let Some(slot) = accrete.options_source().and_then(|b| b.name) {
        let defaults: Arc<Vec<Arc<Accrete>>> = Arc::new(
            accrete
                .children
                .clone()
                .unwrap_or_default()
                .into_iter()
                .map(Arc::new)
                .collect(),
        );
        let _ = ctx.cast_list(&slot, || (*defaults).clone());
    }
    let attrs = accrete.attrs.clone().unwrap_or_default();
    let folded = attrs.expand.unwrap_or(false);
    let sideways = matches!(attrs.dir, Some(Dir::Row) | Some(Dir::RowReverse));
    let multiple = attrs.multiple.unwrap_or(false);
    let options_slot = accrete.options_source().and_then(|b| b.name);
    let query_sink = accrete.query_sink();
    let load_sink = accrete.load_sink();
    let pick_sink = accrete.pick_sink();
    let ask_counter = Arc::new(AtomicU64::new(1));
    let ask: Arc<dyn Fn(&str, Vec<String>, bool, Value) + Send + Sync> = {
        let ctx = ctx.clone();
        let node_id = accrete.id.clone();
        let options_slot = options_slot.clone();
        let query_sink = query_sink.clone();
        let load_sink = load_sink.clone();
        let pick_sink = pick_sink.clone();
        let ask_counter = Arc::clone(&ask_counter);
        Arc::new(move |event: &str, path: Vec<String>, track: bool, args: Value| {
            let sink = match event {
                "query" => query_sink.as_ref(),
                "load" => load_sink.as_ref(),
                "pick" => pick_sink.as_ref(),
                _ => None,
            };
            let Some(sink) = sink else { return };
            let token = ask_counter.fetch_add(1, Ordering::Relaxed).to_string();
            if track && let Some(slot) = &options_slot {
                let key = (slot.clone(), path.clone());
                ctx.asks.update(|m| {
                    m.insert(key, token.clone());
                });
            }
            let mut data = serde_json::json!({"path": path, "token": token});
            if let Value::Object(extra) = args
                && let Some(map) = data.as_object_mut()
            {
                for (k, v) in extra {
                    map.insert(k, v);
                }
            }
            ctx.emit(sink, node_id.clone(), data);
        })
    };
    let expanded: RwSignal<std::collections::HashSet<String>> =
        RwSignal::new(std::collections::HashSet::new());

    let mut own: Vec<String> = vec!["picker".into(), "menu".into()];
    if folded {
        own.push("folded".into());
    }
    if multiple {
        own.push("multiple".into());
    }
    let mut traits: Vec<String> = vec!["flex".into()];
    common_traits(&accrete, &mut traits);
    let external = external_classes(&accrete);
    let css = component_class("picker", &own.join(" "), &traits.join(" "), &external);

    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    // ADR 0107: a menu picker rendered inside an input's template is that input's candidate list;
    // its tag does not become a loom field — accepting a row writes the input's value instead.
    let auto: Option<Autocomplete> = autocomplete::current();
    let field = if auto.is_some() {
        None
    } else {
        tag.as_ref()
            .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)))
    };
    let default_key = picker_placeholder_key(&ctx, &accrete);

    // Initial value read untracked (same reason as `input_`: a component that emits must not subscribe to the
    // slot its own send writes).
    let initial = match field {
        Some(sig) => sig.get_untracked(),
        None => {
            value_of(&ctx, value_source.as_ref(), false).unwrap_or_else(|| Value::String(String::new()))
        }
    };
    let chosen = RwSignal::new(keys_of(&initial));
    // The shown choice follows the loom's copy, so a reset shows up here too.
    if let Some(sig) = field {
        Effect::new(move |_| chosen.set(keys_of(&sig.get())));
    } else if tag.is_none() {
        // Untagged = no uplink, so the display can follow the source slot without echoing (ADR 0032 §2).
        let src = accrete.value_source();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true) {
                chosen.set(keys_of(&v));
            }
        });
    }
    let open = RwSignal::new(false);
    // ADR 0107: the row Tab moved onto (None = no candidate selected yet, so Enter keeps its own
    // meaning).
    let active = RwSignal::new(None::<usize>);

    // A loom that used up its `sends` disables the select with its fields.
    let locked_ctx = ctx.clone();
    let is_locked = move || locked(locked_ctx.loom.as_ref()).then_some("");

    let layer = rough::drawn_border(&ctx, accrete.id.as_deref());
    // ADR 0075: the pill is a shape of the menu — same candidates slot / options slot and the same
    // single key, only the drawing is one horizontal capsule with a thumb that slides to the choice.
    if attrs.pill.unwrap_or(false) {
        let ctx_p = ctx.clone();
        let accrete_p = accrete.clone();
        let tag_p = tag.clone();
        let mut pill_own: Vec<String> = vec!["picker".into(), "pill".into()];
        if multiple {
            pill_own.push("multiple".into());
        }
        let css_pill = component_class("picker", &pill_own.join(" "), &traits.join(" "), &external);
        return div()
            .class(css_pill)
            .style("flex-direction: row; align-items: center;")
            .attr("aria-disabled", is_locked.clone())
            .child({
                let ask_pill = Arc::clone(&ask);
                move || pill_views(&ctx_p, &accrete_p, &tag_p, chosen, field, Arc::clone(&ask_pill))
            })
            .child(layer)
            .into_any();
    }
    let direction = if sideways {
        "flex-direction: row; align-items: center; gap: 4px;"
    } else {
        "flex-direction: column;"
    };

    // ADR 0107: the row labels and active index. A template picker registers its driver in the
    // input's autocomplete cell; a standalone picker drives itself from its own root keydown.
    let root_ref = NodeRef::<Div>::new();
    let keys_now: Arc<dyn Fn() -> Vec<String> + Send + Sync> = {
        let ctx_k = ctx.clone();
        let accrete_k = accrete.clone();
        Arc::new(move || picker_keys(&ctx_k, &accrete_k))
    };
    let move_active: Arc<dyn Fn(i32) + Send + Sync> = {
        let keys = keys_now.clone();
        Arc::new(move |delta: i32| {
            let len = keys().len();
            if len == 0 {
                return;
            }
            if folded && !open.get_untracked() {
                open.set(true);
                active.set(Some(if delta > 0 { 0 } else { len - 1 }));
                return;
            }
            active.set(next_active(active.get_untracked(), len, delta));
        })
    };
    let choose_active: Arc<dyn Fn() + Send + Sync> = {
        let keys = keys_now.clone();
        let ctx_c = ctx.clone();
        let tag_c = tag.clone();
        let auto_c = auto.clone();
        let ask_pick = Arc::clone(&ask);
        Arc::new(move || {
            let Some(idx) = active.get_untracked() else {
                return;
            };
            let Some(key) = keys().get(idx).cloned() else {
                return;
            };
            let label = row_label(&root_ref, idx);
            choose_picker_row(
                &ctx_c,
                &tag_c,
                field,
                multiple,
                chosen,
                open,
                folded,
                &auto_c,
                &key,
                label.as_deref(),
            );
            let value = pack(&chosen.get_untracked(), multiple);
            let path: Vec<String> = key.split('/').filter(|s| !s.is_empty()).map(String::from).collect();
            ask_pick("pick", path, false, serde_json::json!({"value": value}));
            active.set(None);
        })
    };
    let has_rows: Arc<dyn Fn() -> bool + Send + Sync> = {
        let keys = keys_now.clone();
        Arc::new(move || !keys().is_empty())
    };
    let has_active: Arc<dyn Fn() -> bool + Send + Sync> =
        Arc::new(move || active.get_untracked().is_some());
    let clear_active: Arc<dyn Fn() + Send + Sync> = Arc::new(move || active.set(None));
    if let Some(cell) = &auto {
        if let Ok(mut slot) = cell.driver.lock() {
            *slot = Some(PickerDriver {
                has_rows: has_rows.clone(),
                move_by: move_active.clone(),
                has_active: has_active.clone(),
                choose_active: choose_active.clone(),
                clear_active: clear_active.clone(),
            });
        }
    }
    let keydown: Arc<dyn Fn(web_sys::KeyboardEvent) + Send + Sync> = {
        let ctx_k = ctx.clone();
        let move_active = move_active.clone();
        let choose_active = choose_active.clone();
        let has_active = has_active.clone();
        let keys = keys_now.clone();
        Arc::new(move |ev: web_sys::KeyboardEvent| {
            if locked(ctx_k.loom.as_ref()) {
                return;
            }
            match ev.key().as_str() {
                "Tab" => {
                    ev.prevent_default();
                    move_active(if ev.shift_key() { -1 } else { 1 });
                }
                "Enter" => {
                    if folded && !open.get_untracked() {
                        ev.prevent_default();
                        open.set(true);
                        let keys = keys();
                        let at = chosen
                            .get_untracked()
                            .first()
                            .and_then(|key| keys.iter().position(|k| k == key))
                            .unwrap_or(0);
                        if !keys.is_empty() {
                            active.set(Some(at));
                        }
                    } else if has_active() {
                        ev.prevent_default();
                        choose_active();
                    }
                }
                _ => {}
            }
        })
    };

    let body = if folded {
        let toggle_ctx = ctx.clone();
        let toggle = move |_ev: web_sys::MouseEvent| {
            if !locked(toggle_ctx.loom.as_ref()) {
                open.set(!open.get_untracked());
            }
        };
        let close = move |_ev: web_sys::MouseEvent| open.set(false);

        let summary = {
            let ctx = ctx.clone();
            let accrete = accrete.clone();
            let tag = tag.clone();
            let auto = auto.clone();
            let ask_summary = Arc::clone(&ask);
            move || {
                row_views(
                    &ctx, &accrete, &tag, chosen, field, folded, multiple, open, active,
                    auto.clone(), true, expanded, Arc::clone(&ask_summary),
                )
            }
        };
        let anchor = next_anchor_name("picker");
        let spot = attrs.direction.unwrap_or(Spot {
            h: SpotH::Left,
            v: SpotV::Bottom,
        });
        let menu_pos = spot.key();
        let arrow = if matches!(spot.v, SpotV::Top) {
            "▴"
        } else {
            "▾"
        };
        let menu_ref = NodeRef::<Div>::new();
        let scrim_ref = NodeRef::<Div>::new();
        let menu = {
            let ctx = ctx.clone();
            let accrete = accrete.clone();
            let tag = tag.clone();
            let auto = auto.clone();
            let ask_menu = Arc::clone(&ask);
            let has_query = query_sink.is_some();
            // The fold is a box like any other: the default card (surface, corner and soft shadow) in the
            // plain skin, and the same box drawn by the pen under the skin (`is-card` is the stylesheet's
            // handle for exactly that swap). The menu is a top-layer popover anchored to this picker, so a
            // row inside a table (`.tiles > *` carries `translate`, a stacking context and fixed containing
            // block) cannot paint its next row over the menu. The positioning sits on the popover wrapper,
            // while `.is-card` on the inner box keeps its own relative geometry.
            let place = format!(
                "position: fixed; inset: auto; position-anchor: {anchor}; \
                 min-width: anchor-size(width); padding: 0; border: 0; \
                 background: transparent; overflow: visible;"
            );
            let box_style = format!(
                "padding: 4px; display: flex; {direction} background: var(--surface); \
                 border-radius: var(--round);"
            );
            move || {
                open.get().then(|| {
                    let ctx_box = ctx.clone();
                    let ask_menu = Arc::clone(&ask_menu);
                    div()
                        .class("picker-pop")
                        .attr("popover", "manual")
                        .attr("data-pos", menu_pos)
                        .style(place.clone())
                        .node_ref(menu_ref)
                        .child(
                            div()
                                .class("picker-menu is-card")
                                .style(box_style.clone())
                                .child(search_opt(&ctx, Arc::clone(&ask_menu), has_query))
                                .child(row_views(
                                    &ctx, &accrete, &tag, chosen, field, folded, multiple, open,
                                    active, auto.clone(), false, expanded, Arc::clone(&ask_menu),
                                ))
                                .child(rough::drawn_border(&ctx_box, None)),
                        )
                        .into_any()
                })
            }
        };

        // The scrim and the menu are top-layer popovers: the scrim must cover the whole viewport even
        // when the picker lives inside an ancestor with translate/transform (fixed alone still binds to
        // that ancestor). Showing the scrim first and the menu second keeps the menu above it.
        {
            Effect::new(move |_| {
                if open.get() {
                    if let Some(el) = scrim_ref.get() {
                        top_layer_show(&el);
                    }
                    if let Some(el) = menu_ref.get() {
                        top_layer_show(&el);
                    }
                } else {
                    if let Some(el) = menu_ref.get() {
                        top_layer_hide(&el);
                    }
                    if let Some(el) = scrim_ref.get() {
                        top_layer_hide(&el);
                    }
                }
            });
        }

        // ADR 0049: Escape closes the fold — the scrim is pointer-only, so the keyboard needs its own leg.
        let esc =
            leptos::leptos_dom::helpers::window_event_listener(leptos::ev::keydown, move |ev| {
                if ev.key() == "Escape" && open.get_untracked() {
                    open.set(false);
                }
            });
        on_cleanup(move || esc.remove());
        div()
            .style(format!("position: relative; anchor-name: {anchor};"))
            .child({
                let default_trigger = default_key.clone();
                div()
                    .class(move || {
                        let state = picker_display_state(&chosen.get(), default_trigger.as_deref());
                        format!(
                            "picker-trigger flex row as-stretch {}",
                            picker_state_class(state)
                        )
                    })
                    .style("align-items: center; gap: 6px; cursor: pointer;")
                    .on(ev::click, toggle)
                    .child(summary)
                    .child(span().class("picker-state-mark"))
                    .child(span().class("muted").child(arrow))
            })
            .child(move || {
                open.get().then(|| {
                    div()
                        .class("picker-scrim")
                        .attr("popover", "manual")
                        .style(
                            "position: fixed; inset: 0; width: 100vw; height: 100vh; margin: 0; \
                             padding: 0; border: 0; background: transparent; overflow: visible;",
                        )
                        .node_ref(scrim_ref)
                        .on(ev::click, close)
                        .into_any()
                })
            })
            .child(menu)
            .into_any()
    } else {
        // The plain form hangs the rows straight on the box: a wrapper would sit between the select and its
        // rows, and readers (a gate, a stylesheet) would have to reach around it.
        let ctx = ctx.clone();
        let accrete = accrete.clone();
        let tag = tag.clone();
        let auto = auto.clone();
        let ask_plain = Arc::clone(&ask);
        let ask_plain2 = Arc::clone(&ask_plain);
        div()
            .child(search_opt(&ctx, Arc::clone(&ask_plain), query_sink.is_some()))
            .child(move || {
                row_views(
                    &ctx, &accrete, &tag, chosen, field, folded, multiple, open, active,
                    auto.clone(), false, expanded, Arc::clone(&ask_plain2),
                )
            })
            .into_any()
    };

    if folded {
        let kd = keydown.clone();
        let default_root = default_key.clone();
        div()
            .class(css.clone())
            .style(direction.to_string())
            .attr("data-state", move || {
                picker_display_state(&chosen.get(), default_root.as_deref())
            })
            .attr("aria-disabled", is_locked.clone())
            .attr("tabindex", "0")
            .attr("data-picker", "")
            .node_ref(root_ref)
            .on(ev::keydown, move |ev: web_sys::KeyboardEvent| kd(ev))
            .child(body)
            .child(layer)
            .into_any()
    } else {
        // Unfolded: the rows are the box's children, as they were before ADR 0049 — no wrapper between the
        // select and its rows.
        let ctx = ctx.clone();
        let accrete = accrete.clone();
        let tag = tag.clone();
        let kd = keydown.clone();
        let ask_plain = Arc::clone(&ask);
        let ask_plain2 = Arc::clone(&ask_plain);
        let default_root = default_key.clone();
        div()
            .class(css.clone())
            .style(direction.to_string())
            .attr("data-state", move || {
                picker_display_state(&chosen.get(), default_root.as_deref())
            })
            .attr("aria-disabled", is_locked.clone())
            .attr("tabindex", "0")
            .attr("data-picker", "")
            .node_ref(root_ref)
            .on(ev::keydown, move |ev: web_sys::KeyboardEvent| kd(ev))
            .child(search_opt(&ctx, Arc::clone(&ask_plain), query_sink.is_some()))
            .child(move || {
                row_views(
                    &ctx, &accrete, &tag, chosen, field, folded, multiple, open, active,
                    auto.clone(), false, expanded, Arc::clone(&ask_plain2),
                )
            })
            .child(layer)
            .into_any()
    }
}

/// The readout's spelling: an integral float prints without its `.0`, so a choice of `18` reads as `18`
/// rather than as the JSON spelling `18.0` (the same rule `input`'s number box follows).
fn display_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// The name the hand draws by: the tag if it has one, else the id — the same rule as `input`'s seed.
fn seed_of(accrete: &Picker) -> Option<&str> {
    accrete.tag.as_deref().or(accrete.id.as_deref())
}

/// A slider (ADR 0050 §three): `kind: {type: number, min, max, step?}`.
///
/// The element is a native range input, because the interval IS the control's declaration: the browser
/// clamps to it, and the keyboard (arrows, Home/End) and the touch drag come for free rather than from
/// us. `step: None` is `step="any"` — a smooth drag, no detents; HTML refuses a step of zero, which is
/// why a declared `0` was read back as `None` before it ever reached this function.
///
/// A drag writes the loom's copy on every move, the way typing does, and whether a move is also a SEND
/// is the loom's decision (`emit`) — never the field's.
fn slider_(accrete: Picker, ctx: &Ctx, min: f64, max: f64, step: Option<f64>) -> AnyView {
    let ctx = ctx.clone();
    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));
    // A picker carries no `emit` of its own: a menu row is a click and sends at once. A DRAG is a
    // stream of moves, so it takes the loom's default timing (`None` = the 250 ms debounce, ADR 0032
    // §8) rather than one frame per pixel.

    // A slider has to show A number, and the interval says which ones are legal: the field's value, else
    // the source literal, else the bottom of the range — never a value outside it.
    let initial = match field {
        Some(sig) => sig.get_untracked().as_f64(),
        None => value_of(&ctx, accrete.value_source().as_ref(), false).and_then(|v| v.as_f64()),
    }
    .unwrap_or(min)
    .clamp(min, max);
    let slot = RwSignal::new(initial);

    if let Some(sig) = field {
        // A write this control did not make (a reset, another writer) moves the handle. Writing the value
        // the handle already shows is skipped, so following the signal this control writes costs no loop.
        Effect::new(move |_| {
            let Some(v) = sig.get().as_f64() else { return };
            let v = v.clamp(min, max);
            if (v - slot.get_untracked()).abs() > f64::EPSILON {
                slot.set(v);
            }
        });
    } else if tag.is_none() {
        // Untagged = no uplink (ADR 0032 §2): the display can follow the source slot without echoing.
        let src = accrete.value_source();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true).and_then(|v| v.as_f64()) {
                slot.set(v.clamp(min, max));
            }
        });
    }

    let drag = {
        let ctx = ctx.clone();
        let tag = tag.clone();
        move |ev: web_sys::Event| {
            // A spent loom (ADR 0032 §7) refuses the send, and the handle must not look like it landed.
            if locked(ctx.loom.as_ref()) {
                return;
            }
            let Some(target) = ev.target() else { return };
            let Some(el) = target.dyn_ref::<web_sys::HtmlInputElement>() else {
                return;
            };
            let v = el.value_as_number().clamp(min, max);
            slot.set(v);
            if let (Some(sig), Some(name)) = (field, tag.clone()) {
                sig.set(Value::from(v));
                field_changed(&ctx, ctx.loom.as_ref(), &name, None);
            }
        }
    };

    // Touch (PLAN 66): hold anywhere on the row, drag horizontally to preview the value in the
    // top-layer surface above the finger, lift to write the loom's copy once. A mouse or pen never
    // enters this path — pointerType is read per event (ADR 0079).
    let touch_state = TouchState::new();
    let touch_origin = RwSignal::new(initial);
    let touch_span = RwSignal::new(120.0);
    let touch_root = NodeRef::<Div>::new();
    touch::guard_native_range(touch_root);
    let touch_enabled = {
        let ctx = ctx.clone();
        Arc::new(move || !locked(ctx.loom.as_ref()))
    };
    let touch_hooks = TouchHooks {
        start: {
            let root = touch_root;
            let origin = touch_origin;
            let span = touch_span;
            Arc::new(move || {
                let width = root
                    .get_untracked()
                    .map(|el| el.get_bounding_client_rect().width())
                    .unwrap_or(0.0);
                span.set(width.max(120.0));
                origin.set(slot.get_untracked());
            })
        },
        delta: {
            let origin = touch_origin;
            let span = touch_span;
            Arc::new(move |dx, _dy| {
                let value = touch::drag_value(
                    origin.get_untracked(),
                    dx,
                    span.get_untracked(),
                    min,
                    max,
                    step,
                );
                slot.set(value);
            })
        },
        commit: {
            let ctx = ctx.clone();
            let tag = tag.clone();
            let origin = touch_origin;
            Arc::new(move || {
                let value = slot.get_untracked();
                if (value - origin.get_untracked()).abs() <= f64::EPSILON {
                    return;
                }
                if locked(ctx.loom.as_ref()) {
                    return;
                }
                if let (Some(sig), Some(name)) = (field, tag.as_ref()) {
                    sig.set(Value::from(value));
                    field_changed(
                        &ctx,
                        ctx.loom.as_ref(),
                        name,
                        Some(accrete::Emit::IMMEDIATE),
                    );
                }
            })
        },
        cancel: {
            let origin = touch_origin;
            Arc::new(move || slot.set(origin.get_untracked()))
        },
    };
    let touch_body = div()
        .child(
            div()
                .class("touch-surface-top")
                .child(span().class("touch-surface-label").child("value"))
                .child(
                    span()
                        .class("touch-surface-value")
                        .child(move || display_number(slot.get())),
                ),
        )
        .child(
            div().class("touch-surface-track").child(
                span()
                    .class("touch-surface-fill")
                    .style(move || {
                        let fraction = if (max - min).abs() > f64::EPSILON {
                            ((slot.get() - min) / (max - min)).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        format!("width: {:.1}%;", fraction * 100.0)
                    }),
            ),
        )
        .into_any();

    let disabled_ctx = ctx.clone();
    let el = input()
        .r#type("range")
        .class("slider")
        .attr("min", min.to_string())
        .attr("max", max.to_string())
        .attr(
            "step",
            match step {
                Some(s) => s.to_string(),
                None => "any".to_string(),
            },
        )
        .attr("disabled", move || {
            locked(disabled_ctx.loom.as_ref()).then_some("")
        })
        .prop("value", move || slot.get().to_string())
        .on(ev::input, drag)
        .into_any();

    let readout = span()
        .class("value muted")
        .child(move || display_number(slot.get()))
        .into_any();

    let layer = rough::drawn_border(&ctx, accrete.id.as_deref());
    let class = component_class(
        "picker",
        "picker slider",
        "touch-edit flex",
        &external_classes(&accrete),
    );
    div()
        .class(class)
        .node_ref(touch_root)
        .add_any_attr(touch::attrs(
            touch_state,
            touch_hooks,
            touch_enabled,
            None,
        ))
        .child(el)
        .child(readout)
        .child(touch::surface(touch_state, touch_body))
        .child(layer)
        .into_any()
}

/// A discrete interval — `kind: {type: number, …, unit: "<svg …>"}`.
///
/// The interval is drawn as its notches: one unit sign per step, its number inside it. Five stars
/// read "five levels of importance" where a track reads "somewhere between", and the number is the
/// value while the sign is the unit it counts in.
///
/// The card is the fusion the colour field uses: the chip that was hovered does not move, the other
/// notches extend from it along `dir`, and the card's edge is a ring rather than a border — a border
/// would inset the head by a pixel and make it twitch the moment the card opened.
///
/// The chip is a READOUT, not one of the candidates: it says what the value is, and when nothing is
/// chosen it is the bare sign. What the card lists is the whole interval — every candidate, each
/// wearing the number it always has (a ladder where the numbers move with the selection cannot be
/// read as a scale). Clicking the candidate that is already chosen is the way back to nothing, and
/// clicking the head does the same.
#[allow(clippy::too_many_arguments)]
fn interval_(
    accrete: Picker,
    ctx: &Ctx,
    min: f64,
    max: f64,
    step: Option<f64>,
    unit: String,
    tint: Option<String>,
    quick: Option<bool>,
) -> AnyView {
    let ctx = ctx.clone();
    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));
    let emit = accrete.attrs.as_ref().and_then(|a| a.emit);

    // The candidates. A declared step of zero or a negative one is not a ladder — read it as one
    // whole number per notch, the only step a sign can stand for.
    let step = step.filter(|s| *s > 0.0).unwrap_or(1.0);
    let mut values = Vec::new();
    let mut v = min;
    while v <= max + step * 0.5 && values.len() < 256 {
        // Zero has no notch: it is the absence of a choice — what the head shows when nothing is
        // picked — not a step of the scale. An interval that crosses zero therefore runs straight
        // from -1 to 1, which is also what puts the minus side against the head instead of at the
        // far end of the card.
        if v != 0.0 {
            values.push(v);
        }
        v += step;
    }
    // Ascending, so a signed interval reads ..., -2, -1, 1, 2, ... and each notch keeps the number
    // it was born with: the ladder is the same five icons whatever the current value is.
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    let dir = accrete.attrs.as_ref().and_then(|a| a.dir);
    let sideways = matches!(dir, Some(Dir::Row) | Some(Dir::RowReverse));
    // Small to large, AWAY FROM THE CHIP, on both axes: the head is the first thing in the card, so
    // the candidate nearest it is the smallest step and the scale grows outward. (Reversing a column
    // would print "5" beside the head and read as if the scale ran backwards.)
    let reversed = matches!(dir, Some(Dir::RowReverse) | Some(Dir::ColReverse));

    // The value: the loom's, else the source literal, else nothing at all. Nothing is not zero — an
    // interval nobody has touched has no notch yet, and the head has to show that.
    let initial = match field {
        Some(sig) => sig.get_untracked().as_f64(),
        None => value_of(&ctx, accrete.value_source().as_ref(), false).and_then(|v| v.as_f64()),
    };
    let slot = RwSignal::new(initial.map(|v| v.clamp(min, max)));

    if let Some(sig) = field {
        // A write this control did not make (a reset, another writer) moves the choice.
        Effect::new(move |_| {
            let value = sig.get().as_f64().map(|v| v.clamp(min, max));
            if value != slot.get_untracked() {
                slot.set(value);
            }
        });
    } else if tag.is_none() {
        // Untagged = no uplink (ADR 0032 §2): the display can follow the source slot without echoing.
        let src = accrete.value_source();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            slot.set(
                value_of(&ctx2, src.as_ref(), true)
                    .and_then(|v| v.as_f64())
                    .map(|v| v.clamp(min, max)),
            );
        });
    }

    let open = RwSignal::new(false);
    // Which candidate the pointer is on, as an INDEX — the fill is a count from the chip outward, so
    // it follows the order the notches are laid in, not their values (a signed ladder's first notch
    // is -2 and its second -1, and both are "one more than the last").
    let hover = RwSignal::new(None::<usize>);
    // What the head reads: the value in place, or — while the pointer is on a candidate — the value
    // that candidate would commit. Both are self-consistent (the readout moves with the state either
    // way); this one wins for two reasons. A person scores the thing itself, not an adjustment to the
    // previous score — and most score once, so "the previous score" would spend the prime spot on a
    // zero that first time. Lit notches already say how much on a five-point scale; the number earns
    // its place where the eye cannot count them (a hundred candidates).
    let ladder = Arc::new(values.clone());
    let shown: Arc<dyn Fn() -> Option<f64> + Send + Sync> = {
        let ladder = Arc::clone(&ladder);
        Arc::new(move || {
            hover
                .get()
                .and_then(|i| ladder.get(i).copied())
                .or(slot.get())
        })
    };
    // The chip's rect, unrounded: a half pixel is a visible nudge on a 20px sign.
    let at = RwSignal::new(None::<(f64, f64, f64, f64)>);
    // Which side the rest of the ladder grows on. Reset per opening, then decided by measurement.
    let flip = RwSignal::new((false, false));

    // One notch: the sign, the number inside it, and — when the number is negative — the minus drawn
    // beside the sign rather than in it. The sign has no room for a minus, and drawing it outside
    // means it never changes the notch's box: at the top of a bar there is no space above, and the
    // row must be cut off there rather than pushed down.
    // `show` is the head's number. The candidates carry none: they are read by where they sit
    // and by how many of them are lit, and a column of five digits under a chip that already
    // says the value is the same fact said three times.
    //
    // The value arrives as a GETTER, not as a number, and that is load-bearing: the head and the
    // chip say the candidate the pointer is on, so their number changes while the hand moves. If
    // that change rebuilt the box, the pointer could press one node and release on its
    // replacement — and the click would land on an ancestor that has no handler. So the box is
    // fixed and only its digits and its minus update in place.
    let notch: Notch = Arc::new({
        let unit = unit.clone();
        move |read: NotchGetter, show: bool| {
            let glyph = if unit.trim_start().starts_with('<') {
                span().class("unit").inner_html(unit.clone()).into_any()
            } else {
                span()
                    .class("unit")
                    .child(img().attr("src", unit.clone()).attr("alt", ""))
                    .into_any()
            };
            if !show {
                // A candidate: the minus belongs to the number it was born with, and nothing
                // else about it ever changes.
                let negative = read().is_some_and(|v| v < 0.0);
                let sign = negative.then(|| i().class("sign").child("-").into_any());
                return span().class("notch").child(glyph).child(sign).into_any();
            }
            let num = Arc::clone(&read);
            let mask = Arc::clone(&read);
            let sgn = Arc::clone(&read);
            span()
                .class("notch")
                .child(glyph)
                .child(
                    b().style((
                        "display",
                        move || if mask().is_some() { "inline" } else { "none" },
                    ))
                    .child(move || num().map(|v| display_number(v.abs())).unwrap_or_default()),
                )
                .child(
                    i().class("sign")
                        .style(("display", move || {
                            if sgn().is_some_and(|v| v < 0.0) {
                                "inline"
                            } else {
                                "none"
                            }
                        }))
                        .child("-"),
                )
                .into_any()
        }
    });

    let write: Arc<dyn Fn(Option<f64>) + Send + Sync> = Arc::new({
        let ctx = ctx.clone();
        let tag = tag.clone();
        move |value: Option<f64>| {
            if locked(ctx.loom.as_ref()) {
                return;
            }
            slot.set(value);
            if let (Some(sig), Some(name)) = (field, tag.as_ref()) {
                sig.set(match value {
                    Some(v) => Value::from(v),
                    None => Value::Null,
                });
                field_changed(&ctx, ctx.loom.as_ref(), name, emit);
            }
            open.set(false);
            // The pointer is no longer over a candidate either: a preview left standing after the
            // card closes would have the chip announce a number nobody is pointing at.
            hover.set(None);
        }
    });

    // The quick toggle's memory: the value the head click put away. It is a gesture, not a second
    // value — it is never sent anywhere, and toggling again overwrites it, so what comes back is
    // always the value that was just dropped.
    let quick = quick.unwrap_or(false);
    let stash = RwSignal::new(None::<f64>);

    let make_head: Arc<dyn Fn() -> AnyView + Send + Sync> = {
        let notch = notch.clone();
        let write = write.clone();
        let shown = Arc::clone(&shown);
        Arc::new(move || {
            // Cloned per call: the click handler owns its copy, or this closure could run once.
            let write = write.clone();
            // Tracked on purpose: the picks beside this head decide once, when the card is built,
            // whether they are the chosen one (`on`), so the card has to be rebuilt when the value
            // moves — otherwise pressing the number already held sets it again instead of clearing.
            let _ = slot.get();
            let n = notch(Arc::clone(&shown), true);
            span()
                .class("notch head")
                // the colour IS the state: a mark holding a value takes the tint, an empty one stays
                // muted — a control nobody has touched must not glow
                .class(("has", move || slot.get().is_some()))
                .attr(
                    "title",
                    if quick {
                        "click to put it away, click again to bring it back"
                    } else {
                        "click to clear"
                    },
                )
                .on(ev::click, move |ev: web_sys::MouseEvent| {
                    ev.stop_propagation();
                    let now = slot.get_untracked();
                    if quick {
                        // The head is the toggle: a value goes away and is kept, an empty head
                        // puts the kept one back. Clicking the notch already held still clears
                        // without keeping anything — that gesture is the ladder's, not this one.
                        match now {
                            Some(v) => {
                                stash.set(Some(v));
                                write(None);
                            }
                            None => match stash.get_untracked() {
                                Some(v) => write(Some(v)),
                                None => open.set(false),
                            },
                        }
                    } else if now.is_some() {
                        write(None);
                    } else {
                        open.set(false);
                    }
                })
                .child(n)
                .into_any()
        })
    };

    let ladder = {
        let notch = notch.clone();
        let write = write.clone();
        let values = values.clone();
        move || {
            let current = slot.get();
            // How many notches are lit when the pointer is elsewhere: the ones up to the value, the
            // same way a rating reads.
            let resting = current
                .and_then(|c| values.iter().position(|v| *v == c))
                .map_or(0, |i| i + 1);
            let picks = values
                .iter()
                .copied()
                .enumerate()
                .map(|(i, v)| {
                    let n = notch(Arc::new(move || Some(v)), false);
                    let write = write.clone();
                    let on = Some(v) == current;
                    span()
                        .class("notch pick")
                        .class(("lit", move || i < hover.get().map_or(resting, |h| h + 1)))
                        .attr("title", display_number(v))
                        .on(ev::mouseenter, move |_: web_sys::MouseEvent| {
                            hover.set(Some(i))
                        })
                        .on(ev::click, move |ev: web_sys::MouseEvent| {
                            ev.stop_propagation();
                            // The same number again is the way back to no choice at all.
                            write(if on { None } else { Some(v) });
                        })
                        .child(n)
                        .into_any()
                })
                .collect::<Vec<_>>();
            span()
                .class("picker-ladder")
                .on(ev::mouseleave, move |_: web_sys::MouseEvent| {
                    hover.set(None)
                })
                .child(picks)
        }
    };

    let card_ref = NodeRef::<Div>::new();
    let card = {
        let make_head = make_head.clone();
        let ladder = ladder.clone();
        move || {
            if !open.get() {
                return None;
            }
            let rect = at.get()?;
            let (fx, fy) = flip.get();
            // The card is anchored by the edge the ladder grows from: with the head first it is the
            // card's start edge, with the head last it is the card's end edge — and either way the
            // head lands exactly on the chip, because the head and the chip are the same box.
            let mut style = format!(
                "display: flex; flex-direction: {};",
                if sideways { "row" } else { "column" }
            );
            if sideways {
                if fx {
                    style += &format!("right: calc(100vw - {}px);", rect.2);
                } else {
                    style += &format!("left: {}px;", rect.0);
                }
                style += &format!("top: {}px;", rect.1);
            } else {
                style += &format!("left: {}px;", rect.0);
                if fy {
                    style += &format!("bottom: calc(100vh - {}px);", rect.3);
                } else {
                    style += &format!("top: {}px;", rect.1);
                }
            }
            let head = make_head();
            let body = ladder();
            // With the head first it is the card's start edge; with the head last the card is
            // anchored by its end edge instead, so the head still lands on the chip.
            let head_first = !(if sideways { fx } else { fy });
            let kids: Vec<AnyView> = if head_first {
                vec![head.into_any(), body.into_any()]
            } else {
                vec![body.into_any(), head.into_any()]
            };
            Some(
                div()
                    .class(if sideways {
                        "picker-card row"
                    } else {
                        "picker-card col"
                    })
                    .style(style)
                    .node_ref(card_ref)
                    .child(kids)
                    .into_any(),
            )
        }
    };

    // Measure, then decide the side. Done after the card is in the DOM, because the answer is its
    // own length — guessing it from the notch count would drift the moment a glyph has a different
    // width from its neighbour.
    Effect::new(move |_| {
        let (Some(rect), true) = (at.get(), open.get()) else {
            return;
        };
        let Some(el) = card_ref.get() else { return };
        let (card_w, card_h) = (f64::from(el.client_width()), f64::from(el.client_height()));
        let (ew, eh) = web_sys::window()
            .map(|w| {
                let h = |r: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
                    r.ok().and_then(|v| v.as_f64()).unwrap_or(0.0)
                };
                (h(w.inner_width()), h(w.inner_height()))
            })
            .unwrap_or((0.0, 0.0));
        let head = el
            .query_selector(".notch.head")
            .ok()
            .flatten()
            .and_then(|h| h.dyn_into::<web_sys::HtmlElement>().ok())
            .map(|h| {
                let r = h.get_bounding_client_rect();
                (r.width(), r.height())
            })
            .unwrap_or((card_w, card_h));
        let (fx, fy) = flip.get_untracked();
        let next = if sideways {
            let need = card_w - head.0;
            let grow_left = fx || (ew - rect.2 < need && rect.0 >= need);
            (grow_left, fy)
        } else {
            let need = card_h - head.1;
            let grow_up = fy || (eh - rect.3 < need && rect.1 >= need);
            (fx, grow_up)
        };
        if next != (fx, fy) {
            flip.set(next);
        }
    });

    let measure = move |ev: web_sys::MouseEvent| {
        let Some(target) = ev.current_target() else {
            return;
        };
        let Ok(el) = target.dyn_into::<web_sys::HtmlElement>() else {
            return;
        };
        // Anchor the card at the chip, not at the picker's root: the root is a flex item and may be
        // stretched taller than the chip (a loom beside a taller button), which would leave the
        // card's head over the chip and its ladder under the pointer.
        let anchor = el
            .query_selector(".picker-chip")
            .ok()
            .flatten()
            .and_then(|chip| chip.dyn_into::<web_sys::HtmlElement>().ok())
            .unwrap_or(el);
        let r = anchor.get_bounding_client_rect();
        at.set(Some((r.left(), r.top(), r.right(), r.bottom())));
        flip.set((reversed && sideways, reversed && !sideways));
        open.set(true);
    };
    let close = move |_ev: web_sys::MouseEvent| {
        open.set(false);
        hover.set(None);
    };
    let toggle = move |_ev: web_sys::MouseEvent| {
        if open.get_untracked() {
            open.set(false);
        } else {
            open.set(true);
        }
    };

    let esc = window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.key() == "Escape" && open.get_untracked() {
            open.set(false);
        }
    });
    on_cleanup(move || esc.remove());

    let chip = {
        let notch = notch.clone();
        let write = write.clone();
        let shown = Arc::clone(&shown);
        span()
            .class("picker-chip")
            // same rule as the card's head: the colour says whether the chip is holding a value
            .class(("has", move || slot.get().is_some()))
            .style("display: inline-flex; align-items: center; cursor: pointer;")
            .attr(
                "title",
                if quick {
                    "click to put it away, click again to bring it back"
                } else {
                    "click to clear"
                },
            )
            // The resting chip is the same button as the card's head (the card is what a hover
            // opens; this is what the page shows before that), so `quick` answers a click here
            // too — the button must not be live only while the pointer happens to be over it.
            .on(ev::click, move |ev: web_sys::MouseEvent| {
                ev.stop_propagation();
                if !quick {
                    return;
                }
                match slot.get_untracked() {
                    Some(v) => {
                        stash.set(Some(v));
                        write(None);
                    }
                    None => match stash.get_untracked() {
                        Some(v) => write(Some(v)),
                        None => open.set(true),
                    },
                }
            })
            .child(notch(Arc::clone(&shown), true))
    };

    // The tint rides as a custom property on the control's root: one declaration reaches the chip
    // and every rung, which is what "the same colour" means — a colour written twice is a colour
    // that can disagree with itself.
    // `;` and braces would leave the declaration the tint is written into, so a value carrying them
    // is not a colour — it is dropped and the accent stands. (Checked here, once, rather than escaped:
    // there is no escaping a `;` inside a declaration.)
    let tint = tint
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty() && !t.contains(';') && !t.contains('{') && !t.contains('}'));
    let tint_style = match tint {
        Some(colour) => format!(
            "display: inline-flex; position: relative; align-items: center; --tint: {colour};"
        ),
        None => "display: inline-flex; position: relative; align-items: center;".to_string(),
    };
    let class = component_class("picker", "picker interval", "", &external_classes(&accrete));
    div()
        .class(class)
        .style(tint_style)
        .on(ev::mouseenter, measure)
        .on(ev::mouseleave, close)
        .on(ev::click, toggle)
        .child(chip)
        .child(card)
        .into_any()
}

/// A switch (ADR 0050 §three): `kind: bool`. Two values and nothing to declare, so the element carries the
/// whole contract — a checkbox, whose `checked` IS the value (which is why a switch can follow the source
/// slot: writing it is idempotent).
fn switch_(accrete: Picker, ctx: &Ctx) -> AnyView {
    let labels = accrete.kind().and_then(PickerKind::labels);
    let external = external_classes(&accrete);
    let ctx = ctx.clone();
    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));
    let initial = match field {
        Some(sig) => sig.get_untracked().as_bool(),
        None => value_of(&ctx, accrete.value_source().as_ref(), false).and_then(|v| v.as_bool()),
    }
    .unwrap_or(false);
    let slot = RwSignal::new(initial);

    if let Some(sig) = field {
        Effect::new(move |_| slot.set(sig.get().as_bool().unwrap_or(false)));
    } else {
        let src = accrete.value_source();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true) {
                slot.set(v.as_bool().unwrap_or(false));
            }
        });
    }

    let toggle = {
        let ctx = ctx.clone();
        let tag = tag.clone();
        move |ev: web_sys::Event| {
            if locked(ctx.loom.as_ref()) {
                return;
            }
            let Some(target) = ev.target() else { return };
            let Some(el) = target.dyn_ref::<web_sys::HtmlInputElement>() else {
                return;
            };
            let on = el.checked();
            slot.set(on);
            if let (Some(sig), Some(name)) = (field, tag.clone()) {
                sig.set(Value::Bool(on));
                // A flip is already discreet: no window to wait for, like a click on a menu row.
                field_changed(
                    &ctx,
                    ctx.loom.as_ref(),
                    &name,
                    Some(accrete::Emit::IMMEDIATE),
                );
            }
        }
    };

    let disabled_ctx = ctx.clone();
    let el = input()
        .r#type("checkbox")
        .class("switch-input")
        .prop("checked", move || slot.get())
        .attr("disabled", move || {
            locked(disabled_ctx.loom.as_ref()).then_some("")
        })
        .on(ev::change, toggle)
        .into_any();

    // The two words sit on either side of the switch, off first — the order the array itself carries
    // (ADR 0050 §three). The one that is not current is dimmed rather than hidden: a switch whose
    // other word disappears makes the reader work out what it flips back to.
    let body = match labels {
        None => el,
        Some([off, on]) => {
            let word = |text: String, on_word: bool| {
                span()
                    .class("word")
                    .style(move || {
                        if slot.get() == on_word {
                            ""
                        } else {
                            "opacity: .45"
                        }
                    })
                    .child(text)
            };
            div()
                .class("switch flex")
                .child(word(off, false))
                .child(el)
                .child(word(on, true))
                .into_any()
        }
    };

    let host_class = component_class("picker", "picker switch rough-host", "", &external);
    rough::field_host(&ctx, seed_of(&accrete), host_class, body)
}

/// The option rows of a menu, from its two sources (ADR 0050 §three): a non-empty `candidates` list
/// spelled in the frame wins; otherwise the `options` list slot supplies the rows.
fn option_rows(ctx: &Ctx, accrete: &Picker) -> Arc<Vec<Arc<Accrete>>> {
    // Two sources for a menu's rows, and they are not merged (ADR 0050 §three): `candidates` is a word
    // list spelled in the frame and travels with it; the `options` slot is where rows come from data. A
    // frame that names its words means those words, so a non-empty list wins — otherwise the declared
    // vocabulary would be a field nothing draws.
    let spelled: Arc<Vec<Arc<Accrete>>> = match accrete.kind() {
        Some(PickerKind::Stated(PickerStated::Text { candidates })) if !candidates.is_empty() => {
            Arc::new(
                candidates
                    .iter()
                    .map(|word| {
                        Arc::new(Accrete::text(accrete::Text {
                            id: Some(word.clone()),
                            slot: Some(accrete::SlotMap::from_bind("value", accrete::SlotBind {
                                default: Some(accrete::Value::Str(word.clone())),
                                ..Default::default()
                            })),
                            ..Default::default()
                        }))
                    })
                    .collect(),
            )
        }
        _ => Arc::new(Vec::new()),
    };
    // The rows channel is `options`, not the value channel: `source` says which value the picker
    // holds (ADR 0031 §1), `options` is the named second value that names the rows (ADR 0050 §three).
    // Reading `source` here was a bug: a page wrote rows into the slot it declared in `options` and
    // nothing ever arrived.
    if spelled.is_empty() {
        bind_list(ctx, accrete.options_source().as_ref()).unwrap_or_else(|| {
            Arc::new(
                accrete
                    .children
                    .clone()
                    .unwrap_or_default()
                    .into_iter()
                    .map(Arc::new)
                    .collect(),
            )
        })
    } else {
        spelled
    }
}

/// The pill shape of a menu (ADR 0075): every option drawn as a segment on one horizontal track, the
/// current one marked by a thumb that slides. The segments and the thumb are stable nodes whose
/// classes/styles track `chosen`, so the movement is a CSS transition — not a rebuild per click.

fn search_opt(ctx: &Ctx, ask: Arc<dyn Fn(&str, Vec<String>, bool, Value) + Send + Sync>, has_query: bool) -> AnyView {
    if !has_query {
        return span().into_any();
    }
    let ctx_q = ctx.clone();
    let ask_q = Arc::clone(&ask);
    let timer: Arc<Mutex<Option<leptos::leptos_dom::helpers::TimeoutHandle>>> =
        Arc::new(Mutex::new(None));
    let timer_ev = Arc::clone(&timer);
    let timer_cb = Arc::clone(&timer);
    input()
        .r#type("search")
        .class("picker-search")
        .attr("placeholder", "Search…")
        .on(ev::input, move |ev: web_sys::Event| {
            let Some(el) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else {
                return;
            };
            let text = el.value();
            if let Ok(mut open) = timer_ev.lock()
                && let Some(handle) = open.take()
            {
                handle.clear();
            }
            let timer_cb = Arc::clone(&timer_cb);
            let ask_q = Arc::clone(&ask_q);
            let ctx_q = ctx_q.clone();
            if let Ok(handle) = leptos::leptos_dom::helpers::set_timeout_with_handle(
                move || {
                    if let Ok(mut open) = timer_cb.lock() {
                        open.take();
                    }
                    let _ = &ctx_q;
                    ask_q("query", Vec::new(), true, serde_json::json!({"text": text}));
                },
                std::time::Duration::from_millis(250),
            ) && let Ok(mut open) = timer.lock()
            {
                *open = Some(handle);
            }
        })
        .into_any()
}

fn pill_views(
    ctx: &Ctx,
    accrete: &Picker,
    tag: &Option<String>,
    chosen: RwSignal<Vec<String>>,
    field: Option<RwSignal<Value>>,
    ask: Arc<dyn Fn(&str, Vec<String>, bool, Value) + Send + Sync>,
) -> AnyView {
    let option = option_rows(ctx, accrete);
    let keys: Vec<String> = option
        .iter()
        .enumerate()
        .map(|(idx, child)| child.get_id().clone().unwrap_or_else(|| idx.to_string()))
        .collect();
    if keys.is_empty() {
        return div().class("picker-pill pill-empty").into_any();
    }
    let count = keys.len();
    let thumb_keys = Arc::new(keys.clone());
    let thumb = div().class("picker-pill-thumb").attr("style", move || {
        let picked = chosen.get();
        let at = picked
            .first()
            .and_then(|key| thumb_keys.iter().position(|k| k == key));
        let count = thumb_keys.len().max(1);
        let (idx, opacity) = match at {
            Some(i) => (i, 1),
            None => (0, 0),
        };
        format!("--pill-count: {count}; --pill-at: {idx}; opacity: {opacity};")
    });
    let mut segs: Vec<AnyView> = Vec::with_capacity(count);
    for (idx, child) in option.iter().enumerate() {
        let key = keys[idx].clone();
        let ctx_click = ctx.clone();
        let tag_click = tag.clone();
        let key_click = key.clone();
        let key_class = key.clone();
        let key_pressed = key.clone();
        let locked_ctx = ctx.clone();
        let ask_seg = Arc::clone(&ask);
        let label = render_accrete(ctx, child.as_ref());
        segs.push(
            button()
                .attr("type", "button")
                .attr("role", "radio")
                .attr("class", move || {
                    let selected = chosen.get().iter().any(|k| k == &key_class);
                    if selected {
                        "picker-pill-seg selected"
                    } else {
                        "picker-pill-seg"
                    }
                })
                .attr("aria-checked", move || {
                    if chosen.get().iter().any(|k| k == &key_pressed) {
                        "true"
                    } else {
                        "false"
                    }
                })
                .attr("disabled", move || {
                    locked(locked_ctx.loom.as_ref()).then_some("")
                })
                .on(ev::click, move |ev| {
                    ev.stop_propagation();
                    if locked(ctx_click.loom.as_ref()) {
                        return;
                    }
                    let current = chosen.get_untracked();
                    if current.len() == 1 && current[0] == key_click {
                        return;
                    }
                    let next = vec![key_click.clone()];
                    chosen.set(next.clone());
                    if let Some(sig) = field {
                        sig.set(pack(&next, false));
                        field_changed(
                            &ctx_click,
                            ctx_click.loom.as_ref(),
                            tag_click.as_deref().unwrap_or_default(),
                            Some(accrete::Emit::IMMEDIATE),
                        );
                    }
                    let path: Vec<String> = key_click.split('/').filter(|s| !s.is_empty()).map(String::from).collect();
                    ask_seg("pick", path, false, serde_json::json!({"value": pack(&next, false)}));
                })
                .child(span().class("picker-pill-label").child(label))
                .into_any(),
        );
    }
    div()
        .class("picker-pill")
        .attr("role", "radiogroup")
        .child(thumb)
        .child(segs)
        .into_any()
}

/// The option rows as view nodes: all of them, or (for a folded select's face) only the chosen ones.
#[allow(clippy::too_many_arguments)]
fn row_views(
    ctx: &Ctx,
    accrete: &Picker,
    tag: &Option<String>,
    chosen: RwSignal<Vec<String>>,
    field: Option<RwSignal<Value>>,
    folded: bool,
    multiple: bool,
    open: RwSignal<bool>,
    active: RwSignal<Option<usize>>,
    auto: Option<Autocomplete>,
    only_chosen: bool,
    expanded: RwSignal<std::collections::HashSet<String>>,
    ask: Arc<dyn Fn(&str, Vec<String>, bool, Value) + Send + Sync>,
) -> Vec<AnyView> {
    let option = option_rows(ctx, accrete);
    let layout: RowLayout = accrete.roles.clone().unwrap_or_default().into();
    let picked_raw = chosen.get();
    let ghost_default = (only_chosen && picked_raw.is_empty())
        .then(|| picker_placeholder_key(ctx, accrete))
        .flatten();
    let ghost = ghost_default.is_some();
    let picked = ghost_default
        .as_ref()
        .map(|default| vec![default.clone()])
        .unwrap_or(picked_raw);
    let expanded_set = expanded.get();
    let load_enabled = accrete.load_sink().is_some();
    let prefetch = accrete.prefetch();
    let options_slot = accrete.options_source().and_then(|b| b.name);
    let mut out: Vec<AnyView> = Vec::new();
    for (idx, child) in option.iter().enumerate() {
        let key = child.get_id().clone().unwrap_or_else(|| idx.to_string());
        let selected = picked.iter().any(|k| k == &key);
        if only_chosen && !selected {
            continue;
        }
        let segments: Vec<String> = key.split('/').filter(|s| !s.is_empty()).map(String::from).collect();
        let depth = segments.len().saturating_sub(1);
        let visible = (0..depth).all(|i| expanded_set.contains(&segments[..=i].join("/")));
        if !visible {
            continue;
        }
        let prefix = format!("{key}/");
        let children_exist = option.iter().any(|c| c.get_id().as_deref().is_some_and(|id| id.starts_with(&prefix)));
        let can_expand = load_enabled || children_exist;
        // Rows are shared, and `add_class` mutates: copy this row, not the whole list.
        let mut node = child.as_ref().clone();
        node.add_class("flex as-stretch");
        if selected {
            node.add_class("selected");
        }
        let row_active = active.get() == Some(idx);
        if only_chosen {
            // The face of a folded select is a readout, not a menu: it does not choose anything.
            let rendered = render_accrete(ctx, &node);
            out.push(if ghost {
                div().class("picker-ghost").child(rendered).into_any()
            } else {
                div().child(rendered).into_any()
            });
            continue;
        }
        let ctx_row = ctx.clone();
        let tag_row = tag.clone();
        let key_row = key.clone();
        let segments_row = segments.clone();
        let auto_row = auto.clone();
        let _value = to_value(&key).unwrap_or_else(|_| Value::String(String::new()));
        let rendered = match layout.select(child.as_ref()) {
            Some(template) => match apply_row_template(&template, &node, RowHost::Picker) {
                Some(shell) => shell,
                None => node.clone(),
            },
            None => node.clone(),
        };
        let row_class = if row_active {
            "picker-row active"
        } else {
            "picker-row"
        };
        let caret_view: AnyView = if can_expand {
            let key_label = key.clone();
            let key_caret = key.clone();
            let segments_caret = segments.clone();
            let ctx_caret = ctx.clone();
            let ask_caret = Arc::clone(&ask);
            let slot_caret = options_slot.clone();
            let children_caret = children_exist;
            let prefetch_caret = prefetch;
            button()
                .r#type("button")
                .class("picker-caret")
                .child(move || if expanded.get().contains(&key_label.clone()) { "▾" } else { "▸" })
                .on(ev::click, move |ev: web_sys::MouseEvent| {
                    ev.stop_propagation();
                    ev.prevent_default();
                    let opened = !expanded.get_untracked().contains(&key_caret);
                    expanded.update(|set| {
                        if opened {
                            set.insert(key_caret.clone());
                        } else {
                            set.remove(&key_caret);
                        }
                    });
                    if opened && !children_caret {
                        let slot = slot_caret.clone().unwrap_or_default();
                        let pair = (slot, segments_caret.clone());
                        let loaded = ctx_caret.loaded.get_untracked().contains(&pair);
                        let pending = ctx_caret.asks.get_untracked().contains_key(&pair);
                        if !loaded && !pending {
                            let levels = prefetch_caret.max(1);
                            ask_caret(
                                "load",
                                segments_caret.clone(),
                                true,
                                serde_json::json!({"levels": levels}),
                            );
                        }
                    }
                })
                .into_any()
        } else {
            span().into_any()
        };
        let ctx_hover = ctx.clone();
        let ask_hover = Arc::clone(&ask);
        let slot_hover = options_slot.clone();
        let segments_hover = segments.clone();
        let hover_enabled = load_enabled && prefetch > 0;
        let children_hover = children_exist;
        let prefetch_hover = prefetch;
        let ask_pick = Arc::clone(&ask);
        let row = div()
            .class(row_class)
            .attr("data-row-index", idx.to_string())
            .style(format!("margin-left: {}px;", depth * 12))
            .on(ev::mouseenter, move |_| {
                if !hover_enabled || children_hover {
                    return;
                }
                let slot = slot_hover.clone().unwrap_or_default();
                let path = segments_hover.clone();
                let pair = (slot, path.clone());
                let loaded = ctx_hover.loaded.get_untracked().contains(&pair);
                let pending = ctx_hover.asks.get_untracked().contains_key(&pair);
                if !loaded && !pending {
                    ask_hover(
                        "load",
                        path,
                        true,
                        serde_json::json!({"levels": prefetch_hover}),
                    );
                }
            })
            .on(ev::mousedown, move |ev: web_sys::MouseEvent| {
                // ADR 0107: a click on a candidate must not move focus out of the field that
                // owns the menu (the editable control in a composite input, or the picker).
                // Controls inside a row template keep the browser's default: an input would
                // otherwise never take focus from a click (rename forms live in picker rows).
                if ev
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .and_then(|el| {
                        el.closest(
                            "button, a, input, select, textarea, [contenteditable='true']",
                        )
                        .ok()
                        .flatten()
                    })
                    .is_some()
                {
                    return;
                }
                ev.prevent_default();
            })
            .on(ev::click, move |ev| {
                ev.stop_propagation();
                // ADR 0090: chrome inside a row template can hold its own controls; a click
                // that starts inside one of them acts on it and must not choose the row.
                if ev
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .and_then(|el| {
                        el.closest(
                            "button, a, input, select, textarea, [contenteditable='true']",
                        )
                        .ok()
                        .flatten()
                    })
                    .is_some()
                {
                    return;
                }
                let label = ev
                    .current_target()
                    .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
                    .and_then(|el| el.text_content())
                    .map(|text| text.trim().to_string())
                    .filter(|text| !text.is_empty());
                choose_picker_row(
                    &ctx_row,
                    &tag_row,
                    field,
                    multiple,
                    chosen,
                    open,
                    folded,
                    &auto_row,
                    &key_row,
                    label.as_deref(),
                );
                let value = pack(&chosen.get_untracked(), multiple);
                ask_pick(
                    "pick",
                    segments_row.clone(),
                    false,
                    serde_json::json!({"value": value}),
                );
            })
            .child(caret_view)
            .child(render_accrete(ctx, &rendered));
        out.push(row.into_any());
    }
    if out.is_empty() && only_chosen {
        match ghost_default {
            Some(default) => out.push(span().class("muted").child(default).into_any()),
            None => out.push(span().class("muted").child("—").into_any()),
        }
    }
    out
}

/// The option keys at this moment, from the same sources `row_views` draws (ADR 0050 §three).
fn picker_keys(ctx: &Ctx, accrete: &Picker) -> Vec<String> {
    option_rows(ctx, accrete)
        .iter()
        .enumerate()
        .map(|(idx, child)| {
            child
                .get_id()
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| idx.to_string())
        })
        .collect()
}

/// The next active row index under Tab/Shift+Tab, wrapping; `None` starts at the edge the move
/// comes from (ADR 0107).
pub(crate) fn next_active(current: Option<usize>, len: usize, delta: i32) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let len = len as isize;
    Some(match current {
        Some(i) => ((i as isize + delta as isize).rem_euclid(len)) as usize,
        None if delta > 0 => 0,
        None => (len - 1) as usize,
    })
}

/// The visible label of the option row at `idx`, read from the rendered row (ADR 0107: accepting a
/// candidate writes its label into the input, not its key).
fn row_label(root: &NodeRef<Div>, idx: usize) -> Option<String> {
    let el = root.get_untracked()?;
    let row = el
        .query_selector(&format!(".picker-row[data-row-index='{idx}']"))
        .ok()
        .flatten()?;
    let text = row.text_content()?.trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

/// Choose one row: a template picker accepts its label into the owning input; any other picker
/// packs the key into its loom field (ADR 0032) and closes a folded face.
#[allow(clippy::too_many_arguments)]
fn choose_picker_row(
    ctx: &Ctx,
    tag: &Option<String>,
    field: Option<RwSignal<Value>>,
    multiple: bool,
    chosen: RwSignal<Vec<String>>,
    open: RwSignal<bool>,
    folded: bool,
    auto: &Option<Autocomplete>,
    key: &str,
    label: Option<&str>,
) {
    if let Some(cell) = auto {
        (cell.accept)(label.unwrap_or(key));
        if folded {
            open.set(false);
        }
        return;
    }
    // A spent loom (ADR 0032 §7) refuses the send; the row must not look like it landed.
    if locked(ctx.loom.as_ref()) {
        return;
    }
    let next = clicked(&chosen.get_untracked(), key, multiple);
    chosen.set(next.clone());
    // A select with no tag keeps the choice to itself: a field has no exit (ADR 0032 §2), so a
    // loom is what sends a choice anywhere.
    if let Some(sig) = field {
        sig.set(pack(&next, multiple));
        // A click is already discreet: no window to wait for.
        field_changed(
            ctx,
            ctx.loom.as_ref(),
            tag.as_deref().unwrap_or_default(),
            Some(accrete::Emit::IMMEDIATE),
        );
    }
    if folded && !multiple {
        open.set(false);
    }
}

/// The keys inside a value: one key, or a list of them. Anything else is "nothing chosen".
pub fn keys_of(value: &Value) -> Vec<String> {
    match value {
        Value::String(one) if !one.is_empty() => vec![one.clone()],
        Value::Array(items) => items
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// What a set of keys packs: one key as a string, several as a list — the shape the field then carries.
pub fn pack(keys: &[String], multiple: bool) -> Value {
    if multiple {
        Value::Array(keys.iter().map(|k| Value::String(k.clone())).collect())
    } else {
        Value::String(keys.first().cloned().unwrap_or_default())
    }
}

/// The set after a click on `key`: one choice replaces, several toggle.
pub fn clicked(keys: &[String], key: &str, multiple: bool) -> Vec<String> {
    if !multiple {
        return vec![key.to_string()];
    }
    let mut next: Vec<String> = keys.to_vec();
    match next.iter().position(|k| k == key) {
        Some(at) => {
            next.remove(at);
        }
        None => next.push(key.to_string()),
    }
    next
}

#[cfg(test)]
mod picker_tests {
    use super::{
        clicked, display_number, keys_of, next_active, pack, picker_display_state,
        picker_state_class,
    };
    use serde_json::{Value, json};

    /// ADR 0107: Tab and Shift+Tab walk the rows and wrap; without an active row the first move
    /// starts at the edge the move comes from.
    #[test]
    fn tab_walks_and_wraps_the_rows() {
        assert_eq!(next_active(None, 3, 1), Some(0));
        assert_eq!(next_active(None, 3, -1), Some(2));
        assert_eq!(next_active(Some(0), 3, 1), Some(1));
        assert_eq!(next_active(Some(2), 3, 1), Some(0));
        assert_eq!(next_active(Some(0), 3, -1), Some(2));
        assert_eq!(next_active(Some(1), 0, 1), None);
    }

    /// A slider's readout is the number a person set, not the JSON spelling of the float that carries
    /// it: an interval of whole numbers would otherwise read `0`, `1.0`, `2.0`…
    #[test]
    fn a_slider_reads_the_number_not_its_float_spelling() {
        assert_eq!(display_number(18.0), "18");
        assert_eq!(display_number(-3.0), "-3");
        assert_eq!(display_number(1.5), "1.5");
    }

    #[test]
    fn a_click_replaces_or_toggles() {
        assert_eq!(clicked(&["a".into()], "b", false), vec!["b".to_string()]);
        assert_eq!(
            clicked(&["a".into()], "b", true),
            vec!["a".to_string(), "b".to_string()]
        );
        assert_eq!(
            clicked(&["a".into(), "b".into()], "a", true),
            vec!["b".to_string()]
        );
    }

    #[test]
    fn several_choices_pack_as_a_list_and_one_as_a_key() {
        assert_eq!(pack(&["a".into(), "b".into()], true), json!(["a", "b"]));
        assert_eq!(pack(&["a".into(), "b".into()], false), json!("a"));
        assert_eq!(pack(&[], false), json!(""));
    }

    #[test]
    fn picker_states_follow_presence_and_the_default_key() {
        assert_eq!(picker_display_state(&[], Some("solid")), "unset");
        assert_eq!(picker_display_state(&["solid".into()], Some("solid")), "default");
        assert_eq!(picker_display_state(&["dashed".into()], Some("solid")), "custom");
        assert_eq!(picker_display_state(&["solid".into()], None), "custom");
        assert_eq!(picker_state_class("unset"), "is-unset");
        assert_eq!(picker_state_class("default"), "is-default");
        assert_eq!(picker_state_class("custom"), "is-custom");
    }

    #[test]
    fn a_value_reads_back_into_keys() {
        assert_eq!(keys_of(&json!("a")), vec!["a"]);
        assert_eq!(keys_of(&json!(["a", "b"])), vec!["a", "b"]);
        assert_eq!(keys_of(&json!("")), Vec::<String>::new(), "nothing chosen");
        assert_eq!(keys_of(&Value::Null), Vec::<String>::new());
        assert_eq!(keys_of(&json!([1, "a"])), vec!["a"], "only keys count");
    }
}
