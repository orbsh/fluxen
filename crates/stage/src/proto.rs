//! Wire payloads between CLI and mirror. The mirror never inspects payloads;
//! it routes raw bytes between peers. What crosses the socket is the **action
//! list** — the shape `content::Content<Accrete>` defines, and the only thing
//! the renderer decodes (ADR 0021 decision 6).
//!
//! stage has **no envelope**: it has one verb (draw), so an `ev` would only
//! restate that, a `sender` would be a field no reader has, and `created` was
//! wrote by nobody since it appeared. A host with real verbs of its own (prism:
//! `connected`, `init.error`, `echo.result`) wraps its own frames; this one
//! sends the list.
//!
//! KDL was retired (2026-10-02, user ruling: maintain YAML/JSON only — the
//! hand-maintained KDL layer kept drifting from the wire shape: unlisted
//! fields dropped or 400'd, layout wraps forced into `Content::Create`
//! with a stray event name, examples silently diverging from the YAML
//! originals they mirrored).

use serde::Deserialize;

/// Parse a YAML document into the frame itself: the action list (one item or an
/// array — the fluxora file shape: `action:/event:/data:` heads). The action
/// survives: create/set/append/patch/remove/tmpl files are all first-class.
pub fn parse_yaml_to_frame(
    src: &str,
) -> Result<Vec<content::Content<accrete::Accrete>>, crate::error::ParseError> {
    // serde_yaml deserializes straight into the typed Content<Accrete> — the
    // current accrete shape (children + tagged bind), NOT fluxora's retired
    // `sub:` form. One item or an array is the wire's one-or-many shape, spelled
    // once in `content`, so a single-action file and a single append agree.
    #[derive(Deserialize)]
    struct ContentItems(
        #[serde(deserialize_with = "content::one_or_many")] Vec<content::Content<accrete::Accrete>>,
    );
    let ContentItems(items) =
        serde_yaml::from_str(src).map_err(|e| crate::error::ParseError { msg: e.to_string() })?;
    // serde ignores unknown fields, so fluxora's retired `sub:` would be
    // silently DROPPED (empty subtree, no error) — refuse it explicitly.
    if let Ok(v) = serde_yaml::from_str::<serde_yaml::Value>(src) {
        if has_retired_key(&v) {
            return Err(crate::error::ParseError {
                msg: "retired fluxora key `sub:` found — migrate to `children:`".into(),
            });
        }
        if let Some(msg) = illegal_channel(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = dead_end_drop(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = header_without_fields(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = stepper_without_window(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = tiles_conflict(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = candidates_children_conflict(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = retired_stage(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = retired_header_rows(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = retired_template_body(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = container_source_default(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = flatten_conflict(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = pill_conflict(&v) {
            return Err(crate::error::ParseError { msg });
        }
        if let Some(msg) = remote_merge(&v) {
            return Err(crate::error::ParseError { msg });
        }
    }
    let content = items;
    if content.is_empty() {
        return Err(crate::error::ParseError {
            msg: "yaml document has no content items".into(),
        });
    }
    Ok(content)
}

/// Recursive walk over the raw YAML tree for the retired `sub:` key.
fn has_retired_key(v: &serde_yaml::Value) -> bool {
    match v {
        serde_yaml::Value::Mapping(m) => m
            .iter()
            .any(|(k, val)| k.as_str() == Some("sub") || has_retired_key(val)),
        serde_yaml::Value::Sequence(s) => s.iter().any(has_retired_key),
        _ => false,
    }
}

/// A node without a write channel carrying `sink:` — serde would silently drop that key (most node structs take no unknown
/// fields, but there is no `deny_unknown_fields`, because once the internally tagged enum arms are tightened, schemars expands every arm
/// inline and the named types under `$defs` disappear with it, leaving the SDK generator to number them by order). So the "took a channel
/// it does not support" error is reported loudly here, rather than inside serde.
///
/// `input` and `select` are not in the list: they no longer have the field at all and refuse it in serde (ADR 0032 §2), so this
/// check would never see them get that far. Neither is `button`: its sink was a confirm-key marker, not a channel, and ADR 0039 §2
/// dropped it — the enclosing loom's `submit` set is what names the timing.
fn illegal_channel(v: &serde_yaml::Value) -> Option<String> {
    const WRITERS: &[&str] = &["addon", "loom", "frame", "tag", "chart"];
    match v {
        serde_yaml::Value::Mapping(m) => {
            let kind = m.get("type").and_then(|t| t.as_str());
            if let Some(kind) = kind {
                let tree_mode = kind == "tiles"
                    && m.get("attrs")
                        .and_then(|a| a.as_mapping())
                        .and_then(|a| a.get(serde_yaml::Value::String("tree".into())))
                        .and_then(|t| t.as_bool())
                        .unwrap_or(false);
                if m.contains_key("sink") && !WRITERS.contains(&kind) && !tree_mode {
                    return Some(format!(
                        "node `{kind}` has no `sink` channel — it only reads; \
                         move the value into `source:` or use a node that writes"
                    ));
                }
            }
            m.iter().find_map(|(_, val)| illegal_channel(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(illegal_channel),
        _ => None,
    }
}

/// A drop that cannot emit is a dead end (ADR 0034): `accept` promises the box takes
/// cargo, and `sink` is the only way the landing says what arrived. Nothing downstream
/// can repair that, so it is refused where every other impossible frame is — at load,
/// next to `illegal_channel` (same reason: serde would take the key and drop it).
fn dead_end_drop(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            let accepts = m
                .get("attrs")
                .and_then(|a| a.get("accept"))
                .is_some_and(|a| !a.is_null());
            let kind = m.get("type").and_then(|t| t.as_str()).unwrap_or("frame");
            if kind == "frame" && accepts && !m.contains_key("sink") && !m.contains_key("dest") {
                return Some(format!(
                    "node `{kind}` has `attrs.accept` but no `sink` — a drop that cannot \
                     emit is a dead end; add `sink: {{slot: <event name or local slot>}}`"
                ));
            }
            m.iter().find_map(|(_, val)| dead_end_drop(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(dead_end_drop),
        _ => None,
    }
}

/// A header cell is derived from a field key (ADR 0031 §4): with no fields there is no key to
/// derive one from, so `attrs.header` on a `tiles` without `attrs.fields` can never render. Same
/// rule as `dead_end_drop` — refused at load, because serde would take the key and draw nothing.
fn header_without_fields(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            let kind = m.get("type").and_then(|t| t.as_str());
            let attrs = m.get("attrs");
            let headed = attrs
                .and_then(|a| a.get("header"))
                .is_some_and(|h| !h.is_null());
            // An empty field list is the same as none: a grid with no fields has no cells, so
            // the renderer treats `fields: []` as absent and so does this check.
            let fielded = attrs
                .and_then(|a| a.get("fields"))
                .and_then(|c| c.as_sequence())
                .is_some_and(|c| !c.is_empty());
            if kind == Some("tiles") && headed && !fielded {
                return Some(
                    "node `tiles` has `attrs.header` but no `attrs.fields` — a header cell is \
                     derived from a field key, so it can never render; add `attrs.fields: \
                     [{key: <entry field>}]`"
                        .into(),
                );
            }
            m.iter().find_map(|(_, val)| header_without_fields(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(header_without_fields),
        _ => None,
    }
}

/// Tiles axes (ADR 0098, ADR 0099) must agree with each other before draw:
/// - `attrs.wrap` is retired; geometry is `attrs.overflow` and header side is `attrs.header.side`.
/// - a 2D grid (`fields`) accepts only `overflow: grow` (absent defaults to grow);
/// - `overflow: stack` needs a horizontal main axis (`dir: row` or `row-reverse`);
/// - `min_column` is a parameter of the cross-axis `wrap` and stays a 1D wall.
///
/// Refused at load with the offending key named, like the other contradiction checks.
fn tiles_conflict(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            if m.get("type").and_then(|t| t.as_str()) == Some("tiles") {
                let attrs = m.get("attrs");
                if attrs
                    .and_then(|a| a.get("wrap"))
                    .is_some_and(|w| !w.is_null())
                {
                    return Some(
                        "node `tiles` has retired `attrs.wrap` — geometry overflow is \
                         `attrs.overflow: wrap | wrap-reverse | grow | stack`, and the header \
                         side is `attrs.header.side: start | end`"
                            .into(),
                    );
                }
                let fielded = attrs
                    .and_then(|a| a.get("fields"))
                    .and_then(|f| f.as_sequence())
                    .is_some_and(|f| !f.is_empty());
                let overflow = attrs
                    .and_then(|a| a.get("overflow"))
                    .and_then(|o| o.as_str())
                    .filter(|o| !o.is_empty());
                let dir = attrs.and_then(|a| a.get("dir")).and_then(|d| d.as_str());
                if let Some(ov) = overflow {
                    if !matches!(ov, "wrap" | "wrap-reverse" | "grow" | "stack") {
                        return Some(format!(
                            "node `tiles` has unknown `attrs.overflow: {ov}` — expected \
                             `wrap | wrap-reverse | grow | stack`"
                        ));
                    }
                    if fielded && ov != "grow" {
                        return Some(format!(
                            "node `tiles` has `attrs.overflow: {ov}` with `attrs.fields` — a \
                             2D grid accepts only `overflow: grow` (or absent); drop \
                             `overflow` or use `overflow: grow`"
                        ));
                    }
                    if !fielded
                        && ov == "stack"
                        && !matches!(dir, Some("row") | Some("row-reverse"))
                    {
                        return Some(
                            "node `tiles` has `attrs.overflow: stack` without `attrs.dir: row` \
                             or `row-reverse` — stack switches a horizontal main axis to a column"
                                .into(),
                        );
                    }
                }
                let min = attrs
                    .and_then(|a| a.get("min_column"))
                    .filter(|v| !v.is_null());
                let rules = attrs.and_then(|a| a.get("rules")).filter(|r| !r.is_null());
                if rules.is_some() && !fielded {
                    return Some(
                        "node `tiles` has `attrs.rules` without `attrs.fields` — rules are a \
                         2D grid feature; add `attrs.fields` or drop `rules`"
                            .into(),
                    );
                }
                let windowed = attrs
                    .and_then(|a| a.get("window"))
                    .is_some_and(|w| !w.is_null());
                let followed = attrs
                    .and_then(|a| a.get("follow"))
                    .is_some_and(|f| !f.is_null());
                if followed && windowed {
                    return Some(
                        "node `tiles` has `attrs.follow` with `attrs.window` — tail-follow belongs \
                         to an all-items scrolling list; drop `follow` or `window`"
                            .into(),
                    );
                }
                if let Some(indicator) = attrs
                    .and_then(|a| a.get("indicator"))
                    .filter(|i| !i.is_null())
                {
                    let word = indicator.as_str();
                    if !matches!(word, Some("top" | "bottom" | "left" | "right")) {
                        return Some(
                            "node `tiles` has an invalid `attrs.indicator` — expected \
                             `top | bottom | left | right`"
                                .into(),
                        );
                    }
                    if !windowed {
                        return Some(
                            "node `tiles` has `attrs.indicator` without `attrs.window` — the \
                             indicator is the window's state display; add `window` or drop \
                             `indicator`"
                                .into(),
                        );
                    }
                }
                if let Some(min) = min {
                    if min.as_str().is_some_and(|s| s.trim().is_empty()) {
                        return Some(
                            "node `tiles` has an empty `attrs.min_column` — it is a CSS length \
                             such as `22rem` (`minmax(min(<value>, 100%), 1fr)`)"
                                .into(),
                        );
                    }
                    if fielded {
                        return Some(
                            "node `tiles` has both `attrs.min_column` and `attrs.fields` — \
                             `min_column` is a one-dimensional card wall; drop `fields` (the 2D \
                             grid) or drop `min_column`"
                                .into(),
                        );
                    }
                    if let Some(dir) = attrs
                        .and_then(|a| a.get("dir"))
                        .and_then(|d| d.as_str())
                        .filter(|d| *d != "row")
                    {
                        return Some(format!(
                            "node `tiles` has `attrs.min_column` with `attrs.dir: {dir}` — the \
                             card wall flows row-major; omit `dir` or say `dir: row`"
                        ));
                    }
                    match overflow {
                        Some("wrap") => {}
                        Some(ov) => {
                            return Some(format!(
                                "node `tiles` has `attrs.min_column` with `attrs.overflow: {ov}` \
                                 — `min_column` is a parameter of `overflow: wrap`; omit \
                                 `overflow` or say `overflow: wrap`"
                            ));
                        }
                        None => {
                            return Some(
                                "node `tiles` has `attrs.min_column` without `attrs.overflow` — \
                                 `min_column` is a parameter of the cross-axis wrap; add \
                                 `attrs.overflow: wrap`"
                                    .into(),
                            );
                        }
                    }
                }
            }
            m.iter().find_map(|(_, val)| tiles_conflict(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(tiles_conflict),
        _ => None,
    }
}

/// A `step` moves a window and nothing else, so a stepper on a `tiles` that says no `window` is a
/// clock ticking for nobody: either the frame wants a window (`{size: 1}` for a page or a marquee)
/// or it does not want the step.
fn stepper_without_window(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            let kind = m.get("type").and_then(|t| t.as_str());
            let attrs = m.get("attrs");
            let stepped = attrs
                .and_then(|a| a.get("step"))
                .is_some_and(|s| !s.is_null());
            let windowed = attrs
                .and_then(|a| a.get("window"))
                .is_some_and(|w| !w.is_null());
            if kind == Some("tiles") && stepped && !windowed {
                return Some(
                    "node `tiles` has `attrs.step` but no `attrs.window` — a stepper only advances \
                     a window; add `attrs.window: {size: 1}` (one item on stage) or drop the step"
                        .into(),
                );
            }
            m.iter().find_map(|(_, val)| stepper_without_window(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(stepper_without_window),
        _ => None,
    }
}

/// `attrs.stage` was the count before ADR 0031's `window`: the attribute bag drops keys it does not
/// know, so a frame that still says `stage: one` would silently lay every item out. Refused at
/// load, with the spelling that replaced it.
fn retired_stage(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            let kind = m.get("type").and_then(|t| t.as_str());
            let staged = m
                .get("attrs")
                .and_then(|a| a.get("stage"))
                .is_some_and(|s| !s.is_null());
            if kind == Some("tiles") && staged {
                return Some(
                    "node `tiles` has `attrs.stage`, which is gone — the count of items on stage \
                     is `attrs.window: {size: N}` (`size: 1` is what `stage: one` meant)"
                        .into(),
                );
            }
            m.iter().find_map(|(_, val)| retired_stage(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(retired_stage),
        _ => None,
    }
}

/// `attrs.header.rows` was where the header's layers lived before `dir` could make the header a
/// column (ADR 0035). The attribute bag drops keys it does not know, so a frame that still says
/// `rows: 2` would silently render one layer — refused at load, with the spelling that replaced it.
fn retired_header_rows(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            let kind = m.get("type").and_then(|t| t.as_str());
            let rows = m
                .get("attrs")
                .and_then(|a| a.get("header"))
                .and_then(|h| h.get("rows"))
                .is_some_and(|r| !r.is_null());
            if kind == Some("tiles") && rows {
                return Some(
                    "node `tiles` has `attrs.header.rows`, which is gone — a header is not \
                     necessarily a row now (`dir: row` makes it a column), so the count of header \
                     layers is `attrs.header.layers: 1 | 2`"
                        .into(),
                );
            }
            m.iter().find_map(|(_, val)| retired_header_rows(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(retired_header_rows),
        _ => None,
    }
}

/// A `tmpl` whose body is still a string is the retired `{{key}}` form (ADR 0037): a
/// definition is the node tree itself now. serde would take the string and the renderer
/// would reject it at registration — refused here instead, with the spelling that replaced it.
fn retired_template_body(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            if m.get("action").and_then(|a| a.as_str()) == Some("tmpl")
                && m.get("data").is_some_and(|d| d.is_string())
            {
                return Some(
                    "a `tmpl` body is a node tree, not a `{{key}}` JSON string — write the \
                     tree under `data:` and put `\"$name\"` (the whole value) where a value \
                     goes; list the names it takes in `params:`"
                        .into(),
                );
            }
            m.iter().find_map(|(_, val)| retired_template_body(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(retired_template_body),
        _ => None,
    }
}

/// A container's default content is its `children` (ADR 0067), so a `source.default` on one is
/// refused at load: it was never read, and a silently ignored default reads as one that works.
///
/// A `set` / `append` / `tmpl` payload is not a drawing: a node there may carry a value default on
/// purpose — that is how a module's data rides in a slot (ADR 0059) — so the walk stops at those.
fn container_source_default(v: &serde_yaml::Value) -> Option<String> {
    const CONTAINERS: &[&str] = &["frame", "tiles"];
    const PAYLOADS: &[&str] = &["set", "append", "tmpl"];
    match v {
        serde_yaml::Value::Mapping(m) => {
            let action = m.get("action").and_then(|a| a.as_str());
            if action.is_some_and(|a| PAYLOADS.contains(&a)) {
                return None;
            }
            let kind = m.get("type").and_then(|t| t.as_str());
            let defaulted = m
                .get("source")
                .and_then(|s| s.get("default"))
                .is_some_and(|d| !d.is_null());
            if let Some(kind) = kind {
                if CONTAINERS.contains(&kind) && defaulted {
                    return Some(format!(
                        "node `{kind}` has `source.default` — a container's default content is its \
                         `children`, because a value is not a subtree (ADR 0067)"
                    ));
                }
            }
            m.iter().find_map(|(_, val)| container_source_default(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(container_source_default),
        _ => None,
    }
}

/// A loom that pulls its child looms' keys (`attrs.flatten`, ADR 0072) has one key space for the
/// packed object, so a collision between a pulled key and any other key in that scope is refused at
/// load. Only direct child looms are pulled: whether a deeper loom is flattened is decided by that
/// child's own `flatten`, and the walk follows it the same way the renderer does.
fn flatten_conflict(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            let kind = m.get("type").and_then(|t| t.as_str());
            let flatten = m
                .get("attrs")
                .and_then(|a| a.get("flatten"))
                .and_then(|f| f.as_bool())
                .unwrap_or(false);
            if kind == Some("loom") && flatten {
                let mut seen = Vec::new();
                let mut dups = Vec::new();
                if let Some(serde_yaml::Value::Sequence(children)) = m.get("children") {
                    for child in children {
                        flatten_keys(child, true, &mut seen, &mut dups);
                    }
                }
                if let Some(name) = dups.first() {
                    return Some(format!(
                        "loom flatten conflict: key {name:?} appears twice in the flattened scope — \
                         a pulled child-loom tag collides with another key; keep every tag unique"
                    ));
                }
            }
            m.iter().find_map(|(_, val)| flatten_conflict(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(flatten_conflict),
        _ => None,
    }
}

/// ADR 0115: a picker's option rows have one shape — `children` (default) + `options` slot +
/// `roles` templates; the closed word list `kind.candidates` is a shortcut for text menus and must
/// not coexist with explicit `children` rows.
fn candidates_children_conflict(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            if m.get("type").and_then(|t| t.as_str()) == Some("picker") {
                let has_children = m
                    .get("children")
                    .and_then(|c| c.as_sequence())
                    .is_some_and(|s| !s.is_empty());
                let has_candidates = m
                    .get("attrs")
                    .and_then(|a| a.get("kind"))
                    .and_then(|k| k.as_mapping())
                    .and_then(|k| k.get("candidates"))
                    .and_then(|c| c.as_sequence())
                    .is_some_and(|s| !s.is_empty());
                if has_children && has_candidates {
                    return Some(
                        "picker option conflict: `kind.candidates` is the closed-word shortcut and \
                         `children` are explicit option rows; give one"
                            .into(),
                    );
                }
            }
            m.iter().find_map(|(_, val)| candidates_children_conflict(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(candidates_children_conflict),
        _ => None,
    }
}

/// A `picker`'s pill shape is a single-choice menu drawn as a capsule with a sliding thumb (ADR 0075).
/// It cannot fold, cannot be multiple and cannot run as a column; refuse the contradictory combos at
/// load instead of silently picking one meaning. Only a menu (kind absent or `text`) can be a pill.
fn pill_conflict(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            if m.get("type").and_then(|t| t.as_str()) == Some("picker") {
                let attrs = m.get("attrs");
                let pill = attrs
                    .and_then(|a| a.get("pill"))
                    .and_then(|p| p.as_bool())
                    .unwrap_or(false);
                if pill {
                    let kind = attrs.and_then(|a| a.get("kind"));
                    let is_menu = match kind {
                        None => true,
                        Some(serde_yaml::Value::String(s)) => s == "text",
                        Some(serde_yaml::Value::Mapping(km)) => {
                            km.get("type").and_then(|t| t.as_str()) == Some("text")
                        }
                        _ => false,
                    };
                    if !is_menu {
                        return Some(
                            "picker pill conflict: `attrs.pill` is a shape of the menu (kind absent or \
                             `kind: text` / `{type: text}`); a slider, switch or colour is another component"
                                .into(),
                        );
                    }
                    if attrs
                        .and_then(|a| a.get("multiple"))
                        .and_then(|b| b.as_bool())
                        .unwrap_or(false)
                    {
                        return Some(
                            "picker pill conflict: `attrs.multiple` conflicts with the single-choice pill \
                             shape — one thumb cannot mark several choices; drop `multiple`"
                                .into(),
                        );
                    }
                    if attrs
                        .and_then(|a| a.get("expand"))
                        .and_then(|b| b.as_bool())
                        .unwrap_or(false)
                    {
                        return Some(
                            "picker pill conflict: `attrs.expand` conflicts with the pill shape — the capsule \
                             shows every choice at once; drop `expand`"
                                .into(),
                        );
                    }
                    if let Some(dir) = attrs.and_then(|a| a.get("dir")).and_then(|d| d.as_str()) {
                        if matches!(dir, "col" | "col-reverse") {
                            return Some(
                                "picker pill conflict: the pill track is horizontal; `attrs.dir: col` \
                                 cannot apply — leave `dir` absent or use `row`"
                                    .into(),
                            );
                        }
                    }
                }
            }
            m.iter().find_map(|(_, val)| pill_conflict(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(pill_conflict),
        _ => None,
    }
}

/// `sink.merge` is the local half only (ADR 0106): a sink whose scope is `remote` alone would
/// quietly ignore it, so it is refused at load rather than read as a merge that did not happen.
fn remote_merge(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::Mapping(m) => {
            if let Some(sink) = m.get("sink").or_else(|| m.get("dest").and_then(|d| d.get("value"))) {
                let merge = sink.get("merge").and_then(|x| x.as_bool()).unwrap_or(false);
                let scope = sink
                    .get("scope")
                    .and_then(|x| x.as_str())
                    .unwrap_or("remote");
                if merge && scope == "remote" {
                    let kind = m.get("type").and_then(|t| t.as_str()).unwrap_or("node");
                    return Some(format!(
                        "node `{kind}`: `sink.merge: true` is the local half only, but its scope \
                         is `remote` — add `local`/`both` or drop `merge`"
                    ));
                }
            }
            m.iter().find_map(|(_, val)| remote_merge(val))
        }
        serde_yaml::Value::Sequence(s) => s.iter().find_map(remote_merge),
        _ => None,
    }
}

/// The keys a node contributes to a loom's scope on the YAML tree: a tagged input/picker is one
/// key; a nested loom is its own `tag` or, when the enclosing loom pulls, its scope keys instead.
fn flatten_keys(
    node: &serde_yaml::Value,
    pull: bool,
    seen: &mut Vec<String>,
    dups: &mut Vec<String>,
) {
    let serde_yaml::Value::Mapping(m) = node else {
        return;
    };
    let kind = m.get("type").and_then(|t| t.as_str());
    match kind {
        Some("loom") => {
            if pull {
                let child_flatten = m
                    .get("attrs")
                    .and_then(|a| a.get("flatten"))
                    .and_then(|f| f.as_bool())
                    .unwrap_or(false);
                if let Some(serde_yaml::Value::Sequence(children)) = m.get("children") {
                    for child in children {
                        flatten_keys(child, child_flatten, seen, dups);
                    }
                }
            } else if let Some(tag) = tag_of(m) {
                push_key(tag, seen, dups);
            }
        }
        Some("input") | Some("picker") => {
            if let Some(tag) = tag_of(m) {
                push_key(tag, seen, dups);
            }
        }
        _ => {
            if let Some(serde_yaml::Value::Sequence(children)) = m.get("children") {
                for child in children {
                    flatten_keys(child, pull, seen, dups);
                }
            }
        }
    }
}

fn tag_of(m: &serde_yaml::Mapping) -> Option<String> {
    m.get("tag")
        .and_then(|t| t.as_str())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

fn push_key(name: String, seen: &mut Vec<String>, dups: &mut Vec<String>) {
    if seen.contains(&name) {
        dups.push(name);
    } else {
        seen.push(name);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        container_source_default, dead_end_drop, flatten_conflict, header_without_fields,
        illegal_channel, pill_conflict, remote_merge, retired_header_rows, retired_stage,
        retired_template_body, stepper_without_window, tiles_conflict,
    };

    fn y(src: &str) -> serde_yaml::Value {
        serde_yaml::from_str(src).expect("yaml")
    }

    #[test]
    fn a_pill_menu_refuses_the_shapes_that_contradict_it() {
        let ok = y("type: picker\nattrs: {pill: true, kind: {type: text, candidates: [a, b]}}\n");
        assert!(pill_conflict(&ok).is_none());

        let multi = y("type: picker\nattrs: {pill: true, multiple: true}\n");
        let msg = pill_conflict(&multi).expect("multiple conflicts with pill");
        assert!(msg.contains("multiple"), "{msg}");

        let folded = y("type: picker\nattrs: {pill: true, expand: true}\n");
        let msg = pill_conflict(&folded).expect("expand conflicts with pill");
        assert!(msg.contains("expand"), "{msg}");

        let column = y("type: picker\nattrs: {pill: true, dir: col}\n");
        let msg = pill_conflict(&column).expect("column conflicts with pill");
        assert!(msg.contains("dir"), "{msg}");

        let boolean = y("type: picker\nattrs: {pill: true, kind: bool}\n");
        let msg = pill_conflict(&boolean).expect("a switch is not a menu pill");
        assert!(msg.contains("menu"), "{msg}");

        let plain = y("type: picker\nattrs: {multiple: true, kind: bool}\n");
        assert!(pill_conflict(&plain).is_none());
    }

    #[test]
    fn a_container_defaults_its_children_not_a_value() {
        let bad = y("type: tiles\nsource: {slot: rows, default: 3}\nchildren: []\n");
        let msg = container_source_default(&bad).expect("source.default on a container");
        assert!(msg.contains("children"), "{msg}");

        // No `default`: a container's source is an address only.
        let ok = y("type: tiles\nsource: {slot: rows}\nchildren: [{type: text}]\n");
        assert!(container_source_default(&ok).is_none());

        // A value-bearing node keeps its literal — this is the one node class that defaults a value.
        let text = y("type: text\nsource: {default: hi}\n");
        assert!(container_source_default(&text).is_none());

        // A slot payload is not a drawing: the frame that carries a module's data holds it in
        // `source.default` on purpose (ADR 0059).
        let payload =
            y("action: set\nslot: graph\ndata:\n  type: frame\n  source: {default: {nodes: []}}\n");
        assert!(container_source_default(&payload).is_none());
    }

    #[test]
    fn merge_is_the_local_half_only() {
        let ok = y("type: loom\ndest: {value: {name: cfg, scope: local, merge: true}}\nchildren: []\n");
        assert!(remote_merge(&ok).is_none());
        let both = y("type: loom\ndest: {value: {name: cfg, scope: both, merge: true}}\nchildren: []\n");
        assert!(remote_merge(&both).is_none());
        let bad = y("type: loom\ndest: {value: {name: cfg, merge: true}}\nchildren: []\n");
        assert!(
            remote_merge(&bad).is_some(),
            "remote-only merge must be refused"
        );
        let remote = y("type: loom\ndest: {value: {name: cfg, scope: remote, merge: true}}\nchildren: []\n");
        assert!(remote_merge(&remote).is_some());
    }

    #[test]
    fn a_read_only_node_may_not_write() {
        let bad = y("type: text\nsink: {dest: x}\nsource: {default: hi}\n");
        assert!(illegal_channel(&bad).is_some(), "text 收了 sink 应当报错");

        // A field has no write channel at all any more (ADR 0032 §2), so the frame itself refuses the key.
        let field = y("type: input\nsink: {dest: x}\n");
        assert!(
            illegal_channel(&field).is_some(),
            "input 没有 sink，这个检查也要拒绝"
        );

        let ok = y("type: loom\nsink: {dest: x}\nchildren: []\n");
        assert!(illegal_channel(&ok).is_none(), "loom 可以写");

        let addon = y("type: addon\nurl: /x.js\nsink: {dest: x}\n");
        assert!(illegal_channel(&addon).is_none(), "addon 有 sink 通道");
    }

    #[test]
    fn the_check_reaches_into_children() {
        let nested = y("type: frame\nchildren:\n- type: text\n  sink: {slot: y}\n");
        assert!(illegal_channel(&nested).is_some(), "子节点也要查");
    }

    #[test]
    fn a_drop_needs_a_sink() {
        let bad = y("type: frame\nattrs: {accept: {tag: note}}\n");
        let msg = dead_end_drop(&bad).expect("accept 没有 sink 应当报错");
        assert!(msg.contains("sink"), "错误要说该补什么：{msg}");

        let ok = y("type: frame\nattrs: {accept: {tag: note}}\nsink: {dest: pin}\n");
        assert!(dead_end_drop(&ok).is_none(), "落点带 sink 就成立");
    }

    #[test]
    fn the_drop_check_reaches_into_children() {
        let nested = y("type: frame\nchildren:\n- type: frame\n  attrs: {accept: {}}\n");
        assert!(dead_end_drop(&nested).is_some(), "子节点也要查");
    }

    #[test]
    fn a_header_needs_fields() {
        let bad = y("type: tiles\nattrs: {header: {role: --head}}\n");
        let msg = header_without_fields(&bad).expect("有 header 没有 fields 应当报错");
        assert!(msg.contains("fields"), "错误要说该补什么：{msg}");

        // An empty field list is no fields: nothing to derive a header cell from.
        let empty = y("type: tiles\nattrs: {header: {role: h}, fields: []}\n");
        assert!(
            header_without_fields(&empty).is_some(),
            "空列表也算没有字段"
        );

        let ok = y("type: tiles\nattrs: {header: {role: h}, fields: [{key: qty}]}\n");
        assert!(header_without_fields(&ok).is_none(), "有字段才有表头");
    }

    #[test]
    fn a_stepper_needs_a_window() {
        let bad = y("type: tiles\nattrs: {step: {slot: page}}\n");
        let msg = stepper_without_window(&bad).expect("step 没有 window 应当报错");
        assert!(msg.contains("window"), "错误要说该补什么：{msg}");

        let ok = y("type: tiles\nattrs: {window: {size: 1}, step: {slot: page}}\n");
        assert!(
            stepper_without_window(&ok).is_none(),
            "窗口上的 stepper 成立"
        );

        // The checks are per node: a sibling's window does not license this node's stepper.
        let mixed = y("children:\n- type: tiles\n  attrs: {step: {timer: 100}}\n");
        assert!(stepper_without_window(&mixed).is_some(), "子节点也要查");
    }

    #[test]
    fn tiles_axes_refuse_contradictions_and_the_retired_wrap_key() {
        let ok =
            y("type: tiles\nattrs: {min_column: 22rem, overflow: wrap}\nsource: {slot: cards}\n");
        assert!(tiles_conflict(&ok).is_none(), "{:?}", tiles_conflict(&ok));

        let missing_overflow =
            y("type: tiles\nattrs: {min_column: 22rem}\nsource: {slot: cards}\n");
        let msg = tiles_conflict(&missing_overflow).expect("min_column needs overflow: wrap");
        assert!(msg.contains("overflow: wrap"), "{msg}");

        let row = y("type: tiles\nattrs: {min_column: 22rem, dir: row, overflow: wrap}\n");
        assert!(tiles_conflict(&row).is_none(), "{:?}", tiles_conflict(&row));

        let empty = y("type: tiles\nattrs: {min_column: '  '}\n");
        let msg = tiles_conflict(&empty).expect("an empty length");
        assert!(msg.contains("min_column"), "{msg}");

        let fields = y("type: tiles\nattrs: {min_column: 22rem, fields: [{key: a}]}\n");
        let msg = tiles_conflict(&fields).expect("fields conflicts with the wall");
        assert!(msg.contains("fields"), "{msg}");

        let col = y("type: tiles\nattrs: {min_column: 22rem, dir: col}\n");
        let msg = tiles_conflict(&col).expect("dir: col conflicts");
        assert!(msg.contains("dir"), "{msg}");

        let grow = y("type: tiles\nattrs: {min_column: 22rem, overflow: grow}\n");
        let msg = tiles_conflict(&grow).expect("grow conflicts with min_column");
        assert!(msg.contains("overflow"), "{msg}");

        let retired = y("type: tiles\nattrs: {wrap: wrap}\nsource: {slot: cards}\n");
        let msg = tiles_conflict(&retired).expect("wrap is retired");
        assert!(msg.contains("overflow") && msg.contains("wrap"), "{msg}");

        let grid_wrap =
            y("type: tiles\nattrs: {fields: [{key: a}], overflow: wrap}\nsource: {slot: rows}\n");
        let msg = tiles_conflict(&grid_wrap).expect("a grid only accepts grow");
        assert!(msg.contains("grow"), "{msg}");

        let grid_grow =
            y("type: tiles\nattrs: {fields: [{key: a}], overflow: grow}\nsource: {slot: rows}\n");
        assert!(tiles_conflict(&grid_grow).is_none());

        let stack_col = y("type: tiles\nattrs: {overflow: stack, dir: col}\nsource: {slot: x}\n");
        let msg = tiles_conflict(&stack_col).expect("stack needs a row axis");
        assert!(msg.contains("stack"), "{msg}");

        let stack_row = y("type: tiles\nattrs: {overflow: stack, dir: row}\nsource: {slot: x}\n");
        assert!(tiles_conflict(&stack_row).is_none());

        let rules_1d = y("type: tiles\nattrs: {rules: [inner-horizontal]}\nsource: {slot: x}\n");
        let msg = tiles_conflict(&rules_1d).expect("rules need fields");
        assert!(msg.contains("fields"), "{msg}");

        let follow_window =
            y("type: tiles\nattrs: {window: {size: 1}, follow: false}\nsource: {slot: x}\n");
        let msg = tiles_conflict(&follow_window).expect("follow with window");
        assert!(msg.contains("follow") && msg.contains("window"), "{msg}");

        let indicator_ok =
            y("type: tiles\nattrs: {window: {size: 1}, indicator: left}\nsource: {slot: x}\n");
        assert!(
            tiles_conflict(&indicator_ok).is_none(),
            "{:?}",
            tiles_conflict(&indicator_ok)
        );

        let indicator_no_window = y("type: tiles\nattrs: {indicator: bottom}\nsource: {slot: x}\n");
        let msg = tiles_conflict(&indicator_no_window).expect("indicator needs window");
        assert!(msg.contains("indicator") && msg.contains("window"), "{msg}");

        let indicator_bad =
            y("type: tiles\nattrs: {window: {size: 1}, indicator: side}\nsource: {slot: x}\n");
        let msg = tiles_conflict(&indicator_bad).expect("bad indicator side");
        assert!(msg.contains("indicator"), "{msg}");

        let nested = y("- type: tiles\n  attrs: {min_column: 22rem, dir: col}\n");
        assert!(
            tiles_conflict(&nested).is_some(),
            "children are checked too"
        );
    }

    #[test]
    fn the_old_stage_key_is_refused_by_name() {
        let bad = y("type: tiles\nattrs: {stage: one}\n");
        let msg = retired_stage(&bad).expect("stage 应当报错");
        assert!(msg.contains("window"), "错误要说新拼法：{msg}");

        // `stage` as a VALUE is not this key: only a tiles node's `attrs.stage` is the old count.
        let slot = y("type: tiles\nattrs: {}\nsource: {slot: stage}\n");
        assert!(retired_stage(&slot).is_none(), "`slot: stage` 是值，不是键");
    }

    #[test]
    fn the_old_header_rows_key_is_refused_by_name() {
        let bad = y("type: tiles\nattrs: {header: {role: h, rows: 2}, fields: [{key: q}]}\n");
        let msg = retired_header_rows(&bad).expect("header.rows 应当报错");
        assert!(msg.contains("layers"), "错误要说新拼法：{msg}");

        let ok = y("type: tiles\nattrs: {header: {role: h, layers: 2}, fields: [{key: q}]}\n");
        assert!(retired_header_rows(&ok).is_none(), "layers 是现在的拼法");
    }

    #[test]
    fn a_template_body_must_be_a_tree() {
        let bad = y("action: tmpl\nname: segment\ndata: \"{\\\"type\\\": \\\"text\\\"}\"\n");
        let msg = retired_template_body(&bad).expect("字符串本体应当报错");
        assert!(msg.contains("node tree"), "错误要说定义是什么：{msg}");
        assert!(msg.contains("$name"), "错误要说新拼法：{msg}");

        let ok = y(
            "action: tmpl\nname: segment\nparams: [q]\ndata:\n  type: text\n  source: {default: \"$q\"}\n",
        );
        assert!(retired_template_body(&ok).is_none(), "树本体成立");
    }

    #[test]
    fn a_flattened_loom_refuses_colliding_keys() {
        // Pulling a child loom's `q` into a scope that already has `q` is refused at load.
        let clash = y(r#"
type: loom
attrs: {flatten: true}
children:
  - {type: input, tag: q}
  - type: loom
    tag: mention
    children:
      - {type: input, tag: q}
"#);
        let msg = flatten_conflict(&clash).expect("冲突应当报错");
        assert!(msg.contains("\"q\""), "{msg}");

        // Two child looms pulling the same key collide just as well.
        let twins = y(r#"
type: loom
attrs: {flatten: true}
children:
  - type: loom
    tag: a
    children:
      - {type: input, tag: q}
  - type: loom
    tag: b
    children:
      - {type: input, tag: q}
"#);
        assert!(flatten_conflict(&twins).is_some());

        // Without flatten a nested loom is one key under its own tag, and the same tag twice in
        // that shape is not this check's business.
        let nested = y(r#"
type: loom
children:
  - {type: input, tag: q}
  - type: loom
    tag: mention
    children:
      - {type: input, tag: q}
"#);
        assert!(flatten_conflict(&nested).is_none());

        // Distinct keys in a flattened scope are fine, including a deeper loom that stays its own key.
        let ok = y(r#"
type: loom
attrs: {flatten: true}
children:
  - {type: input, tag: title}
  - type: loom
    tag: mention
    children:
      - {type: input, tag: q}
      - type: loom
        tag: deep
        children:
          - {type: input, tag: r}
"#);
        assert!(flatten_conflict(&ok).is_none());
    }

    #[test]
    fn a_deeper_loom_is_pulled_only_when_it_says_so_itself() {
        // Outer flatten pulls the child's scope as the child packs it. That child does not flatten
        // its own nested loom, so `deep` arrives as one key and collides with the outer's own `deep`.
        let shallow = y(r#"
type: loom
attrs: {flatten: true}
children:
  - {type: input, tag: deep}
  - type: loom
    tag: child
    children:
      - type: loom
        tag: deep
        children:
          - {type: input, tag: r}
"#);
        assert!(flatten_conflict(&shallow).is_some());
        // When the child flattens too, its nested loom's key `r` replaces `deep` and nothing collides.
        let deeper = y(r#"
type: loom
attrs: {flatten: true}
children:
  - {type: input, tag: deep}
  - type: loom
    tag: child
    attrs: {flatten: true}
    children:
      - type: loom
        tag: deep
        children:
          - {type: input, tag: r}
"#);
        assert!(flatten_conflict(&deeper).is_none());
    }
}
