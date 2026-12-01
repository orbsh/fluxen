//! `Step` is an untagged enum with exactly two answers (ADR 0031 §4). A frame that
//! names both, or names a third key, is a frame error — not a silent pick of `Timer`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::Step;
use serde_json::json;

#[test]
fn a_step_that_names_both_timer_and_slot_is_refused() {
    assert!(
        serde_json::from_value::<Step>(json!({ "timer": 4000, "slot": "page" })).is_err(),
        "naming both timer and slot must be an error, not a silent Timer"
    );
}

#[test]
fn an_unknown_step_key_is_refused() {
    assert!(
        serde_json::from_value::<Step>(json!({ "timer": 4000, "dwell": 3 })).is_err(),
        "an unknown key must not be silently ignored"
    );
}

#[test]
fn the_two_single_answer_steps_still_parse() {
    assert_eq!(
        serde_json::from_value::<Step>(json!({ "timer": 4000 })).unwrap(),
        Step::Timer { timer: 4000 }
    );
    assert_eq!(
        serde_json::from_value::<Step>(json!({ "slot": "page" })).unwrap(),
        Step::Slot {
            slot: "page".into()
        }
    );
}
