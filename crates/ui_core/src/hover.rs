//! Pointer origin for hover traits.
//!
//! `is-hover-wash` and `is-hover-line` draw their animation from the pointer entry point. CSS
//! cannot read a pointer position, so this module keeps two custom properties (`--hover-x` /
//! `--hover-y`) on the hover-trait elements as the pointer crosses them. The stylesheet owns the
//! visual contract and the 50% 50% fallback; this is only the runtime half.

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

const HOVER_TRAITS: &str = ".is-hover-wash, .is-hover-line";

/// Install one delegated listener pair on this region's root. Hosts that write their own boot call
/// this once beside `rough::watch_skin`; the stylesheet still works from the centre without it.
pub fn watch_pointer(root: &web_sys::HtmlElement) {
    let on_over =
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(|event: web_sys::PointerEvent| {
            set_origin(&event);
        });
    let on_down =
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(|event: web_sys::PointerEvent| {
            set_origin(&event);
        });
    let _ = root.add_event_listener_with_callback("pointerover", on_over.as_ref().unchecked_ref());
    let _ = root.add_event_listener_with_callback("pointerdown", on_down.as_ref().unchecked_ref());
    // The root lives for the whole mount; keeping the closures alive is the listener lifetime.
    on_over.forget();
    on_down.forget();
}

fn set_origin(event: &web_sys::PointerEvent) {
    let Some(target) = event.target() else {
        return;
    };
    let Ok(target) = target.dyn_into::<web_sys::Element>() else {
        return;
    };
    let Ok(hit) = target.closest(HOVER_TRAITS) else {
        return;
    };
    let Some(hit) = hit else {
        return;
    };
    let rect = hit.get_bounding_client_rect();
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let Ok(el) = hit.dyn_into::<web_sys::HtmlElement>() else {
        return;
    };
    let x = (event.client_x() as f64 - rect.left()).clamp(0.0, rect.width());
    let y = (event.client_y() as f64 - rect.top()).clamp(0.0, rect.height());
    let style = el.style();
    style.set_property("--hover-x", &format!("{x:.1}px")).ok();
    style.set_property("--hover-y", &format!("{y:.1}px")).ok();
}
