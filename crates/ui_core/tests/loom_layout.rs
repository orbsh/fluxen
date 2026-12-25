//! Loom default sizing: the wrapper stays in the DOM for its component marker and id, but as a
//! flex item it is content-sized (`0 0 auto`), with `grow` as the opt-in to take free space.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

const TRAIT: &str = include_str!("../../../assets/trait.css");
const COMPONENT: &str = include_str!("../../../assets/component.css");

#[test]
fn loom_defaults_to_content_size_and_grow_is_opt_in() {
    assert!(
        COMPONENT.contains(":where(.case) {\n        flex: 0 0 auto;"),
        "component.css must give the loom root its content-sized default"
    );
    assert!(
        TRAIT.contains(
            "&.grow,\n        & > ._grow {\n            flex-grow: 1;"
        ),
        "trait.css must offer the grow opt-in"
    );
    let nogrow = TRAIT.find("&.nogrow").expect("nogrow trait");
    let grow = TRAIT.find("&.grow").expect("grow trait");
    assert!(grow > nogrow, "grow must come after nogrow so it wins when both appear");
}
