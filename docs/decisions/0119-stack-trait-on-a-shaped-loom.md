# 0119 — The stack trait applies to a shaped loom

English | [简体中文](0119-stack-trait-on-a-shaped-loom.zh-CN.md)

- Status: **Accepted** (2027-01-01, implemented)
- Scope: `component.css` stack trait selectors, `loom_layout` contract test, docs

## Context

ADR 0101 gave input templates the responsive `stack` trait: `.stack` on a template root plus
`.stack-actions` on the action group, with the field box (`.input-box`) as the named `input-box`
container. Its single-container premise was that a plain frame cannot query its own width.

ADR 0115 then made the `loom` a shaped container (`box`, uniform padding, stack layout). A page
that wants a form box to own its border and padding no longer needs an input template for layout:
the composer migration (reSKILL ADR 0017) puts the visible box on the `#send` loom and places the
input, prefix contributions and send button inside it. Keeping the responsive stack rules scoped
only to `.input-box` would leave that shaped loom with no way to put its content and actions on
one row and switch to a column at narrow widths.

## Decision

The stack trait's size container is the box that owns the layout: either `.input-box` (an input
field template, unchanged) or a shaped `.loom` (the loom root own box). Concretely, the same
rules that named `.input-box` also name `.loom`:

1. `:where(.input-box, .loom):has(> .stack)` is the `input-box` inline-size container (the
   container name stays `input-box` for compatibility; the shape is "the owning box").
2. `:where(.input-box, .loom) > .stack` is the one-row flex root, with direct content children
   flexing and `.stack-actions` fixed.
3. Inside `@container input-box (max-width: 24rem)`, the loom's direct non-action children join
   `.input-inner` in dropping to `flex: 0 0 auto`, stretching, and the action group moves to
   `align-self: flex-end`. The input-template path is unchanged.
4. The multiline hook (`textarea[data-multiline="true"]`) also stacks a `.loom > .stack` at any
   width; direct non-action children drop to `flex: 0 0 auto` so the content grows vertically.

No wire, schema, or protocol change: `classes` already carries `stack`/`stack-actions` and the
loom already carries `box`. The existing input-template stack trait is untouched.

## Why not

- **Keep the trait input-box-only and style the composer in product CSS.** Every shaped-loom form
  with actions would repeat the container query and multiline stacking in its own stylesheet.
- **Make the loom root itself the `.stack` flex root (no child template frame).** A CSS container
  query cannot change the queried container's own flex-direction; the flex root has to be a child
  of the box that queries it.
- **Use `LoomAttr.stack` (vertical always) for the composer.** It has no responsive switch and no
  action-group contract.

## Consequences

- A shaped loom with a direct `.stack` child gets responsive row/column layout and multiline
  stacking; `.stack` without `.stack-actions` still stacks but does not auto-group actions.
- Existing input templates keep the same rules and container name; no page changes required.
- Tests: `crates/ui_core/tests/loom_layout.rs` pins the combined selectors and the loom multiline
  rule.
- `component.css`'s appended shaped-loom/chips/tag block lives inside `@layer components`; an
  unlayered tail previously beat product stylesheets (reSKILL's `.loom.rx-composer-field` radius,
  border and padding were overridden by `.loom.boxed`), so that tail is wrapped back in the layer.
