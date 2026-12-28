//! Data path expressions (ADR 0106).
//!
//! A data path is an expression over a value: a variable root and dot segments. `$` is the context
//! variable — the channel's input, the whole value by itself; `$name` is a variable in the same
//! whole-value vocabulary stamp uses (ADR 0037), `$$…` the literal escape. Segments are `.ident`,
//! `.'quoted key'` (single quotes, `\'` and `\\` escapes), or a numeric segment, which is an array
//! index — there is no `[0]` form. A JSON literal whose string leaves are expressions is a
//! construction template: every leaf is evaluated against the same value and the result is built.
//!
//! Structural paths (JSON Pointer for `patch`, tree row paths) keep `/` and are not parsed here.

use serde_json::Value;

/// One step of a path: a member name or an array index.
#[derive(Debug, Clone, PartialEq)]
enum Segment {
    Key(String),
    Index(usize),
}

/// A parsed expression: the root variable (None = `$`) and its segments.
#[derive(Debug, Clone, PartialEq)]
struct Expr<'a> {
    var: Option<&'a str>,
    segments: Vec<Segment>,
}

/// Evaluate a path spec — a string expression or a JSON literal template — against `value`.
pub fn eval(value: &Value, spec: &Value) -> Result<Value, String> {
    match spec {
        Value::String(s) => eval_expr(value, s),
        other => template(value, other),
    }
}

/// Evaluate a string path expression against `value`.
pub fn eval_expr(value: &Value, expr: &str) -> Result<Value, String> {
    let parsed = parse(expr)?;
    let mut cur = match parsed.var {
        None => value.clone(),
        Some(name) => return Err(format!("path {expr:?}: unbound variable `${name}`")),
    };
    for seg in &parsed.segments {
        cur = match (&cur, seg) {
            (Value::Object(map), Segment::Key(key)) => map
                .get(key)
                .cloned()
                .ok_or_else(|| format!("path miss: {expr:?} (no key {key:?})"))?,
            (Value::Array(items), Segment::Index(at)) => items
                .get(*at)
                .cloned()
                .ok_or_else(|| format!("path miss: {expr:?} (no index {at})"))?,
            (Value::Object(_), Segment::Index(_)) => {
                return Err(format!(
                    "path miss: {expr:?} (object needs a key, quote a numeric one)"
                ));
            }
            (Value::Array(_), Segment::Key(key)) => {
                return Err(format!(
                    "path miss: {expr:?} (array index expected, got key {key:?})"
                ));
            }
            _ => return Err(format!("path miss: {expr:?} (hit non-container)")),
        };
    }
    Ok(cur)
}

/// Evaluate a construction template: an object/array literal whose string leaves are expressions
/// (whole-value rule). `$$…` is a literal starting with one `$`; any other string is data.
pub fn template(value: &Value, spec: &Value) -> Result<Value, String> {
    match spec {
        Value::String(s) => {
            if let Some(rest) = s.strip_prefix("$$") {
                Ok(Value::String(format!("${rest}")))
            } else if s.starts_with('$') {
                eval_expr(value, s)
            } else {
                Ok(Value::String(s.clone()))
            }
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(template(value, item)?);
            }
            Ok(Value::Array(out))
        }
        Value::Object(map) => {
            let mut out = serde_json::Map::with_capacity(map.len());
            for (k, v) in map {
                out.insert(k.clone(), template(value, v)?);
            }
            Ok(Value::Object(out))
        }
        other => Ok(other.clone()),
    }
}

/// Parse `<var>('.' segment)*`.
fn parse(expr: &str) -> Result<Expr<'_>, String> {
    let Some(mut rest) = expr.strip_prefix('$') else {
        return Err(format!("path must start with `$`: {expr:?}"));
    };
    let var = if rest.is_empty() || rest.starts_with('.') {
        None
    } else {
        let name = ident(rest)
            .ok_or_else(|| format!("path {expr:?}: expected a name after `$` or `.`"))?;
        rest = &rest[name.len()..];
        Some(name)
    };
    let mut segments = Vec::new();
    while !rest.is_empty() {
        let Some(after) = rest.strip_prefix('.') else {
            return Err(format!(
                "path {expr:?}: expected `.` at {:?}",
                rest
            ));
        };
        rest = after;
        if let Some(quoted) = rest.strip_prefix('\'') {
            let (key, used) = quoted_key(quoted, expr)?;
            segments.push(Segment::Key(key));
            rest = &quoted[used..];
        } else if rest.starts_with(|c: char| c.is_ascii_digit()) {
            let len = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            let digits = &rest[..len];
            if digits.len() > 1 && digits.starts_with('0') {
                return Err(format!(
                    "path {expr:?}: array index must not have a leading zero: {digits:?}"
                ));
            }
            let at: usize = digits
                .parse()
                .map_err(|_| format!("path {expr:?}: bad array index {digits:?}"))?;
            segments.push(Segment::Index(at));
            rest = &rest[len..];
        } else if let Some(key) = ident(rest) {
            segments.push(Segment::Key(key.to_string()));
            rest = &rest[key.len()..];
        } else {
            return Err(format!(
                "path {expr:?}: expected a key, quoted key or index at {:?}",
                rest
            ));
        }
    }
    Ok(Expr { var, segments })
}

/// One identifier: `[A-Za-z_][A-Za-z0-9_]*`. Returns the used prefix.
fn ident(s: &str) -> Option<&str> {
    let mut chars = s.char_indices();
    let (_, first) = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    let mut end = first.len_utf8();
    for (i, c) in chars {
        if c.is_ascii_alphanumeric() || c == '_' {
            end = i + c.len_utf8();
        } else {
            break;
        }
    }
    Some(&s[..end])
}

/// A single-quoted key body (after the opening quote): `\'` and `\\` escape; returns the key and
/// the bytes consumed including the closing quote.
fn quoted_key(s: &str, expr: &str) -> Result<(String, usize), String> {
    let mut out = String::new();
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\'' => return Ok((out, i + 1)),
            '\\' => {
                let Some((_, esc)) = chars.next() else {
                    return Err(format!("path {expr:?}: unterminated escape in quoted key"));
                };
                match esc {
                    '\'' | '\\' => out.push(esc),
                    other => {
                        return Err(format!(
                            "path {expr:?}: unsupported escape `\\{other}` in quoted key"
                        ));
                    }
                }
            }
            other => out.push(other),
        }
    }
    Err(format!("path {expr:?}: unterminated quoted key"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;
    use serde_json::json;

    #[test]
    fn the_context_variable_reads_fields_and_indexes() {
        let v = json!({"a": {"b": [10, 20]}});
        assert_eq!(eval_expr(&v, "$.a.b.1").unwrap(), json!(20));
        assert_eq!(eval_expr(&v, "$").unwrap(), v);
    }

    #[test]
    fn a_quoted_key_names_anything() {
        let v = json!({"a": {"b-123": {"c": true}}});
        assert_eq!(eval_expr(&v, "$.a.'b-123'.c").unwrap(), json!(true));
    }

    #[test]
    fn a_numeric_segment_is_an_index_only() {
        let v = json!({"0": "key", "list": ["x"]});
        assert_eq!(eval_expr(&v, "$.list.0").unwrap(), json!("x"));
        assert_eq!(eval_expr(&v, "$.'0'").unwrap(), json!("key"));
        assert!(eval_expr(&v, "$.0").is_err());
    }

    #[test]
    fn misses_and_malformed_paths_are_errors() {
        let v = json!({"a": 1});
        assert!(eval_expr(&v, "$.b").is_err());
        assert!(eval_expr(&v, "$.a.b").is_err());
        assert!(eval_expr(&v, "/a").is_err());
        assert!(eval_expr(&v, "$.list.01").is_err());
        assert!(eval_expr(&v, "$.list.+1").is_err());
        assert!(eval_expr(&v, "$name.a").is_err());
    }
}
