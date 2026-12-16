# 0072 — A flattening loom pulls its child looms' keys

Status: **Accepted** (2026-12-16).

## Problem

A nested loom contributes one key to its parent's object — its `tag` (ADR 0032 §4), which is what makes nesting carry structure. That shape is right when the inner loom is a reusable group with its own identity, but it gets in the way when a nested loom exists only for a different behavior (for example the autocomplete's `submit: [change]` inner loom inside a `submit: [enter, button]` message loom): the outer object becomes `{q: {q: "…", pick: …}}` even though the far side wants one flat record `{q, pick}`. The only way to get a flat object was to avoid nesting, which loses the extra loom that owns the inner timing.

## Decision

1. **`attrs.flatten` pulls direct child looms' keys into the packing loom's own scope.** When `flatten: true`, a direct child loom contributes the keys of its own scope directly instead of one key under its `tag`; the child loom's `tag` is not a key in that object. Absent/`false` keeps the existing nested shape and is omitted from the wire.
2. **One level only.** `flatten` pulls the direct child looms' scope as those looms pack it. A loom nested inside a child is still one key under that child's scope unless the child itself also sets `flatten: true`; cross-layer flattening is each layer pulling its own children.
3. **One key space; a collision is an error.** A flattened scope must have unique keys — two pulled fields, a pulled field colliding with an own field, or a pulled key colliding with a nested loom's tag are refused at load (`stage/proto.rs`, next to the other impossible-frame checks) with the colliding key named. The renderer also logs `loom flatten: duplicate key …` if a frame reaches it without the load check, keeping the first key.
4. **Fields are shared, not copied.** A pulled child loom adopts the parent's field entries for its scope keys: the same signals hold the value, so typing in the child writes what the parent packs, a parent `reset` reaches the field once, and the parent's `loom.source` object fills those keys by their own tags (not through the child's `tag`). A pulled child that declares its own `source` still reads its own address; the parent's object skips its keys (ADR 0064).
5. **The child's own pack is unchanged.** If the pulled loom has its own `sink`, it still packs its own scope object and sends it itself; `flatten` only changes the flattening parent's packed object.

## Consequences

- A flat form with nested behavior is one object: `loom(attrs.flatten)` over a `loom(tag: mention)` around `input(tag: q)` and `picker(tag: pick)` packs `{q, pick}` while the inner loom keeps its `submit: [change]` exit.
- Existing frames and packs do not move: `flatten` absent means the nested shape, and `false` never appears on the wire.
- Nesting without `flatten` remains the way to keep named sub-objects (a person with several addresses).
- The schema gains `LoomAttr.flatten` automatically (schema derives from serde).
