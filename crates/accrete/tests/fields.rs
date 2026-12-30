//! ADR 0031 §4 step 4b: `tiles` grew `columns` (a grid) and a `header`, and the row came with it
//! as its own node, `record`. The `table/thead/tbody/tr/th/td` family is deleted, not aliased.
//! (That step shipped under those two spellings; the frame now says `fields` and `entry`.)
//!
//! These are wire-contract checks, so every shape is decoded through the codec: what a frame may
//! say is the thing being pinned, and a retired spelling must not decode at all.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::Accrete;
use serde_json::json;

fn roundtrip(v: serde_json::Value) -> Accrete {
    let a: Accrete = serde_json::from_value(v).expect("decode");
    let back = serde_json::to_string(&a).expect("encode");
    let b: Accrete = serde_json::from_str(&back).expect("re-decode");
    assert_eq!(a, b, "round-trip changed the node: {back}");
    b
}

/// A grid is `tiles` + `fields` + `header` + `entry` items — the four things step 4b adds, in
/// one frame, because they are only meaningful together: fields project an entry's fields, and the
/// header reads the fields' keys.
#[test]
fn a_grid_round_trips_with_its_header_and_rows() {
    let grid = roundtrip(json!({
        "type": "tiles",
        "attrs": {
            "fields": [
                {"key": "qty", "title": "", "width": "4rem"},
                {"key": "name", "title": "Name"},
                {"key": "price/retail", "title": "Retail", "width": "6rem", "align": "end",
                 "valign": "start"},
                {"key": "note", "selectors": ["muted", "wrap"]}
            ],
            "header": {"role": "--goods-head", "layers": 2}
        },
        "slot": {"value": {"name": "goods"}},
        "children": [
            {
                "type": "entry",
                "id": "853736",
                "children": [
                    {"type": "loom", "attrs": {"role": "qty", "submit": ["change"]},
                     "dest": {"value": {"name": "853736", "scope": "local"}},
                     "children": [{"type": "input", "tag": "qty", "attrs": {"kind": "number"},
                                   "slot": {"value": {"default": 1}}}]},
                    {"type": "text", "attrs": {"role": "name"},
                     "slot": {"value": {"default": "Honeywell 901 Mask Headband Color Box"}}},
                    {"type": "text", "attrs": {"role": "price/retail"},
                     "slot": {"value": {"default": "2.25"}}},
                    {"type": "text", "attrs": {"role": "note"},
                     "slot": {"value": {"default": "Efficient filtration, headband design"}}}
                ]
            }
        ]
    }));

    let Accrete::tiles(t) = &grid else {
        panic!("not tiles: {grid:?}")
    };
    let attrs = t.attrs.as_ref().expect("attrs");

    let fields = attrs.fields.as_ref().expect("fields");
    assert_eq!(fields.len(), 4);
    assert_eq!(fields[0].key, "qty");
    assert_eq!(fields[0].title.as_deref(), Some(""));
    assert_eq!(fields[0].width.as_deref(), Some("4rem"));
    // Absent width/align stay absent: the renderer's defaults, not a value the frame guessed.
    assert_eq!(fields[1].width, None);
    assert_eq!(fields[1].align, None);
    assert_eq!(fields[1].valign, None);
    assert_eq!(
        fields[2].key, "price/retail",
        "the key is a path, not a name"
    );
    assert_eq!(fields[2].align, Some(accrete::Align::End));
    assert_eq!(fields[2].valign, Some(accrete::Align::Start));
    assert_eq!(
        fields[3].selectors.as_deref(),
        Some(&["muted".to_string(), "wrap".to_string()][..])
    );

    let header = attrs.header.as_ref().expect("header");
    assert_eq!(header.role, "--goods-head");
    assert_eq!(header.layers, 2);

    // ADR 0050: `input` states a form, not a domain — its kind stays a bare word, and a number box
    // carries no interval (that is the slider's business, under `picker`).
    let row = roundtrip(json!({"type": "input", "attrs": {"kind": "number"}}));
    let Accrete::input(i) = &row else {
        panic!("not input: {row:?}")
    };
    let kind = i.kind().cloned().expect("kind");
    assert_eq!(kind.input_type(), "number");
    assert!(kind.is_number());

    // A picker is several components under one name, so its kind carries the domain: an interval for
    // the slider must be stated, and a number that states none does not decode at all.
    let row = roundtrip(json!({
        "type": "picker",
        "attrs": {"kind": {"type": "number", "min": 0, "max": 64, "step": 1}}
    }));
    let Accrete::picker(p) = &row else {
        panic!("not picker: {row:?}")
    };
    assert_eq!(
        p.kind().and_then(|k| k.numbers()),
        Some((0.0, 64.0, Some(1.0)))
    );
    assert!(
        serde_json::from_value::<Accrete>(json!({
            "type": "picker",
            "attrs": {"kind": {"type": "number"}}
        }))
        .is_err()
    );
    // A switch states nothing, so it is a bare word; the menu keeps the slot's rows.
    let sw = roundtrip(json!({"type": "picker", "attrs": {"kind": "bool"}}));
    let Accrete::picker(p) = &sw else {
        panic!("not picker: {sw:?}")
    };
    assert!(p.kind().is_some_and(|k| k.is_bool()));
    // A switch that says which value is which states something, so it is a map — and the labels are
    // the pairing itself: `[off, on]`, index 0 false. One word alone has no shape to land in.
    let labelled = roundtrip(json!({
        "type": "picker",
        "attrs": {"kind": {"type": "bool", "labels": ["no", "yes"]}}
    }));
    let Accrete::picker(p) = &labelled else {
        panic!("not picker: {labelled:?}")
    };
    let kind = p.kind().expect("kind");
    assert!(kind.is_bool());
    assert_eq!(kind.labels(), Some(["no".to_string(), "yes".to_string()]));
    assert!(
        serde_json::from_value::<Accrete>(json!({
            "type": "picker",
            "attrs": {"kind": {"type": "bool", "labels": ["no"]}}
        }))
        .is_err(),
        "half a pairing is not a pairing"
    );
    let plain = roundtrip(json!({"type": "picker"}));
    let Accrete::picker(p) = &plain else {
        panic!("not picker: {plain:?}")
    };
    assert!(p.kind().is_none(), "absent kind means the menu, not a slider");

    // The row is a node of its own, and its fields are its children — one role per field.
    let rows = t.children.as_ref().expect("children");
    assert_eq!(rows.len(), 1);
    let Accrete::entry(e) = &rows[0] else {
        panic!("not an entry: {:?}", rows[0])
    };
    assert_eq!(e.id.as_deref(), Some("853736"));
    assert_eq!(e.children.as_ref().map(|c| c.len()), Some(4));
}

/// `layers` is a closed set of two answers: a third would render as something nobody chose, so it
/// is refused at decode rather than at paint.
#[test]
fn a_header_of_three_layers_does_not_decode() {
    let bad = json!({
        "type": "tiles",
        "attrs": {
            "fields": [{"key": "qty"}],
            "header": {"role": "head", "layers": 3}
        },
        "slot": {"value": {"name": "goods"}}
    });
    let err = serde_json::from_value::<Accrete>(bad).expect_err("layers: 3 must not decode");
    assert!(err.to_string().contains("1 or 2"), "{err}");

    // 1 is the default and stays off the wire; 2 is the one value worth writing.
    let one = roundtrip(json!({
        "type": "tiles",
        "attrs": {"fields": [{"key": "qty"}], "header": {"role": "head", "layers": 1}},
        "slot": {"value": {"name": "goods"}}
    }));
    let wire = serde_json::to_value(&one).expect("encode");
    assert!(
        wire["attrs"]["header"].get("layers").is_none(),
        "the default layer count is not written: {wire}"
    );
}

/// The whole `table` family is deleted: a frame from before ADR 0031 §4 is a frame, not a synonym.
#[test]
fn the_retired_table_names_do_not_decode() {
    for old in ["table", "thead", "tbody", "tr", "th", "td"] {
        let wire = format!(r#"{{"type":"{old}","children":[]}}"#);
        let err = serde_json::from_str::<Accrete>(&wire)
            .expect_err(&format!("`{old}` must not decode any more"));
        assert!(
            err.to_string().contains("unknown variant"),
            "`{old}`: {err}"
        );
    }
}
