# 0092 — Default orientation is component metadata

Status: **Accepted** (2026-12-24, implemented). Verified: `cargo test --workspace` green; the
`default_col_metadata` integration test checks the five vertical components and the rest false;
`class::tests::col_follows_the_component_metadata_and_horizontal_override` checks `common_internal`.

## Context

`common_internal` in `crates/ui_core/src/class.rs` decided which components get the default `col`
class from a hardcoded list of type-name strings:

    t != "Tiles" && ["Box", "Frame", "Entry", "Text", "Tab", "Picker", "Tree"].contains(&t)

That list duplicated knowledge of the component set in the renderer, drifted from it (`Box` and
`Tab` no longer exist as Accrete kinds), and made any new component's default orientation invisible
at the component definition. The component itself already carries metadata through its type
(`AccreteOps`/`Classify`); the default axis belongs there too.

## Decision

1. **`AccreteOps` gains `fn default_col(&self) -> bool { false }`** — component metadata saying
   "this component's root is a vertical cell (`col`) unless its attrs say `horizontal: true`". The
   default is false.
2. **A component declares it on its own struct**: `#[cfg_attr(feature = "ops", ui_acrete(default_col =
   "true"))]`. The `AccreteOps` derive reads the flag and emits the method; the `Accrete` enum impl
   forwards each variant's `default_col` to its payload, so a parsed node answers the metadata
   without a match in the renderer.
3. **The vertical components declare true**: `Frame`, `Entry`, `Text`, `Picker`, `Tree`. All others
   keep the false default: `Tiles` (it owns its axis classes), `Loom` (its legacy `case` class is
   explicit), `Input`, `Button`, `Link`, `Svg`, `Path`, `Upload`, `Addon`, `Image`.
4. **`common_internal` queries the metadata**: `vertical = accrete.default_col()`, then
   `attrs.horizontal == Some(true)` forces false, then pushes `col`. No type-name list, no `get_type`
   string comparison.
5. The flag is Rust compile-time metadata only; it is not a wire field and does not appear in the
   JSON/schema.

## Why Not

- **Keep the list and just fix the dead names**: the next component still has to remember to edit a
  file in another crate; the metadata has the same drift failure mode with a shorter feedback loop
  only if it lives on the component definition. The list has already drifted once.
- **Put it on `Attr`/`Classify`**: orientation is a property of the component type, not of this
  node's `attrs`; a component with no `attrs` (or `attrs: None`) still has a default. `Classify` is
  the per-node class/selector view; `AccreteOps` is the static node metadata home.
- **Add a wire field**: component defaults are not page data; a producer should not have to write
  `default_col: true` on every frame, and old frames must keep decoding.

## Consequences

- New components state `default_col` next to their type; forgetting it means vertical is not the
  default (explicit false), never an invisible renderer-side exception.
- `common_internal` no longer imports a component list; it only asks the node and its attrs.
- The macro helper attribute `ui_acrete` gains the `default_col` key (existing `has_id`/`skip` keys
  are unchanged).
