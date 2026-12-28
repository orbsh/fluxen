# 0106 — Data paths are expressions; `Sink.path` goes, `Sink.merge` stays

Status: **Accepted** (2026-12-28, implemented). Wire/schema change; content protocol 19.

## Context

`Source.path` borrowed RFC 6901 JSON Pointer from the `patch` op and `Accrete::get_at`, so two
different paths shared one lexical form:

- a structural path into a node's wire shape — what `patch` edits, the node tree's own path
  vocabulary next to tree row paths (`a/b`);
- a read path over the producer-owned value a slot carries — no root (must start with `/`), the
  empty string for "the whole value", select only, and its shape "has nothing to do with wire
  shape" (ADR 0008).

`Sink.path` was never its mirror. It came in with the shared type (ADR 0039), is ignored on remote
sends (ADR 0039 §5), and became live only through ADR 0038's option slot: the presence of `path`
(only `/` was ever used outside unit tests) switched a local write from the `Outflow` event
wrapper to a member merge into the `vals` slot. Non-root paths had no production use, and the
payload's hierarchy is already produced by the loom — tags are the keys, nested looms / `flatten`
make the nesting — so a write path would give writers two places to name keys (tag and path).

## Decision

1. **Paths split by domain.** Structural paths keep `/`: `patch` stays RFC 6901
   (`/children/0/source/default`), tree row paths stay `a/b`. Data paths with `.`: the write side
   (`Sink`) gets none, and the read side (`Source.path`) becomes an expression.
2. **Grammar.** `path := var ('.' segment)*`; `var` is `$` (the context variable — the channel's
   input) or `$name` (a variable, the same whole-value `"$name"` vocabulary as stamp, ADR 0037;
   `$$` stays the literal escape). Segments: `.ident` (`[A-Za-z_][A-Za-z0-9_]*`), `.'quoted key'`
   (single quotes, `\'` and `\\` escapes) for any key, and a numeric segment is an array index
   (`$.items.0.id`) — no `[0]` form; a leading zero or sign is refused. `$` alone is the whole
   value (replaces the empty pointer `""`).
3. **Templates.** A JSON literal whose string leaves are expressions is a construction template
   (`{a: {b: "$.x"}}`). Expressions are whole-value strings recognized by a leading `$`;
   `$$…` escapes a literal `$…`; everything else is data. `Source.path` therefore becomes a JSON
   value: a string (a select path) or an object/array literal (a template). A template adapts the
   shape of a structure read — a loom reading a structure whose keys differ from its tags, e.g.
   `{a: "$.b", b: "$.a"}`; a single-value reader only needs a path.
4. **Read semantics.** `$` is the channel's value: on `vals` the stored JSON value; on a data-slot
   node the node's wire shape first and its payload (`source.default`) as the fallback second
   step (ADR 0012), unchanged. A miss yields no value (the channel takes its default); a malformed
   expression is a parse error (warn, no value). `loom.source` honours its `Source.path`: the
   expression is evaluated on the slot value before tag distribution (it previously read only
   `slot`).
5. **`Sink.path` is removed; `Sink.merge: bool` replaces it** (default false). On the local half of
   a sink, `merge: true` places the payload object's members at the root of `vals[dest]` (siblings
   kept; a `null` member removes that key, handing it back to the far side); a non-object payload
   replaces the value. Without `merge` a local write still stores the `Outflow {dest, id?, data}`
   wrapper (a message channel). A remote-only sink with `merge` is refused at load. No write-side
   expression: a writer renames a key by renaming the loom tag or nests by nesting looms.
   `merge` sits on the `Sink` of the emitting node (`loom`, `frame`, `tree`, `addon`); fields
   (`input`, `picker`) have no sink (ADR 0032 §2).
6. **Wire.** `Source.path` changes type to a JSON value, `Sink.path` is removed and `Sink.merge`
   added: content protocol 18 → 19, reflux SDK regenerated. Old pointer strings on `Source.path`
   now fail expression parsing (warn, default); `Sink.path` is an unknown key (deny_unknown_fields).

## Consequences

- Examples: `00.main.yaml` / `17.controls.yaml` sink `path: /` → `merge: true`; source paths
  `/sketch` → `$.sketch`, `/data/chan` → `$.data.chan`, `/data/page` → `$.data.page`.
  reSKILL `settings` `Sink(..., path="/")` → `merge=True`.
- `replace_at` / `append_at` / `with_pointer` keep RFC 6901 for `patch`; the dead local-write
  pointer machinery (`write_local_at` / `write_into`) is removed.
- Design note and site list: `docs/data-path.md`.
