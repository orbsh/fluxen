//! Browser-harness behaviour: what a host build cannot see — a field's DOM, and a click a locked loom must
//! refuse. Browser-only by construction; the host build (`cargo test`) compiles it away.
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
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use transport::Transport;
use ui_core::ctx::{Ctx, Hooks, LeptosTransport};
use ui_core::hooks::{Field, LoomState};
use ui_core::widgets::{input_, picker_};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

/// A transport the widgets never actually use in these tests: they only read their slots.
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

fn test_ctx(loom: Option<Arc<LoomState>>) -> Ctx {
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
        loom,
        hooks: Hooks::default(),
        tmpl: Default::default(),
        op_tmpl: Default::default(),
        pending: RwSignal::new(HashMap::new()),
    }
}

/// Mount a view built *inside* the closure: `mount_to` initialises the executor first, and a widget creates its
/// Effects while it is built, so building the view before `mount_to` spawns before there is an executor.
fn mount(make: impl FnOnce() -> AnyView + 'static) -> web_sys::HtmlElement {
    let doc = web_sys::window().unwrap().document().unwrap();
    let container: web_sys::HtmlElement = doc.create_element("div").unwrap().dyn_into().unwrap();
    doc.body().unwrap().append_child(&container).unwrap();
    // The handle owns the view: dropping it unmounts. A test keeps the page alive, so it is forgotten.
    std::mem::forget(leptos::mount::mount_to(container.clone(), make));
    container
}

fn slot_node(default: &str) -> Arc<Accrete> {
    Arc::new(
        serde_json::from_value(json!({ "type": "text", "slot": { "value": { "default": default } } }))
            .unwrap(),
    )
}

/// The first element whose text is exactly `text`. Rows carry no class of their own, and web-sys here has
/// no `query_selector_all` feature, so the tree is walked by child nodes.
fn find_by_text(root: &web_sys::Node, text: &str) -> Option<web_sys::HtmlElement> {
    let mut cur = root.first_child();
    while let Some(node) = cur {
        if let Ok(el) = node.clone().dyn_into::<web_sys::HtmlElement>() {
            if el.text_content().as_deref() == Some(text) {
                return Some(el);
            }
            if let Some(found) = find_by_text(&node, text) {
                return Some(found);
            }
        }
        cur = node.next_sibling();
    }
    None
}

#[wasm_bindgen_test]
async fn an_untagged_input_follows_the_slot_it_names() {
    let owner = Owner::new();
    owner.set();
    let ctx = test_ctx(None);
    ctx.slot_for_data("notice").set(Some(slot_node("hello")));

    let Accrete::input(node) = serde_json::from_value(json!({
        "type": "input",
        "slot": { "value": { "name": "notice" } }
    }))
    .unwrap() else {
        panic!("expected an input")
    };
    let view_ctx = ctx.clone();
    let container = mount(move || input_(node, &view_ctx));
    leptos::task::tick().await;

    let found = container.query_selector("input").unwrap();
    assert!(
        found.is_some(),
        "the field rendered an input; html = {}",
        container.inner_html()
    );
    let el: web_sys::HtmlInputElement = found.unwrap().dyn_into().unwrap();
    assert_eq!(
        el.value(),
        "hello",
        "an untagged field is a display of its slot, not of its literal"
    );

    ctx.slot_for_data("notice").set(Some(slot_node("world")));
    leptos::task::tick().await;
    assert_eq!(
        el.value(),
        "world",
        "and it follows the slot after the first read"
    );
}

#[wasm_bindgen_test]
async fn a_locked_loom_refuses_a_picker_row_click() {
    let owner = Owner::new();
    owner.set();
    let sig = RwSignal::new(serde_json::Value::Null);
    let loom = Arc::new(LoomState {
        fields: vec![Field::new(
            "choice".to_owned(),
            sig,
            serde_json::Value::Null,
        )],
        modes: Default::default(),
        enter_modifier: None,
        reset: Default::default(),
        sends: Some(0),
        remaining: RwSignal::new(0),
        children: StoredValue::new(Vec::new()),
        sink: None,
        id: None,
        parent: None,
        mirror: None,
        key: None,
        source: None,
        flatten: false,
        pulled: false,
        busy: RwSignal::new(0),
    });
    let ctx = test_ctx(Some(loom));

    let options: Vec<Arc<Accrete>> = ["a", "b"]
        .iter()
        .map(|id| {
            Arc::new(
                serde_json::from_value(json!({
                    "type": "text",
                    "id": id,
                    "slot": { "value": { "default": id } }
                }))
                .unwrap(),
            )
        })
        .collect();
    ctx.slot_for_list("nav").set(ui_core::ListState {
        rows: Arc::new(options),
        cast: true,
        cast_rows: 0,
    });

    // Rows come from the picker's primary `source` slot (the renderer reads `list[source.slot]`), so the
    // rows and the value share one name here — the test only needs the rows.
    let Accrete::picker(node) = serde_json::from_value(json!({
        "type": "picker",
        "tag": "choice",
        "slot": { "value": { "name": "nav", "default": "" } }
    }))
    .unwrap() else {
        panic!("expected a picker")
    };
    let view_ctx = ctx.clone();
    let container = mount(move || picker_(node, &view_ctx));
    leptos::task::tick().await;

    let row = find_by_text(container.as_ref(), "a")
        .unwrap_or_else(|| panic!("row a rendered; html = {}", container.inner_html()));
    row.click();
    leptos::task::tick().await;

    assert_eq!(
        sig.get(),
        serde_json::Value::Null,
        "a spent loom refuses the click instead of silently packing it"
    );
}
