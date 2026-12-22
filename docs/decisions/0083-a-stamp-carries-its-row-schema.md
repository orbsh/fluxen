# 0083 — A stamp carries its own row schema

Status: **Accepted** (2026-12-22).

## Problem

A `stamp` action instantiates one registered op template over one parameter map or a batch of
parameter maps. Its rows are a homogeneous struct array, but they are encoded as `acc::Records`:
the field names are written once per stamp, then every row writes one generic variant value per
cell. Every string cell therefore repeats its variant head byte (and an escaped head plus length
for a long string), and a column carries no type contract at all — a later row can put an integer
where the first row put a string without the codec objecting.

The parameter maps have a schema, but the schema belongs to the data in the `stamp` action, not to
the `tmpl` definition. The two actions are independent: a template may be registered on an earlier
connection or in an earlier frame, and a stamp may carry a batch whose shape follows the values of
this draw. Attaching types to `tmpl.params` would couple those independent declarations and would
make the encoder consult per-connection template state.

The op-template table also validates at registration: holes must equal `params`, and the body is
probed by substituting empty strings for every hole and parsing it as one action. The string probe
restricts where a hole may stand (a numeric `position` cannot be a hole), while the renderer's
substitution itself is whole-value and accepts any JSON value. When producer and consumer are both
under the same owner and a wrong value is a deliberate producer action, registration-time checks
only duplicate a guarantee the producer already owns and reject valid shapes on the way in.

## Decision

1. **The schema lives on `stamp`, never on `tmpl`.** `StampOp` gains an optional schema; the op
   template table stays a name-to-body definition. The stamp wire encoding always carries a schema
   in its header, and decodes its rows as one typed collection.
2. **`stamp` rows are `acc::TypedRecords`.** Wire order is
   `name` then `[schema value][0x01 array kind][payload_len][row documents]`. The schema is a
   top-level `Spec::Struct`; cells carry no per-cell type tag. A stamp's rows have no `Records`
   encoding.
3. **Explicit schema, or infer from the first row.** `StampOp` may carry an explicit
   `Spec::Struct`; in the JSON action it is the `Spec::to_value` descriptor under `schema` (grammar: `docs/stamp-schema.md`, full reference in acc's `docs/schema-descriptor.md`). When it
   is absent, the encoder infers the schema from the first row: fields in first-row key order,
   `str → Str`, `bool → Bool`, `int → I64` when it fits an `i64` else `U64`, `float → F64`, and
   `null`, arrays, objects or out-of-range integers → `Variant`. With an inferred schema every
   row must carry the same field names; with an explicit schema, rows must satisfy that schema
   (a required field present, an optional field may be absent, closed structs refuse unknown
   fields), and the typed encoder enforces the declared types on every cell. Explicit schema
   overrides inference. A mismatch or wrong value type is an encode error; there is no silent
   fallback to `Records`. An empty parameter row (`{}`) is represented by one optional `null` field
   in the schema so the typed collection can carry its row count; the decoded row is still `{}`.
4. **Op-template registration does not validate.** `OpTemplates::register` stores the body as
   given; `params` remain names for introspection only. Expansion still substitutes whole values
   of any JSON type; a definition that no longer parses or a missing hole fails at instantiation
   through the existing warned drop. The node-level template table is outside this record.
5. **Python passes the optional descriptor through.** `reflux.wire.stamp(name, data,
   schema=None)` adds `"schema"` when given and leaves the existing one-or-many data shape
   unchanged; omission uses the Rust encoder's inference. `reflux/ingest.py` accepts `schema` on a
   `stamp` action; `reflux._acc` needs no new schema surface because the Rust binding already owns
   the conversion. Decoding returns the action list without a redundant `schema` field: the rows
   are the value, and the schema is the wire frame's encoding header.
6. **Wire version 11.** The stamp bytes change for every batch; v10 decoders cannot read them and
   v11 decoders do not read `Records` for stamp rows. Fluxen's protocol version moves 10 → 11 (ADR 0084; `acc::VERSION` stays 10); cached `.acc`
   blobs, devtools goldens and downstream bindings move together.

## Rejected alternatives

- **Types on `tmpl.params`.** It attaches a stamp batch's shape to an independent registration
  action, makes `encode_frame` consult per-connection state, and still forces a check at
  registration. Schema follows the data.
- **Keeping `Records` and inferring only when convenient.** Per-cell tags repeat for every row and
  there is no type contract; a fallback to `Records` hides a producer's wrong shape until the
  renderer expands it. The wire has one stamp encoding.
- **Registration-time validation of op templates.** A string probe both rejects valid non-string
  holes and re-checks a closed producer/consumer path. Wrong data is the producer's deliberate
  action; let the renderer fail at expansion instead.
- **Inferring on the Python side or adding typed params to the Python DSL.** Two implementations
  of the inference rules drift. The Rust encoder is the single implementation; Python either omits
  `schema` or passes the descriptor through.
- **Referencing the schema through `SchemaVocab`.** Emitting the inline schema per stamp pays a
  fixed header, but a vocabulary introduces an out-of-band scope and a second contract for a
  saving that is only interesting for a schema repeated across many stamps. Revisit if a measured
  workload shows the header dominating.

## Consequences

- `cost`: the schema header is paid once per stamp; a one-row stamp can be larger than the
  `Records` form, while a several-row batch is smaller the more rows it has. Type safety and
  uniform decoding apply to every batch regardless of size.
- `VERSION` 10 → 11: acc goldens, fluxen devtools `acc_decoder.wasm` and its golden frames,
  reflux's `_acc.so` and version assertions, prism/okm and other acc consumers move on the next
  release; old `.reflux-cache` blobs are stale and rematerialize.
- `crates/content/src/lib.rs`: `StampOp { name, data, schema }`; `wire.rs` replaces
  `stamp_records`/`stamp_rows` with `TypedRecords` encoding and first-row inference;
  `crates/ui_core/src/op_tmpl.rs` drops registration checks.
- Tests: stamp round-trip covers inferred and explicit schemas, wrong later-row types and ragged
  rows refuse, op-template registration accepts a non-string hole and rejects only at expansion,
  and Python `wire.stamp` round-trips with and without a schema descriptor.
