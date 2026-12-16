//! The link hover traits live in `core.css` and compose by class: the wash is a radial gradient
//! computed from `currentColor`, the lines are four edge bits grown through `background-size`.

const CORE: &str = include_str!("../../../assets/core.css");

#[test]
fn hover_traits_exist_as_independent_effects() {
    for needle in [
        ".is-hover-wash {",
        ".is-hover-line {",
        "--hover-line-color: currentColor;",
        "--hover-line-color: var(--tone);",
        "transition: opacity 180ms ease;",
        "transition: background-size 180ms ease;",
        "&.edge-all {",
        "&.edge-top {",
        "&.edge-right {",
        "&.edge-bottom {",
        "&.edge-left {",
    ] {
        assert!(CORE.contains(needle), "core.css lost `{needle}`");
    }
}

#[test]
fn a_hover_trait_replaces_the_link_underline() {
    assert!(
        CORE.contains("&:is(.is-hover-wash, .is-hover-line):hover"),
        "the link needs the underline opt-out for both hover traits"
    );
    assert!(
        CORE.contains("text-decoration: none;"),
        "the underline opt-out must turn text-decoration off"
    );
}
