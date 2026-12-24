# 0090 — Row templates carry a hole

Status: **Accepted** (2026-12-23, implemented). Verified: `cargo test --workspace` green; Chromium probe: picker menu rows take the hole with fixed siblings, the hole class lands on the row root, a link click inside the template does not select the row, and a row click does. Revises ADR 0020 §4 (the template's
`children` is no longer replaced whole) and extends the hole convention of ADR 0082 to `items` on
`tiles`, `tree` and `picker`.

## Context

`picker`'s option rows are arbitrary components, which covers each row's content but not chrome
shared by every row: a fixed-width action area that is reserved in every row and revealed on hover
cannot be repeated inside every data row — it belongs to the layout of the list. The same need
exists on `tiles` and `tree` rows.

`tiles.items` (ADR 0020) answered a narrower question before the repo had a hole concept. Its
template is a shell: the matched template is cloned and `set_children(vec![row])` replaces every
child of the template. Everything else on the template (type, attrs, non-children fields) stays,
but there is no place for a fixed sibling next to the row. The contract was explicit about the
limit: "reuse stops at the shell; each row's internal structure travels with the row." A leaf type
as a template is a silent no-op (`set_children` does not exist on it), leaving an empty shell.

ADR 0082 introduced the hole convention for `input.children`: an ordinary node tree with one nested
node of the same host kind (`{type: input}`) marking where the real control goes; template siblings
stay, the hole may sit anywhere in the tree, and more than one hole is refused. That convention is
not specific to `input`. `items` row templates should use the same hole rule, and `picker` should
gain `items`.

## Decision

1. **A row template is a node tree with an optional hole.** For an `items` list on a host kind,
   a nested node of the same host kind is the hole where the actual row goes:
   `{type: picker}` inside `picker.items`, `{type: tiles}` inside `tiles.items`,
   `{type: tree}` inside `tree.items`. The hole is a position token, not a second control; its
   non-layout fields are ignored (its `attrs.class`, when present, lands on the row root, the same
   rule as ADR 0082).
2. **At most one hole.** More than one is a declaration error: warn and draw the row with no
   template. **No hole means an implicit trailing hole**: the template's own children render as
   written and the row is appended after them. This is the compatibility rule — an existing empty
   `frame` shell plus a trailing row is exactly what `set_children(vec![row])` produced before.
   A template root must be a container with a `children` field (a leaf root warns and the row is
   drawn raw instead of being swallowed silently).
3. **Template matching stays as `tiles` has it** (`Layout`, ADR 0020 §2–3): `items` is a list of
   ordinary nodes; one with `attrs.selector` is indexed by that selector, one without is the
   default (later defaults override earlier); a row is matched by its own `attrs.selector`, falls
   back to the default, and with no match draws raw. Matched templates are cloned per row.
4. **Row identity stays on the row**: the row's `id` (else position-born `#{idx}`) is its key and
   its selection key in a picker. The template never contributes an id or a key. Row events are
   attached to the row wrapper, outside the template's chrome.
5. **`picker` gains `items: Option<Vec<Accrete>>`** with the same matching rule. It applies to
   menu rows — the standing menu and the rows of a folded menu — not to the folded face (the
   selected readout) and not to `pill` segments, which are a readout and segments, not list items.
   The existing `options`/`candidates` row sources are unchanged; `items` only wraps each row's
   layout. The option row's own node fills the hole, so rich row content and the row's key keep
   working. With no `items`, the picker rendering path is unchanged.
6. **Fixed chrome and hover.** Chrome in the template (outside the hole) may reserve space with a
   fixed size/`visibility: hidden` rather than `display: none`, so showing actions on
   `.row:hover`/`:focus-within` never shifts layout. Interactive descendants in the template
   (buttons/links) stop the row selection: the picker row click handler yields when the click
   starts inside an interactive element. Hover is never wire state.
7. **Row-specific exits are not created here.** The template is shared; its chrome cannot by
   itself name the current row. Row-specific actions must live in the row node's own content (where
   the row id is authored) or wait for a separate row-context binding. The hole template covers
   layout, fixed placeholders and row-agnostic chrome.

## How `tiles` did it before this

ADR 0020's template was a shell, not a layout: the matched template was cloned and its
`children` replaced whole by `vec![row]`. That made a wrapper class/type/attrs possible, and
explicitly rejected a placeholder syntax ("which placeholder, may there be several, how is a slot
told apart from a `source` slot"). The no-hole default of this ADR reproduces that exact result for
empty shells, so shipped `tiles` templates keep working; a template that carries its own children
now keeps them and gets the row appended, instead of silently losing them.

## Why Not

- **Keep the shell model for `tiles` and add a different model for `picker`**: the same list-row
  layout problem would have two template conventions; the hole already exists in the repo
  (ADR 0082) and is the minimal way to allow siblings next to a row.
- **A new placeholder node type**: a dedicated marker would add a node to the closed vocabulary
  for one job; a nested node of the host kind is already the convention and needs no new variant
  (same ruling as ADR 0082).
- **Replace `children` with the row on `picker` like old `tiles`**: the template could not hold the
  hover action area next to the option content; it is exactly the shape this ADR is asked to make
  possible.
- **Put hover/fixed-placeholder behaviour into `picker` CSS instead of a template**: the hover
  action area is page layout, not picker chrome; a template keeps the layout in the wire where the
  page author can change it.

## Consequences

- `tiles`/`tree` templates become one step more capable (fixed siblings around the row); existing
  templates with no children behave identically. Templates that relied on their children being
  discarded (if any) change to keeping them — the old rule had no way to keep fixed content, so
  this is a revision of ADR 0020 §4, not a second mode.
- Picker menus can express a fixed-width action column that reveals on hover/focus, with one
  template instead of repeated markup per row; no `items` on a picker means no change.
- The picker row wrapper must let clicks on interactive template descendants through without
  selecting the row, and keyboard focus must be able to reveal the same chrome (`:focus-within`).
- Leaf templates no longer disappear silently; a warning names the non-container template.
- A separate row-context mechanism may later let template chrome name the current row; this ADR
  deliberately leaves that out so the layout template stays a layout template.
