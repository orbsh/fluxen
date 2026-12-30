//! ADR 0097: relative placement is a two-axis spot, not U|D|L|R.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::{Accrete, Picker, PickerAttr, Spot, SpotH, SpotV};

#[test]
fn the_nine_spots_have_vertical_then_horizontal_tokens() {
    let all = [
        (
            Spot {
                h: SpotH::Left,
                v: SpotV::Top,
            },
            "tl",
        ),
        (
            Spot {
                h: SpotH::Center,
                v: SpotV::Top,
            },
            "tc",
        ),
        (
            Spot {
                h: SpotH::Right,
                v: SpotV::Top,
            },
            "tr",
        ),
        (
            Spot {
                h: SpotH::Left,
                v: SpotV::Center,
            },
            "cl",
        ),
        (
            Spot {
                h: SpotH::Center,
                v: SpotV::Center,
            },
            "cc",
        ),
        (
            Spot {
                h: SpotH::Right,
                v: SpotV::Center,
            },
            "cr",
        ),
        (
            Spot {
                h: SpotH::Left,
                v: SpotV::Bottom,
            },
            "bl",
        ),
        (
            Spot {
                h: SpotH::Center,
                v: SpotV::Bottom,
            },
            "bc",
        ),
        (
            Spot {
                h: SpotH::Right,
                v: SpotV::Bottom,
            },
            "br",
        ),
    ];
    for (spot, token) in all {
        assert_eq!(spot.key(), token);
    }
    assert_eq!(Spot::ANCHOR_DEFAULT.key(), "bl");
    assert_eq!(Spot::DRAWER_DEFAULT.key(), "cl");
}

#[test]
fn frame_direction_and_head_pos_roundtrip_and_absent_fields_stay_off_the_wire() {
    let wire = r#"{
        "type": "frame",
        "attrs": {
            "place": "anchor",
            "direction": {"h": "left", "v": "top"},
            "head_pos": {"h": "right", "v": "bottom"}
        },
        "open": {"toggle": false},
        "head": {"type": "text", "slot": {"value": {"default": "menu"}}},
        "children": []
    }"#;
    let a: Accrete = serde_json::from_str(wire).expect("decode frame");
    let back = serde_json::to_string(&a).expect("encode frame");
    let b: Accrete = serde_json::from_str(&back).expect("re-decode frame");
    assert_eq!(a, b);
    assert!(
        back.contains(r#""direction":{"h":"left","v":"top"}"#),
        "{back}"
    );
    assert!(
        back.contains(r#""head_pos":{"h":"right","v":"bottom"}"#),
        "{back}"
    );

    let plain: Accrete = serde_json::from_str(r#"{"type":"frame","children":[]}"#).expect("plain");
    let back = serde_json::to_string(&plain).expect("encode plain");
    assert!(!back.contains("direction"), "{back}");
    assert!(!back.contains("head_pos"), "{back}");
}

#[test]
fn old_one_letter_direction_is_refused() {
    let err = serde_json::from_str::<Accrete>(
        r#"{"type":"frame","attrs":{"place":"anchor","direction":"U"},"open":{"toggle":false},"children":[]}"#,
    )
    .expect_err("old direction spelling must not decode");
    assert!(
        err.to_string().contains("invalid type") || err.to_string().contains("expected"),
        "{err}"
    );
}

#[test]
fn picker_direction_roundtrips_and_stays_off_absent() {
    let p: Picker = serde_json::from_str(
        r#"{"attrs":{"expand":true,"direction":{"h":"left","v":"top"}},"slot":{"value":{"default":"a"}}}"#,
    )
    .expect("decode picker");
    let back = serde_json::to_string(&p).expect("encode picker");
    let q: Picker = serde_json::from_str(&back).expect("re-decode picker");
    assert_eq!(p, q);
    assert!(
        back.contains(r#""direction":{"h":"left","v":"top"}"#),
        "{back}"
    );

    let plain = PickerAttr::default();
    let back = serde_json::to_string(&plain).expect("encode attrs");
    assert!(!back.contains("direction"), "{back}");
}
