//! Picker row interaction states live on the `.picker-row` wrapper so row templates can style the
//! outer surface and products do not have to clear inner washes or add their own rounding.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

const COMPONENT: &str = include_str!("../../../assets/component.css");

#[test]
fn picker_row_hover_and_active_states_live_on_the_row_wrapper() {
    assert!(
        COMPONENT.contains(
            "& .picker-row {\n            cursor: pointer;\n            transition: all 0.3s ease-in-out 0s;\n            border-radius: var(--round);\n\n            &:hover {\n                background-color: var(--wash);\n            }\n        }"
        ),
        "hover wash and rounding belong to the row wrapper: {COMPONENT}"
    );
    assert!(
        COMPONENT.contains(
            "& .picker-row.active {\n            background-color: var(--wash);\n            box-shadow: inset 0 0 0 2px color-mix(in oklab, var(--primary) 55%, transparent);\n            border-radius: var(--round);\n        }"
        ),
        "active style belongs to the row wrapper: {COMPONENT}"
    );
}
