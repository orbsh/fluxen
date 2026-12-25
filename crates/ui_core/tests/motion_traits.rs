//! Motion traits (ADR 0076): tokens tune duration/easing, each trait owns its property, and the
//! reduced-motion media query is present for every one.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

const TRAIT: &str = include_str!("../../../assets/trait.css");
const COMPONENT: &str = include_str!("../../../assets/component.css");

fn in_sheets(needle: &str) -> bool {
    TRAIT.contains(needle) || COMPONENT.contains(needle)
}

#[test]
fn motion_tokens_and_traits_exist() {
    for needle in [
        "--motion-duration: 180ms;",
        "--motion-easing: ease;",
        "--motion-fast: calc(var(--motion-duration) * 0.5);",
        "--motion-slow: calc(var(--motion-duration) * 2);",
        "--hover-duration: var(--motion-duration);",
        "--hover-easing: var(--motion-easing);",
        "--fade-duration: var(--motion-duration);",
        "--fade-easing: var(--motion-easing);",
        "--pill-duration: var(--motion-duration);",
        "--pill-easing: var(--motion-easing);",
        "--lift-distance: 2px;",
        "--lift-duration: var(--motion-duration);",
        "--lift-easing: var(--motion-easing);",
        "--press-scale: 0.97;",
        "--press-duration: var(--motion-fast);",
        "--press-easing: var(--motion-easing);",
        "--shimmer-duration: calc(var(--motion-duration) * 8);",
        "--pulse-duration: calc(var(--motion-duration) * 10);",
        "--frame-fade-duration: 600ms;",
        "--frame-fade-easing: ease;",
        "--fade-in-out-color: oklch(from var(--bg) calc(l + (0.5 - l) * 0.22) calc(c * 2) h);",
        "animation-duration: var(--frame-fade-duration);",
        "animation-timing-function: var(--frame-fade-easing);",
        ".is-hover-lift {",
        ".is-press {",
        ".is-shimmer {",
        ".is-pulse {",
        "translate: 0 calc(-1 * var(--lift-distance));",
        "scale: var(--press-scale);",
        "@keyframes fx-shimmer {",
        "@keyframes fx-pulse {",
        ".glyph {",
        "&.breathe {",
        "&.blink {",
        "&.spin {",
        "@keyframes glyph-breathe {",
        "@keyframes glyph-blink {",
        "@keyframes glyph-spin {",
        "animation: glyph-breathe 1.6s ease-in-out infinite;",
        "animation: glyph-blink 1s steps(1, end) infinite;",
        "animation: glyph-spin 1.4s linear infinite;",
    ] {
        assert!(in_sheets(needle), "trait.css and component.css lost `{needle}`");
    }
}

#[test]
fn motion_composition_and_reduced_motion_are_present() {
    // One transition list carries fade's colours plus translate/scale; a per-trait shorthand would
    // overwrite another trait's transition by source order.
    let shared = TRAIT
        .find("translate var(--lift-duration, 0ms) var(--lift-easing, linear)")
        .expect("shared transition lacks translate");
    let scale = TRAIT
        .find("scale var(--press-duration, 0ms) var(--press-easing, linear)")
        .expect("shared transition lacks scale");
    assert!(shared < scale);
    assert!(
        TRAIT.contains("--lift-distance: 0px;"),
        "reduced motion must stop the lift"
    );
    assert!(
        TRAIT.contains("--press-scale: 1;"),
        "reduced motion must stop the press scale"
    );
    assert!(
        TRAIT.contains("animation: none;"),
        "reduced motion must stop the looping states"
    );
}
