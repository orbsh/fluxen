# 0101 — Input-template `stack` trait: one row wide, action group below narrow

Status: **Accepted** (2026-12-24). Lands the responsive input-template trait from ADR 0098's
open item.

## Context

Input templates (ADR 0082) lay their inside content out as a row: a hole/field plus action
buttons. When the field box shrinks, the row overflows or wraps unpredictably; each application
was writing its own workaround. ADR 0098 already classified this as the axis-switch `stack`
behaviour and noted that a plain single-layer frame cannot query itself: the existing outer
layout box (the input field's `.input-box`) must be the size container.

## Decision

1. **Two trait classes, one contract.**

   - `.stack` goes on the input template's root frame (the block inside `.input-box`).
   - `.stack-actions` goes on the nested frame that groups the action controls (buttons/loom
     wrappers). The template root is expected to have its content (hole or content group) as the
     other child and the action group as one child.

   The trait does not discover or reorder arbitrary siblings: action nodes are grouped explicitly,
   and the group is kept in one non-wrapping row (`flex-direction: row; flex-wrap: nowrap`).

2. **The field box is the measured container.** `:where(.input-box):has(> .stack)` gets
   `container-type: inline-size` with `container-name: input-box`. A plain `.input-box` without a
   `stack` template is unchanged. The template root is a flex row by default
   (`flex: 1 1 auto; flex-direction: row; align-items: flex-end`); direct content children outside
   `.stack-actions` share space (`flex: 1 1 auto; min-width: 0`), and `.stack-actions` does not
   shrink (`flex: 0 0 auto`) with its children fixed (`> * { flex: 0 0 auto }`).

3. **The breakpoint belongs to the trait.** `@container input-box (max-width: 24rem)` switches the
   template root to `flex-direction: column; align-items: stretch` (template content above, action
   group below) and the action group to `align-self: flex-end`; a direct `.input-inner` field in a
   column becomes full width with `flex: 0 0 auto`. `24rem` is the same breakpoint as `tiles`
   `stack`; because container queries cannot read a custom property in their condition, the value
   is written once here and documented as the contract.

4. **Content-driven stack for a grown multiline field.** The input widget marks a `<textarea>`
   `data-multiline="true"` when its measured height passes one line (checked on `input` and on
   value writes, cleared when the value returns to one line). The same `.stack` rule switches to
   the column shape whenever the template contains such a textarea, at any viewport width; the
   action group drops under the content and aligns to the right edge instead of riding beside a
   growing paragraph. The CSS breakpoint stays width-only; line count is content, so the widget
   exposes it as that one measured attribute.

5. **Placement and ownership.** The rules live in `component.css` next to `.input-box` because the
   selector needs the input component's box; they are still a trait contract (the page writes only
   `stack` / `stack-actions` in `attrs.class` and never needs its own container query). No wire
   field or protocol bump is introduced by this trait; CSS stays in the stylesheet, as ADR 0098
   requires.

6. **Example and first consumer.** `examples/yaml/30.input-template.yaml` uses the trait, and
   reSKILL's composer groups its send/stop actions under `.stack-actions` inside `.stack`.

### Rejected alternatives

- **A generic trait on a plain `frame`.** A single-layer frame has no outer box to measure; adding
  a wrapper to every frame was rejected in ADR 0098. The trait names its outer box (`.input-box`)
  instead of pretending frame can query itself.
- **Auto-detecting action nodes by tag/class or `:last-child`.** Buttons and looms are nodes, not
  a separate role; explicit `.stack-actions` grouping keeps the contract visible and avoids
  guessing which children are actions.
- **A standalone JS resize observer for the width breakpoint.** The width switch remains a CSS
  container query, matching the rest of fluxen's layout traits. Only line count needs a
  measurement, and the input widget takes it from its own textarea events and value writes rather
  than an app-level observer.
- **A wire/protocol field for the breakpoint.** This is appearance/layout policy, not a data or
  protocol axis; pages that need a different box width can style their own container rule.

## Consequences

- Input templates can say `stack` + `stack-actions` and get responsive row/column behaviour in
  any fluxen page without per-application CSS; a multiline field that wraps past one line stacks
  its action group below the content and returns to one row when the text is short again.
- Existing input templates without those classes are unchanged; a `.stack` template without a
  direct `.stack-actions` group still stacks, but its children are not auto-grouped.
- reSKILL's composer no longer carries a page-local row/align workaround for the action grouping;
  its textarea wrap fix remains because `field-sizing: content` is a separate issue.
- Protocol rename note: ADR 0099's axis-switch value is called `stack` (renamed from the earlier
  `rotate`); that wire/protocol bump is tracked in ADR 0099/0100, not by this trait.
