//! Browser-harness probe: proves the headless wasm test path actually runs before
//! the render tests depend on it. Browser-only by construction; the host build
//! (`cargo test`) compiles it away.
#![cfg(target_arch = "wasm32")]

use wasm_bindgen_test::wasm_bindgen_test;
wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn the_browser_harness_runs() {
    assert!(
        web_sys::window().is_some(),
        "a browser context exists (headless chrome via chromedriver)"
    );
}
