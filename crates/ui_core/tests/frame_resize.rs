//! ADR 0113: browser-local frame edge resize and the picker notch rank metrics.

const COMPONENT: &str = include_str!("../../../assets/component.css");

#[test]
fn frame_resize_handles_are_present_for_every_edge() {
    for needle in [
        ".frame-resize-handle {",
        ".frame-resize-handle.edge-top {",
        ".frame-resize-handle.edge-bottom {",
        ".frame-resize-handle.edge-left {",
        ".frame-resize-handle.edge-right {",
        "cursor: ns-resize;",
        "cursor: ew-resize;",
        "touch-action: none;",
        ".frame:has(> .frame-resize-handle) {",
    ] {
        assert!(COMPONENT.contains(needle), "component.css lost `{needle}`");
    }
}

#[test]
fn rank_picker_notches_use_the_13px_mark_and_8px_value() {
    for needle in [
        "--notch-size: 13px;",
        "--notch-value: 8px;",
        "width: var(--notch-size);",
        "height: var(--notch-size);",
        "font-size: var(--notch-value);",
        "color: var(--bg);",
        "text-shadow: 0 0 1px var(--tint), 0 0 2px var(--tint);",
    ] {
        assert!(COMPONENT.contains(needle), "component.css lost `{needle}`");
    }
}
