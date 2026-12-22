//! The `acc` wire contract: every shipped example frame round-trips through the binary codec
//! to the same value the JSON codec produces (ADR 0080).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use content::codec::{ActiveCodec, CodecType};

#[test]
fn every_example_frame_roundtrips_through_acc() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/yaml");
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("examples/yaml")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let c = ActiveCodec::new(CodecType::Acc);
    let mut checked = 0usize;
    for path in files {
        let src = std::fs::read_to_string(&path).expect("read example");
        let frame = match stage::proto::parse_yaml_to_frame(&src) {
            Ok(f) => f,
            Err(_) => continue, // a fragment file that is not a full frame
        };
        let bytes = c.encode(&frame).expect("encode acc");
        let back: Vec<content::Content<accrete::Accrete>> = c.decode(&bytes).expect("decode acc");
        let want = serde_json::to_value(&frame).unwrap();
        let got = serde_json::to_value(&back).unwrap();
        assert_eq!(got, want, "acc roundtrip differs for {}", path.display());
        // Canonical bytes: re-encoding the decoded frame yields the identical byte string.
        let again = c.encode(&back).expect("re-encode acc");
        assert_eq!(again, bytes, "bytes not canonical for {}", path.display());
        // Both wire forms decode through the receive-side auto-detect.
        let via_auto_acc: Vec<content::Content<accrete::Accrete>> =
            ActiveCodec::Acc.decode_auto(&bytes).unwrap();
        assert_eq!(serde_json::to_value(&via_auto_acc).unwrap(), want);
        let json_bytes = ActiveCodec::Json.encode(&frame).unwrap();
        let via_auto_json: Vec<content::Content<accrete::Accrete>> =
            ActiveCodec::Acc.decode_auto(&json_bytes).unwrap();
        assert_eq!(serde_json::to_value(&via_auto_json).unwrap(), want);
        checked += 1;
    }
    assert!(
        checked >= 30,
        "expected the example corpus, checked {checked}"
    );
}

#[test]
fn acc_is_smaller_than_json_on_the_main_example() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/yaml/00.main.yaml");
    let src = std::fs::read_to_string(path).unwrap();
    let frame = stage::proto::parse_yaml_to_frame(&src).unwrap();
    let json = ActiveCodec::Json.encode(&frame).unwrap();
    let acc = ActiveCodec::Acc.encode(&frame).unwrap();
    assert!(
        acc.len() * 2 < json.len(),
        "acc {} bytes vs json {} bytes: expected under half on a layout frame",
        acc.len(),
        json.len()
    );
}

#[test]
fn the_vocab_dump_walks_every_nested_type_from_the_roots() {
    let accrete_vocab = accrete::wire_vocab();
    let names: Vec<&str> = accrete_vocab
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v["name"].as_str())
        .collect();
    // Roots, node payloads, nested attrs, tied enums and newtype-wrapped structs all appear
    // without any hand-kept list: the dump walks the descriptors the derive linked.
    for want in [
        "Accrete",
        "Frame",
        "Addon",
        "Input",
        "Picker",
        "Source",
        "FrameAttr",
        "PositionAttr",
        "PosH",
        "PickerStated",
        "Emit",
        "Debounce",
        "SubmitSet",
        "Step",
        "Field",
        "Header",
    ] {
        assert!(names.contains(&want), "vocab misses {want}: {names:?}");
    }
    let content_vocab = content::wire_vocab();
    let cnames: Vec<&str> = content_vocab
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v["name"].as_str())
        .collect();
    assert!(cnames.contains(&"Content"));
    assert!(cnames.contains(&"PatchKind"));
    assert!(cnames.contains(&"Outflow"));
}

#[test]
fn set_payloads_use_the_typed_node_encoding_not_value_maps() {
    let node: accrete::Accrete = serde_json::from_value(serde_json::json!({
        "type": "frame",
        "id": "card",
        "children": [{
            "type": "text",
            "id": "title",
            "source": {"default": "hi"}
        }]
    }))
    .unwrap();
    let frame = vec![
        content::Content::Set(content::SetOp {
            slot: "routes".to_string(),
            data: Some(content::SetData::Node(node.clone())),
        }),
        content::Content::Set(content::SetOp {
            slot: "rows".to_string(),
            data: Some(content::SetData::Rows(vec![node.clone(), node])),
        }),
    ];
    let bytes = ActiveCodec::Acc.encode(&frame).unwrap();
    assert_eq!(bytes.first(), Some(&11), "the acc version byte");
    for name in [
        "children", "source", "default", "scope", "type", "id", "attrs",
    ] {
        assert!(
            !bytes
                .windows(name.len())
                .any(|window| window == name.as_bytes()),
            "set payload leaked schema field name {name:?}: {bytes:02x?}"
        );
    }
    let back: Vec<content::Content<accrete::Accrete>> =
        ActiveCodec::Acc.decode(&bytes).expect("decode set frame");
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        serde_json::to_value(&frame).unwrap()
    );
}

#[test]
fn stage_decode_prints_the_same_action_list() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/yaml/00.main.yaml");
    let src = std::fs::read_to_string(path).unwrap();
    let frame = stage::proto::parse_yaml_to_frame(&src).unwrap();
    let acc = ActiveCodec::Acc.encode(&frame).unwrap();
    let tmp = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("stage-decode-probe.acc");
    std::fs::write(&tmp, &acc).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_stage"))
        .args(["decode", tmp.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "decode cli failed: {:?}", out.stderr);
    let decoded: Vec<content::Content<accrete::Accrete>> =
        serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        serde_json::to_value(&decoded).unwrap(),
        serde_json::to_value(&frame).unwrap()
    );
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn stage_toacc_prints_the_binary_frame_as_hex() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/yaml/00.main.yaml");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_stage"))
        .args(["toacc", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "toacc failed: {:?}", out.stderr);
    let hex = String::from_utf8(out.stdout).unwrap();
    let hex = hex.trim();
    let src = std::fs::read_to_string(&path).unwrap();
    let frame = stage::proto::parse_yaml_to_frame(&src).unwrap();
    let want: String = ActiveCodec::Acc
        .encode(&frame)
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(hex, want);
}

#[test]
fn a_stamp_action_carries_its_parameters_one_or_many_and_roundtrips() {
    let frame: Vec<content::Content<accrete::Accrete>> = serde_json::from_value(serde_json::json!([
        {
            "action": "tmpl",
            "name": "price",
            "params": ["slot", "price"],
            "data": {
                "action": "set",
                "slot": "$slot",
                "data": {"type": "text", "source": {"default": "$price"}}
            }
        },
        {"action": "stamp", "name": "price", "data": {"slot": "a", "price": "1"}},
        {"action": "stamp", "name": "price", "data": [{"slot": "b", "price": "2"}, {"slot": "c", "price": "3"}]}
    ]))
    .unwrap();
    // One map and a one-element list are the same thing (one_or_many): both come back as one param set.
    let one: Vec<content::Content<accrete::Accrete>> = serde_json::from_value(serde_json::json!([
        {"action": "stamp", "name": "price", "data": {"slot": "a", "price": "1"}},
        {"action": "stamp", "name": "price", "data": [{"slot": "a", "price": "1"}]}
    ]))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&one[0]).unwrap(),
        serde_json::to_value(&one[1]).unwrap()
    );
    let bytes = ActiveCodec::Acc.encode(&frame).unwrap();
    let back: Vec<content::Content<accrete::Accrete>> = ActiveCodec::Acc.decode(&bytes).unwrap();
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        serde_json::to_value(&frame).unwrap()
    );
    // The action header's low four bits are the kind (stamp = 8), flags live above them: a `set`
    // with a node payload (shape 1) writes kind 2 | 1 << 4 = 0x12 behind the version byte.
    let set = ActiveCodec::Acc
        .encode(&[content::Content::<accrete::Accrete>::Set(content::SetOp {
            slot: "s".into(),
            data: Some(content::SetData::Node(
                serde_json::from_value(serde_json::json!({"type": "text"})).unwrap(),
            )),
        })])
        .unwrap();
    assert_eq!(set[1], 0x12, "kind 2 in the low nibble, shape 1 above it");
    let stamp = ActiveCodec::Acc
        .encode(&[content::Content::<accrete::Accrete>::Stamp(
            content::StampOp {
                name: "price".into(),
                data: vec![serde_json::Map::new()],
                schema: None,
            },
        )])
        .unwrap();
    assert_eq!(stamp[1], 0x08, "stamp is kind 8, no flags");
    // The batch is one struct array: the field names sit in the header once, each row is a bare
    // value list (v3 repeated the names on every row's map).
    let batch = ActiveCodec::Acc
        .encode(&[content::Content::<accrete::Accrete>::Stamp(
            content::StampOp {
                name: "p".into(),
                data: vec![
                    serde_json::json!({"slot": "a", "amount": "1"})
                        .as_object()
                        .unwrap()
                        .clone(),
                    serde_json::json!({"slot": "b", "amount": "2"})
                        .as_object()
                        .unwrap()
                        .clone(),
                ],
                schema: None,
            },
        )])
        .unwrap();
    for key in [b"slot".as_slice(), b"amount".as_slice()] {
        assert_eq!(
            batch.windows(key.len()).filter(|w| *w == key).count(),
            1,
            "the field name {:?} is written once for the whole batch",
            String::from_utf8_lossy(key)
        );
    }
    // Rows that do not name the same fields are not a batch and do not encode.
    let ragged = ActiveCodec::Acc.encode(&[content::Content::<accrete::Accrete>::Stamp(
        content::StampOp {
            name: "price".into(),
            data: vec![
                serde_json::json!({"slot": "a", "price": "1"})
                    .as_object()
                    .unwrap()
                    .clone(),
                serde_json::json!({"slot": "b"})
                    .as_object()
                    .unwrap()
                    .clone(),
            ],
            schema: None,
        },
    )]);
    assert!(ragged.is_err(), "a ragged batch is refused at encode");

    // Explicit schema wins over inference and decodes back to the same rows; the schema is a
    // wire header, so the JSON action shape does not grow one on the way out.
    let explicit: Vec<content::Content<accrete::Accrete>> =
        serde_json::from_value(serde_json::json!([{
            "action": "stamp",
            "name": "p",
            "schema": {"struct": [
                {"name": "slot", "type": "str"},
                {"name": "price", "type": "str"}
            ]},
            "data": [{"slot": "a", "price": "1"}, {"slot": "b", "price": "2"}]
        }]))
        .unwrap();
    let bytes = ActiveCodec::Acc.encode(&explicit).unwrap();
    let back: Vec<content::Content<accrete::Accrete>> = ActiveCodec::Acc.decode(&bytes).unwrap();
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        serde_json::to_value(&explicit).unwrap()
    );

    // A later row with a different value type than the inferred schema is refused, not encoded
    // as a generic `Records` row.
    let mixed: Vec<content::Content<accrete::Accrete>> =
        serde_json::from_value(serde_json::json!([{
            "action": "stamp",
            "name": "p",
            "data": [{"slot": "a", "price": "1"}, {"slot": "b", "price": 2}]
        }]))
        .unwrap();
    assert!(
        ActiveCodec::Acc.encode(&mixed).is_err(),
        "a mixed cell type is refused"
    );
}

#[test]
fn strict_decode_rejects_a_json_frame_and_the_wrong_version() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/yaml/00.main.yaml");
    let src = std::fs::read_to_string(path).unwrap();
    let frame = stage::proto::parse_yaml_to_frame(&src).unwrap();
    let json = ActiveCodec::Json.encode(&frame).unwrap();
    assert_eq!(json[0], b'[');
    assert!(
        ActiveCodec::Acc
            .decode::<Vec<content::Content<accrete::Accrete>>>(&json)
            .is_err(),
        "strict acc decode must not accept JSON"
    );
    let mut acc = ActiveCodec::Acc.encode(&frame).unwrap();
    acc[0] = acc[0].wrapping_add(1);
    assert!(
        ActiveCodec::Acc
            .decode_auto::<Vec<content::Content<accrete::Accrete>>>(&acc)
            .is_err(),
        "an unknown wire version is refused loudly"
    );
}
