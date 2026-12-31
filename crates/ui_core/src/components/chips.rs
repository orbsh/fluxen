//! `chips` — a string-array display value drawn as a segmented button group (ADR 0115 §5).
//!
//! Display only: no hover controls, no `dest`, no local state. A single string is normalised to a
//! one-element array so there is one implementation path. `attrs.part` picks the last item, all
//! items, or the first item from that array; no string is split on `/`.

use crate::Ctx;
use crate::class::{common_traits, component_class, external_classes};
use crate::hooks::use_source;
use accrete::Chips;
use leptos::html::*;
use leptos::prelude::*;
use serde_json::Value;

/// Normalise a `slot.value` payload into the string array the component draws.
pub fn segments(value: Option<&Value>) -> Vec<String> {
    let mut out = Vec::new();
    match value {
        Some(Value::String(one)) => {
            if !one.is_empty() {
                out.push(one.clone());
            }
        }
        Some(Value::Array(items)) => {
            for item in items {
                if let Some(text) = item.as_str()
                    && !text.is_empty()
                {
                    out.push(text.to_string());
                }
            }
        }
        _ => {}
    }
    out
}

/// Which array entries the display shows: -1 last, 0 all, 1 first.
pub fn shown_parts(segments: Vec<String>, part: i8) -> Vec<String> {
    match part {
        -1 => segments.last().cloned().into_iter().collect(),
        1 => segments.first().cloned().into_iter().collect(),
        _ => segments,
    }
}

pub fn chips_(accrete: Chips, ctx: &Ctx) -> AnyView {
    let mut own = vec!["chips".to_string()];
    if let Some(id) = accrete.id.as_ref().filter(|id| !id.is_empty()) {
        own.push(id.clone());
    }
    let mut traits: Vec<String> = Vec::new();
    common_traits(&accrete, &mut traits);
    let css = component_class(
        "chips",
        &own.join(" "),
        &traits.join(" "),
        &external_classes(&accrete),
    );
    let part = accrete.part();
    let ctx = ctx.clone();
    let shown = Memo::new(move |_| {
        let value = use_source(&ctx, &accrete);
        shown_parts(segments(value.as_ref()), part)
    });
    div()
        .class(css)
        .attr("role", "group")
        .child(move || {
            shown
                .get()
                .into_iter()
                .map(|text| span().class("chip").child(text).into_any())
                .collect_view()
        })
        .into_any()
}

#[cfg(test)]
mod tests {
    use super::{segments, shown_parts};
    use serde_json::json;

    #[test]
    fn a_single_string_is_one_segment_and_arrays_stay_in_order() {
        assert_eq!(segments(Some(&json!("rust"))), vec!["rust"]);
        assert_eq!(
            segments(Some(&json!(["rust", "wasm"]))),
            vec!["rust", "wasm"]
        );
        assert_eq!(segments(Some(&json!(""))), Vec::<String>::new());
        assert_eq!(segments(Some(&json!(["a", "", "b"]))), vec!["a", "b"]);
        assert_eq!(segments(None), Vec::<String>::new());
    }

    #[test]
    fn part_selects_from_the_array_never_splits_strings() {
        let all = vec!["a/b".to_string(), "c".to_string(), "d".to_string()];
        assert_eq!(shown_parts(all.clone(), 0), all);
        assert_eq!(shown_parts(all.clone(), -1), vec!["d"]);
        assert_eq!(shown_parts(all, 1), vec!["a/b"]);
        assert_eq!(shown_parts(vec!["solo".to_string()], -1), vec!["solo"]);
        assert_eq!(shown_parts(Vec::new(), 1), Vec::<String>::new());
    }
}
