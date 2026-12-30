//! Generic row query for `tiles` (ADR 0108): sort, filter and paging over the list's rows.
//!
//! Row identity never changes here: the query returns indices into the list in display order, and
//! the renderer keeps the original key for every row. Filtering is a view, not a deletion.
//!
//! Field lookup is generic across the two shapes: a direct child role (a 2D entry's
//! `fields[].key`), a recursive role for a nested card, or a leading-`$` data-path expression
//! evaluated over the row's wire value (ADR 0106). Missing and null both compare as null for
//! sorting; a missing field fails positive predicate comparisons, exactly like FoF's table.

use accrete::classify::Classify;
use accrete::{
    Accrete, AccreteOps, TileCompare, TileOrder, TilePredicate, TileSortKey, TileView, Value,
};
use std::cmp::Ordering;
use std::sync::Arc;

/// Scalar comparable kinds in the same total order as FoF's `Datum`: null < bool < number < string.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Scalar {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
}

impl Scalar {
    fn from_json(value: &serde_json::Value) -> Self {
        match value {
            serde_json::Value::Null => Scalar::Null,
            serde_json::Value::Bool(value) => Scalar::Bool(*value),
            serde_json::Value::Number(value) => {
                Scalar::Number(value.as_f64().unwrap_or(f64::NAN))
            }
            serde_json::Value::String(value) => Scalar::Str(value.clone()),
            // Non-scalars are a hole for query purposes (same as FoF's Datum).
            serde_json::Value::Array(_) | serde_json::Value::Object(_) => Scalar::Null,
        }
    }

    fn from_value(value: &Value) -> Self {
        Self::from_json(&accrete::json::to_value(value))
    }

    fn rank(&self) -> u8 {
        match self {
            Scalar::Null => 0,
            Scalar::Bool(_) => 1,
            Scalar::Number(_) => 2,
            Scalar::Str(_) => 3,
        }
    }

    pub(crate) fn cmp_total(&self, other: &Self) -> Ordering {
        self.rank().cmp(&other.rank()).then_with(|| match (self, other) {
            (Scalar::Null, Scalar::Null) => Ordering::Equal,
            (Scalar::Bool(a), Scalar::Bool(b)) => a.cmp(b),
            (Scalar::Number(a), Scalar::Number(b)) => a.total_cmp(b),
            (Scalar::Str(a), Scalar::Str(b)) => a.cmp(b),
            _ => Ordering::Equal,
        })
    }

    fn as_number(&self) -> Option<f64> {
        match self {
            Scalar::Number(value) => Some(*value),
            _ => None,
        }
    }
}

/// A node's scalar value: its own `source.default` first, then the first non-null child's value.
/// That covers a 2D field cell (text/input) and a card's nested field node (a loom wrapping an
/// input) without the query knowing any component type.
fn scalar_of_node(node: &Accrete) -> Scalar {
    if let Some(source) = node.value_source()
        && let Some(default) = source.default
    {
        return Scalar::from_value(&default);
    }
    if let Some(children) = node.borrow_children() {
        for child in children {
            let scalar = scalar_of_node(child);
            if !matches!(scalar, Scalar::Null) {
                return scalar;
            }
        }
    }
    Scalar::Null
}

fn find_child<'a>(node: &'a Accrete, key: &str) -> Option<&'a Accrete> {
    let children = node.borrow_children()?;
    children
        .iter()
        .find(|child| child.get_role().as_deref() == Some(key))
}

fn find_selector<'a>(node: &'a Accrete, key: &str) -> Option<&'a Accrete> {
    if let Some(child) = find_child(node, key) {
        return Some(child);
    }
    let children = node.borrow_children()?;
    children
        .iter()
        .find_map(|child| find_selector(child, key))
}

/// Resolve one row's query key. A missing field is `None`; a present field with no scalar value is
/// `Some(Null)`.
pub(crate) fn field_value(row: &Accrete, field: &str) -> Option<Scalar> {
    if let Some(child) = find_selector(row, field) {
        return Some(scalar_of_node(child));
    }
    if field.starts_with('$')
        && let Ok(wire) = serde_json::to_value(row)
        && let Ok(value) =
            accrete::path::eval(&wire, &serde_json::Value::String(field.to_string()))
    {
        return Some(Scalar::from_json(&value));
    }
    None
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0, 0);
    let (mut star, mut retry) = (None, 0);
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            retry = t;
            p += 1;
        } else if let Some(start) = star {
            p = start + 1;
            retry += 1;
            t = retry;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

pub(crate) fn eval_predicate(predicate: &TilePredicate, row: &Accrete) -> bool {
    match predicate {
        TilePredicate::Compare { field, cmp, value } => {
            let Some(left) = field_value(row, field) else {
                return false;
            };
            let right = Scalar::from_value(value);
            let ordering = left.cmp_total(&right);
            match cmp {
                TileCompare::Eq => ordering == Ordering::Equal,
                TileCompare::Ne => ordering != Ordering::Equal,
                TileCompare::Lt => ordering == Ordering::Less,
                TileCompare::Le => ordering != Ordering::Greater,
                TileCompare::Gt => ordering == Ordering::Greater,
                TileCompare::Ge => ordering != Ordering::Less,
            }
        }
        TilePredicate::And { clauses } => {
            clauses.iter().all(|clause| eval_predicate(clause, row))
        }
        TilePredicate::Or { clauses } => {
            clauses.iter().any(|clause| eval_predicate(clause, row))
        }
        TilePredicate::Not { clause } => !eval_predicate(clause, row),
        TilePredicate::IsNull { field } => {
            matches!(field_value(row, field), None | Some(Scalar::Null))
        }
        TilePredicate::NotNull { field } => {
            !matches!(field_value(row, field), None | Some(Scalar::Null))
        }
        TilePredicate::In { field, values } => field_value(row, field).is_some_and(|left| {
            values
                .iter()
                .any(|value| left.cmp_total(&Scalar::from_value(value)) == Ordering::Equal)
        }),
        TilePredicate::Like {
            field,
            pattern,
            ignore_case,
        } => match field_value(row, field) {
            Some(Scalar::Str(text)) => {
                if *ignore_case {
                    wildcard_match(&pattern.to_lowercase(), &text.to_lowercase())
                } else {
                    wildcard_match(pattern, &text)
                }
            }
            _ => false,
        },
        TilePredicate::Between { field, low, high } => field_value(row, field)
            .and_then(|value| value.as_number())
            .is_some_and(|number| number >= *low && number <= *high),
    }
}

fn compare_rows(
    left: &Accrete,
    right: &Accrete,
    sort: &[TileSortKey],
) -> Ordering {
    for key in sort {
        let left_value = field_value(left, &key.field).unwrap_or(Scalar::Null);
        let right_value = field_value(right, &key.field).unwrap_or(Scalar::Null);
        let ordering = left_value.cmp_total(&right_value);
        let ordering = match key.order {
            TileOrder::Asc => ordering,
            TileOrder::Desc => ordering.reverse(),
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    Ordering::Equal
}

/// Apply filter → stable multi-key sort → page to the row list and return raw indices in display
/// order. `page_size == 0` keeps all rows; an out-of-range page clamps to the last page.
pub(crate) fn query_indices(rows: &[Arc<Accrete>], view: &TileView) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rows.len())
        .filter(|&index| {
            view.filter
                .as_ref()
                .is_none_or(|predicate| eval_predicate(predicate, rows[index].as_ref()))
        })
        .collect();
    if !view.sort.is_empty() {
        order.sort_by(|&left, &right| {
            compare_rows(rows[left].as_ref(), rows[right].as_ref(), &view.sort)
        });
    }
    if view.page_size == 0 || order.is_empty() {
        return order;
    }
    let total_pages = order.len().div_ceil(view.page_size);
    let page = view.page.min(total_pages.saturating_sub(1));
    let start = page.saturating_mul(view.page_size);
    order.into_iter().skip(start).take(view.page_size).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(value: serde_json::Value) -> Arc<Accrete> {
        Arc::new(serde_json::from_value(value).expect("accrete node"))
    }

    fn entry(id: &str, fields: serde_json::Value) -> Arc<Accrete> {
        let mut children = Vec::new();
        for (key, value) in fields.as_object().unwrap() {
            children.push(json!({
                "type": "text",
                "attrs": {"role": key},
                "slot": {"value": {"default": value}}
            }));
        }
        node(json!({"type": "entry", "id": id, "children": children}))
    }

    fn view(value: serde_json::Value) -> TileView {
        serde_json::from_value(value).expect("view")
    }

    #[test]
    fn sorts_multi_key_stably_with_null_first() {
        let rows = vec![
            entry("a", json!({"name": "b", "score": 2})),
            entry("b", json!({"name": "a", "score": 3})),
            entry("c", json!({"name": "a", "score": 1})),
            entry("d", json!({"name": null, "score": 9})),
        ];
        let v = view(json!({"sort": [
            {"field": "name", "order": "asc"},
            {"field": "score", "order": "desc"}
        ]}));
        let order: Vec<usize> = query_indices(&rows, &v);
        assert_eq!(order, vec![3, 1, 2, 0], "null first, then name asc/score desc");
    }

    #[test]
    fn filters_with_the_fof_predicate_vocabulary() {
        let rows = vec![
            entry("a", json!({"name": "Alpha", "score": 2, "note": null})),
            entry("b", json!({"name": "beta", "score": 7})),
            entry("c", json!({"name": "Alpine", "score": 12})),
        ];
        let v = view(json!({
            "filter": {"op": "and", "clauses": [
                {"op": "like", "field": "name", "pattern": "al*", "ignore_case": true},
                {"op": "between", "field": "score", "low": 1, "high": 20},
                {"op": "is_null", "field": "note"}
            ]}
        }));
        assert_eq!(query_indices(&rows, &v), vec![0, 2]);

        let v = view(json!({"filter": {
            "op": "or", "clauses": [
                {"op": "compare", "field": "score", "cmp": "gt", "value": 10},
                {"op": "in", "field": "name", "values": ["beta"]}
            ]
        }}));
        assert_eq!(query_indices(&rows, &v), vec![1, 2]);

        let v = view(json!({"filter": {"op": "not", "clause": {
            "op": "compare", "field": "score", "cmp": "gt", "value": 5
        }}}));
        assert_eq!(query_indices(&rows, &v), vec![0]);
    }

    #[test]
    fn pages_after_filter_and_sort_and_clamps() {
        let rows = vec![
            entry("a", json!({"score": 1})),
            entry("b", json!({"score": 4})),
            entry("c", json!({"score": 2})),
            entry("d", json!({"score": 3})),
        ];
        let v = view(json!({
            "sort": [{"field": "score", "order": "asc"}],
            "page": 9,
            "page_size": 2
        }));
        assert_eq!(query_indices(&rows, &v), vec![3, 1], "clamped to last page");
        let all = view(json!({"page_size": 0, "page": 5}));
        assert_eq!(query_indices(&rows, &all), vec![0, 1, 2, 3]);
    }

    #[test]
    fn one_dimensional_rows_use_nested_selectors_and_paths() {
        let rows = vec![
            node(json!({"type": "frame", "children": [
                {"type": "text", "attrs": {"role": "price"}, "slot": {"value": {"default": 3}}},
                {"type": "text", "slot": {"value": {"default": "x"}}}
            ]})),
            node(json!({"type": "frame", "children": [
                {"type": "text", "attrs": {"role": "price"}, "slot": {"value": {"default": 1}}},
                {"type": "text", "slot": {"value": {"default": "y"}}}
            ]})),
        ];
        let v = view(json!({"sort": [{"field": "price", "order": "asc"}]}));
        assert_eq!(query_indices(&rows, &v), vec![1, 0]);
    }
}
