//! A colour field (ADR 0052): a swatch, the `oklch` literal beside it, and a panel of three sliders behind
//! them. It replaces ADR 0048's disc — same value, same field rules, a gesture that costs one line instead of
//! 128 pixels.
//!
//! The value is the written-out triple `"<light> <chroma> <hue>"`, exactly what colour members already store,
//! so the picker and the value stay one thing and nothing downstream knows a picker was involved. Nothing here
//! computes colour either: the swatch is `oklch()` handed to the browser, the same reason `picker` renders its
//! options as nodes instead of computing a menu.
//!
//! Opening: hover on a pointer device, click, or focus — ADR 0026's lesson is that state must not live only in
//! `:hover`. What opens is the WHOLE block (header included), not a menu hung under a static header; the header
//! inside the panel is the same swatch and literal, so it reads as the field lifting off the page.
//!
//! The head must not MOVE while that happens, which is geometry, not taste: the card is anchored to the face,
//! offset by `--border-width`, and carries no padding above the head — so the copy's content box lands exactly on
//! the face's. Padding above the head, or anchoring to the field instead of the face, is what made the head jump
//! on open. Any change here should be checked against that one number: zero pixels between the two heads.

use crate::Ctx;
use crate::class::{common_traits, component_class, external_classes};
use crate::hooks::{field_changed, locked, node_id, value_of};
use crate::rough;
use crate::touch::{self, DragAxis, TouchHooks, TouchState};
use accrete::Picker;
use leptos::ev;
use leptos::html::*;
use leptos::leptos_dom::helpers::window_event_listener;
use leptos::prelude::*;
use serde_json::Value;
use std::sync::Arc;
use wasm_bindgen::JsCast;

/// Lightness a field starts at when it has no value yet: mid grey, one term already in the panel.
pub const DEFAULT_LIGHT: f64 = 0.70;
/// The most chroma the panel offers — the same cap a colour member is validated against, so the slider and the
/// validator agree about how far "saturated" goes.
pub const MAX_CHROMA: f64 = 0.4;

/// The three rows of the panel: name, range, and step. Lightness and chroma are fractions, hue is degrees.
const ROWS: [(&str, f64, f64, f64); 3] = [
    ("L", 0.0, 1.0, 0.01),
    ("C", 0.0, MAX_CHROMA, 0.01),
    ("H", 0.0, 360.0, 1.0),
];

fn num(index: usize, value: f64) -> String {
    match index {
        2 => format!("{}", value.round() as i64),
        _ => format!("{value:.2}"),
    }
}

/// A hue folded onto the wheel, except that `360` is left alone: it names the same colour as `0`, and the bar
/// has an end at both.
fn wrap_hue(hue: f64) -> f64 {
    if (0.0..=360.0).contains(&hue) {
        hue
    } else {
        hue.rem_euclid(360.0)
    }
}

fn terms_of(value: &str) -> Option<(f64, f64, f64)> {
    let parts: Vec<f64> = value
        .split_whitespace()
        .filter_map(|p| p.parse::<f64>().ok())
        .collect();
    match parts.as_slice() {
        [light, chroma, hue] if (0.0..=1.0).contains(light) && (0.0..=1.0).contains(chroma) => {
            // `360` stays `360`: it is where the hue bar ENDS, and folding it to `0` there is what made the
            // slider jump back to the start the moment it reached the far end. Only a value off the wheel wraps.
            Some((*light, *chroma, wrap_hue(*hue)))
        }
        _ => None,
    }
}

/// What the field packs: the written-out triple, rounded to what the panel shows.
pub fn triple(light: f64, chroma: f64, hue: f64) -> String {
    format!("{} {} {}", num(0, light), num(1, chroma), num(2, hue))
}

/// The literal the page can paste into CSS: the same three numbers, wrapped once.
pub fn literal(light: f64, chroma: f64, hue: f64) -> String {
    format!(
        "oklch({} {} {})",
        num(0, light),
        num(1, chroma),
        num(2, hue)
    )
}

/// The colour field's three display states: no value (default shown as a ghost), an explicit
/// value that equals the provided default reference, or an explicit custom value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ColorState {
    Unset,
    Default,
    Custom,
}

impl ColorState {
    fn class(self) -> &'static str {
        match self {
            ColorState::Unset => "is-unset",
            ColorState::Default => "is-default",
            ColorState::Custom => "is-custom",
        }
    }

    fn name(self) -> &'static str {
        match self {
            ColorState::Unset => "unset",
            ColorState::Default => "default",
            ColorState::Custom => "custom",
        }
    }
}

/// Compare colours the way the field writes and shows them: the panel rounds L/C to two decimals
/// and H to whole degrees, so `0.84 0.12 92.82` and the picker's `0.84 0.12 93` are the same shown value.
fn same_terms(a: (f64, f64, f64), b: (f64, f64, f64)) -> bool {
    triple(a.0, a.1, a.2) == triple(b.0, b.1, b.2)
}

fn color_state(
    has_value: bool,
    terms: (f64, f64, f64),
    default: Option<(f64, f64, f64)>,
) -> ColorState {
    if !has_value {
        return ColorState::Unset;
    }
    match default {
        Some(d) if same_terms(terms, d) => ColorState::Default,
        _ => ColorState::Custom,
    }
}

fn chip_style(state: ColorState, has_default: bool, light: f64, chroma: f64, hue: f64) -> String {
    let base = "width: 16px; height: 16px; border-radius: 4px; flex: 0 0 auto;";
    match state {
        ColorState::Unset if has_default => format!(
            "{base} background: color-mix(in oklab, {} 38%, transparent); \
             border: var(--border-width) dashed var(--border-color); box-sizing: border-box;",
            literal(light, chroma, hue)
        ),
        ColorState::Unset => format!(
            "{base} box-shadow: inset 0 0 0 1px var(--border-width) var(--border-style) var(--border-color);"
        ),
        _ => format!("{base} background: {};", literal(light, chroma, hue)),
    }
}

/// The header: the swatch and the literal. It appears twice — once in the page, once inside the open panel —
/// and both read the same signals, so the panel really is the whole block lifting rather than a menu.
fn header_view(
    terms: RwSignal<(f64, f64, f64)>,
    has_value: RwSignal<bool>,
    default_terms: Option<(f64, f64, f64)>,
) -> AnyView {
    div()
        .class("color-head flex row")
        .style("align-items: center; gap: 6px; min-height: 20px;")
        .child(move || {
            let (l, c, h) = terms.get();
            let state = color_state(has_value.get(), (l, c, h), default_terms);
            div()
                .style(chip_style(state, default_terms.is_some(), l, c, h))
                .into_any()
        })
        .child(
            span()
                .class("color-literal")
                .style(
                    "font-family: var(--mono, ui-monospace, monospace); font-size: 12px; \
                     user-select: text; cursor: text; white-space: nowrap;",
                )
                .child(move || {
                    let (l, c, h) = terms.get();
                    if has_value.get() || default_terms.is_some() {
                        literal(l, c, h)
                    } else {
                        "—".to_string()
                    }
                }),
        )
        .into_any()
}

/// One panel row: the term's name, its slider, and a box that follows it.
#[allow(clippy::too_many_arguments)]
fn row_view(
    ctx: &Ctx,
    accrete: &Picker,
    tag: &Option<String>,
    field: Option<RwSignal<Value>>,
    terms: RwSignal<(f64, f64, f64)>,
    has_value: RwSignal<bool>,
    texts: [RwSignal<String>; 3],
    active_channel: Option<RwSignal<usize>>,
    index: usize,
) -> AnyView {
    let (name, min, max, step) = ROWS[index];
    let text_sig = texts[index];
    let write = {
        let ctx = ctx.clone();
        let tag = tag.clone();
        let window = accrete.emission();
        move |l: f64, c: f64, h: f64| {
            // A spent loom (ADR 0032 §7) has no member left to write; dragging must not move the field.
            if locked(ctx.loom.as_ref()) {
                return;
            }
            if let Some(sig) = field {
                sig.set(Value::String(triple(l, c, h)));
                // A field has no exit of its own (ADR 0032 §2): it writes its loom's copy, and the loom sends.
                // Dragging is continuous, so the window is the field's own clock, not one frame per event.
                field_changed(
                    &ctx,
                    ctx.loom.as_ref(),
                    tag.as_deref().unwrap_or_default(),
                    Some(window),
                );
            }
        }
    };

    // Slider and number box share this: `rewrite_text` is false while someone is typing, because a half-typed
    // `0.` must not be replaced by the rounded value under their cursor.
    let put = {
        let write = write.clone();
        move |value: f64, rewrite_text: bool| {
            let (mut l, mut c, mut h) = terms.get_untracked();
            match index {
                0 => l = value,
                1 => c = value,
                _ => h = wrap_hue(value),
            }
            terms.set((l, c, h));
            has_value.set(true);
            if rewrite_text {
                text_sig.set(num(index, value));
            }
            write(l, c, h);
        }
    };

    div()
        .class(move || match active_channel {
            Some(active) if active.get() == index => "color-row touch-active flex row",
            _ => "color-row flex row",
        })
        .attr("data-term", name)
        // The bar each slider paints is one rule in `trait.css` (`.color-row[data-term=…]`), so the chart
        // module's copy of this panel — plain JS, no renderer involved — gets the same bars by carrying the
        // same class and the same three numbers.
        .style(move || {
            let (l, c, h) = terms.get();
            format!(
                "align-items: center; gap: 6px; --l: {l:.4}; --c: {c:.4}; --h: {};",
                num(2, h)
            )
        })
        .child(
            span()
                .class("muted")
                .style("width: 12px; font-size: 11px;")
                .child(name),
        )
        .child(
            input()
                .attr("type", "range")
                .attr("min", min.to_string())
                .attr("max", max.to_string())
                .attr("step", step.to_string())
                .style("flex: 1 1 auto; min-width: 90px;")
                .prop("value", move || {
                    let (l, c, h) = terms.get();
                    num(index, [l, c, h][index])
                })
                .on(ev::input, {
                    let put = put.clone();
                    move |e| {
                        if let Ok(value) = input_value(&e).parse::<f64>() {
                            put(value, true);
                        }
                    }
                }),
        )
        .child(
            input()
                .attr("type", "number")
                .attr("min", min.to_string())
                .attr("max", max.to_string())
                .attr("step", step.to_string())
                .style("width: 62px; font-family: var(--mono, ui-monospace, monospace); font-size: 12px;")
                .prop("value", move || text_sig.get())
                .on(ev::input, {
                    let put = put.clone();
                    move |e| {
                        // The text is the browser's while someone types; only a parseable value moves the
                        // sliders and the swatch.
                        let raw = input_value(&e);
                        text_sig.set(raw.clone());
                        if let Ok(value) = raw.parse::<f64>() {
                            put(value, false);
                        }
                    }
                }),
        )
        .into_any()
}

/// The shared colour panel body: the normal pointer panel and the touch panel draw the exact
/// same card; only the host position and the optional active-row highlight differ.
#[allow(clippy::too_many_arguments)]
fn panel_view(
    ctx: &Ctx,
    accrete: &Picker,
    tag: &Option<String>,
    field: Option<RwSignal<Value>>,
    terms: RwSignal<(f64, f64, f64)>,
    has_value: RwSignal<bool>,
    texts: [RwSignal<String>; 3],
    default_terms: Option<(f64, f64, f64)>,
    active_channel: Option<RwSignal<usize>>,
) -> AnyView {
    let rows: Vec<AnyView> = (0..3)
        .map(|i| {
            row_view(
                ctx,
                accrete,
                tag,
                field,
                terms,
                has_value,
                texts,
                active_channel,
                i,
            )
        })
        .collect();
    div()
        .class("color-panel is-card")
        // Uniform padding keeps the head and the rows inside the rounded corners; the face header
        // stays hidden while the pointer panel is open, so the panel's own copy is the only one.
        .style(
            "display: flex; flex-direction: column; gap: 6px; padding: 8px; \
             min-width: 240px; background: var(--surface); border-radius: var(--round);",
        )
        .child(header_view(terms, has_value, default_terms))
        .child(
            div()
                .class("color-rows")
                .style("display: flex; flex-direction: column; gap: 4px;")
                .child(rows),
        )
        .child(rough::drawn_border(ctx, None))
        .into_any()
}

pub fn color_(accrete: Picker, ctx: &Ctx) -> AnyView {
    let ctx = ctx.clone();
    let node_id = node_id(&accrete);
    let mut traits: Vec<String> = vec!["flex".into()];
    common_traits(&accrete, &mut traits);
    traits.push("touch-edit".into());
    let css = component_class("picker", "picker color", &traits.join(" "), &external_classes(&accrete));

    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));

    // Initial value read untracked (same reason as `input_`): a component that emits must not subscribe to the
    // slot its own send writes, or every change would rebuild its own subtree.
    let initial = match field {
        Some(sig) => sig.get_untracked(),
        None => accrete
            .value_source()
            .as_ref()
            .and_then(|s| s.default.as_ref())
            .map(accrete::json::to_value)
            .unwrap_or(Value::Null),
    };
    let start = initial.as_str().and_then(terms_of);
    let default_text = value_of(&ctx, accrete.placeholder_source().as_ref(), false)
        .and_then(|v| v.as_str().map(str::to_string));
    let default_terms = default_text.as_deref().and_then(terms_of);
    let seed = start.or(default_terms).unwrap_or((DEFAULT_LIGHT, 0.0, 0.0));

    let terms = RwSignal::new(seed);
    let has_value = RwSignal::new(start.is_some());
    let texts = [
        RwSignal::new(num(0, seed.0)),
        RwSignal::new(num(1, seed.1)),
        RwSignal::new(num(2, seed.2)),
    ];
    let open = RwSignal::new(false);
    let pinned = RwSignal::new(false);
    let touch_state = TouchState::new();

    // The shown value follows the loom's copy, so a reset lands here too.
    if let Some(sig) = field {
        Effect::new(move |_| {
            let value = sig.get();
            let text = value.as_str().unwrap_or("");
            match terms_of(text) {
                Some((l, c, h)) => {
                    terms.set((l, c, h));
                    texts[0].set(num(0, l));
                    texts[1].set(num(1, c));
                    texts[2].set(num(2, h));
                    has_value.set(true);
                }
                None if text.is_empty() => {
                    has_value.set(false);
                    if let Some(default) = default_terms {
                        terms.set(default);
                        texts[0].set(num(0, default.0));
                        texts[1].set(num(1, default.1));
                        texts[2].set(num(2, default.2));
                    }
                }
                None => {}
            }
        });
    } else if tag.is_none() {
        // Untagged = no uplink, so the display can follow the source slot without echoing (ADR 0032 §2).
        let src = accrete.value_source();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true) {
                let text = v.as_str().unwrap_or("");
                match terms_of(text) {
                    Some((l, c, h)) => {
                        terms.set((l, c, h));
                        texts[0].set(num(0, l));
                        texts[1].set(num(1, c));
                        texts[2].set(num(2, h));
                        has_value.set(true);
                    }
                    None if text.is_empty() => {
                        has_value.set(false);
                        if let Some(default) = default_terms {
                            terms.set(default);
                            texts[0].set(num(0, default.0));
                            texts[1].set(num(1, default.1));
                            texts[2].set(num(2, default.2));
                        }
                    }
                    None => {}
                }
            }
        });
    }

    let is_locked = {
        let ctx = ctx.clone();
        move || locked(ctx.loom.as_ref()).then_some("")
    };

    // Open on hover (pointer devices), on click, and on focus; a click pins it so the pointer can travel into
    // the panel without it closing.
    let hover_in = {
        let ctx = ctx.clone();
        move |_| {
            if touch_state.pressed.get_untracked() || touch_state.active.get_untracked() {
                return;
            }
            if !locked(ctx.loom.as_ref()) {
                open.set(true);
            }
        }
    };
    let hover_out = move |_| {
        if !pinned.get_untracked() {
            open.set(false);
        }
    };
    let toggle_pin = {
        let ctx = ctx.clone();
        move |_| {
            if touch_state.take_click() {
                return;
            }
            if locked(ctx.loom.as_ref()) {
                return;
            }
            let next = !pinned.get_untracked();
            pinned.set(next);
            open.set(next || open.get_untracked());
        }
    };
    let close = move || {
        pinned.set(false);
        open.set(false);
    };

    // Both legs of closing hang on the window, the way `panel` does it (components/panel.rs): an outside click
    // can land anywhere, and `Escape` only reaches a focused element — hovering opens this panel without
    // focusing anything, so a keydown listener on the panel itself never fired.
    let root = NodeRef::<Div>::new();
    // Touch (PLAN 66): hold the field to edit its three channels with a two-dimensional gesture.
    // Horizontal motion changes the active channel, vertical motion wraps L/C/H; the preview stays
    // local until lift commits the triple once. The read shape never moves (top-layer surface).
    let touch_enabled = {
        let ctx = ctx.clone();
        Arc::new(move || !locked(ctx.loom.as_ref()))
    };
    let touch_origin_terms = RwSignal::new(seed);
    let touch_origin_has = RwSignal::new(start.is_some());
    let touch_span = RwSignal::new(160.0);
    let touch_active_channel = RwSignal::new(0usize);
    let touch_last_dx = RwSignal::new(0.0);
    let touch_last_dy = RwSignal::new(0.0);
    let touch_channel_accum = RwSignal::new(0.0);
    let touch_work = RwSignal::new(seed);
    let touch_hooks = TouchHooks {
        start: {
            let root = root;
            let origin_terms = touch_origin_terms;
            let origin_has = touch_origin_has;
            let span = touch_span;
            let active = touch_active_channel;
            let last_dx = touch_last_dx;
            let last_dy = touch_last_dy;
            let accum = touch_channel_accum;
            let work = touch_work;
            Arc::new(move || {
                let width = root
                    .get_untracked()
                    .map(|el| el.get_bounding_client_rect().width())
                    .unwrap_or(0.0);
                span.set(width.max(160.0));
                let current = terms.get_untracked();
                let has = has_value.get_untracked();
                origin_terms.set(current);
                origin_has.set(has);
                work.set(current);
                active.set(0);
                last_dx.set(0.0);
                last_dy.set(0.0);
                accum.set(0.0);
                open.set(false);
                pinned.set(false);
            })
        },
        delta: {
            let span = touch_span;
            let active = touch_active_channel;
            let last_dx = touch_last_dx;
            let last_dy = touch_last_dy;
            let accum = touch_channel_accum;
            let work = touch_work;
            Arc::new(move |dx, dy| {
                // Classify each movement segment by its 45-degree diagonal wedge: horizontal edits
                // the active slider, vertical advances the highlighted slider. Per-event deltas
                // keep vertical drift from flipping a horizontal drag into a channel switch.
                let step_dx = dx - last_dx.get_untracked();
                let step_dy = dy - last_dy.get_untracked();
                last_dx.set(dx);
                last_dy.set(dy);
                if step_dx.abs() < f64::EPSILON && step_dy.abs() < f64::EPSILON {
                    return;
                }
                match touch::drag_axis(step_dx, step_dy) {
                    DragAxis::Horizontal => {
                        let channel = active.get_untracked();
                        let (mut l, mut c, mut h) = work.get_untracked();
                        let (base, min, max) = match channel {
                            0 => (l, 0.0, 1.0),
                            1 => (c, 0.0, MAX_CHROMA),
                            _ => (h, 0.0, 360.0),
                        };
                        let mut value = touch::drag_value(
                            base,
                            step_dx,
                            span.get_untracked(),
                            min,
                            max,
                            None,
                        );
                        if channel == 2 {
                            value = wrap_hue(value);
                        }
                        match channel {
                            0 => l = value,
                            1 => c = value,
                            _ => h = value,
                        }
                        work.set((l, c, h));
                        terms.set((l, c, h));
                        has_value.set(true);
                        active.set(channel);
                        texts[channel].set(num(channel, value));
                    }
                    DragAxis::Vertical => {
                        let (channel, rest) = touch::advance_channel(
                            active.get_untracked(),
                            accum.get_untracked(),
                            step_dy,
                            touch::CHANNEL_STEP_PX,
                            3,
                        );
                        accum.set(rest);
                        active.set(channel);
                    }
                }
            })
        },
        commit: {
            let ctx = ctx.clone();
            let tag = tag.clone();
            let origin_terms = touch_origin_terms;
            let origin_has = touch_origin_has;
            Arc::new(move || {
                let (l, c, h) = touch_work.get_untracked();
                let changed = !same_terms((l, c, h), origin_terms.get_untracked())
                    || (has_value.get_untracked() && !origin_has.get_untracked());
                if !changed || locked(ctx.loom.as_ref()) {
                    return;
                }
                if let (Some(sig), Some(name)) = (field, tag.as_ref()) {
                    sig.set(Value::String(triple(l, c, h)));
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
            let origin_terms = touch_origin_terms;
            let origin_has = touch_origin_has;
            Arc::new(move || {
                let (l, c, h) = origin_terms.get_untracked();
                let has = origin_has.get_untracked();
                terms.set((l, c, h));
                has_value.set(has);
                texts[0].set(num(0, l));
                texts[1].set(num(1, c));
                texts[2].set(num(2, h));
            })
        },
    };
    let touch_panel = panel_view(
        &ctx,
        &accrete,
        &tag,
        field,
        terms,
        has_value,
        texts,
        default_terms,
        Some(touch_active_channel),
    );
    {
        let on_key = window_event_listener(ev::keydown, move |e| {
            if open.get_untracked() && e.key() == "Escape" {
                close();
            }
        });
        let on_click = window_event_listener(ev::click, move |e| {
            if !open.get_untracked() {
                return;
            }
            // The face and the panel are both inside this element, and a click there is not "outside".
            let inside = root
                .get_untracked()
                .zip(e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()))
                .map(|(el, target)| el.contains(Some(&target)))
                .unwrap_or(false);
            if !inside {
                close();
            }
        });
        on_cleanup(move || {
            on_key.remove();
            on_click.remove();
        });
    }

    let panel = {
        let ctx = ctx.clone();
        let accrete = accrete.clone();
        let tag = tag.clone();
        move || {
            open.get().then(|| {
                div()
                    // The card's CONTENT box starts exactly where the face is, not its border box: offset by the
                    // border width so the head inside the card lands on the head in the flow. Without this the copy
                    // sat at (border + padding) and the head jumped right and down the instant the panel opened —
                    // the field looked like it twitched whenever it was touched.
                    .style(
                        "position: absolute; z-index: 30; top: 0; left: 0;",
                    )
                    // A click inside the panel must not reach the face's toggle, or picking a value would
                    // unpin the panel and the first mouse-leave would close it mid-drag.
                    .on(ev::click, |e| e.stop_propagation())
                    .child(panel_view(
                        &ctx,
                        &accrete,
                        &tag,
                        field,
                        terms,
                        has_value,
                        texts,
                        default_terms,
                        None,
                    ))
                    .into_any()
            })
        }
    };

    // ADR 0052 §6 / ADR 0026: hover is pointer-only, so focusing the face opens the panel too. Focus-in opens
    // (without pinning); focus-out that leaves the root closes it. Click still pins.
    let focus_in = {
        let ctx = ctx.clone();
        move |_| {
            if touch_state.pressed.get_untracked() {
                return;
            }
            if !locked(ctx.loom.as_ref()) {
                open.set(true);
            }
        }
    };
    let focus_out = move |ev: web_sys::FocusEvent| {
        if pinned.get_untracked() {
            return;
        }
        let inside = root
            .get_untracked()
            .zip(
                ev.related_target()
                    .and_then(|t| t.dyn_into::<web_sys::Node>().ok()),
            )
            .map(|(el, target)| el.contains(Some(&target)))
            .unwrap_or(false);
        if !inside {
            open.set(false);
        }
    };

    let face_layer = rough::drawn_border(&ctx, None);
    div()
        .class(css)
        .attr("data-state", move || {
            color_state(has_value.get(), terms.get(), default_terms).name()
        })
        .attr("aria-disabled", is_locked)
        .attr("id", node_id)
        .attr("tabindex", "0")
        .node_ref(root)
        .style("position: relative; align-items: center; gap: 6px; cursor: pointer;")
        .on(ev::mouseenter, hover_in)
        .on(ev::mouseleave, hover_out)
        .on(ev::click, toggle_pin)
        .on(ev::focus, focus_in)
        .on(ev::blur, focus_out)
        .add_any_attr(touch::attrs(
            touch_state,
            touch_hooks,
            touch_enabled,
            Some("button, .color-panel, input"),
        ))
        .child(
            div()
                .class(move || {
                    format!(
                        "color-face {}",
                        color_state(has_value.get(), terms.get(), default_terms).class()
                    )
                })
                .style("position: relative;")
                .child(header_view(terms, has_value, default_terms))
                .child(face_layer)
                // anchored to the FACE, not to the field: the card's job is to land on the head, and any
                // padding the field itself carries must not come between them
                .child(panel),
        )
        .child(touch::surface_bare(touch_state, touch_panel))
        .into_any()
}

/// The text an input event carries, whichever input it came from.
fn input_value(e: &web_sys::Event) -> String {
    e.target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|el| el.value())
        .unwrap_or_default()
}

#[cfg(test)]
mod color_tests {
    use super::{ColorState, MAX_CHROMA, color_state, literal, terms_of, triple};

    #[test]
    fn the_value_it_packs_is_a_triple() {
        assert_eq!(triple(0.7, 0.12, 200.4), "0.70 0.12 200");
        assert_eq!(terms_of("0.70 0.12 200"), Some((0.7, 0.12, 200.0)));
        assert_eq!(terms_of(""), None, "nothing chosen yet is not hue zero");
        assert_eq!(terms_of("nonsense"), None);
    }

    #[test]
    fn the_literal_is_the_value_wrapped_once() {
        assert_eq!(literal(0.7, 0.12, 200.4), "oklch(0.70 0.12 200)");
        assert_eq!(literal(1.0, MAX_CHROMA, 0.0), "oklch(1.00 0.40 0)");
    }

    #[test]
    fn a_hue_outside_the_wheel_comes_back_inside_it() {
        assert_eq!(terms_of("0.5 0.1 400"), Some((0.5, 0.1, 40.0)));
        assert_eq!(terms_of("0.5 0.1 -40"), Some((0.5, 0.1, 320.0)));
    }

    /// The far end of the hue bar is `360`, not `0`. Folding it was what made the slider jump back to the start
    /// as soon as it reached the end — and the value comes back through the loom, so the fold happened twice.
    #[test]
    fn the_end_of_the_hue_bar_is_not_its_start() {
        assert_eq!(terms_of("0.5 0.1 360"), Some((0.5, 0.1, 360.0)));
        assert_eq!(triple(0.5, 0.1, 360.0), "0.50 0.10 360");
    }

    #[test]
    fn colour_states_follow_presence_and_the_default_reference() {
        let default = terms_of("0.84 0.12 92.82").unwrap();
        assert_eq!(
            color_state(false, default, Some(default)),
            ColorState::Unset
        );
        let picked = terms_of("0.84 0.12 93").unwrap();
        assert_eq!(
            color_state(true, picked, Some(default)),
            ColorState::Default
        );
        let custom = terms_of("0.55 0.2 250").unwrap();
        assert_eq!(color_state(true, custom, Some(default)), ColorState::Custom);
        assert_eq!(color_state(true, custom, None), ColorState::Custom);
    }
}
