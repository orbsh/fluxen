//! WASM boundary for the forcegraph Addon module.
//!
//! This crate contains no graph logic: it adapts the host contract
//! (`mount/update/apply/resize/unmount`) to [`forcegraph::View`]. The JavaScript
//! entry (`index.js`) only instantiates this module and forwards the contract;
//! the graph, camera, picking and WebGL loop stay in Rust/wasm.
//!
//! Data is CBOR at the boundary, like every Addon: the initial `data` is one
//! snapshot, and each `apply` is a delta. A delta is merged into the accumulated
//! snapshot here, so the host never resends the graph's history.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use forcegraph::scene::Snapshot;
use serde::Deserialize;
use serde_json::Value;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

thread_local! {
    static CONTEXTS: RefCell<HashMap<u32, Context>> = RefCell::new(HashMap::new());
    static NEXT_ID: Cell<u32> = const { Cell::new(1) };
}

struct Context {
    view: forcegraph::View,
    snapshot: Snapshot,
}

/// The style options are the same vocabulary as `ForceGraphStyle`, but this
/// crate deliberately does not depend on `accrete`: the module is the boundary,
/// and its options are module-private. Every field is optional; omitted fields
/// keep the renderer's default.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StyleOptions {
    node_size_px: Option<f32>,
    node_size_step_px: Option<f32>,
    node_tiers: Option<u8>,
    link_width_px: Option<f32>,
    link_shape: Option<LinkShapeOption>,
    node_size_ratio: Option<f32>,
    link_opacity: Option<f32>,
    charge: Option<f32>,
    link_distance: Option<f32>,
    link_strength: Option<f32>,
    velocity_decay: Option<f32>,
    labels: Option<bool>,
    label_px: Option<f32>,
    label_max_nodes: Option<u32>,
    auto_fit: Option<bool>,
    fit_padding_px: Option<f32>,
    background: Option<String>,
    palette: Option<Vec<String>>,
    theme: Option<ThemeOption>,
    glow_alpha: Option<f32>,
    highlight_reach: Option<bool>,
    reach_hops: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LinkShapeOption {
    Straight,
    Axes,
    Tetra,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ThemeOption {
    Light,
    Dark,
}

impl ThemeOption {
    fn into_theme(self) -> forcegraph::style::Theme {
        match self {
            ThemeOption::Light => forcegraph::style::Theme::Light,
            ThemeOption::Dark => forcegraph::style::Theme::Dark,
        }
    }
}

fn style_of(options: JsValue) -> forcegraph::Style {
    let parsed: StyleOptions = if options.is_undefined() || options.is_null() {
        StyleOptions::default()
    } else {
        serde_wasm_bindgen::from_value(options).unwrap_or_default()
    };
    let mut style = forcegraph::Style::default();
    if let Some(v) = parsed.node_size_px {
        style.node_size_px = v;
    }
    if let Some(v) = parsed.node_size_step_px {
        style.node_size_step_px = v;
    }
    if let Some(v) = parsed.node_tiers {
        style.node_tiers = v;
    }
    if let Some(v) = parsed.link_width_px {
        style.link_width_px = v;
    }
    if let Some(v) = parsed.link_shape {
        style.link_shape = match v {
            LinkShapeOption::Straight => forcegraph::frame::LinkShape::Straight,
            LinkShapeOption::Axes => forcegraph::frame::LinkShape::Axes,
            LinkShapeOption::Tetra => forcegraph::frame::LinkShape::Tetra,
        };
    }
    if let Some(v) = parsed.node_size_ratio {
        style.node_size_ratio = v;
    }
    if let Some(v) = parsed.link_opacity {
        style.link_opacity = v;
    }
    if let Some(v) = parsed.charge {
        style.charge = v;
    }
    if let Some(v) = parsed.link_distance {
        style.link_distance = v;
    }
    if let Some(v) = parsed.link_strength {
        style.link_strength = Some(v);
    }
    if let Some(v) = parsed.velocity_decay {
        style.velocity_decay = v;
    }
    if let Some(v) = parsed.labels {
        style.labels = v;
    }
    if let Some(v) = parsed.label_px {
        style.label_px = v;
    }
    if let Some(v) = parsed.label_max_nodes {
        style.label_max_nodes = v;
    }
    if let Some(v) = parsed.auto_fit {
        style.auto_fit = v;
    }
    if let Some(v) = parsed.fit_padding_px {
        style.fit_padding_px = v;
    }
    if let Some(v) = parsed.background {
        style.background = Some(v);
    }
    if let Some(v) = parsed.palette {
        style.palette = v;
    }
    if let Some(v) = parsed.theme {
        style.theme = v.into_theme();
    }
    if let Some(v) = parsed.glow_alpha {
        style.glow_alpha = v;
    }
    if let Some(v) = parsed.highlight_reach {
        style.highlight_reach = v;
    }
    if let Some(v) = parsed.reach_hops {
        style.reach_hops = v;
    }
    style
}

fn err(message: impl Into<String>) -> JsValue {
    JsValue::from_str(&message.into())
}

fn decode(bytes: &[u8]) -> Result<(Snapshot, Option<ThemeOption>), JsValue> {
    // The host writes CBOR; decode through `Value` so integer numbers can land
    // in f32 fields exactly as they do on the native JSON path (`weight: 5`
    // is legal in YAML/JSON, and ciborium's integer visitor is stricter than
    // serde_json's when deserialising directly into `Option<f32>`).
    let mut value: Value =
        ciborium::from_reader(bytes).map_err(|e| err(format!("forcegraph payload: {e}")))?;
    // `theme` is a renderer control, not a data-slot field: a delta may carry
    // `{"theme":"light"}` with no nodes or links. Pull it out before the
    // Snapshot decoder (which intentionally ignores unknown fields).
    let theme = match value
        .as_object_mut()
        .and_then(|object| object.remove("theme"))
    {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) => Some(
            serde_json::from_value::<ThemeOption>(Value::String(name))
                .map_err(|e| err(format!("forcegraph theme: {e}")))?,
        ),
        Some(_) => return Err(err("forcegraph theme: expected \"light\" or \"dark\"")),
    };
    let snapshot =
        serde_json::from_value(value).map_err(|e| err(format!("forcegraph payload: {e}")))?;
    Ok((snapshot, theme))
}

fn encode(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    // `Value` is always encodable (an error here would mean a ciborium bug).
    let _ = ciborium::into_writer(value, &mut out);
    out
}

/// Forward a renderer event to the Addon host (`host.send(event, cborBytes)`).
fn send(host: &JsValue, event: &str, data: Value) {
    let Ok(Some(send)) = js_sys::Reflect::get(host, &JsValue::from_str("send"))
        .map(|v| v.dyn_into::<js_sys::Function>().ok())
    else {
        return;
    };
    let bytes = encode(&data);
    let payload = js_sys::Uint8Array::from(bytes.as_slice());
    let args = js_sys::Array::new();
    args.push(&JsValue::from_str(event));
    args.push(&payload);
    let _ = js_sys::Reflect::apply(&send, host, &args);
}

fn merge(into: &mut Snapshot, delta: Snapshot) {
    for node in delta.nodes {
        if let Some(index) = into.nodes.iter().position(|n| n.id == node.id) {
            into.nodes[index] = node;
        } else {
            into.nodes.push(node);
        }
    }
    for link in delta.links {
        let same = |l: &forcegraph::GraphLink| {
            l.source == link.source && l.target == link.target && l.kind == link.kind
        };
        if let Some(index) = into.links.iter().position(same) {
            into.links[index] = link;
        } else {
            into.links.push(link);
        }
    }
    if delta.focus.is_some() {
        into.focus = delta.focus;
    }
}

fn with_context<R>(id: u32, f: impl FnOnce(&mut Context) -> R) -> Result<R, JsValue> {
    CONTEXTS.with(|contexts| {
        let mut contexts = contexts.borrow_mut();
        let context = contexts
            .get_mut(&id)
            .ok_or_else(|| err(format!("forcegraph: unknown context {id}")))?;
        Ok(f(context))
    })
}

#[wasm_bindgen]
pub fn mount(
    host: HtmlElement,
    data: &[u8],
    hooks: JsValue,
    options: JsValue,
) -> Result<u32, JsValue> {
    let (snapshot, theme) = decode(data)?;
    let style = style_of(options);
    host.remove_attribute("data-forcegraph-failed").ok();
    let emit_hooks = hooks.clone();
    let mut view = forcegraph::View::mount(&host, style, move |event, data| {
        send(&emit_hooks, event, data);
    })
    .ok_or_else(|| {
        host.set_attribute("data-forcegraph-failed", "webgl2").ok();
        err("forcegraph: WebGL2 unavailable")
    })?;
    // `View::mount` starts empty; the initial snapshot has to be fed before the
    // first frame. Without this the graph stays at zero nodes until an update
    // row arrives (measured: `data-fg nodes=0` while the decoded snapshot had
    // the initial nodes).
    view.set_payload(&snapshot);
    if let Some(theme) = theme {
        view.set_theme(theme.into_theme());
    }
    let id = NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1).max(1));
        id
    });
    CONTEXTS.with(|contexts| {
        contexts.borrow_mut().insert(id, Context { view, snapshot });
    });
    Ok(id)
}

/// Contract compatibility: a full replacement. The Addon host only calls this
/// for modules without `updates`; it is not the incremental path.
#[wasm_bindgen]
pub fn update(id: u32, data: &[u8]) -> Result<(), JsValue> {
    let (snapshot, theme) = decode(data)?;
    with_context(id, |context| {
        context.snapshot = snapshot.clone();
        if let Some(theme) = theme {
            context.view.set_theme(theme.into_theme());
        }
        context.view.set_payload(&snapshot);
    })
}

/// Incremental path: merge one delta and redraw. The host's cursor means an old
/// row is never replayed. A row may also carry `theme`; it changes presentation
/// only and is not part of the accumulated snapshot.
#[wasm_bindgen]
pub fn apply(id: u32, delta: &[u8]) -> Result<(), JsValue> {
    let (delta, theme) = decode(delta)?;
    with_context(id, |context| {
        merge(&mut context.snapshot, delta);
        if let Some(theme) = theme {
            context.view.set_theme(theme.into_theme());
        }
        let snapshot = context.snapshot.clone();
        context.view.set_payload(&snapshot);
    })
}

/// The renderer observes its own canvas; the Addon host still has a resize
/// contract. This is a no-op until the view grows an explicit resize method, and
/// deliberately does not add a second observer.
#[wasm_bindgen]
pub fn resize(_id: u32, _w: f32, _h: f32) {}

#[wasm_bindgen]
pub fn unmount(id: u32) {
    CONTEXTS.with(|contexts| {
        if let Some(mut context) = contexts.borrow_mut().remove(&id) {
            context.view.dispose();
        }
    });
}
