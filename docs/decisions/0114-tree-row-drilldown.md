# 0114 — Tree-row drill-down in a 2D table

- Status: accepted
- Date: 2026-12-30

## Context

A 2D `tiles` grid holds `entry` rows. A row can carry child entries through a field whose direct
children are themselves entries (ADR 0031 §4). Drawing those children as indented rows inline
makes a deep hierarchy unreadable in a table with shared columns. A grid nested inside a cell is
not the target — it is uncommon and is not drawn here as a drill target.

## Decision

1. **A row with child entries shows its own fields and a has-children glyph.** The row draws its
   cells as before, gets the `has-children` class and a `▸` glyph button (`.tiles-row-drill`) at
   its end. The children are not drawn inline as indented rows in the outer table.
2. **Clicking the glyph drills into the children as a table of the same shape.** The drill frame
   is a synthetic `tiles` node cloned from the outer table with the same fields, header, rules and
   row templates, `source` cleared, DOM `id` cleared and `children` set to the direct child
   entries. Deeper levels recurse naturally: a child row with its own children shows the same
   glyph.
3. **Drill state is browser-local.** Each `tiles` instance owns a stack of drill frames (node,
   label, source-rect). No wire field, no slot, no protocol bump. The opened levels render into
   one `.tiles-drill` overlay filling the outer tiles box; the outer content stays in the DOM but
   hidden and inert. All levels stay mounted; only the top layer is visible and interactive, so
   popping back keeps inner state.
4. **Esc and the back glyph pop one level.** The overlay takes focus on open (`tabindex=-1`); a
   window keydown listener answers Esc only when focus is inside this instance's own overlay, so
   nested instances pop innermost first. A back button and the frame label sit in a 1.6em bar
   above the active layer; popping back focuses the next outer overlay when one remains.
5. **Zoom transition is transform-only.** On open the active layer animates from the glyph's rect
   to the full overlay (FLIP: translate + scale, 200ms ease-out, opacity 0.85→1); on pop it
   animates back (160ms) before the frame is removed. `prefers-reduced-motion: reduce` skips the
   animation.

## Consequences

- No schema or protocol change; `examples/yaml/45.tree-drill.yaml` demonstrates it.
- Child rows share the same column definitions as their parent; the drilled table is an
  independent `tiles` instance with its own drill stack.
- A cell whose value is itself a 2D grid gets no special drill treatment; only entry hierarchy is
  drillable.
