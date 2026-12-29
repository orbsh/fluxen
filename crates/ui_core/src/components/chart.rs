//! Native FoF `chart` component (ADR 0112): in-process scene/state, Canvas2D paint through
//! `fof-web`, slot payload/delta updates and fluxen sink events.

use crate::Ctx;
use crate::class::{component_class, external_classes};
use crate::hooks::value_of;
use accrete::Chart;
use accrete::AccreteOps;
use fof::{
    Color, Data, DataDelta, Datum, Event, EventRow, LayoutAxis, Margin, PointerEvent, ReaderState,
    Scene, Spec, Style, View, build_scene_with, events as fof_events,
};
use leptos::html::*;
use leptos::prelude::*;
use send_wrapper::SendWrapper;
use serde::Deserialize;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

const DEFAULT_STYLE: &str = r#"{"font_family":"system-ui, sans-serif","font_size":12,"text_color":{"r":60,"g":60,"b":60,"a":255},"axis_color":{"r":140,"g":140,"b":140,"a":255},"axis_width":1,"tick_length":4,"label_gap":4,"stroke_width":1.5,"point_radius":3,"size_range":[3,12],"grid_color":{"r":225,"g":225,"b":225,"a":255},"grid_width":1,"donut_hole":0,"background":null,"selection_color":null,"hover_color":null,"focus_color":null}"#;

const DEFAULT_MARGIN: Margin = Margin {
    top: 40.0,
    right: 42.0,
    bottom: 52.0,
    left: 50.0,
};

#[derive(Clone)]
struct ChartDoc {
    spec: Spec,
    data: Data,
    state: ReaderState,
    style: Style,
    margin: Margin,
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MountPayload {
    spec: Spec,
    #[serde(default)]
    data: Option<Data>,
    #[serde(default)]
    state: ReaderState,
    #[serde(default)]
    style: Option<serde_json::Value>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Delta {
    #[serde(default)]
    spec: Option<Spec>,
    #[serde(default)]
    data: Option<Data>,
    #[serde(default)]
    row_delta: Option<DataDelta>,
    #[serde(default)]
    state: Option<ReaderState>,
    #[serde(default)]
    style: Option<serde_json::Value>,
}

fn default_style() -> Option<Style> {
    serde_json::from_str(DEFAULT_STYLE).ok()
}

fn merge_json(base: &mut serde_json::Value, patch: &serde_json::Value) {
    if patch.is_null() {
        return;
    }
    match (base, patch) {
        (serde_json::Value::Object(base_map), serde_json::Value::Object(patch_map)) => {
            for (key, value) in patch_map {
                match base_map.get_mut(key) {
                    Some(existing) => merge_json(existing, value),
                    None => {
                        base_map.insert(key.clone(), value.clone());
                    }
                }
            }
        }
        (base, patch) => *base = patch.clone(),
    }
}

fn merge_style(base: &Option<serde_json::Value>, patch: &serde_json::Value) -> Option<Style> {
    let mut merged = base
        .clone()
        .or_else(|| serde_json::from_str::<serde_json::Value>(DEFAULT_STYLE).ok())?;
    merge_json(&mut merged, patch);
    serde_json::from_value(merged).ok()
}

fn parse_hex_byte(text: &str) -> Option<u8> {
    u8::from_str_radix(text, 16).ok()
}

fn parse_css_color(raw: &str) -> Option<Color> {
    let text = raw.trim();
    if let Some(hex) = text.strip_prefix('#') {
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|index| parse_hex_byte(hex.get(index..index + 2)?))
            .collect::<Option<Vec<_>>>()?;
        return match bytes.as_slice() {
            [r, g, b] => Some(Color::rgb(*r, *g, *b)),
            [r, g, b, a] => Some(Color::rgba(*r, *g, *b, *a)),
            _ => None,
        };
    }
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    let parts: Vec<&str> = text[open + 1..close]
        .split([',', '/', ' '])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 3 {
        return None;
    }
    let parse_channel = |part: &str| -> Option<u8> {
        if let Some(percent) = part.strip_suffix('%') {
            percent
                .parse::<f64>()
                .ok()
                .map(|value| (value * 2.55).round().clamp(0.0, 255.0) as u8)
        } else {
            part.parse::<f64>()
                .ok()
                .map(|value| value.round().clamp(0.0, 255.0) as u8)
        }
    };
    let r = parse_channel(parts[0])?;
    let g = parse_channel(parts[1])?;
    let b = parse_channel(parts[2])?;
    let a = if let Some(part) = parts.get(3) {
        if let Some(percent) = part.strip_suffix('%') {
            percent
                .parse::<f64>()
                .ok()
                .map(|value| (value * 2.55).round().clamp(0.0, 255.0) as u8)
        } else {
            part.parse::<f64>()
                .ok()
                .map(|value| (value * 255.0).round().clamp(0.0, 255.0) as u8)
        }
        .unwrap_or(255)
    } else {
        255
    };
    Some(Color::rgba(r, g, b, a))
}

fn token_color(anchor: &HtmlCanvasElement, token: &str) -> Option<Color> {
    let window = web_sys::window()?;
    let document = window.document()?;
    let span = document.create_element("span").ok()?.dyn_into::<web_sys::HtmlElement>().ok()?;
    let style = span.style();
    let _ = style.set_property("color", &format!("var({token})"));
    let _ = style.set_property("display", "none");
    anchor.append_child(&span).ok()?;
    let raw = window
        .get_computed_style(&span)
        .ok()
        .flatten()
        .map(|computed| computed.get_property_value("color").unwrap_or_default());
    span.remove();
    parse_css_color(&raw?)
}

fn apply_page_tokens(canvas: &HtmlCanvasElement, style: &mut Style) {
    if let Some(window) = web_sys::window()
        && let Ok(Some(computed)) = window.get_computed_style(canvas)
    {
        let family = computed.get_property_value("font-family").unwrap_or_default();
        if !family.trim().is_empty() {
            style.font_family = family.trim().to_string();
        }
        let size = computed.get_property_value("font-size").unwrap_or_default();
        if let Some(px) = size.strip_suffix("px").and_then(|n| n.parse::<f64>().ok())
            && px.is_finite()
            && px > 0.0
        {
            style.font_size = px;
        }
    }
    if let Some(color) = token_color(canvas, "--fg") {
        style.text_color = color;
    }
    if let Some(color) = token_color(canvas, "--muted-fg") {
        style.axis_color = color;
    }
    if let Some(color) = token_color(canvas, "--bg") {
        style.background = Some(color);
    }
    if let Some(color) = token_color(canvas, "--border-color") {
        style.grid_color = Some(color);
    }
}

fn apply_delta(doc: &mut ChartDoc, delta: &Delta) -> Result<(), String> {
    if let Some(spec) = &delta.spec {
        let reset_data = delta.data.is_none() && delta.row_delta.is_none();
        doc.spec = spec.clone();
        if reset_data {
            doc.data = spec.data.clone();
        }
    }
    if let Some(data) = &delta.data {
        doc.data = data.clone();
    }
    if let Some(row_delta) = &delta.row_delta {
        doc.data
            .apply_delta(row_delta)
            .map_err(|errors| format!("row_delta: {errors}"))?;
    }
    if let Some(state) = &delta.state {
        doc.state = state.clone();
    }
    if let Some(style_patch) = &delta.style
        && let Some(style) = merge_style(&serde_json::to_value(&doc.style).ok(), style_patch)
    {
        doc.style = style;
    }
    Ok(())
}

fn view_of(doc: &ChartDoc) -> View {
    View {
        width: doc.width,
        height: doc.height,
        margin: doc.margin,
    }
}

fn build_scene(doc: &ChartDoc) -> Result<Scene, String> {
    build_scene_with(&doc.spec, &doc.data, &doc.state, &view_of(doc), &doc.style)
        .map_err(|error| format!("{error:?}"))
}

fn datum_json(datum: &Datum) -> serde_json::Value {
    match datum {
        Datum::Null => serde_json::Value::Null,
        Datum::Bool(value) => serde_json::json!(value),
        Datum::Number(value) => serde_json::json!(value),
        Datum::Str(value) => serde_json::json!(value),
    }
}

fn row_json(row: &EventRow) -> serde_json::Value {
    let mut fields = serde_json::Map::new();
    for (key, value) in &row.fields {
        fields.insert(key.clone(), datum_json(value));
    }
    serde_json::json!({
        "id": row.id,
        "series": row.series,
        "fields": fields,
    })
}

fn axis_json(axis: LayoutAxis) -> &'static str {
    match axis {
        LayoutAxis::X => "x",
        LayoutAxis::Y => "y",
    }
}

fn event_payload(event: &Event) -> (&'static str, serde_json::Value) {
    match event {
        Event::Hover { row, x, y } => (
            "hover",
            serde_json::json!({
                "type": "hover",
                "row": row.as_ref().map(row_json),
                "x": x,
                "y": y,
            }),
        ),
        Event::Leave => ("leave", serde_json::json!({"type": "leave"})),
        Event::Select {
            row,
            selection,
            x,
            y,
        } => (
            "select",
            serde_json::json!({
                "type": "select",
                "row": row.as_ref().map(row_json),
                "selection": selection,
                "x": x,
                "y": y,
            }),
        ),
        Event::Brush {
            axis,
            min,
            max,
            rows,
            start,
            end,
        } => (
            "brush",
            serde_json::json!({
                "type": "brush",
                "axis": axis_json(*axis),
                "min": min,
                "max": max,
                "rows": rows.iter().map(row_json).collect::<Vec<_>>(),
                "start": start,
                "end": end,
            }),
        ),
        Event::BrushPreview {
            axis,
            min,
            max,
            rows,
            start,
            end,
        } => (
            "brush_preview",
            serde_json::json!({
                "type": "brush_preview",
                "axis": axis_json(*axis),
                "min": min,
                "max": max,
                "rows": rows.iter().map(row_json).collect::<Vec<_>>(),
                "start": start,
                "end": end,
            }),
        ),
        Event::Focus { row } => (
            "focus",
            serde_json::json!({"type": "focus", "row": row.as_ref().map(row_json)}),
        ),
        Event::Activate {
            row,
            selection,
            extend,
        } => (
            "activate",
            serde_json::json!({
                "type": "activate",
                "row": row.as_ref().map(row_json),
                "selection": selection,
                "extend": extend,
            }),
        ),
        Event::LegendToggle {
            series,
            hidden,
            hidden_series,
        } => (
            "legend_toggle",
            serde_json::json!({
                "type": "legend_toggle",
                "series": series,
                "hidden": hidden,
                "hidden_series": hidden_series,
            }),
        ),
        Event::Zoom { axis, zoom } => (
            "zoom",
            serde_json::json!({
                "type": "zoom",
                "axis": axis_json(*axis),
                "zoom": zoom,
            }),
        ),
    }
}

fn canvas_context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()
        .flatten()?
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()
}

fn paint(doc: &ChartDoc, canvas: &HtmlCanvasElement) {
    let Some(ctx) = canvas_context(canvas) else {
        return;
    };
    let Ok(scene) = build_scene(doc) else {
        return;
    };
    fof_web::size_canvas(canvas, doc.width, doc.height);
    fof_web::paint_scene(
        &ctx,
        &scene,
        &doc.style,
        doc.width,
        doc.height,
        doc.state.zoom.is_some(),
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn handle_pointer(
    doc: &Rc<RefCell<Option<ChartDoc>>>,
    ctx: &Ctx,
    sink: &Option<accrete::Sink>,
    node_id: &Option<String>,
    pointer: PointerEvent,
    repaint: RwSignal<u64>,
) {
    let mut borrow = doc.borrow_mut();
    let Some(doc) = borrow.as_mut() else {
        return;
    };
    let Ok(scene) = build_scene(doc) else {
        return;
    };
    let (next_state, emitted) = fof_events(&scene, &pointer, &doc.state);
    doc.state = next_state;
    for event in emitted {
        let (name, payload) = event_payload(&event);
        if let Some(sink) = sink {
            // The existing FoF event payloads are JSON objects carrying their own `type`.
            let _ = name;
            ctx.emit(sink, node_id.clone(), payload);
        }
    }
    repaint.update(|version| *version = version.wrapping_add(1));
}

pub fn chart_(accrete: Chart, ctx: &Ctx, id: String) -> AnyView {
    let css = {
        let mut own = vec!["chart".to_string()];
        if !id.is_empty() {
            own.push(id.clone());
        }
        component_class("chart", &own.join(" "), "", &external_classes(&accrete))
    };

    let initial = value_of(ctx, accrete.data.as_ref(), false);
    let doc: Rc<RefCell<Option<ChartDoc>>> = Rc::new(RefCell::new(None));
    if let Some(value) = initial
        && let Ok(payload) = serde_json::from_value::<MountPayload>(value)
        && let Some(style) = merge_style(&None, &payload.style.unwrap_or(serde_json::Value::Null)).or_else(default_style)
    {
        let data = payload.data.unwrap_or_else(|| payload.spec.data.clone());
        *doc.borrow_mut() = Some(ChartDoc {
            spec: payload.spec,
            data,
            state: payload.state,
            style,
            margin: DEFAULT_MARGIN,
            width: 0.0,
            height: 0.0,
        });
    }

    let canvas_ref = NodeRef::<Canvas>::new();
    let repaint = RwSignal::new(0u64);
    let size = RwSignal::new((0.0_f64, 0.0_f64));

    // Payload slot: replacement rebuilds the document; if width/height are known, keep them.
    {
        let ctx = ctx.clone();
        let data_source = accrete.data.clone();
        let doc = Rc::clone(&doc);
        Effect::new(move |_| {
            let value = value_of(&ctx, data_source.as_ref(), true);
            let Some(value) = value else {
                return;
            };
            let Ok(payload) = serde_json::from_value::<MountPayload>(value) else {
                return;
            };
            let Some(style) = merge_style(&None, &payload.style.unwrap_or(serde_json::Value::Null))
                .or_else(default_style)
            else {
                return;
            };
            let previous = doc.borrow().clone();
            let (width, height) = previous
                .as_ref()
                .map(|old| (old.width, old.height))
                .unwrap_or((0.0, 0.0));
            let data = payload.data.unwrap_or_else(|| payload.spec.data.clone());
            *doc.borrow_mut() = Some(ChartDoc {
                spec: payload.spec,
                data,
                state: payload.state,
                style,
                margin: previous.map(|old| old.margin).unwrap_or(DEFAULT_MARGIN),
                width,
                height,
            });
            repaint.update(|version| *version = version.wrapping_add(1));
        });
    }

    // Updates list slot: each appended row is one FoF delta; keep a cursor like the Addon host.
    if let Some(updates) = accrete.updates.clone() {
        let ctx = ctx.clone();
        let doc = Rc::clone(&doc);
        let cursor = Rc::new(std::cell::Cell::new(0usize));
        let cursor_effect = Rc::clone(&cursor);
        Effect::new(move |_| {
            let Some(slot) = updates.slot.clone() else {
                return;
            };
            let rows = ctx.slot_for_list(&slot).get().rows;
            let apply_from = |start: usize| -> usize {
                let mut applied = start;
                for row in rows.iter().skip(start) {
                    let value = row
                        .payload_value()
                        .map(accrete::json::to_value)
                        .or_else(|| {
                            row.get_source()
                                .and_then(|source| source.default.as_ref())
                                .map(accrete::json::to_value)
                        })
                        .unwrap_or(serde_json::Value::Null);
                    let Ok(delta) = serde_json::from_value::<Delta>(value) else {
                        applied += 1;
                        continue;
                    };
                    if let Some(doc) = doc.borrow_mut().as_mut() {
                        let _ = apply_delta(doc, &delta);
                    }
                    applied += 1;
                }
                applied
            };
            let previous = cursor_effect.get();
            let end = cursor_effect.get().min(rows.len());
            let next = apply_from(end);
            cursor_effect.set(next);
            if next > previous {
                repaint.update(|version| *version = version.wrapping_add(1));
            }
        });
    }

    // ResizeObserver: update document size and repaint; the canvas owns no resize contract
    // externally now.
    {
        let doc = Rc::clone(&doc);
        let observer_slot: SendWrapper<Rc<RefCell<Option<web_sys::ResizeObserver>>>> =
            SendWrapper::new(Rc::new(RefCell::new(None)));
        let observer_for_cleanup = observer_slot.clone();
        on_cleanup(move || {
            if let Some(observer) = observer_for_cleanup.borrow().as_ref() {
                observer.disconnect();
            }
        });
        canvas_ref.on_load(move |canvas| {
            let doc = Rc::clone(&doc);
            let observer_slot = observer_slot.clone();
            let size = size;
            let repaint = repaint;
            let canvas_for_obs = canvas.clone();
            let canvas_for_tokens = canvas_for_obs.clone();
            let callback = wasm_bindgen::closure::Closure::<dyn FnMut(js_sys::Array, wasm_bindgen::JsValue)>::new(
                move |entries: js_sys::Array, _observer: wasm_bindgen::JsValue| {
                    let Some(entry) = entries.get(0).dyn_into::<web_sys::ResizeObserverEntry>().ok()
                    else {
                        return;
                    };
                    let rect = entry.content_rect();
                    let width = rect.width().max(1.0);
                    let height = rect.height().max(1.0);
                    size.set((width, height));
                    if let Some(doc) = doc.borrow_mut().as_mut() {
                        doc.width = width;
                        doc.height = height;
                        apply_page_tokens(&canvas_for_tokens, &mut doc.style);
                    }
                    repaint.update(|version| *version = version.wrapping_add(1));
                },
            );
            if let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
                observer.observe(&canvas_for_obs);
                callback.forget();
                *observer_slot.borrow_mut() = Some(observer);
            }
        });
    }

    // Painting effect: any document/repaint/size change repaints the canvas.
    {
        let doc = Rc::clone(&doc);
        Effect::new(move |_| {
            let _ = repaint.get();
            let (width, height) = size.get();
            if let Some(doc) = doc.borrow_mut().as_mut()
                && width > 0.0
                && height > 0.0
            {
                doc.width = width;
                doc.height = height;
            }
            if let Some(canvas) = canvas_ref.get_untracked()
                && let Some(doc) = doc.borrow().as_ref()
            {
                paint(doc, &canvas);
            }
        });
    }

    let sink = accrete.sink.clone();
    let node_id = if id.is_empty() { None } else { Some(id.clone()) };

    let on_move = {
        let doc = Rc::clone(&doc);
        let ctx = ctx.clone();
        let sink = sink.clone();
        let node_id = node_id.clone();
        move |ev: web_sys::PointerEvent| {
            let Some(canvas) = ev
                .current_target()
                .and_then(|target| target.dyn_into::<HtmlCanvasElement>().ok())
            else {
                return;
            };
            let rect = canvas.get_bounding_client_rect();
            let x = f64::from(ev.client_x()) - rect.left();
            let y = f64::from(ev.client_y()) - rect.top();
            handle_pointer(&doc, &ctx, &sink, &node_id, PointerEvent::Move { x, y }, repaint);
        }
    };
    let on_leave = {
        let doc = Rc::clone(&doc);
        let ctx = ctx.clone();
        let sink = sink.clone();
        let node_id = node_id.clone();
        move |_ev: web_sys::PointerEvent| {
            handle_pointer(&doc, &ctx, &sink, &node_id, PointerEvent::Leave, repaint);
        }
    };
    let on_click = {
        let doc = Rc::clone(&doc);
        let ctx = ctx.clone();
        let sink = sink.clone();
        let node_id = node_id.clone();
        move |ev: web_sys::MouseEvent| {
            let Some(canvas) = ev
                .current_target()
                .and_then(|target| target.dyn_into::<HtmlCanvasElement>().ok())
            else {
                return;
            };
            let rect = canvas.get_bounding_client_rect();
            let x = f64::from(ev.client_x()) - rect.left();
            let y = f64::from(ev.client_y()) - rect.top();
            let extend = ev.shift_key() || ev.ctrl_key() || ev.meta_key();
            handle_pointer(
                &doc,
                &ctx,
                &sink,
                &node_id,
                PointerEvent::Click { x, y, extend },
                repaint,
            );
        }
    };

    canvas()
        .node_ref(canvas_ref)
        .class(css)
        .style("width: 100%; height: 100%; display: block;")
        .attr("data-fof-canvas", "")
        .on(leptos::ev::pointermove, on_move)
        .on(leptos::ev::pointerleave, on_leave)
        .on(leptos::ev::click, on_click)
        .into_any()
}
