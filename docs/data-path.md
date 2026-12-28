# Data path expressions (`Source.path`)

Status: implemented as ADR 0106 (2026-12-28). Design note covering the read side (`Source.path`) and the write side (`Sink`); the ADR is the decision record.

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
- Quoting: an expression is just a JSON string whose whole value matches the path grammar. On the wire (JSON) it carries quotes (`"$.b.c.d"`); in YAML an unquoted scalar is already a string, so `path: $.b.c.d` and `{a: $.b.c.d}` need no extra quotes. A literal string that starts with `$` escapes as `$$…` (ADR 0037).
- The `path` field therefore accepts a JSON value: a string (a select path) or an object/array literal (a template), not only a string.

## When a template is useful

A single-value reader (`text`, `image`, …) wants one value: a path is enough. A template is for a **structure** reader whose input shape differs from what the slot carries — `loom.source` filling its fields from an object slot is the case, e.g. `{a: "$.b", b: "$.a"}` swaps two keys. `loom.source` evaluates its `Source.path` (a select path or a template) on the slot value before tag distribution (ADR 0106 §4); `scope`/`default` are still ignored there.

## What `$` is on the read side

- `vals` (`scope: local` / `both`): `$` is the stored JSON value; `Source.path` is evaluated on it (`hooks::extract` for a single control; `loom.source` for a loom's object slot). `$.data.chan` replaces `/data/chan`.
- data slot node (`scope: remote`): `$` is the node's wire shape; the payload fallback (ADR 0012: a slot's value lives in `source.default`) stays the second step (ADR 0106 §4).

## Errors

A miss (missing key, index out of range, walking into a scalar) yields no value, as a pointer miss does today (the channel then takes its default); a malformed expression is a parse error (warn, no value).

## Considered and not taken

- Arithmetic, conditionals, function calls: a computation language was considered and rejected for now — the value is server-controlled, and selection plus construction covers the read needs.
- Evaluating JS in the browser: possible later, not needed now. The expression string rides in the frame that already crosses the boundary, so transport cost is negligible; the cost would be evaluation surface, not size.
- Renaming `path` to `expr`: rejected — it is still a path expression; `expr` only earns its name when computation exists.

## Sites changed

- `crates/accrete`: `crates/accrete/src/path.rs` — the path-expression parser and evaluator (plus template evaluation); `Accrete::get_at` / `get_at_value` use the new syntax; `replace_at` / `append_at` / `with_pointer` keep RFC 6901 for `patch`.
- `crates/ui_core`: `hooks::extract` / `value_of` (read side); `loom.rs` applies `source_path` before tag distribution; `ctx.rs` `emit` local half goes through `merge_local`, and `write_local_at` / `write_into` / local pointer walking are gone.
- Examples: `00.main.yaml` `path: $.sketch`; `14.local_routing.yaml` `$.data.chan`; `15.tabs.yaml` `$.data.page`; `00.main.yaml` / `17.controls.yaml` sink `merge: true`.
- reflux `reflux/sdk/types.py` `Source.path` / `Sink` descriptions (generated from the schema via `sync_schema` + `gen_sdk`); ADR 0008 / 0031 / 0038 / 0039 / 0063 amendments.
- Tests: `crates/accrete/tests/pointer_grammar.rs` (`patch` pointer grammar only) and `tests/patch.rs` / `bind_routing.rs` / `tree.rs` in the new grammar; `crates/ui_core` path / merge tests.

## Sink side

`Sink.path` was never the mirror of `Source.path`: it came in with the shared type (ADR 0039), `emit` ignored it until ADR 0038's option slot gave it one local use (`write_local_at`), and ADR 0039 §5 records that it is ignored on remote sinks. What it did before ADR 0106:

- only on a `scope: local` / `both` write: merge the emitter's payload at the pointer into the `vals` slot;
- its presence — not its value — is the switch between the two local write shapes: path present = value merge; path absent = the `Outflow {dest, id?, data}` event wrapper (a message channel, read back with `$.data…`);
- the only value any example or downstream writes is `/` (root merge: the settings form's `{sketch, paper, …}` members merge into `__CONFIG__`, siblings kept). Non-root paths exist only in `ctx.rs` unit tests. The payload's hierarchy is already produced by the loom — tags are the keys, nested looms / `flatten` make the nesting — so a write needs no path to build structure.

**Decision: remove `Sink.path`.** Keep the behaviour it switched on as an explicit flag, `Sink.merge: true` (local half only): the payload object's members are merged into `vals[dest]` at the root, siblings kept; without it a local sink still writes the `Outflow` wrapper. A remote-only sink with `merge` is meaningless and refused at load. No write-side path expression: if a writer wants another key, the loom tag is that key; if it wants nesting, the loom nests. `merge` sits on the `Sink` of the node that emits — `loom`, `frame`, `tree`, `addon` — not on a field: `input`/`picker` have no sink at all (ADR 0032 §2), the enclosing loom sends.

Sites: `accrete::Sink` (drop `path`, add `merge`), `ui_core::Ctx::emit` (root merge only; drop pointer walking for local writes), examples `00.main.yaml` / `17.controls.yaml` (`path: /` → `merge: true`), reSKILL `settings` `Sink(dest=CONFIG, scope="both", path="/")` → `merge=True`, reflux `sdk` `Sink` description, ADR 0008 / 0031 / 0038 / 0039 wording, `ctx.rs` tests (pointer-write tests go with `write_into`; keep the root merge test).
