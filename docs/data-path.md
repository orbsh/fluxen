# Data path expressions (`Source.path`)

Status: design note (2026-12-28). Not implemented; no ADR yet. Scope: the read side (`Source.path`). The `Sink` side is analysed separately and will be appended below.

## The problem

`Source.path` today is a JSON Pointer (RFC 6901: `/a/b`, `/0`, `~0`/`~1`) — the same lexical form the `patch` action uses and that `Accrete::get_at` / `replace_at` / `append_at` share. Two different things got one syntax:

- a structural path into a node's wire shape — what `patch` edits; the node tree's own path vocabulary, next to tree row paths (`a/b`);
- a read path over the producer-owned value a slot carries (a `vals` JSON value or a data-slot node) — "the shape belongs to the producer and has nothing to do with wire shape" (ADR 0008).

The read path has no root (it must begin with `/`), spells "the whole value" as the empty string, and can only select — it cannot construct or reshape what it reads.

## Split by domain

- Structural paths keep `/`: `patch` stays RFC 6901 (`/children/0/source/default`), tree row paths stay `a/b`.
- Data paths are expressions: a root variable and dot segments.

## Grammar

    path  := var ( '.' seg )*
    var   := '$' | '$' ident
    seg   := ident | "'" chars "'" | digits
    ident := [A-Za-z_][A-Za-z0-9_]*

- `$` is the context variable — the channel's input (for a read, the slot's value). `$` alone is the whole value (replaces the empty pointer `""`).
- `$name` is a variable — the same whole-value `"$name"` vocabulary as stamp (ADR 0037); `$name.a` is a path on that variable; `$$` stays the literal escape.
- `.ident` names a member; `.'quoted key'` names any key (`$.a.'b-123'.c`); a numeric segment is an array index (`$.items.0.id`) — no `[0]` form. A leading zero or sign is refused (the RFC 6901 index rule, kept).
- A JSON literal whose string leaves are expressions is a construction template: `{a: {b: "$.x"}}` (whole-value rule as in ADR 0037 — a string is an expression only when it is the whole value). `{a: {b: "$"}}` is the wrap-under-a-path case (the old `path: /a/b` with a value). Everything else in the literal is data.

## What `$` is on the read side

- `vals` (`scope: local` / `both`): `$` is the stored JSON value; `Source.path` is evaluated on it (today `hooks::extract`). `$.data.chan` replaces `/data/chan`.
- data slot node (`scope: remote`): `$` is the node's wire shape; the existing payload fallback (ADR 0012: a slot's value lives in `source.default`) stays the second step. Open: whether the two inputs stay (wire shape first, payload fallback) or become one.

## Errors

A miss (missing key, index out of range, walking into a scalar) yields no value, as a pointer miss does today (the channel then takes its default); a malformed expression is a parse error (warn, no value).

## Considered and not taken

- Arithmetic, conditionals, function calls: a computation language was considered and rejected for now — the value is server-controlled, and selection plus construction covers the read needs.
- Evaluating JS in the browser: possible later, not needed now. The expression string rides in the frame that already crosses the boundary, so transport cost is negligible; the cost would be evaluation surface, not size.
- Renaming `path` to `expr`: rejected — it is still a path expression; `expr` only earns its name when computation exists.

## Sites to change

- `crates/accrete`: a path-expression parser and evaluator (new module); `Accrete::get_at` takes the new syntax; `replace_at` / `append_at` / `with_pointer` keep RFC 6901 for `patch`.
- `crates/ui_core`: `hooks::extract` / `value_of` (read side). `Ctx::write_local_at` / `write_into` are the sink side (deferred).
- Examples: `00.main.yaml` `path: /sketch` → `$.sketch`; `14.local_routing.yaml` `/data/chan` → `$.data.chan`; `15.tabs.yaml` `/data/page` → `$.data.page`.
- reflux `reflux/sdk/types.py` `Source.path` description (generated from the schema); ADR 0008 / 0031 / 0039 / 0066 wording that calls `Source.path` a JSON Pointer.
- Tests: `crates/accrete/tests/pointer_grammar.rs` (the `get_at` part moves to the new grammar; the pointer grammar stays for `patch`), `bind_routing.rs`, the `crates/ui_core` path tests.

## Sink side

Pending analysis. `Sink.path` exists since ADR 0039 (shared shape) and is live only through ADR 0038's local merge write (`write_local_at`); ADR 0039 §5 records that it is ignored on remote sinks. The decision goes here once made.
