//! Loom default sizing: the wrapper stays in the DOM for its component marker and id, but as a
//! flex item it is content-sized (`0 0 auto`), with `grow` as the opt-in to take free space.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

const TRAIT: &str = include_str!("../../../assets/trait.css");
const COMPONENT: &str = include_str!("../../../assets/component.css");

#[test]
fn loom_defaults_to_content_size_and_grow_is_opt_in() {
    assert!(
        COMPONENT.contains(":where(.loom) {\n        flex: 0 0 auto;\n        min-width: 0;"),
        "component.css must give the loom root a shrinkable content-sized default"
    );
    assert!(
        COMPONENT.contains(":where(.loom) > .input > input:not(")
            && COMPONENT.contains("flex: 1 1 0;\n        width: 0;\n        min-width: 0;"),
        "a direct field in a loom must flex and shrink; a button keeps its size"
    );
    assert!(
        COMPONENT.contains(":where(.loom) > .button {\n        flex: 0 0 auto;"),
        "loom buttons must not shrink"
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
    assert!(
        COMPONENT.contains(".loom.chips {")
            && COMPONENT.contains(".loom.chips.round {")
            && COMPONENT.contains(".loom.chips > .loom-removable > .chips,"),
        "component.css must carry the compact chips shell, its inner capsule and its round modifier"
    );
    assert!(
        COMPONENT.contains("& .picker-caret {"),
        "the picker submenu caret must be flat menu chrome"
    );
    assert!(
        COMPONENT.contains(":where(.input-box, .loom):has(> .stack)")
            && COMPONENT.contains(":where(.input-box, .loom) > .stack > .stack-actions")
            && COMPONENT.contains(
                ":where(.loom) > .stack:has(textarea[data-multiline=\"true\"])"
            ),
        "a shaped loom is a stack container too: the trait must cover input boxes and looms"
    );
}
