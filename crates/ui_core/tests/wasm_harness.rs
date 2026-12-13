//! Browser-harness probe for ui_core: proves the headless wasm test path runs, and
//! that a Leptos view can be mounted into a container and read back from the DOM.
//! Browser-only by construction; the host build (`cargo test`) compiles it away.
#![cfg(target_arch = "wasm32")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;
wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn the_browser_harness_runs() {
    assert!(
        web_sys::window().is_some(),
        "a browser context exists (headless chrome via chromedriver)"
    );
}

#[wasm_bindgen_test]
fn leptos_mounts_a_view_into_a_container() {
    let doc = web_sys::window().unwrap().document().unwrap();
    let container: web_sys::HtmlElement = doc.create_element("div").unwrap().dyn_into().unwrap();
    doc.body().unwrap().append_child(&container).unwrap();

    let _handle = leptos::mount::mount_to(container.clone(), || {
        leptos::html::p().attr("id", "probe").child("mounted")
    });

    let html = container.inner_html();
    assert!(html.contains("mounted"), "the view rendered: {html}");
}
