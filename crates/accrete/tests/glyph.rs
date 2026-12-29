//! The glyph node's wire shape: a closed preset name survives the round trip; defaults stay absent.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use accrete::{Accrete, GlyphPreset, TextAttr, TextTailPreset};

#[test]
fn glyph_preset_round_trips_and_unknown_presets_are_refused() {
    let raw = serde_json::json!({
        "type": "glyph",
        "attrs": {
            "preset": "thinking",
            "size": "2rem",
        }
    });
    let node: Accrete = serde_json::from_value(raw).expect("glyph parses");
    let Accrete::glyph(glyph) = &node else {
        panic!("not a glyph");
    };
    let attrs = glyph.attrs.as_ref().expect("attrs");
    assert_eq!(attrs.preset, Some(GlyphPreset::thinking));
    assert_eq!(attrs.size.as_deref(), Some("2rem"));
    let back = serde_json::to_value(&node).unwrap();
    let parsed: Accrete = serde_json::from_value(back).expect("round trip");
    assert_eq!(node, parsed);

    let bad = serde_json::json!({"type": "glyph", "attrs": {"preset": "hexagon"}});
    assert!(serde_json::from_value::<Accrete>(bad).is_err());
}

#[test]
fn text_live_is_optional_on_the_wire() {
    let attrs = TextAttr::default();
    assert!(!attrs.live);
    let raw = serde_json::json!({"type": "text", "attrs": {"live": true}});
    let node: Accrete = serde_json::from_value(raw).expect("text live parses");
    let Accrete::text(text) = node else {
        panic!("not text");
    };
    assert!(text.attrs.expect("attrs").live);
    let json = serde_json::to_value(Accrete::text(Default::default())).unwrap();
    assert!(json.get("attrs").is_none());
}

#[test]
fn text_tail_is_a_closed_six_preset_enum() {
    for (word, expected) in [
        ("dot", TextTailPreset::dot),
        ("bar", TextTailPreset::bar),
        ("sparkle", TextTailPreset::sparkle),
        ("ring", TextTailPreset::ring),
        ("block", TextTailPreset::block),
        ("dots", TextTailPreset::dots),
    ] {
        let raw = serde_json::json!({"type": "text", "attrs": {"tail": word}});
        let node: Accrete = serde_json::from_value(raw).unwrap();
        let Accrete::text(text) = node else {
            panic!("not text");
        };
        assert_eq!(text.attrs.unwrap().tail, Some(expected));
    }
    for bad in ["gear", "", "hexagon"] {
        let raw = serde_json::json!({"type": "text", "attrs": {"tail": bad}});
        assert!(serde_json::from_value::<Accrete>(raw).is_err());
    }
}

#[test]
fn glyph_presets_are_a_closed_vocabulary() {
    for (word, expected) in [
        ("tool", GlyphPreset::tool),
        ("workflow", GlyphPreset::workflow),
        ("search", GlyphPreset::search),
        ("thinking", GlyphPreset::thinking),
        ("streaming", GlyphPreset::streaming),
        ("document", GlyphPreset::document),
        ("code", GlyphPreset::code),
        ("database", GlyphPreset::database),
        ("voice", GlyphPreset::voice),
        ("browser", GlyphPreset::browser),
        ("image", GlyphPreset::image),
        ("inference", GlyphPreset::inference),
        ("memory", GlyphPreset::memory),
        ("done", GlyphPreset::done),
    ] {
        let raw = serde_json::json!({"type": "glyph", "attrs": {"preset": word}});
        let node: Accrete = serde_json::from_value(raw).unwrap();
        let Accrete::glyph(glyph) = node else {
            panic!("not glyph");
        };
        assert_eq!(glyph.attrs.unwrap().preset, Some(expected));
    }
}
