//! Does the host call `unmount(cid)` when the layout replaces it? ADR 0012/0007 say a module owns its
//! context until `unmount`, and PLAN records the opposite as measured (2026-10-23: a rebuilt host never
//! reaches `unmount`). This is the test that decides which is true.
//!
//! The module is a Blob URL (an ES module the page can import) that counts its four contract calls on
//! `window.__fx`, so the host's behaviour is read from JS state rather than guessed from the DOM.
#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::Accrete;
use content::codec::ActiveCodec;
use leptos::prelude::*;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use transport::Transport;
use ui_core::components::addon::addon_;
use ui_core::ctx::{Ctx, Hooks, LeptosTransport};
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen_test::wasm_bindgen_test;

wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

/// A transport the host never uses here: the canvas only reads its payload slot.
#[derive(Clone, Copy)]
struct Silent;

impl Transport for Silent {
    fn emit(&self, _: Vec<u8>) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>> {
        Box::pin(async {})
    }
    fn on(&self) -> futures::stream::LocalBoxStream<'static, Vec<u8>> {
        Box::pin(futures::stream::empty())
    }
}

fn test_ctx() -> Ctx {
    Ctx {
        transport: LeptosTransport {
            inner: send_wrapper::SendWrapper::new(Rc::new(Silent)),
            frame: RwSignal::new(Vec::new()),
        },
        codec: ActiveCodec::Json,
        layout: RwSignal::new(serde_json::from_value(json!({ "type": "text" })).unwrap()),
        data: RwSignal::new(HashMap::new()),
        list: RwSignal::new(HashMap::new()),
        vals: RwSignal::new(HashMap::new()),
        config: RwSignal::new(None),
        drag: RwSignal::new(None),
        owner: Owner::current().expect("a reactive owner"),
        loom: None,
        hooks: Hooks::default(),
        tmpl: Default::default(),
        op_tmpl: Default::default(),
        pending: RwSignal::new(HashMap::new()),
    }
}

/// The view is built inside the closure: `mount_to` initialises the executor first.
fn mount(make: impl FnOnce() -> AnyView + 'static) -> web_sys::HtmlElement {
    let doc = web_sys::window().unwrap().document().unwrap();
    let container: web_sys::HtmlElement = doc.create_element("div").unwrap().dyn_into().unwrap();
    doc.body().unwrap().append_child(&container).unwrap();
    std::mem::forget(leptos::mount::mount_to(container.clone(), make));
    container
}

fn window() -> web_sys::Window {
    web_sys::window().unwrap()
}

/// Install the counting module and return the URL the canvas node points at.
fn counting_module() -> String {
    let src = r#"
window.__fx = { mount: 0, update: 0, apply: 0, resize: 0, unmount: 0, mounted: [], unmounted: [] };
export function mount(el, data, host, options) {
  window.__fx.mount += 1;
  const cid = window.__fx.mount;
  window.__fx.mounted.push(cid);
  el.setAttribute('data-test-module', String(cid));
  return cid;
}
export function update(cid, data) { window.__fx.update += 1; }
export function apply(cid, data) { window.__fx.apply += 1; }
export function resize(cid, w, h) { window.__fx.resize += 1; }
export function unmount(cid) { window.__fx.unmount += 1; window.__fx.unmounted.push(cid); }
"#;
    let setup = format!(
        "window.__fxurl = URL.createObjectURL(new Blob([{}], {{type: 'text/javascript'}}));",
        js_sys::JSON::stringify(&JsValue::from_str(src)).unwrap()
    );
    js_sys::eval(&setup).unwrap();
    let url = js_sys::Reflect::get(&window().into(), &JsValue::from_str("__fxurl")).unwrap();
    url.as_string().expect("a blob url")
}

fn counter(name: &str) -> f64 {
    let fx = js_sys::Reflect::get(&window().into(), &JsValue::from_str("__fx")).unwrap();
    js_sys::Reflect::get(&fx, &JsValue::from_str(name))
        .unwrap()
        .as_f64()
        .unwrap_or(-1.0)
}

fn mounted_ids() -> Vec<f64> {
    let fx = js_sys::Reflect::get(&window().into(), &JsValue::from_str("__fx")).unwrap();
    let list = js_sys::Reflect::get(&fx, &JsValue::from_str("unmounted")).unwrap();
    js_sys::Array::from(&list)
        .iter()
        .map(|v| v.as_f64().unwrap_or(-1.0))
        .collect()
}

async fn settle(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(resolve.unchecked_ref(), ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
}

/// An addon whose payload is an inline default (non-empty), so ADR 0012's "empty payload = no import"
/// never enters: the mount is expected on the first Effect run.
fn addon_node(url: &str) -> accrete::Addon {
    let parsed: Accrete = serde_json::from_value(json!({
        "type": "addon",
        "url": url,
        "data": { "default": { "spec": 1 } }
    }))
    .unwrap();
    let Accrete::addon(node) = parsed else {
        panic!("expected an addon node");
    };
    node
}

#[wasm_bindgen_test]
async fn the_host_unmounts_a_module_whose_layout_was_replaced() {
    let url = counting_module();
    let node = addon_node(&url);
    let flip = RwSignal::new(0);

    mount(move || {
        let ctx = test_ctx();
        let inner = {
            let ctx = ctx.clone();
            let node = node.clone();
            move || {
                if flip.get() == 0 {
                    addon_(node.clone(), &ctx, "cv".to_string()).into_any()
                } else {
                    leptos::html::p().child("replaced").into_any()
                }
            }
        };
        leptos::html::div().child(inner).into_any()
    });

    settle(250).await;
    assert_eq!(counter("mount"), 1.0, "the canvas mounted once");

    // Replace the node: the branch that owned the host is disposed, and its cleanup is the only thing
    // that can tell the module to release its context.
    flip.set(1);
    settle(250).await;

    assert_eq!(
        counter("unmount"),
        1.0,
        "a replaced host must call unmount(cid); mounts were {:?}, unmounted {:?}",
        counter("mount"),
        mounted_ids()
    );
    assert_eq!(
        mounted_ids(),
        vec![1.0],
        "the unmount names the instance that mounted"
    );
}

#[wasm_bindgen_test]
async fn the_host_applies_only_update_rows() {
    let url = counting_module();
    let parsed: Accrete = serde_json::from_value(json!({
        "type": "addon",
        "url": url,
        "slot": { "data": { "default": { "spec": 1 } }, "updates": { "name": "chart_updates" } }
    }))
    .unwrap();
    let Accrete::addon(node) = parsed else {
        panic!("expected an addon node");
    };
    let ctx_slot: Rc<RefCell<Option<Ctx>>> = Rc::new(RefCell::new(None));
    let ctx_for_mount = Rc::clone(&ctx_slot);

    mount(move || {
        let ctx = test_ctx();
        *ctx_for_mount.borrow_mut() = Some(ctx.clone());
        addon_(node.clone(), &ctx, "cv".to_string()).into_any()
    });
    settle(250).await;
    assert_eq!(counter("mount"), 1.0);

    let ctx = ctx_slot.borrow().clone().expect("the test context");
    let row: Accrete = serde_json::from_value(json!({
        "type": "frame",
        "id": "u1",
        "slot": { "value": { "default": { "data": [{ "day": "09-18" }] } } }
    }))
    .unwrap();
    ctx.slot_for_list("chart_updates").set(ui_core::ListState {
        rows: std::sync::Arc::new(vec![std::sync::Arc::new(row)]),
        cast: true,
        cast_rows: 0,
    });
    settle(250).await;
    assert_eq!(
        counter("apply"),
        1.0,
        "one appended update row must become one incremental apply"
    );
}
