# 0082 — Children inside the input's field box

Status: **Accepted** (2026-12-21; revised 2026-12-23: `children` is a layout template with a hole).

## Problem

`input` had no content inside its box: the box was the `<input>`/`<textarea>` element itself, the value
came from `source`/`tag`, and there was nowhere to draw a tag row or a prefix glyph. Two common shapes
the field could not express: an autocomplete pick landing in the box as a removable tag (chips before
the editable text), and a search glyph in front of the text.

Two shortcuts were rejected for the reason ADR 0077 already recorded. Widening `source`/`placeholder`
to accept a node tree puts structure in a value channel (the ADR 0066/0067 boundary); a built-in
"tags" kind puts an application pattern into the closed vocabulary, when the chips themselves are
ordinary nodes.

`Picker` also still declared `children: Option<Vec<Accrete>>` from the retired `select`. After
ADR 0050 option rows come from `options`/`candidates`, and nothing read the field — a caller could put
children on a picker and the renderer would draw nothing, which reads as a missing feature rather than
a leftover.

## Decision

1. **`children` is the input's internal layout template.** `Input` gains `children: Option<Vec<Accrete>>`
   (skipped when absent; old frames are byte-identical). The nodes render through the ordinary
   `render_accrete` path **inside the field's box** and are layout, not value: `source`/`tag`/the
   enclosing loom still own the value, and children take no part in packing, `emit`, `reset` or
   `sends`. The channel joins the two roles ADR 0077 named (a container's area default, a
   label-bearing control's label): a field's internal layout template.
2. **A nested `input` node is the hole.** Inside `children`, a node `{type: input}` marks where the
   real editable control goes; it is a position token, not a second field, and its own `source`,
   `tag`, `kind`, `multiline`, `emit` and `placeholder` are ignored. The hole may be nested in any
   static template container (`frame` rows/cols, etc.) and may carry `attrs.class`; those classes
   land on the root of the control placed in the hole (the input/textarea, or the stepper wrapper
   for numbers). Without a hole the old behavior stays: children draw before the editable element
   (an implicit trailing hole). More than one hole is a declaration error: the renderer logs an
   error and draws no field rather than guessing one. The template is static layout — do not put
   the hole inside a `frame` whose `source` replaces its children.
3. **The box is a wrapper when children are present.** In normal mode a plain field's box is painted
   by the `<input>` element itself (`input[type=…]` rule) and `.rough-host` is `display: contents`;
   under `data-sketch` the host becomes the box. With children the widget wraps the template and
   the editable control in a `.input-box` div that carries the node's own classes (`input`,
   `is-shadow`, `flex`, the page's `attrs.class`) — one control, one border. The editable element
   inside is `.input-inner` with its edge dropped in `trait.css` (matched anywhere inside
   `.input-box`, so nested template frames work), `:focus-within` carries the focus border a bare
   input shows on itself, and the sketch rules treat `.input-box` as the field child they flex and
   clear the border on. The control is rendered once in a hidden host span and moved into the hole
   marker after mount, keeping its listeners, node refs and reactivity. A switch (`bool`) has no
   field box to share: its children sit before the checkbox inside the host, or at a template hole
   when one is present.
4. **Dynamic tags and deletion use existing mechanisms.** A runtime tag list is a slot-bound `tiles`
   (list plane, one row per chip) or `frame` (data plane, a node tree) inside `children` — no new
   channel. A chip's × is a small `loom` (`id` + `sink`, `submit: [button]`) around a `button`: a
   field-less loom packs `{}` and the Outflow's `id` is the loom's id (ADR 0032, ADR 0005), so the
   producer knows which tag was removed and rewrites the slot; a `scope: local` sink does it in-page.
   The input stays dumb (ADR 0008). Field nodes stop an enclosing loom's field walk (`collect_scope`),
   so a loom inside `children` is its own sender and is never packed by the outer loom.
5. **The dead `Picker.children` field is removed.** Every node that declares `children` now renders
   it. A picker frame that still carries `children` is refused at decode (`deny_unknown_fields`)
   instead of being accepted and drawn as nothing.
6. **Wire version.** Both changes alter a variant's positional layout; per ADR 0080 Versioning they
   ride the wire-v8 cut (acc v0.6.0, `acc::VERSION = 8`) — no new version byte is minted here. The
   2026-12-23 template revision adds no field, no node type and no wire shape: a hole is an existing
   `input` node inside `children`, and zero-hole frames stay byte-identical.
7. **ADR 0077's scope narrows.** Its consequence sentence "`input` stays string-only" is revised:
   input's `children` is internal layout content (this ADR), not a label, and its string channels
   (`placeholder`) keep their roles. `picker kind: bool` labels remain two strings.

## Consequences

- `examples/yaml/28.input-tags.yaml` — chips inside an input box plus an anchored `panel` whose menu
  opens by writing `shown`; the popup body paints its own surface (`--surface`, radius, shadow) so
  the menu covers the page text behind it. `30.input-template.yaml` shows the template hole: a
  magnifier, `input` hole, and a button in one box. `24.compose.yaml` and `00.main.yaml` anchor
  bodies lose their now-duplicated box/border/shadow classes.
- `crates/accrete/tests/serialize.rs` pins `Input.children` on the wire, its absence when `None`, and
  that a picker carrying `children` is refused. Runtime probe: the hole template places the real
  input between icon and button with one border, typing works, number fields move the whole stepper
  and accept hole classes, a two-hole template draws no field, and the no-hole 28 example is unchanged.
- `docs/data-areas.md` names the third role of `children` (container area, label, field layout
  template); `docs/forms.md` carries the input-template composition; `llms.txt` / `llms.zh-CN.md` follow.
- The popup body surface rides with it as a `docs/PLAN.md` Fixed entry: a floating panel's body now
  paints the surface, radius and shadow the page had to wrap it in before (and often forgot, leaving
  the menu transparent).
