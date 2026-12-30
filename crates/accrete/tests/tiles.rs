//! ADR 0031 §4: `rack` and `pages` are one node, `tiles`, with two axes — `window` (how many items
//! are on it) and `step` (what advances it).
//!
//! These are wire-contract checks, so the shapes are decoded through the codec rather than by
//! building the Rust enums: what a frame may say is the thing being pinned, and the retired
//! spellings must not decode at all.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::{
    Accrete, AccreteOps, HeaderSide, Indicator, Overflow, Scope, Step, TileOrder, TileView, Window,
};

fn tiles(src: &str) -> accrete::Tiles {
    let node: Accrete = serde_json::from_str(src).expect("decode");
    let back = serde_json::to_string(&node).expect("encode");
    let again: Accrete = serde_json::from_str(&back).expect("re-decode");
    assert_eq!(node, again, "round-trip changed the node: {back}");
    match again {
        Accrete::tiles(t) => t,
        other => panic!("not tiles: {other:?}"),
    }
}

/// A frame that says nothing about the two axes gets neither: every item laid out, nothing
/// stepping — which is the plain list a `rack` that omitted `view` always was.
#[test]
fn a_frame_that_says_nothing_lays_everything_out() {
    let bare = tiles(r#"{"type":"tiles","slot":{"value":{"name":"chat"}}}"#);
    let attrs = bare.attrs.unwrap_or_default();
    assert!(attrs.window.is_none(), "no window: everything is laid out");
    assert!(attrs.step.is_none(), "no clock, no external stepper");
}

/// A page is a window of one, driven from outside: the slot names the item on stage, and no clock
/// is involved.
#[test]
fn a_page_is_a_window_of_one_stepped_by_a_slot() {
    let pager = tiles(
        r#"{"type":"tiles","attrs":{"window":{"size":1},"step":{"slot":"page"}},
            "slot":{"value":{"name":"pages"}}}"#,
    );
    let attrs = pager.attrs.expect("attrs");
    assert_eq!(attrs.window, Some(Window { size: 1 }));
    assert_eq!(
        attrs.step,
        Some(Step::Slot {
            slot: "page".into()
        })
    );
}

/// The other shape of `step`: a clock the node owns. Both shapes live on the same key, so a frame
/// says which one by what it puts there, not by a mode.
#[test]
fn a_marquee_is_a_window_of_one_stepped_by_a_clock() {
    let notice = tiles(
        r#"{"type":"tiles","attrs":{"window":{"size":1},"step":{"timer":6000}},
            "slot":{"value":{"name":"notice"}}}"#,
    );
    let attrs = notice.attrs.expect("attrs");
    assert_eq!(attrs.window, Some(Window { size: 1 }));
    assert_eq!(attrs.step, Some(Step::Timer { timer: 6000 }));
}

/// A window of N is the same thing with a bigger number — the paged table, the board, the strip: one
/// node, one field, and N consecutive items drawn from the cursor.
#[test]
fn a_paged_table_is_a_window_of_n() {
    let page = tiles(
        r#"{"type":"tiles","attrs":{"window":{"size":20},"step":{"slot":"page"}},
            "slot":{"value":{"name":"rows"}}}"#,
    );
    let attrs = page.attrs.expect("attrs");
    assert_eq!(attrs.window, Some(Window { size: 20 }));
}

/// A window narrower than one item can never show what the frame asked for, so it is refused where
/// every other impossible shape is: at decode.
#[test]
fn a_zero_width_window_is_refused() {
    assert!(
        serde_json::from_str::<Accrete>(r#"{"type":"tiles","attrs":{"window":{"size":0}}}"#)
            .is_err(),
        "size 0 must not decode"
    );
}

/// The defaults are not written out: a tiles that names no window encodes without `attrs`, and the
/// one that does carries that number and nothing else.
#[test]
fn the_defaults_do_not_appear_on_the_wire() {
    let n: Accrete =
        serde_json::from_str(r#"{"type":"tiles","slot":{"value":{"name":"chat"}}}"#).expect("decode");
    assert_eq!(
        serde_json::to_value(&n).expect("encode"),
        serde_json::json!({"type":"tiles","slot":{"value":{"name":"chat"}}})
    );

    let one: Accrete = serde_json::from_str(
        r#"{"type":"tiles","attrs":{"window":{"size":1}},"slot":{"value":{"name":"pages"}}}"#,
    )
    .expect("decode");
    assert_eq!(
        serde_json::to_value(&one).expect("encode"),
        serde_json::json!({"type":"tiles","attrs":{"window":{"size":1}},
                           "slot":{"value":{"name":"pages"}}})
    );
}

/// `stage` was the count before it was a window. Attribute bags drop keys they do not know (the
/// arms cannot deny them without inlining every `$defs` entry), so the load check in stage is what
/// makes the old spelling loud; here the point is only that it is not a synonym for anything.
#[test]
fn the_old_stage_key_is_not_a_window() {
    let n: Accrete = serde_json::from_str(
        r#"{"type":"tiles","attrs":{"stage":"one"},"slot":{"value":{"name":"chat"}}}"#,
    )
    .expect("unknown attribute keys are dropped, not refused");
    match n {
        Accrete::tiles(t) => assert!(t.attrs.unwrap_or_default().window.is_none()),
        other => panic!("not tiles: {other:?}"),
    }
}

/// Two containers became one, and the old spellings are gone rather than aliased: a frame that
/// still says `rack` or `pages` is a frame from before ADR 0031, not a synonym.
#[test]
fn the_retired_names_do_not_decode() {
    for old in ["rack", "pages"] {
        let wire = format!(r#"{{"type":"{old}","slot":{{"value":{{"name":"chat"}}}}}}"#);
        assert!(
            serde_json::from_str::<Accrete>(&wire).is_err(),
            "`{old}` must not decode any more"
        );
    }
}

/// The template a tile is drawn with is `children` — the node's one "inside" field, like every
/// other container. The `item` a `rack` carried is not a second place to put it.
#[test]
fn a_tile_layout_arrives_as_children() {
    let t = tiles(
        r#"{"type":"tiles","slot":{"value":{"name":"chat"}},
            "children":[{"type":"text","slot": {"value": {"default":"x"}}}]}"#,
    );
    assert_eq!(t.children.as_ref().map(|c| c.len()), Some(1));
    assert!(t.get_id().is_none());
}

/// ADR 0035: the direction is the way the items flow, spelled as flex spells it — a frame author
/// reads `row-reverse` and already knows what it means.
#[test]
fn the_four_directions_are_wire_words() {
    for (word, dir) in [
        ("row", accrete::Dir::Row),
        ("row-reverse", accrete::Dir::RowReverse),
        ("col", accrete::Dir::Col),
        ("col-reverse", accrete::Dir::ColReverse),
    ] {
        let t = tiles(&format!(
            r#"{{"type":"tiles","attrs":{{"dir":"{word}"}},"slot":{{"value":{{"name":"x"}}}}}}"#
        ));
        assert_eq!(t.attrs.expect("attrs").dir, Some(dir), "dir: {word}");
    }
}

/// Absent is `col`, not flex's `row`: `tiles` is a list of items, so an unlabelled `tiles` is a
/// vertical list — which is also the shape every frame written before the axis existed already had.
/// Nothing is added to the wire for it — a default that appears is a default that can disagree.
#[test]
fn an_absent_direction_is_col_and_stays_off_the_wire() {
    let n: Accrete =
        serde_json::from_str(r#"{"type":"tiles","slot":{"value":{"name":"chat"}}}"#).expect("decode");
    match &n {
        Accrete::tiles(t) => {
            assert_eq!(t.attrs.as_ref().and_then(|a| a.dir), None);
            // The default the renderer reads when the field is absent.
            assert_eq!(
                t.attrs.as_ref().and_then(|a| a.dir).unwrap_or_default(),
                accrete::Dir::Col,
                "a tiles with no dir is a vertical list"
            );
        }
        other => panic!("not tiles: {other:?}"),
    }
    assert_eq!(
        serde_json::to_value(&n).expect("encode"),
        serde_json::json!({"type":"tiles","slot":{"value":{"name":"chat"}}})
    );
}

/// ADR 0099: geometry is `overflow` with four words; the retired `wrap` key is not a synonym.
#[test]
fn the_geometry_overflow_has_four_words() {
    for (word, overflow) in [
        ("wrap", Overflow::Wrap),
        ("wrap-reverse", Overflow::WrapReverse),
        ("grow", Overflow::Grow),
        ("stack", Overflow::Stack),
    ] {
        let t = tiles(&format!(
            r#"{{"type":"tiles","attrs":{{"overflow":"{word}"}},"slot":{{"value":{{"name":"x"}}}}}}"#
        ));
        assert_eq!(
            t.attrs.expect("attrs").overflow,
            Some(overflow),
            "overflow: {word}"
        );
    }
    assert!(
        serde_json::from_str::<Accrete>(r#"{"type":"tiles","attrs":{"overflow":"nowrap"}}"#).is_err(),
        "`nowrap` is not an overflow word"
    );
    let retired: Accrete = serde_json::from_str(
        r#"{"type":"tiles","attrs":{"wrap":"wrap"},"slot":{"value":{"name":"x"}}}"#,
    )
    .expect("unknown attribute keys are dropped, not refused");
    match retired {
        Accrete::tiles(t) => assert!(
            t.attrs.unwrap_or_default().overflow.is_none(),
            "old wrap is not a synonym for overflow"
        ),
        other => panic!("not tiles: {other:?}"),
    }
}

/// ADR 0099: header side is a header field, not wrap-reverse.
#[test]
fn header_side_round_trips_and_stays_off_the_wire_when_absent() {
    let end = tiles(
        r#"{"type":"tiles","attrs":{"fields":[{"key":"q"}],"header":{"role":"h","side":"end"}},"slot":{"value":{"name":"x"}}}"#,
    );
    assert_eq!(
        end.attrs.expect("attrs").header.expect("header").side,
        Some(HeaderSide::End)
    );
    let start = tiles(
        r#"{"type":"tiles","attrs":{"fields":[{"key":"q"}],"header":{"role":"h","side":"start"}},"slot":{"value":{"name":"x"}}}"#,
    );
    assert_eq!(
        start.attrs.expect("attrs").header.expect("header").side,
        Some(HeaderSide::Start)
    );
    let bare: Accrete = serde_json::from_str(
        r#"{"type":"tiles","attrs":{"fields":[{"key":"q"}],"header":{"role":"h"}},"slot":{"value":{"name":"x"}}}"#,
    )
    .expect("decode");
    assert!(
        !serde_json::to_string(&bare)
            .expect("encode")
            .contains("side"),
        "absent header side stays off the wire"
    );
}

/// ADR 0100: the window indicator's side is an optional field; absent stays off the wire.
#[test]
fn indicator_side_round_trips_and_stays_off_the_wire_when_absent() {
    for (word, side) in [
        ("top", Indicator::Top),
        ("bottom", Indicator::Bottom),
        ("left", Indicator::Left),
        ("right", Indicator::Right),
    ] {
        let t = tiles(&format!(
            r#"{{"type":"tiles","attrs":{{"window":{{"size":1}},"indicator":"{word}"}},"slot":{{"value":{{"name":"x"}}}}}}"#
        ));
        assert_eq!(
            t.attrs.expect("attrs").indicator,
            Some(side),
            "indicator: {word}"
        );
    }
    let bare: Accrete = serde_json::from_str(
        r#"{"type":"tiles","attrs":{"window":{"size":1}},"slot":{"value":{"name":"x"}}}"#,
    )
    .expect("decode");
    assert!(
        !serde_json::to_string(&bare).expect("encode").contains("indicator"),
        "absent indicator stays off the wire"
    );
}

/// ADR 0099: follow is an explicit automatic policy; absent stays off the wire and means true.
#[test]
fn follow_round_trips_and_stays_off_the_wire_when_absent() {
    let off = tiles(
        r#"{"type":"tiles","attrs":{"follow":false},"slot":{"value":{"name":"chat"}}}"#,
    );
    assert_eq!(off.attrs.expect("attrs").follow, Some(false));
    let bare: Accrete =
        serde_json::from_str(r#"{"type":"tiles","slot":{"value":{"name":"chat"}}}"#).expect("decode");
    assert!(
        !serde_json::to_string(&bare).expect("encode").contains("follow"),
        "absent follow stays off the wire"
    );
}

/// `layers` counts the lines of header cells along the FIELD axis: 1 or 2, because a third one has
/// no key to group by. `rows` described where the header sat, which `dir: row` stopped being true.
#[test]
fn a_header_has_one_or_two_layers() {
    let two = tiles(
        r#"{"type":"tiles","attrs":{"fields":[{"key":"q"}],
            "header":{"role":"h","layers":2}},"slot":{"value":{"name":"x"}}}"#,
    );
    assert_eq!(two.attrs.expect("attrs").header.expect("header").layers, 2);

    let one = tiles(
        r#"{"type":"tiles","attrs":{"fields":[{"key":"q"}],
            "header":{"role":"h"}},"slot":{"value":{"name":"x"}}}"#,
    );
    let h = one.attrs.expect("attrs").header.expect("header");
    assert_eq!(h.layers, 1, "absent layers is one line, not zero");
    // One layer is the default, so it is not written out.
    let n: Accrete = serde_json::from_str(
        r#"{"type":"tiles","attrs":{"fields":[{"key":"q"}],
            "header":{"role":"h","layers":1}},"slot":{"value":{"name":"x"}}}"#,
    )
    .expect("decode");
    assert!(
        !serde_json::to_string(&n)
            .expect("encode")
            .contains("layers"),
        "the default must not appear on the wire"
    );

    // A third layer would render as something nobody chose, so it does not decode.
    assert!(
        serde_json::from_str::<Accrete>(
            r#"{"type":"tiles","attrs":{"fields":[{"key":"q"}],
                "header":{"role":"h","layers":3}}}"#
        )
        .is_err(),
        "layers: 3 must not decode"
    );
}

/// ADR 0094: the four rule words combine freely and stay in a set, so the order a frame writes
/// them in is not a second value. Absent is no rules and stays off the wire; an empty list is the
/// same claim written out and decodes too. A word nobody defined is refused at decode.
#[test]
fn the_four_rule_words_combine_freely() {
    for words in [
        vec![],
        vec!["outer-horizontal"],
        vec!["outer-vertical", "inner-horizontal"],
        vec![
            "outer-horizontal",
            "outer-vertical",
            "inner-horizontal",
            "inner-vertical",
        ],
    ] {
        let wire = format!(
            r#"{{"type":"tiles","attrs":{{"fields":[{{"key":"q"}}],"rules":[{}]}},"slot":{{"value":{{"name":"x"}}}}}}"#,
            words
                .iter()
                .map(|w| format!("\"{w}\""))
                .collect::<Vec<_>>()
                .join(",")
        );
        let t = tiles(&wire);
        let got = t.attrs.expect("attrs").rules.expect("rules");
        let want: Vec<accrete::Rule> = words
            .iter()
            .map(|w| match *w {
                "outer-horizontal" => accrete::Rule::OuterHorizontal,
                "outer-vertical" => accrete::Rule::OuterVertical,
                "inner-horizontal" => accrete::Rule::InnerHorizontal,
                "inner-vertical" => accrete::Rule::InnerVertical,
                other => panic!("unexpected word {other}"),
            })
            .collect();
        assert_eq!(got, want, "rules round-trip: {wire}");
    }

    let bare: Accrete =
        serde_json::from_str(r#"{"type":"tiles","slot":{"value":{"name":"x"}}}"#).expect("decode");
    assert!(
        !serde_json::to_string(&bare).expect("encode").contains("rules"),
        "absent rules stay off the wire"
    );

    assert!(
        serde_json::from_str::<Accrete>(
            r#"{"type":"tiles","attrs":{"rules":["grid"]},"slot":{"value":{"name":"x"}}}"#
        )
        .is_err(),
        "an undefined rule word must not decode"
    );
}

/// ADR 0108: the view binding reuses the Source shape with a local default scope, and the view
/// value is the FoF-compatible sort/filter/page vocabulary.
#[test]
fn tiles_view_defaults_to_local_and_round_trips_query_state() {
    let t = tiles(
        r#"{
            "type": "tiles",
            "attrs": {
                "fields": [{"key": "name"}, {"key": "qty"}]
            },
            "slot": {
                "value": {"name": "rows"},
                "view": {
                    "name": "table-view",
                    "default": {
                        "sort": [{"field": "qty", "order": "desc"}],
                        "filter": {"op": "and", "clauses": [
                            {"op": "compare", "field": "qty", "cmp": "ge", "value": 10},
                            {"op": "like", "field": "name", "pattern": "a*", "ignore_case": true}
                        ]},
                        "page": 1,
                        "page_size": 20
                    }
                }
            }
        }"#,
    );
    let view = t.view_source().expect("view binding");
    assert_eq!(view.slot.as_deref(), Some("table-view"));
    assert_eq!(view.scope, Scope::Local, "absent scope means page-local view state");
    let source = view.as_source();
    assert_eq!(source.scope, Scope::Local);
    assert!(source.path.is_none());

    let value = serde_json::to_value(view.default.as_ref().expect("default")).expect("encode");
    let parsed: TileView = serde_json::from_value(value).expect("view");
    assert_eq!(parsed.page, 1);
    assert_eq!(parsed.page_size, 20);
    assert_eq!(parsed.sort.len(), 1);
    assert_eq!(parsed.sort[0].field, "qty");
    assert_eq!(parsed.sort[0].order, TileOrder::Desc);
    assert!(parsed.filter.is_some());

    let bare: Accrete =
        serde_json::from_str(r#"{"type":"tiles","slot":{"value":{"name":"rows"}}}"#).expect("decode");
    assert!(
        !serde_json::to_string(&bare)
            .expect("encode")
            .contains("view"),
        "absent view stays off the wire"
    );
}

/// ADR 0096: the wall's `min_column` is one optional CSS length on the one-dimensional list; it
/// stays off the wire when absent and round-trips as written.
#[test]
fn min_column_round_trips_and_stays_off_the_wire_when_absent() {
    let wire = r#"{"type":"tiles","attrs":{"min_column":"22rem"},"slot":{"value":{"name":"cards"}}}"#;
    let t = tiles(wire);
    assert_eq!(t.attrs.expect("attrs").min_column.as_deref(), Some("22rem"));

    let bare: Accrete =
        serde_json::from_str(r#"{"type":"tiles","slot":{"value":{"name":"cards"}}}"#).expect("decode");
    assert!(
        !serde_json::to_string(&bare)
            .expect("encode")
            .contains("min_column"),
        "absent min_column stays off the wire"
    );
}

/// ADR 0115: tree mode rides on the tiles node (attrs.tree + tree attributes, sink) instead of a
/// separate node kind; absent tree stays false/off the wire.
#[test]
fn tree_mode_attrs_and_sink_round_trip_on_tiles() {
    let wire = r#"{"type":"tiles","attrs":{"tree":true,"indent":"1.2rem","guides":false,"draggable":true,"deletable":true,"check":"$.value","collapsed":["a"]},"dest":{"value":{"name":"out"}},"slot":{"value":{"name":"nodes"}}}"#;
    let t = tiles(wire);
    let a = t.attrs.as_ref().expect("attrs");
    assert!(a.tree);
    assert_eq!(a.indent.as_deref(), Some("1.2rem"));
    assert_eq!(a.guides, Some(false));
    assert_eq!(a.draggable, Some(true));
    assert_eq!(a.deletable, Some(true));
    assert_eq!(a.check.as_deref(), Some("$.value"));
    assert_eq!(a.collapsed.as_deref(), Some(&["a".to_string()][..]));
    assert!(t.value_sink().is_some());

    let bare: Accrete =
        serde_json::from_str(r#"{"type":"tiles","slot":{"value":{"name":"rows"}}}"#).expect("decode");
    let out = serde_json::to_string(&bare).expect("encode");
    assert!(!out.contains("tree") && !out.contains("indent") && !out.contains("sink"));
}

#[test]
fn shaped_loom_box_and_stack_round_trip_off_the_wire_when_absent() {
    let t: Accrete = serde_json::from_str(r#"{"type":"loom","attrs":{"box":true,"stack":true}}"#).unwrap();
    let Accrete::loom(l) = t else { panic!("loom") };
    let a = l.attrs.unwrap();
    assert!(a.boxed && a.stack);
    let bare: Accrete = serde_json::from_str(r#"{"type":"loom"}"#).unwrap();
    let out = serde_json::to_string(&bare).unwrap();
    assert!(!out.contains("box") && !out.contains("stack"));
}

#[test]
fn shaped_loom_removable_event_rides_dest_remove() {
    let t: Accrete = serde_json::from_str(
        r#"{"type":"loom","dest":{"value":{"name":"form"},"remove":{"name":"form.remove"}}}"#,
    )
    .unwrap();
    let Accrete::loom(l) = t else { panic!("loom") };
    let dest = l.dest.unwrap();
    assert_eq!(dest.to_sink("remove").unwrap().dest.as_deref(), Some("form.remove"));
    assert_eq!(dest.to_sink("value").unwrap().dest.as_deref(), Some("form"));
}
