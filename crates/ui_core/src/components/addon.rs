use crate::Ctx;
use crate::class::component_class;
use crate::hooks::extract;
use accrete::{AccreteOps, Addon, DestBind};
use leptos::html::*;
use leptos::prelude::*;
use send_wrapper::SendWrapper;
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// In-place mounting of an external render module (ADR 0007, now `addon`). This is the **only**
/// visualization host:
///
/// The core does not know what a module is: the url points to an ES module that must export
/// mount/update/resize/unmount, four functions; the data area crosses the boundary as a plain JS
/// value (object, ADR 0081), and the semantics belong entirely to the module. The placeholder element is named by `tag`; its
/// attributes are the dynamic `attrs` bag applied verbatim. The render loop and input events belong
/// to the module itself; the host only provides the container, payload-change notification and size.
pub fn addon_(accrete: Addon, ctx: &Ctx, id: String) -> AnyView {
    let attrs = accrete
        .attrs
        .as_ref()
        .map(|a| accrete::json::to_value(&a.0));
    let style = attrs
        .as_ref()
        .and_then(|a| a.get("style"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let (source, path, inline) = bind_value(accrete.data_source());
    let updates = accrete
        .updates_source()
        .and_then(|u| u.name.map(|slot| (u.scope.unwrap_or_default(), slot)));
    let sink = accrete.value_sink();
    mount_module(
        &id,
        &accrete.url,
        accrete.element.as_deref().unwrap_or("div"),
        &style,
        attrs,
        source,
        path,
        inline,
        updates,
        accrete.options.as_ref().map(accrete::json::to_value),
        sink,
        ctx,
    )
}

/// `source` → (scope, slot name, inline default). A literal keeps its default; a
/// slot keeps its address, and the scope says which plane it is read from.
fn bind_value(
    b: Option<accrete::SlotBind>,
) -> (
    Option<(accrete::Scope, String)>,
    Option<accrete::Value>,
    Option<Value>,
) {
    match b {
        Some(b) => match &b.name {
            Some(slot) => (Some((b.scope.unwrap_or_default(), slot.clone())), b.path.clone(), None),
            None => (
                None,
                None,
                b.default.as_ref().map(accrete::json::to_value),
            ),
        },
        None => (None, None, None),
    }
}

/// Empty-payload criterion (ADR 0012): the value the host synthesises for a missing/empty slot — `Null` or a zero-entry
/// map, i.e. "no data yet" for `payload` below. An empty data area = takes no place: the container collapses,
/// and opens up to the node's size the first time the payload is non-empty. Anything other than `{}`/`Null` (an empty string,
/// an empty array included) counts as "has data"; the semantics look only at whether there is data, never guessing at content.
pub(crate) fn payload_is_empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Object(m) => m.is_empty(),
        _ => false,
    }
}

/// The container's style while it takes no place (ADR 0012). Inline style rather than the `hide` class: `.f` and
/// `.hide` on the same div were measured suppressing each other (see Pitfalls), and inline has no such ambiguity. Shared by the addon/panel host
/// and layer (ADR 0014).
pub(crate) const HIDDEN_STYLE: &str = "display: none;";

/// All of the mounting logic: resolve the payload closure → import(url) → contract check → mount →
/// update subscription → ResizeObserver → unmount. Every failure path is warn + empty container
/// (fail-loud, matching the ADR 0003 convention).
// The pieces are the contract, the payload, the mount and its subscription; a struct would only move them.
#[allow(clippy::too_many_arguments)]
fn mount_module(
    id: &str,
    url: &str,
    tag: &str,
    style: &str,
    attrs: Option<Value>,
    source: Option<(accrete::Scope, String)>,
    path: Option<accrete::Value>,
    inline_default: Option<Value>,
    updates: Option<(accrete::Scope, String)>,
    options: Option<Value>,
    sink: Option<DestBind>,
    ctx: &Ctx,
) -> AnyView {
    // Payload resolution: a literal default is used directly; with a slot, read the node in the slot (its source.default
    // first, otherwise the whole node JSON), and `scope: local` looks at this page's `vals` table first.
    // Streaming data = set/patch on the source slot (ADR 0005 pointer protocol), zero new machinery.
    // Empty slot/no payload = `{}`: every field of a module's spec has a default, so an empty map is a legitimate
    // "no data yet"; feeding null would make a module with strict decode reject at mount — and
    // "mount the empty layout first, write the data slot later" is exactly the standard streaming order (a defect caught by e2e).
    let empty = Value::Object(Default::default());
    let inline = inline_default.unwrap_or(Value::Null);
    let style = style.to_string();
    let payload: Rc<dyn Fn() -> Value> = {
        let source = source.clone();
        let path = path.clone();
        let ctx = ctx.clone();
        let empty = empty.clone();
        Rc::new(move || {
            if let Some((scope, src)) = &source {
                // A local assignment (ADR 0031 §1) is the payload as it stands.
                let out = if scope.local()
                    && let Some(v) = ctx.slot_for_value(src).get_untracked()
                {
                    v
                } else {
                    match ctx.slot_for_data(src).get_untracked().map(|a| (*a).clone()) {
                        Some(node) => node
                            .payload_value()
                            .map(accrete::json::to_value)
                            .or_else(|| {
                                node.value_source()
                                    .and_then(|b| b.default)
                                    .map(|d| accrete::json::to_value(&d))
                            })
                            .unwrap_or_else(|| {
                                serde_json::to_value(&node).unwrap_or(empty.clone())
                            }),
                        None => empty.clone(),
                    }
                };
                // `path` selects one member of the value (ADR 0008 §1); the bare value is the fallback.
                return extract(out.clone(), path.as_ref()).unwrap_or(out);
            }
            if inline.is_null() {
                empty.clone()
            } else {
                inline.clone()
            }
        })
    };

    // Placement follows the payload (ADR 0012): an empty data area = takes no place. The criterion is the same "no
    // data yet" as `payload` (see `payload_is_empty`) — this only extends it from payload semantics to placement
    // semantics, zero new vocabulary and the wire is unchanged.
    // This gives only the value at **the moment of construction** (it decides before the module mounts and again after a row rebuild);
    // the sync after mounting happens in the update Effect below: a reactive attribute (`.style(closure)`) requires
    // the closure to be `Send`, while the emptiness test must read a slot (`Ctx` is not Send), hence the imperative write through an Effect.
    // Opening up does not remount: once the container goes from hidden to visible and the size is in place, the module's own
    // ResizeObserver → resize() takes over redrawing; import does not rerun and the GL context is not lost.
    let style_now = if payload_is_empty(&payload()) {
        HIDDEN_STYLE.to_string()
    } else {
        style.clone()
    };
    // When non-empty, write the node's size style back to the container: the payload guard holds it.
    let style_w = style;

    let nr = NodeRef::<Custom<String>>::new();
    let el_id = id.to_string();
    let ctx2 = ctx.clone();
    let url = url.to_string();
    // Module-private options (ADR 0017): the wire Value is serialised verbatim as JSON text, and only at the mount hop
    // is it `JSON.parse`d into a JS object (fourth argument). No value-layer wrapper — this is one-off configuration at mount time, not streaming,
    // so modules need not carry a decoder for it; the data plane (data) crosses as a plain JS value (ADR 0081), the two legs have different jobs.
    // Absent/Null = `{}`: the module applies its own defaults, the host guesses no keys.
    let options_json = match options {
        None | Some(Value::Null) => "{}".to_string(),
        Some(v) => v.to_string(),
    };
    // A module owns its context until `unmount` (ADR 0007), and the only owner that disposes *with the
    // node* is the one this view is built under — so the cleanup is registered here, while that owner is
    // current, and the mount fills the slots below. It was registered inside the async mount before, whose
    // owner outlives the view: a host replaced by a re-render then never called unmount and the module kept
    // its context (measured 2026-10-23; pinned by `tests/wasm_addon.rs`).
    // `SendWrapper` only because `on_cleanup` asks for `Send + Sync`: everything here lives on the wasm
    // thread, and the wrapper asserts exactly that.
    let cid_slot: SendWrapper<Rc<RefCell<Option<JsValue>>>> =
        SendWrapper::new(Rc::new(RefCell::new(None)));
    let unmount_slot: SendWrapper<Rc<RefCell<Option<js_sys::Function>>>> =
        SendWrapper::new(Rc::new(RefCell::new(None)));
    let observer_slot: SendWrapper<Rc<RefCell<Option<web_sys::ResizeObserver>>>> =
        SendWrapper::new(Rc::new(RefCell::new(None)));
    {
        let cid_slot = cid_slot.clone();
        let unmount_slot = unmount_slot.clone();
        let observer_slot = observer_slot.clone();
        on_cleanup(move || {
            if let Some(ro) = observer_slot.borrow().as_ref() {
                ro.disconnect();
            }
            let (Some(cid), Some(unmount)) =
                (cid_slot.borrow().clone(), unmount_slot.borrow().clone())
            else {
                // Never mounted (the owner went away inside the import window): nothing to release.
                return;
            };
            let a = js_sys::Array::new();
            a.push(&cid);
            if let Err(e) = js_sys::Reflect::apply(&unmount, &JsValue::UNDEFINED, &a) {
                tracing::warn!("module host: unmount threw: {e:?}");
            }
        });
    }
    let attrs_el = attrs.clone();
    nr.on_load(move |el| {
        // Dynamic DOM attributes are applied verbatim; `id` belongs to the host and `style` is
        // owned by the placement effect below.
        if let Some(attrs) = &attrs_el
            && let Some(map) = attrs.as_object()
        {
            for (key, value) in map {
                if key == "id" || key == "style" || value.is_null() {
                    continue;
                }
                if key == "class" {
                    // The component marker and separator stay first; the free-form attrs bag's
                    // class joins the external side (ADR 0091).
                    el.set_attribute("class", &component_class("addon", "addon", "", &[attr_text(value)]))
                        .ok();
                    continue;
                }
                el.set_attribute(key, &attr_text(value)).ok();
            }
        }
        // on_load hands back the very div the host built, so the type narrowing can only succeed.
        #[allow(clippy::expect_used)]
        let el: web_sys::HtmlElement = el.dyn_into().expect("div is element");
        // Idempotency guard (an in-place rebuild reruns on_load): the state is written on the element's attribute.
        // 1) marked "true" and the container still has content the module wrote into it → alive, do nothing;
        // 2) marked "true" but the content was wiped by a rebuild (tachys rewrites the host's child nodes per view, leaving only a
        //    placeholder comment) → clear the marker = treat as never mounted, and the guard below remounts;
        // 3) anything else → install the guard ("pending" = mount in flight, the guard only syncs style, does not re-issue).
        // CDN modules like splatviewer import slowly, so a row rebuild inevitably lands inside the mount window,
        // which is why only it ever exposed this; 3dbrowser is local wasm, milliseconds, and never hit it.
        let mounted = el.get_attribute("data-module-mounted");
        if mounted.as_deref() == Some("true") && el.child_element_count() > 0 {
            return;
        }
        if mounted.as_deref() == Some("true") {
            el.remove_attribute("data-module-mounted").ok();
        }

        // ADR 0007's import + mount is triggered by **the first non-empty payload**, not hooked on on_load
        // (user ruling 2026-10-14: a component's library must be "loaded on use" — an addon bound to a slot whose data has
        // not arrived must not pull down three.js / G2 / wasm first). ADR 0012's
        // "an empty payload takes no place" therefore extends from container style to module loading: empty payload = zero import.
        // This Effect is the only mount initiator: read the slot → sync the placement style → payload non-empty and the host
        // has no mount marker yet → import + mount; later changes go through the existing update leg.
        // The mount marker is still the single source of state, so a second guard installed by a rebuild rerunning on_load
        // will not initiate twice.
        let el_w = el.clone();
        let id_w = el_id.clone();
        let url_w = url.clone();
        let ctx_w = ctx2.clone();
        let source_w = source.clone();
        let payload_w = Rc::clone(&payload);
        let style_w = style_w.clone();
        let options_w = options_json.clone();
        let updates_w = updates.clone();
        Effect::new(move |_| {
            if let Some((scope, src)) = &source_w {
                if scope.local() {
                    let _ = ctx_w.slot_for_value(src).get();
                }
                if scope.remote() {
                    let _ = ctx_w.slot_for_data(src).get();
                }
            }
            let p = payload_w();
            // ADR 0012: placement follows the payload — an empty payload collapses the container, a non-empty one writes the node's size back.
            // Every run writes (idempotently). Opening up does not remount: once the size is in place, the module's own
            // ResizeObserver → resize() takes over; import does not rerun and the GL context is not lost.
            let want = if payload_is_empty(&p) {
                HIDDEN_STYLE.to_string()
            } else {
                style_w.clone()
            };
            el_w.set_attribute("style", &want).ok();
            if payload_is_empty(&p) || el_w.get_attribute("data-module-mounted").is_some() {
                return;
            }
            let el = el_w.clone();
            let id = id_w.clone();
            let url = url_w.clone();
            let ctx2 = ctx_w.clone();
            let opts_json = options_w.clone();
            let updates_for_mount = updates_w.clone();
            // A failed attribute write can only mean the element left the document; the marker is an idempotency guard, not a data plane.
            #[allow(clippy::expect_used)]
            el.set_attribute("data-module-mounted", "pending")
                .expect("set mounted marker");
            // The payload mount actually pushes to the module = the one that triggered the mount, and it must also be the baseline of
            // the update below: the slot must not be read again at that point — if a slot write lands inside the import/mount
            // window (an append row and a set payload sent back to back is the normal case), re-reading would take the new value as the
            // baseline, the Effect would judge "no change" → update never fires → the module stays on the empty
            // spec it mounted with. Symptom: the host is marked mounted and the addon is there, yet not one asset is requested
            // (the import window of a local wasm module is masked by the writer's interval; a CDN module shows it every time).
            let mounted_payload = p;
            // Cloned per run: the Effect is `FnMut`, so the future gets its own handles.
            let cid_slot = cid_slot.clone();
            let unmount_slot = unmount_slot.clone();
            let observer_slot = observer_slot.clone();
            let sink0 = sink.clone();
            leptos::task::spawn_local(async move {
                // Initial data (plain JS value, ADR 0081) — the data argument of mount
                let data0 = to_js(&mounted_payload);

                // Host channel: host.send(event, value) → the existing action frame uplink.
                // The closure holds Rc<Ctx> + id, and hands the event name plus the decoded JSON to
                // ctx.send (the same uplink as a form submit).
                let host = js_sys::Object::new();
                let cb = Closure::<dyn FnMut(String, JsValue)>::new({
                    let ctx = ctx2.clone();
                    let id = id.clone();
                    let sink = sink0.clone();
                    move |ev: String, payload: JsValue| {
                        let decoded: Value = from_js(&payload).unwrap_or_else(|e| {
                            tracing::warn!("addon {id}: host.send({ev}) payload: {e}");
                            Value::Null
                        });
                        let ctx = ctx.clone();
                        let id = id.clone();
                        let sink = sink.clone();
                        leptos::task::spawn_local(async move {
                            match sink {
                                Some(sink) => {
                                    ctx.emit(&sink, Some(id), decoded);
                                }
                                None => {
                                    tracing::warn!(
                                        "addon {id}: host.send({ev}) has no sink; dropped"
                                    );
                                }
                            }
                        });
                    }
                });
                let _ = js_sys::Reflect::set(&host, &JsValue::from_str("send"), cb.as_ref());
                // cb is not dropped (once the closure becomes a JS function the module holds it, so the leak is the module's lifetime to manage)
                cb.into_js_value(); // hand ownership to JS, the host no longer retains it

                // Dynamic import(url). Any contract failure = warn + empty container (fail-loud, no guessing).
                let module = match import_module(&url).await {
                    Some(m) => m,
                    None => {
                        tracing::warn!("module host {id}: import {url:?} failed");
                        el.remove_attribute("data-module-mounted").ok();
                        return;
                    }
                };
                let names = ["mount", "update", "resize", "unmount"];
                let mut contract: [Option<js_sys::Function>; 4] = [None, None, None, None];
                for (slot, name) in contract.iter_mut().zip(names) {
                    *slot = js_sys::Reflect::get(&module, &JsValue::from_str(name))
                        .ok()
                        .and_then(|v| v.dyn_into::<js_sys::Function>().ok());
                }
                let [Some(mount), Some(_update), Some(resize), Some(unmount)] = contract else {
                    tracing::warn!("module host {id}: module {url:?} misses contract exports");
                    el.remove_attribute("data-module-mounted").ok();
                    return;
                };
                // Incremental updates are a separate export: a module that cannot apply deltas simply does not
                // participate in the `updates` slot (fail-loud, never a silent full-snapshot fallback).
                let apply = js_sys::Reflect::get(&module, &JsValue::from_str("apply"))
                    .ok()
                    .and_then(|v| v.dyn_into::<js_sys::Function>().ok());

                // mount(el, data, host, options) → ctx id (sync or Promise<ctx>)
                // options is a JS object (ADR 0017): one-off configuration at mount time, interpreted by the module itself.
                let opts: JsValue = match js_sys::JSON::parse(&opts_json) {
                    Ok(v) => v,
                    Err(e) => {
                        // The text comes from serde_json and normally cannot fail; on failure mount with an empty configuration (does not block rendering).
                        tracing::warn!("module host {id}: options not JSON: {e:?}");
                        js_sys::Object::new().into()
                    }
                };
                let args = js_sys::Array::new();
                args.push(&JsValue::from(el.clone()));
                args.push(&data0);
                args.push(&JsValue::from(host));
                args.push(&opts);
                let ret = match js_sys::Reflect::apply(&mount, &JsValue::UNDEFINED, &args) {
                    Ok(r) => r,
                    Err(e) => {
                        tracing::warn!("module host {id}: mount threw: {e:?}");
                        el.remove_attribute("data-module-mounted").ok();
                        return;
                    }
                };
                let cid: JsValue = if let Ok(p) = ret.clone().dyn_into::<js_sys::Promise>() {
                    match wasm_bindgen_futures::JsFuture::from(p).await {
                        Ok(v) => v,
                        Err(e) => {
                            tracing::warn!("module host {id}: mount rejected: {e:?}");
                            el.remove_attribute("data-module-mounted").ok();
                            return;
                        }
                    }
                } else {
                    ret
                };
                // Only set "true" once the mount actually succeeds (the guard honours only that); before that it is "pending" —
                // an in-progress mount is not re-initiated by an on_load triggered by a rebuild.
                el.set_attribute("data-module-mounted", "true").ok();
                // From here the cleanup can release this instance; before it there is nothing to release.
                *cid_slot.borrow_mut() = Some(cid.clone());
                *unmount_slot.borrow_mut() = Some(unmount.clone());

                // Post-initialization updates: a normal list slot. Each appended row is one delta; the host
                // consumes only new rows (cursor) and calls the module's `apply` export. The initial `data`
                // slot is read only for `mount`; there is deliberately no full-snapshot `update` leg (ADR 0060).
                if let Some((_, slot)) = updates_for_mount.clone() {
                    match apply {
                        Some(apply) => {
                            let cid = cid.clone();
                            let id = id.clone();
                            let ctx = ctx2.clone();
                            let mut cursor = 0usize;
                            Effect::new(move |_| {
                                let rows = ctx.slot_for_list(&slot).get().rows;
                                if cursor > rows.len() {
                                    cursor = 0;
                                }
                                for row in rows.iter().skip(cursor) {
                                    let delta = row
                                        .payload_value()
                                        .map(accrete::json::to_value)
                                        .or_else(|| {
                                            row.value_source()
                                                .and_then(|b| b.default)
                                                .map(|d| accrete::json::to_value(&d))
                                        })
                                        .unwrap_or(Value::Null);
                                    let d = to_js(&delta);
                                    let a = js_sys::Array::new();
                                    a.push(&cid);
                                    a.push(&d);
                                    if let Err(e) =
                                        js_sys::Reflect::apply(&apply, &JsValue::UNDEFINED, &a)
                                    {
                                        tracing::warn!(
                                            "module host {id}: apply threw for update: {e:?}"
                                        );
                                    }
                                }
                                cursor = rows.len();
                            });
                        }
                        None => {
                            tracing::warn!(
                                "module host {id}: updates declared but module {url:?} has no apply export"
                            );
                        }
                    }
                }

                // Size belongs to the host: ResizeObserver watches the container (css pixels) → resize(cid, w, h).
                // dpr conversion and setting canvas.width belong to the module (see each index.js).
                {
                    let cid_ro = cid.clone();
                    let cb = Closure::<dyn FnMut(js_sys::Array, JsValue)>::new({
                        let resize = resize.clone();
                        let id = id.clone();
                        move |entries: js_sys::Array, _obs: JsValue| {
                            let e = js_sys::Reflect::get(&entries, &JsValue::from(0))
                                .ok()
                                .unwrap_or(JsValue::UNDEFINED);
                            let rect = js_sys::Reflect::get(&e, &JsValue::from_str("contentRect"))
                                .ok()
                                .unwrap_or(JsValue::UNDEFINED);
                            let num = |k: &str| {
                                js_sys::Reflect::get(&rect, &JsValue::from_str(k))
                                    .ok()
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0)
                            };
                            let a = js_sys::Array::new();
                            a.push(&cid_ro);
                            a.push(&JsValue::from(num("width")));
                            a.push(&JsValue::from(num("height")));
                            if let Err(err) =
                                js_sys::Reflect::apply(&resize, &JsValue::UNDEFINED, &a)
                            {
                                tracing::warn!("module host {id}: resize threw: {err:?}");
                            }
                        }
                    });
                    let ro = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref());
                    // if ro is unavailable (old browser) sizes are simply not forwarded, which does not affect mounting
                    if let Ok(ro) = ro {
                        ro.observe(&el);
                        cb.forget(); // the observer holds the callback long-term
                        *observer_slot.borrow_mut() = Some(ro); // disconnected by the cleanup above
                    }
                }
            });
        });
    });

    let view = custom(tag.to_string())
        .id(id)
        .class(component_class("addon", "addon", "", &[]))
        .style(style_now);
    view.node_ref(nr).into_any()
}

/// A dynamic attribute value is applied as text; booleans/numbers use their JSON spelling.
fn attr_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `import(new URL(url, document.baseURI))` — relative urls work too (absolute CDN addresses pass straight through).
/// URL parsing happens entirely on the JS side: `new URL(...)` returns a URL object rather than a string,
/// so dyn_into::<JsString>() on the Rust side always fails (a defect caught on the first e2e run).
async fn import_module(url: &str) -> Option<JsValue> {
    let escaped = url.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("import(new URL(\"{escaped}\", document.baseURI).href)");
    let p = match js_sys::eval(&script) {
        Ok(v) => match v.dyn_into::<js_sys::Promise>() {
            Ok(p) => p,
            Err(_) => {
                tracing::warn!("addon import: eval did not return a Promise for {script}");
                return None;
            }
        },
        Err(e) => {
            tracing::warn!(
                "addon import: eval threw: {:?}",
                e.as_string().unwrap_or_else(|| format!("{e:?}"))
            );
            return None;
        }
    };
    match wasm_bindgen_futures::JsFuture::from(p).await {
        // Note: an ES module namespace object has a null prototype chain, so dyn_into::<Object>()
        // (instanceof semantics) necessarily fails on it — keep the JsValue, and contract lookup goes through
        // Reflect::get, which works for any receiver.
        Ok(v) => Some(v),
        Err(e) => {
            tracing::warn!(
                "addon import: promise rejected: {:?}",
                e.as_string().unwrap_or_else(|| format!("{e:?}"))
            );
            None
        }
    }
}

/// Value → plain JS value at the module boundary (ADR 0081): JSON text is the bridge, one
/// `JSON.parse`. The module and its internal components receive an object, never wire bytes —
/// no module carries an acc decoder of its own.
fn to_js(v: &Value) -> JsValue {
    match serde_json::to_string(v)
        .map_err(|e| e.to_string())
        .and_then(|text| js_sys::JSON::parse(&text).map_err(|e| format!("{e:?}")))
    {
        Ok(js) => js,
        Err(e) => {
            tracing::warn!("addon: payload encode failed: {e}");
            JsValue::NULL
        }
    }
}

/// JS value → `serde_json::Value` for the uplink (`host.send`): one `JSON.stringify`.
fn from_js(v: &JsValue) -> Result<Value, String> {
    let text = js_sys::JSON::stringify(v)
        .map_err(|e| format!("stringify: {e:?}"))?
        .as_string()
        .ok_or_else(|| "JSON.stringify returned a non-string".to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::bind_value;

    #[test]
    fn bind_value_carries_the_path() {
        let node: accrete::Accrete = serde_json::from_value(serde_json::json!({
            "type": "addon",
            "url": "mod.js",
            "slot": { "data": { "name": "sketch", "path": "$.spec" } }
        }))
        .unwrap();
        let accrete::Accrete::addon(a) = &node else { panic!("expected addon") };
        let (source, path, inline) = bind_value(a.data_source());
        assert!(source.is_some(), "the slot is kept");
        assert_eq!(
            path.as_ref().map(accrete::json::to_value),
            Some(serde_json::json!("$.spec")),
            "the path is not dropped"
        );
        assert!(inline.is_none());
    }
}
