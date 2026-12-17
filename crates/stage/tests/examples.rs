//! Every shipped example is a frame the loader accepts. The examples are the documentation a reader
//! copies from, so one that no longer parses teaches the wrong wire — and nothing else catches it:
//! the loader's refusals (a `sink:` on a node that has none, a retired key, a stepper without a
//! window) are hand-written checks in `proto`, not serde errors, so a stale example simply stops
//! loading while the rest of the suite stays green. That is exactly what happened when `sink:` left
//! the button (ADR 0039 §2) and six examples kept it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

fn carries_attrs_style(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Object(map) => {
            let inline = map
                .get("attrs")
                .and_then(serde_json::Value::as_object)
                .is_some_and(|attrs| attrs.contains_key("style"));
            inline || map.values().any(carries_attrs_style)
        }
        serde_json::Value::Array(items) => items.iter().any(carries_attrs_style),
        _ => false,
    }
}

#[test]
fn every_example_parses() {
    let dir = format!("{}/../../examples/yaml", env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {dir}: {e}"))
        .map(|entry| entry.expect("dir entry").path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "yaml"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no examples found in {dir}");
    for path in files {
        let src = std::fs::read_to_string(&path).unwrap();
        let frame = stage::proto::parse_yaml_to_frame(&src)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            !frame.is_empty(),
            "{}: parsed to an empty frame",
            path.display()
        );
    }
}

#[test]
fn no_example_sets_inline_style_on_a_node() {
    let dir = format!("{}/../../examples/yaml", env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {dir}: {e}"))
        .map(|entry| entry.expect("dir entry").path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "yaml"))
        .collect();
    files.sort();
    for path in files {
        let src = std::fs::read_to_string(&path).unwrap();
        let frame = stage::proto::parse_yaml_to_frame(&src)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let wire = serde_json::to_value(&frame).unwrap();
        assert!(
            !carries_attrs_style(&wire),
            "{}: node attrs.style is host-owned; sizes are named classes (ADR 0071)",
            path.display()
        );
    }
}
