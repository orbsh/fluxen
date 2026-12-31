# 0115 — Data containers, tree in tiles, picker options and loom box

- Status: recorded (design decisions; only ADR 0114's row drill is implemented)
- Date: 2026-12-30

## Context

A design conversation covered how `frame`, `tiles`, `tree`, `picker`, `loom`, chips and list
slots relate. The conclusions have not all been implemented. This record keeps them together so
the next unit does not rediscover them or mix the two kinds of container again.

## Decisions

1. **Two kinds of container, kept apart.** `frame` is a layout container: `children` are its
   content, one value. `tiles` is a data container: `source` is a list slot, `children` are the
   default rows (one owner, ADR 0067), `items` are row templates (by `selector` + default), and
   `attrs.fields` switches it to a 2D grid over `entry` rows. `picker` is a value field, not a
   layout container; its `options` is a second-value list slot, i.e. data-container semantics,
   and it is multi-valued. A `loom` is the third shape, a **shaped container** (box): optional
   border, uniform padding, stack layout, head/middle/tail regions, and normal field/source
   binding inside; `input` should not own its own border/stack separately (the "form of a loom"). Landed: `LoomAttr.box`/`stack` (wire keys `box`/`stack`), `role: tail` on a direct child, `role: removable` on a direct child or one level inside a grouping container (hover `×` shell; click sends the loom's `dest.remove` event with `{index}` and the loom id).
2. **List slots are forests, with no single root.** A list slot holds `Vec<Accrete>`; each row is
   a normal node and may carry its own `children` block (acc v0.12) or entry children (2D grid).
   A tree is a forest, so no synthetic root node is needed. The content store needs no new
   table: `set`/`append`/`remove`/`move` address top-level rows as today; a nested subtree travels
   with its row, and editing inside one is a `patch` with a JSON Pointer (or the path-id convention
   below). `remove`/`move` of an arbitrary deep child would need a new rule, not a new store.
3. **`tree` merges into `tiles`.** There is one list data container, not two. `tree`'s node kind
   (and wire variant) retires; its attributes (`indent`, `guides`, `draggable`, `deletable`,
   `check`, `collapsed`) fold into `TilesAttr` and tree-ness is a mode of `tiles` over hierarchical
   rows. Two hierarchy encodings stay distinct by data shape: (a) flat rows whose `id` is a path
   (`a/b`), structure derived from prefixes and list order — the existing tree pattern; (b) a
   2D grid's `entry` hierarchy (a field whose direct children are entries); its child rows are
   not drawn inline — the row keeps its own fields and shows a `▸` has-children glyph, clicking
   drills into the children as a table (ADR 0114). Checkbox state is a projection of row values
   (JSON Pointer), expansion is browser state, structural gestures leave via `sink`.
4. **`picker` options use the tiles data-container shape (landed, protocol 28; `children` default rows + `options` slot + `roles` templates; `kind.candidates` conflicts with explicit `children`).** Candidate rows come from `children`
   (default options) or the `options` list slot once written; row templates come from the same
   template mechanism renamed from `items` to `roles` across `tiles`, `picker` and the retired
   `tree`. Tree-shaped candidate data is rendered as a multi-level menu with the same hierarchy
   rule (path prefixes; nested children where a datacontainer carries them). A picker's chosen
   value is its `source` (single or list when `multiple`); options are the second data channel.
5. **Naming sweep (pending).**
   - `items` (the row-template list) becomes `roles` — landed on `tiles` (protocol 25); `picker` keeps
     `items` until its own work. The template's `selector` is renamed `role` — landed everywhere on the node attribute
     (`attrs.selector` → `attrs.role`, shared by templates, fields, header/entry hooks, macros and trait
     method `get_role`; protocol 26). `Field.selectors` (extra cell class tokens, not a role) stays as-is.
   - A display value is **`chips`**: `slot.value` is a string array (a single string normalises to a one-element array internally; there is no separate single-value path) rendered as a segmented button group, one segment per array element, never splitting strings on `/`. `attrs.part` selects last (`-1`), all (`0`), or first (`1`) array entry; default `0`. `chips` is display only — no `dest`, no state, no hover controls. Delete/add chrome belongs to the shaped `loom` staging area and uses the same role mechanism as any other child (image, frame, chips): `role: removable` on a child (direct or one level inside a group) gives hover `×` emitting the loom's `dest.remove` with `{index}`; the loom's `dest.add` draws the trailing `+` and emits `Outflow {dest, id, data: {}}`. A component outside the staging role has no delete semantics (a product-card image has no `×`).
   - `entry` stays the name of a `tiles` field item; pure grid-inside-a-cell nesting is not a
     drill target.
6. **Protocol impact.** Writing implementation items from this record changes wire shape when
   the `tree` variant is removed and when `items`/`selector` become `roles`/`role`; those changes
   bump `content::PROTOCOL_VERSION` and update the decoder wasm. Moving `picker` options to the
   `children` + slot shape and merging tree chrome into `tiles` need their own plan items before
   code lands.

## Consequences

- ADR 0114 implements only decision 3(b), the 2D-grid row drill; the rest of this record is
  pending design, not a claim of landed code.
- Future list/tree/picker work should confirm this record rather than re-deciding container
  semantics.
