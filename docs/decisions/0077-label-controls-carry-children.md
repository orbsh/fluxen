# 0077 — Label-bearing controls carry children, not a tree in a source

Status: **Accepted** (2026-12-17).

## Problem

`upload`, `button` and `link` could only show a string label: `upload` read its `placeholder` Source and
`button`/`link` read their `source` as a labelled scalar (non-strings were stringified). An upload button
with an icon and words, or a link with a glyph before its text, had no way to say that. `picker` already
solved the same kind of question by making option rows nodes, but the three clickable label-bearing
controls had no answer.

The tempting shortcut was to make `upload.source` (or the label Source) accept an Accrete node. That
would put a tree in a value channel and confuse the value/structure boundary (ADR 0066, ADR 0067):
`upload.source` is the field's file record(s), and a node there would be read by `records_of` as a file
record or ignored. The label is **content**, not a value.

## Decision

1. **`children` is the label channel on all three controls.** `upload`, `button` and `link` gain
   `children: Option<Vec<Accrete>>`. When present and non-empty, the nodes are rendered inside the
   control's clickable element (`upload`'s `.upload-choose` button, `button`'s `<button>`, `link`'s
   `<a>`) with the ordinary `render_accrete` path; the existing string channel (`placeholder` on
   `upload`; `source` on `button`/`link`) stays the fallback when `children` is absent or empty.
   Children win over the string; they are never merged with it.
2. **One shared helper.** `widgets::label_view(ctx, children, fallback)` implements the rule for all
   three. `children` may carry text, `svg`, `image`, frames — whatever nodes compose — so an icon plus
   words is `[text("↑"), text("Upload")]` or a `frame` with `flex ac gap`; no icon vocabulary, no
   `icon` attribute and no new CSS trait. The clickable elements are already inline-flex; the reset
   button, `.link` and `.upload-choose` gain `gap: 0.35em` so direct children compose with air.
3. **Dynamic labels keep their existing route.** A producer that needs the label to come from a slot
   puts a `frame` with `source` in `children`: `frame` already resolves a slot value to an Accrete tree
   (ADR 0031 §1). No Source becomes a two-shape channel; `upload.source` stays file records, and
   `button`/`link` `source` stays the string fallback.
4. **Name the roles instead of widening "container".** A node that carries `children` is not thereby a
   content container. The **content containers** remain the nodes with an area the world can own
   (`frame`, `tiles`, `tree`; `panel`'s body is its area) — they have slot ownership rules (ADR 0067),
   list casting or data-area precedence. `upload`, `button` and `link` are **label-bearing controls**:
   their `children` is a label fragment drawn inside the control's own element, with no area
   ownership, no `items` and no slot casting. The old group is not renamed to "layout containers":
   `frame` is the data area, `tiles`/`tree` are list views and `panel` is an overlay, so "layout" would
   be narrower than what they do. `children` is a generic node-content field whose meaning is decided
   by the node: an area default on a container, a label on a label-bearing control. `docs/data-areas.md`
   states the distinction.
5. **Accessibility and compatibility.** A text child provides the accessible name; an icon-only label
   is the author's responsibility (add a text child or an aria-label through the host layer). Existing
   frames without `children` are byte-identical on the wire; `children` is skipped when absent, and
   `upload` is field-only (a loom still owns packing/exit). `input kind: button/submit` remains a plain
   `<input>` with a string value; a rich button is the `button` node inside a `[button]` loom.

## Consequences

- `examples/yaml/27.label-children.yaml` demonstrates link, button and upload labels with an icon glyph
  and text; `crates/accrete/tests/serialize.rs` pins the wire field and its omission when absent.
- The three controls render children through the same helper; existing string behaviour is unchanged
  (verified: children text `↗link with children`, `↑button with children`, `⇪upload with children`,
  computed gap `7px` at 20px font).
- `picker` needs no change: its option rows are already nodes (`row_views`/`pill_views` render the
  chosen row and the folded face). `picker kind: bool` labels remain strings. `input` has no label
  channel: its `children` is internal layout content inside the field box (ADR 0082, revised), not a label.
- The term map: content containers (area/ownership) vs label-bearing controls (composed label). The
  renderer's "container" vocabulary in `docs/data-areas.md` keeps its current scope; no doc renames
  frame/tiles/tree.
