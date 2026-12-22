//! ui-leptos — the REFERENCE BOOT: page shell + WS wiring + the JS uplink handle.
//!
//! Everything that is rendering lives in `ui-core`; what stays here is the part a host is free to
//! replace, and this crate is one such host (ours). A host that wraps the core in its own binary (prism)
//! writes its own boot and never depends on this crate — the ownership rule is
//! `docs/decisions/0021-external-integration.md`, the section on ownership (`## 归属`).
//!
//! Two ways in, one configuration model (ADR 0045):
//!
//!   * the automatic one — this module starts, finds `#fluxen` and mounts it with the defaults (`?token=` and
//!     `?codec=` still apply). That is our own id, not a page landmark: a host's `#main` mounts nothing, so a
//!     page that configures anything (a path, a policy, its own socket) always means to call `mount`;
//!   * the explicit one — `mount(element, options)`, with the element named by the caller and the settings
//!     passed as data. One resolver (`settings::Boot::resolve`) reads both, and the call outranks the address.

// Unit tests may use the unwrap/panic vocabulary the production targets are
// denied (a panicking test is a failing test). `cfg(test)` is on only for this
// crate's own test build; `tests/` crates set the same line at their own root.
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unwrap_in_result,
        clippy::panic_in_result_fn
    )
)]
use leptos::prelude::Get;

mod hook;
mod settings;

use content::codec::{ActiveCodec, CodecType};
use serde_json::Value;
use settings::{Boot, Opts};
use ui_core::Ctx;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;

/// Fluxen's action-wire protocol version, read by `host.js` for the optional connection handshake (ADR 0084).
#[wasm_bindgen]
pub fn protocol_version() -> u8 {
    content::PROTOCOL_VERSION
}

/// Start the module: install the diagnostics, then mount `#fluxen` if the page has one.
///
/// `#fluxen` is our id, and it means "mount me with the defaults" — nothing else can be said in HTML any more,
/// so the element carries no configuration and there is no second reading of anything.
#[wasm_bindgen(start)]
pub fn start() {
    // WASM panics go only to stderr by default (invisible); a console hook is required to see them in devtools
    console_error_panic_hook::set_once();
    tracing_wasm::set_as_global_default_with_config(
        tracing_wasm::WASMLayerConfigBuilder::new()
            .set_max_level(tracing::Level::INFO)
            .build(),
    );

    let Some(win) = web_sys::window() else { return };
    let Some(doc) = win.document() else { return };
    let Ok(Some(el)) = doc.query_selector("#fluxen") else {
        // No `#fluxen` is not an error at start-up: a page may be about to call `mount` itself, or may have no
        // renderer at all. Only a page that asks for something gets an error, and it gets a loud one.
        return;
    };
    let Some(el) = el.dyn_into::<web_sys::HtmlElement>().ok() else {
        report("fluxen: #fluxen is not an HTML element");
        return;
    };
    // The element's `data-codec` is the page's word (ADR-0046): a snippet that read the address can
    // set it, and a page that wants to say more calls `mount` itself. The boot still reads no URL.
    let codec = el
        .dataset()
        .get("codec")
        .filter(|said| !said.trim().is_empty());
    let opts = codec.map(|codec| Opts {
        codec: Some(codec),
        ..Opts::default()
    });
    if let Err(e) = boot(
        el,
        opts,
        None,
        Vec::new(),
        Vec::new(),
        None,
        None,
        None,
        None,
        None,
        None,
    ) {
        report(&e);
    }
}

// Mount explicitly: `await mount(document.querySelector('#app'), { host, path, codec, query, config,
// policy, transport })`.
//
// Nothing is read from `document.location` (ADR-0046): the host knows its own address, its own session
// and its own storage, so it passes `codec` and puts anything else the socket needs — a token included,
// because a token is just one more query parameter — into `query`. The boot joins and escapes them.
// --- the host's hooks: JS functions live here, the context holds only ids ------------------------
//
// `Ctx` is captured by view closures, so it must be `Send + Sync`, and a `js_sys::Function` is
// neither. The way out is not a channel: wasm is single-threaded, so calling the function from here
// IS running it on the JS side (ADR 0047). The table lives on this side; the adapter a `Ctx` holds
// captures one `u32` and nothing else.

thread_local! {
    static SLOT_HOOKS: std::cell::RefCell<std::collections::HashMap<u32, js_sys::Function>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static DEST_HOOKS: std::cell::RefCell<std::collections::HashMap<u32, js_sys::Function>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static CREATE_HOOKS: std::cell::RefCell<std::collections::HashMap<u32, js_sys::Function>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static OPEN_HOOKS: std::cell::RefCell<std::collections::HashMap<u32, js_sys::Function>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static CLOSE_HOOKS: std::cell::RefCell<std::collections::HashMap<u32, js_sys::Function>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static UPLOAD_HOOKS: std::cell::RefCell<std::collections::HashMap<u32, js_sys::Function>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static HANDSHAKE_HOOKS: std::cell::RefCell<std::collections::HashMap<u32, js_sys::Function>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static PING_HOOKS: std::cell::RefCell<std::collections::HashMap<u32, js_sys::Function>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static ABORT_CONTROLLERS: std::cell::RefCell<
        std::collections::HashMap<u32, web_sys::AbortController>,
    > = std::cell::RefCell::new(std::collections::HashMap::new());
    static NEXT_HOOK: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
    static NEXT_ABORT: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
}

fn next_abort_id() -> u32 {
    NEXT_ABORT.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

fn next_hook_id() -> u32 {
    NEXT_HOOK.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

/// One slot observer as `Ctx` sees it: an id, and a call into the table.
fn slot_observer(id: u32) -> ui_core::ctx::SlotObserver {
    std::sync::Arc::new(move |name: &str, value: Option<&accrete::Accrete>| {
        let Ok(js) = serde_wasm_bindgen::to_value(&value) else {
            return;
        };
        SLOT_HOOKS.with(|table| {
            if let Some(callback) = table.borrow().get(&id) {
                // A host callback that throws is the host's bug, not a reason to lose the render: the
                // answer is dropped and said once in the console (ADR 0047 §4).
                if let Err(e) = callback.call2(&JsValue::NULL, &JsValue::from_str(name), &js) {
                    web_sys::console::warn_1(&JsValue::from_str(&format!(
                        "fluxen: hooks.slots[{name}] threw: {e:?}"
                    )));
                }
            }
        });
    })
}

/// The socket's life, said to the host (ADR 0047 §1/§2). `open` gets this instance's uplink handle,
/// because the first word of a connection is the host's to say and there is nothing else it could say it
/// with. The cell is filled the moment `Ctx` exists — before the view is mounted and long before a socket
/// can open — so the hook never sees `null` on a live connection.
fn lifecycle(
    open: Option<u32>,
    close: Option<u32>,
    handle: std::rc::Rc<std::cell::RefCell<Option<JsValue>>>,
) -> std::rc::Rc<dyn Fn(bool)> {
    std::rc::Rc::new(move |up: bool| {
        if up {
            if let Some(id) = open {
                let uplink = handle.borrow().clone().unwrap_or(JsValue::NULL);
                OPEN_HOOKS.with(|table| {
                    if let Some(callback) = table.borrow().get(&id)
                        && let Err(e) = callback.call1(&JsValue::NULL, &uplink)
                    {
                        web_sys::console::warn_1(&JsValue::from_str(&format!(
                            "fluxen: hooks.open threw: {e:?}"
                        )));
                    }
                });
            }
        } else if let Some(id) = close {
            CLOSE_HOOKS.with(|table| {
                if let Some(callback) = table.borrow().get(&id) {
                    let _ = callback.call0(&JsValue::NULL);
                }
            });
        }
    })
}

/// Run `hooks.handshake` with the connection context and return its non-empty string payload,
/// or None (hook absent, returned undefined/null/empty). ADR 0084.
fn handshake_payload(id: u32) -> Option<String> {
    let ctx = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &ctx,
        &JsValue::from_str("fluxenVersion"),
        &JsValue::from(content::PROTOCOL_VERSION),
    );
    let answered = HANDSHAKE_HOOKS.with(|table| {
        table
            .borrow()
            .get(&id)
            .map(|callback| callback.call1(&JsValue::NULL, &ctx))
    })?;
    match answered {
        Ok(value) => match value.as_string() {
            Some(text) if !text.is_empty() => Some(text),
            Some(_) => None,
            None if value.is_undefined() || value.is_null() => None,
            None => {
                web_sys::console::warn_1(&JsValue::from_str(
                    "fluxen: hooks.handshake returned a non-string; nothing sent",
                ));
                None
            }
        },
        Err(e) => {
            web_sys::console::warn_1(&JsValue::from_str(&format!(
                "fluxen: hooks.handshake threw: {e:?}"
            )));
            None
        }
    }
}

/// Run `hooks.ping` with the same context; a non-empty string payload is sent as an outer ping frame.
fn ping_payload(id: u32) -> Option<String> {
    let ctx = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &ctx,
        &JsValue::from_str("fluxenVersion"),
        &JsValue::from(content::PROTOCOL_VERSION),
    );
    let answered = PING_HOOKS.with(|table| {
        table
            .borrow()
            .get(&id)
            .map(|callback| callback.call1(&JsValue::NULL, &ctx))
    })?;
    match answered {
        Ok(value) => match value.as_string() {
            Some(text) if !text.is_empty() => Some(text),
            Some(_) => None,
            None if value.is_undefined() || value.is_null() => None,
            None => {
                web_sys::console::warn_1(&JsValue::from_str(
                    "fluxen: hooks.ping returned a non-string; nothing sent",
                ));
                None
            }
        },
        Err(e) => {
            web_sys::console::warn_1(&JsValue::from_str(&format!(
                "fluxen: hooks.ping threw: {e:?}"
            )));
            None
        }
    }
}

/// One `create` observer: the root was replaced, the page is new (ADR 0047 §3).
fn create_observer(id: u32) -> std::sync::Arc<dyn Fn(&accrete::Accrete) + Send + Sync> {
    std::sync::Arc::new(move |root: &accrete::Accrete| {
        let Ok(js) = serde_wasm_bindgen::to_value(&root) else {
            return;
        };
        CREATE_HOOKS.with(|table| {
            if let Some(callback) = table.borrow().get(&id)
                && let Err(e) = callback.call1(&JsValue::NULL, &js)
            {
                web_sys::console::warn_1(&JsValue::from_str(&format!(
                    "fluxen: hooks.create threw: {e:?}"
                )));
            }
        });
    })
}

/// One upload hook: `hooks.upload` runs in the page's JS (ADR 0074). The closure in `Ctx` holds
/// only the table id; the `File` is handed to the function, `onProgress` / `signal` ride a plain
/// options object, and the returned value (a Promise) is awaited here.
fn upload_hook(id: u32) -> ui_core::ctx::UploadHook {
    use wasm_bindgen::JsCast;
    std::sync::Arc::new(move |file: web_sys::File, call: ui_core::ctx::UploadCall| {
        let done = call.done.clone();
        let Some(function) = UPLOAD_HOOKS.with(|t| t.borrow().get(&id).cloned()) else {
            done(Err(
                "fluxen: hooks.upload is not installed on this page".into()
            ));
            return std::sync::Arc::new(|| {}) as ui_core::ctx::UploadCancel;
        };
        let (abort_id, signal) = match web_sys::AbortController::new() {
            Ok(controller) => {
                let n = next_abort_id();
                let signal = controller.signal();
                ABORT_CONTROLLERS.with(|t| {
                    t.borrow_mut().insert(n, controller);
                });
                (Some(n), Some(signal))
            }
            Err(e) => {
                web_sys::console::warn_1(&JsValue::from_str(&format!(
                    "fluxen: hooks.upload could not build an AbortController: {e:?}"
                )));
                (None, None)
            }
        };
        let opts = js_sys::Object::new();
        if let Some(node_id) = call.id.as_deref() {
            let _ =
                js_sys::Reflect::set(&opts, &JsValue::from_str("id"), &JsValue::from_str(node_id));
        }
        if let Some(signal) = signal.as_ref() {
            let _ = js_sys::Reflect::set(&opts, &JsValue::from_str("signal"), signal.as_ref());
        }
        let progress_cb = call.progress.clone();
        let on_progress =
            Closure::<dyn FnMut(JsValue, JsValue)>::new(move |loaded: JsValue, total: JsValue| {
                let loaded = loaded.as_f64().unwrap_or(0.0).max(0.0).round() as u64;
                let total = total
                    .as_f64()
                    .filter(|t| *t > 0.0)
                    .map(|t| t.round() as u64);
                progress_cb(loaded, total);
            });
        let _ = js_sys::Reflect::set(
            &opts,
            &JsValue::from_str("onProgress"),
            on_progress.as_ref().unchecked_ref(),
        );
        let file_value: &JsValue = file.as_ref();
        let returned = match function.call2(&JsValue::NULL, file_value, opts.as_ref()) {
            Ok(value) => value,
            Err(e) => {
                if let Some(n) = abort_id {
                    ABORT_CONTROLLERS.with(|t| {
                        t.borrow_mut().remove(&n);
                    });
                }
                done(Err(js_message(&e)));
                return std::sync::Arc::new(|| {}) as ui_core::ctx::UploadCancel;
            }
        };
        let promise = js_sys::Promise::resolve(&returned);
        leptos::task::spawn_local(async move {
            let outcome = wasm_bindgen_futures::JsFuture::from(promise).await;
            if let Some(n) = abort_id {
                ABORT_CONTROLLERS.with(|t| {
                    t.borrow_mut().remove(&n);
                });
            }
            match outcome {
                Ok(value) => {
                    if value.is_undefined() || value.is_null() {
                        done(Ok(serde_json::Value::Null));
                    } else {
                        let parsed = serde_wasm_bindgen::from_value::<serde_json::Value>(value)
                            .map_err(|e| {
                                format!("fluxen: hooks.upload returned a non-JSON value: {e}")
                            });
                        done(parsed);
                    }
                }
                Err(e) => done(Err(js_message(&e))),
            }
            drop(on_progress);
        });
        if let Some(n) = abort_id {
            std::sync::Arc::new(move || {
                let controller = ABORT_CONTROLLERS.with(|t| t.borrow_mut().remove(&n));
                if let Some(controller) = controller {
                    controller.abort();
                }
            }) as ui_core::ctx::UploadCancel
        } else {
            std::sync::Arc::new(|| {}) as ui_core::ctx::UploadCancel
        }
    })
}

/// A JS error/throw as text for the field's error row.
fn js_message(e: &JsValue) -> String {
    use wasm_bindgen::JsCast;
    if let Some(err) = e.dyn_ref::<js_sys::Error>() {
        let message = String::from(err.message());
        if !message.is_empty() {
            return message;
        }
    }
    if let Some(text) = e.as_string() {
        return text;
    }
    format!("{e:?}")
}

/// One uplink rewriter: `None` leaves the payload, a value replaces it (ADR 0047 §5).
fn dest_rewriter(id: u32) -> ui_core::ctx::DestRewriter {
    use ui_core::ctx::DestRewrite;
    std::sync::Arc::new(move |dest: &str, data: serde_json::Value| {
        // Nothing to hand the host (unserializable, or no callback for this id): keep.
        let Ok(ok) = serde_wasm_bindgen::to_value(&data) else {
            return DestRewrite::Keep;
        };
        let Some(answered) = DEST_HOOKS.with(|table| {
            table
                .borrow()
                .get(&id)
                .map(|callback| callback.call2(&JsValue::NULL, &JsValue::from_str(dest), &ok))
        }) else {
            return DestRewrite::Keep;
        };
        match answered {
            // `undefined`/`null` mean "leave it"; a value replaces the payload.
            Ok(value) if !value.is_undefined() && !value.is_null() => {
                serde_wasm_bindgen::from_value(value)
                    .map(DestRewrite::Replace)
                    .unwrap_or(DestRewrite::Keep)
            }
            // It threw: refuse the frame (ADR 0047 §5). An un-rewritten payload is not a safe
            // fallback for a rewriter that redacts or authorizes — drop it, and say so.
            Err(e) => {
                web_sys::console::warn_1(&JsValue::from_str(&format!(
                    "fluxen: hooks.dests[{dest}] threw — the frame is dropped: {e:?}"
                )));
                DestRewrite::Drop
            }
            _ => DestRewrite::Keep,
        }
    })
}

#[wasm_bindgen]
pub fn mount(element: web_sys::Element, options: JsValue) -> Result<JsValue, JsValue> {
    let el = element
        .dyn_into::<web_sys::HtmlElement>()
        .map_err(|_| JsValue::from_str("fluxen: mount() needs an HTML element"))?;

    let mut opts = None;
    let mut hook = None;
    let mut slots: Vec<(String, u32)> = Vec::new();
    let mut dests: Vec<(String, u32)> = Vec::new();
    let mut create: Option<u32> = None;
    let mut open: Option<u32> = None;
    let mut close: Option<u32> = None;
    let mut upload: Option<u32> = None;
    let mut handshake: Option<u32> = None;
    let mut ping: Option<u32> = None;
    if !options.is_undefined() && !options.is_null() {
        // A hook is a live object, not data: take it off first, then deserialize the rest, so an unknown key
        // or a mis-shaped value is still a loud refusal.
        if let Ok(found) = js_sys::Reflect::get(&options, &JsValue::from_str("transport"))
            && !found.is_undefined()
            && !found.is_null()
        {
            hook = Some(found);
        }
        // `hooks` is live functions, taken off the same object for the same reason `transport` is: a
        // function is not data, so `Opts` never learns about it and `deny_unknown_fields` stays true.
        if let Ok(found) = js_sys::Reflect::get(&options, &JsValue::from_str("hooks"))
            && !found.is_undefined()
            && !found.is_null()
        {
            (slots, dests, create, open, close, upload, handshake, ping) = collect_hooks(&found)?;
        }
        // Deserialize a copy without that key: `deny_unknown_fields` is the rule, and a key set to
        // `undefined` is still a key — the caller's object is not ours to rewrite either.
        let source = js_sys::Object::from(options.clone());
        let rest = js_sys::Object::assign(&js_sys::Object::new(), &source);
        let _ = js_sys::Reflect::delete_property(&rest, &JsValue::from_str("transport"));
        let _ = js_sys::Reflect::delete_property(&rest, &JsValue::from_str("hooks"));
        opts =
            Some(serde_wasm_bindgen::from_value(rest.into()).map_err(|e| {
                JsValue::from_str(&format!("fluxen: mount(element, options): {e}"))
            })?);
    }

    boot(el, opts, hook, slots, dests, create, open, close, upload, handshake, ping)
        .map_err(|e| JsValue::from_str(&e))
}

/// What the returned handle is, for a page reading the generated `.d.ts`:
/// `{ send(event: string, data: unknown): void }`.

/// The ids a mount's hooks resolved to: slots, dests, then `create`/`open`/`close`/`upload`.
type HookIds = (
    Vec<(String, u32)>,
    Vec<(String, u32)>,
    Option<u32>,
    Option<u32>,
    Option<u32>,
    Option<u32>,
    Option<u32>,
    Option<u32>,
);

/// Read `hooks.slots` / `hooks.dests` off the mount options: keep the functions here, hand the context
/// their ids. A key that is present but not a function is a refusal, not a silent skip — the same rule
/// every other option follows.
fn collect_hooks(hooks: &JsValue) -> Result<HookIds, JsValue> {
    let mut slots: Vec<(String, u32)> = Vec::new();
    let mut dests: Vec<(String, u32)> = Vec::new();
    // `create` stands alone: the root replaced is not a slot, so it gets no name to match on.
    let mut create: Option<u32> = None;
    // `create`, `open` and `close` stand alone: none of them is a slot, so none carries a name.
    let named =
        |key: &str, table: &dyn Fn(u32, js_sys::Function)| -> Result<Option<u32>, JsValue> {
            let Ok(found) = js_sys::Reflect::get(hooks, &JsValue::from_str(key)) else {
                return Ok(None);
            };
            if found.is_undefined() || found.is_null() {
                return Ok(None);
            }
            let callback = found.dyn_into::<js_sys::Function>().map_err(|_| {
                JsValue::from_str(&format!("fluxen: hooks.{key} is not a function"))
            })?;
            let id = next_hook_id();
            table(id, callback);
            Ok(Some(id))
        };
    if let Some(id) = named("create", &|id, f| {
        CREATE_HOOKS.with(|t| {
            t.borrow_mut().insert(id, f);
        })
    })? {
        create = Some(id);
    }
    let open = named("open", &|id, f| {
        OPEN_HOOKS.with(|t| {
            t.borrow_mut().insert(id, f);
        })
    })?;
    let close = named("close", &|id, f| {
        CLOSE_HOOKS.with(|t| {
            t.borrow_mut().insert(id, f);
        })
    })?;
    let upload = named("upload", &|id, f| {
        UPLOAD_HOOKS.with(|t| {
            t.borrow_mut().insert(id, f);
        })
    })?;
    let handshake = named("handshake", &|id, f| {
        HANDSHAKE_HOOKS.with(|t| {
            t.borrow_mut().insert(id, f);
        })
    })?;
    let ping = named("ping", &|id, f| {
        PING_HOOKS.with(|t| {
            t.borrow_mut().insert(id, f);
        })
    })?;
    for (key, into) in [("slots", &mut slots), ("dests", &mut dests)] {
        let Ok(found) = js_sys::Reflect::get(hooks, &JsValue::from_str(key)) else {
            continue;
        };
        if found.is_undefined() || found.is_null() {
            continue;
        }
        let map = found
            .dyn_into::<js_sys::Object>()
            .map_err(|_| JsValue::from_str(&format!("fluxen: hooks.{key} must be an object")))?;
        for entry in js_sys::Object::entries(&map).iter() {
            let pair: js_sys::Array = entry.into();
            let name = pair.get(0).as_string().ok_or_else(|| {
                JsValue::from_str(&format!("fluxen: hooks.{key} needs string keys"))
            })?;
            let callback = pair.get(1).dyn_into::<js_sys::Function>().map_err(|_| {
                JsValue::from_str(&format!("fluxen: hooks.{key}[{name}] is not a function"))
            })?;
            let id = next_hook_id();
            if key == "slots" {
                SLOT_HOOKS.with(|table| {
                    table.borrow_mut().insert(id, callback);
                });
            } else {
                DEST_HOOKS.with(|table| {
                    table.borrow_mut().insert(id, callback);
                });
            }
            into.push((name, id));
        }
    }
    Ok((slots, dests, create, open, close, upload, handshake, ping))
}

/// One boot for both entrances: resolve, open the socket, mount the root, publish the uplink handle.
// The eight pieces are the host's four seams plus the address; a struct would only move them.
#[allow(clippy::too_many_arguments)]
fn boot(
    el: web_sys::HtmlElement,
    opts: Option<Opts>,
    hook_value: Option<JsValue>,
    slots: Vec<(String, u32)>,
    dests: Vec<(String, u32)>,
    create: Option<u32>,
    open: Option<u32>,
    close: Option<u32>,
    upload: Option<u32>,
    handshake: Option<u32>,
    ping: Option<u32>,
) -> Result<JsValue, String> {
    // Mounting is a page-level operation; every step can fail (not in a browser, WS won't connect); these are
    // states the caller must surface, so they go through Result, no panic.
    let win = web_sys::window().ok_or("mount() outside a browser (no window)")?;
    let doc = win.document().ok_or("no document")?;
    let loc = doc.location().ok_or("no document.location")?;

    let boot = Boot::resolve(opts.as_ref())?;

    let host = match &boot.host {
        Some(h) => h.clone(),
        None => loc.host().map_err(|_| "document.location has no host")?,
    };
    let codec_str = match boot.codec {
        CodecType::Json => "json",
        CodecType::Acc => "acc",
    };
    // THE ADDRESS IS THE HOST'S (ADR-0046). We do not look at `document.location`: the host read
    // whatever it had to read (a token in storage, a query parameter, nothing) and handed us the
    // parts. All we do here is join them, escaped, in a fixed order.
    // A token is nothing special here: it is one more query parameter, put there by whoever knows the
    // session (ADR-0046). The boot has no field for it, and no branch for it.
    // The scheme follows the page protocol: an https page gets wss, or the browser blocks the
    // mixed-content socket and the page never connects. The parts are the host's, escaped here.
    let secure = loc
        .protocol()
        .map_err(|_| "document.location has no protocol")?
        == "https:";
    let query: Vec<(String, String)> = boot
        .query
        .iter()
        .map(|(k, v)| (encode(k), encode(v)))
        .collect();
    let url = settings::ws_url(&host, &boot.path, codec_str, &query, secure);
    let codec = ActiveCodec::new(boot.codec);

    // Three modes, decided here and never later (ADR 0040 §3, ADR 0044 §3, ADR 0045 §2):
    //   * the page passed a hook to `mount`, or installed `window.fluxenTransport` → use it (it owns its
    //     socket and its retries);
    //   * otherwise our own live socket → heartbeat + reconnect with backoff;
    //   * a hook that is present but malformed is an error, not a silent fallback.
    let hooked = match hook_value {
        Some(v) => Some(hook::wrap(v)?),
        None => hook::from_window()?,
    };
    // The uplink handle exists as soon as `Ctx` does, but the socket's lifecycle closure is built before
    // that; the cell bridges the gap so `open` is handed this instance's handle and no window global.
    let handle_cell: std::rc::Rc<std::cell::RefCell<Option<JsValue>>> = Default::default();
    let transport: std::rc::Rc<dyn transport::Transport> = match hooked {
        Some(hooked) => {
            if boot.policy_said {
                // A knob that silently does nothing is the defect this file keeps refusing: the hook owns
                // the socket, so the policy of ours it would have tuned is not in play.
                web_sys::console::warn_1(&JsValue::from_str(
                    "fluxen: the transport policy configures the built-in socket; with a hook installed it does nothing — set the heartbeat in the hook",
                ));
            }
            hooked
        }
        None => {
            let live = transport_ws::LiveWs::new(&url, codec.clone(), boot.policy)?;
            if let Some(id) = handshake {
                live.on_handshake(std::rc::Rc::new(move || handshake_payload(id)));
            }
            if let Some(id) = ping {
                live.on_ping(std::rc::Rc::new(move || ping_payload(id)));
            }
            if open.is_some() || close.is_some() {
                live.on_lifecycle(lifecycle(open, close, handle_cell.clone()));
            }
            std::rc::Rc::new(live)
        }
    };

    // The UnmountHandle returned by mount_to unmounts the view when dropped — `let _ =` tears the UI down as soon as it mounts
    // (the symptom is exactly "ws works but the UI is blank"). It must be forgotten to live for the whole app lifetime.
    // The instance's root, kept before `mount_to` consumes the element: the config mirror and the pen write
    // their attributes and custom properties here, not on the document (docs/why-not-json-render.md §5).
    let region = el.clone();
    let cell = handle_cell.clone();
    leptos::mount::mount_to(el, move || {
        // Must be assembled inside the Leptos runtime: `Ctx::new` uses Executor::spawn_local, and calling
        // it before mount_to panics ("before a global executor was initialized").
        let mut ctx = Ctx::new(transport, codec);
        // The host's seams, registered before the first frame can be consumed (ADR 0047). The names
        // are the page's; the closures hold only ids, so nothing here is a JS type in `Ctx`.
        for (name, id) in slots {
            ctx.hooks.slots.push((name, slot_observer(id)));
        }
        for (name, id) in dests {
            ctx.hooks.dests.push((name, dest_rewriter(id)));
        }
        if let Some(id) = create {
            ctx.hooks.create = Some(create_observer(id));
        }
        if let Some(id) = upload {
            ctx.hooks.upload = Some(upload_hook(id));
        }
        ctx.set_config_slot(boot.config.clone());
        // Mirror options onto THIS instance's root (ADR 0038 §3 as amended by docs/why-not-json-render.md §5): `skin` is sent down
        // when the producer builds the page, and CSS looks at `[data-<name>]` in the region's subtree. One line of
        // assembly; a host swapping the boot does the same one line, with its own element.
        ctx.mirror_config(region.clone().unchecked_into());
        // The skin's scrollbar is a drawing, and a drawing is not a config attribute: the pen keeps its own
        // custom properties in step with `sketch` (ui_core's `rough`). One line here; a host that writes its own
        // boot calls the same function, or leaves it out and gets the stylesheet's flat fallback.
        ui_core::rough::watch_skin(&ctx, region.clone().unchecked_into());
        ui_core::hover::watch_pointer(&region);
        *cell.borrow_mut() = Some(page_handle(ctx.clone()));
        // Reactive root: rebuilt only when the layout changes
        move || {
            let layout = ctx.layout.get();
            ui_core::render::dispatch(&layout, &ctx)
        }
    })
    .forget();
    Ok(handle_cell.borrow().clone().unwrap_or(JsValue::NULL))
}

/// One address component, escaped the way a query string wants it.
fn encode(text: &str) -> String {
    js_sys::encode_uri_component(text)
        .as_string()
        .unwrap_or_else(|| text.to_owned())
}

/// A mount failure is a state the page must surface: the log *and* the element we were going to mount into.
/// A blank page plus a devtools line is how a configuration mistake gets read as a renderer bug.
fn report(message: &str) {
    tracing::error!("fluxen: mount failed: {message}");
    web_sys::console::error_1(&JsValue::from_str(message));
    if let Some(doc) = web_sys::window().and_then(|w| w.document())
        && let Ok(Some(el)) = doc.query_selector("#fluxen")
    {
        el.set_text_content(Some(message));
    }
}

/// This instance's uplink handle: `{ send(event, data) }`, handed back by `mount` and passed to the
/// `open` hook.
///
/// It is the same leg the canvas module gets as `host.send` — both land on `Ctx::send`, and an instance
/// has exactly one uplink. It is returned rather than published on `window` (docs/why-not-json-render.md §5): a page may
/// mount several regions, each on its own backend, and a page-wide handle silently belonged to whichever
/// mount ran last. `hello`/`nav` are the page's own conversation — the page holds the handle it was given.
///
/// Calls made while the connection is still opening are not lost: `emit` is a future, and gloo's `Sink::poll_ready`
/// suspends while `readyState == 0` and wakes on `open`, so all this does is spawn.
fn page_handle(ctx: Ctx) -> JsValue {
    let send = Closure::<dyn FnMut(JsValue, JsValue)>::new(move |name: JsValue, data: JsValue| {
        let Some(name) = name.as_string() else {
            web_sys::console::warn_1(&JsValue::from_str(
                "fluxen.send: event name must be a string",
            ));
            return;
        };
        // `Outflow.data` is a serde_json::Value while the page hands over an arbitrary JS value:
        // unserializable values like undefined become null, so they never turn into a bogus frame.
        let data = js_sys::JSON::stringify(&data)
            .ok()
            .and_then(|text| serde_json::from_str(&String::from(text)).ok())
            .unwrap_or(Value::Null);
        let ctx = ctx.clone();
        leptos::task::spawn_local(async move {
            ctx.send(name, None, data).await;
        });
    });

    let handle = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &handle,
        &JsValue::from_str("send"),
        send.as_ref().unchecked_ref(),
    );
    // Live until the page unloads: reclaiming it would pull the handle away (same reasoning as mount's forget).
    send.forget();
    handle.into()
}
