//! Top-layer helpers shared by floating cells (panels and folded pickers).
//!
//! A floating cell draws in the top layer (the Popover API), not in the page's stacking order:
//! an ancestor that carries `translate`/`transform` (`.tiles > *` does) makes a stacking context
//! and a fixed containing block, so a float with a z-index still paints under the following
//! siblings and a `position: fixed` scrim is sized to that ancestor instead of the viewport.
//! `popover="manual"` plus `showPopover()` puts the element above every stacking context; a
//! per-instance `anchor-name` lets CSS anchor positioning attach it to its trigger.

use std::cell::Cell;

thread_local! {
    static NEXT_ANCHOR: Cell<u64> = const { Cell::new(1) };
}

/// A document-unique anchor name with a component prefix (`--fx-panel-1`, `--fx-picker-4`).
/// Monotonic and renderer-internal — never on the wire.
pub fn next_anchor_name(prefix: &str) -> String {
    NEXT_ANCHOR.with(|n| {
        let id = n.get();
        n.set(id + 1);
        format!("--fx-{prefix}-{id}")
    })
}

/// Show an element in the top layer. Idempotent: an element already open is left alone.
pub fn top_layer_show(el: &web_sys::HtmlElement) {
    if el.matches(":popover-open").unwrap_or(false) {
        return;
    }
    if let Err(err) = el.show_popover() {
        tracing::warn!("top layer: showPopover failed: {err:?}");
    }
}

/// Hide an element from the top layer. Idempotent and safe for an element already detached.
pub fn top_layer_hide(el: &web_sys::HtmlElement) {
    if !el.matches(":popover-open").unwrap_or(false) {
        return;
    }
    if let Err(err) = el.hide_popover() {
        tracing::warn!("top layer: hidePopover failed: {err:?}");
    }
}
