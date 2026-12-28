# 0063 — A tree is a node editor, not a layout

Status: **Accepted** (2026-12-10).

`tiles` arranges items; it does not nest them. Every hierarchy the product needs — an organisation chart, a skill tree, a permission group tree — is edited, not arranged: rows expand and collapse, a row is dragged under another, a row is deleted, a row is checked. None of that is a layout question, so it does not belong in `tiles`' axes and it is not one more `dir`.

This adds one node, `tree`, as a sibling of `tiles`. It is the first of the "editors" — a container whose job is to change the structure it draws — and it is deliberately the only one for now: a free canvas and a force graph are the other two shapes the same idea will take, and each is its own decision.

## The decision

```yaml
- type: tree
  id: org
  source: { slot: org.rows }
  sink: { dest: org.ops }
  attrs:
    selector: row            # which child template draws a row
    indent: 1rem             # one level (default)
    guides: true             # per-level guide lines (default true)
    draggable: true          # rows may be dragged
    deletable: true          # rows carry a delete control
    check: $.bind.value.default   # optional tri-state checkbox, a pointer into a row's value
    collapsed: [acme/old]    # initial closed paths
  children: [ ...row templates... ]
```

**Rows are the list plane, and a row's `id` is its path.** The tree reads `source` like `tiles` does, takes each row node's `id`, and builds the nesting from the path prefix (`a/b` is a child of `a`). The list's order is the sibling order. A row without an id cannot be placed and is skipped with a warn; the first row with a given path wins.

**The tree never writes its own data.** Every structural gesture leaves as one uplink on the tree's `sink`, with the tree node as `id` and a path-based payload:

```json
{"op": "move",   "from": "acme/old", "to": "acme/new/old"}
{"op": "delete", "path": "acme/old"}
{"op": "check",  "path": "acme/old", "state": "T"}
```

The producer rewrites the list (or the rows' ids) and the tree redraws. There is no in-place mutation and no optimistic model: a renderer that owns a copy of the tree is a second source of truth.

**Expansion is browser state.** `collapsed` seeds a set of closed paths; toggling a row writes only that set. Collapsing is not a data change and does not go on the wire — the producer's rows are all present either way.

**The checkbox is a projection, not a field of the tree.** `attrs.check` is a JSON Pointer into the row node's wire shape (the same vocabulary ADR 0005 uses for patches). The tree reads the value at that pointer, draws the box, and emits `{op: "check"}`; the producer writes the new value back into its row. A tree without `check` draws no box, and an item may carry any other control in its template. The box is three-valued, which the next section decides.

## The box is three-valued

A yes/no box cannot describe a partly selected subtree, so the checkbox has three states: `F` (none), `H` (some), `T` (all). Two of them combine by one lookup — nine answers, and no rule to derive them from:

```text
      F H T
  F   F H H
  H   H H H
  T   H H T
```

Equal inputs keep their value and disagreement is `H`, so `H` absorbs. A leaf shows the value at `attrs.check`; a row with children shows the fold of its descendants, and its own stored value is not part of that fold — the box says what the subtree looks like, not what the row grants. The fold runs depth-descending once per draw.

A click writes only `F` or `T`; `H` is derived and never persisted. Clicking a partial parent selects the whole subtree, clicking a full one clears it. One click is one op, on the row that was clicked — the renderer never emits an op per row and never rewrites the list itself; the producer applies the state down the subtree:

```json
{"op": "check", "path": "acme/old", "state": "T"}
```

A tree without `attrs.check` draws no box at all. That is the whole switch: scenarios that select nothing (a pure outline, a read-only structure) leave the key out, and there is no separate `checkable`.

## The default look is an IDE file tree

The indent is a spacer, not padding: its width is `depth × indent`, and guide lines are drawn across it one per level, so the levels read as columns. Row spacing is the row's own `padding-block`, not a gap between rows, so guide lines run unbroken down a subtree. `guides: false` drops the lines and leaves plain indentation.

There are no elbow connectors (`├─`, `└─`). An elbow says "this is the last child", which needs sibling-continuation state that a flat, path-derived row list does not carry — and the editors this copies (VS Code, JetBrains) draw vertical guides without elbows too. Rows keep their hover/focus treatment and the disclosure triangle; everything else is the template's.

**Row templates work like `tiles`' `children`.** Each entry is a shell whose own `children` are replaced by exactly the row node; `selector` picks the template, and an unselected row falls back to the default template. The mechanism is copied, not the grid: the tree's children are stacked, not tiled.

## Why the drag is not the frame cargo

ADR 0034's drag session carries a whole subtree across containers and reports the landing at the drop target. A tree's drag is a path moving inside one data set, reported as `from`/`to` on the tree's own sink, and the payload is a string, not a node. Sharing the session would make one grip able to mean two different things ("this frame is moving" and "this row is re-parenting"), so the tree keeps its own transient, keyed by the tree node's id.

## Consequences

- ADR 0017's rule ("a new renderer is a module, never a variant") is not reversed: `tree` renders DOM, owns no third-party library and has no `url`/`options`.
- The structure is derived, never stored: no `children` field on rows, no parent pointer. A producer that wants an explicit order reorders the list; a producer that wants a different nesting renames the ids. Both are ordinary list operations.
- A tree of a few hundred rows is rendered whole; virtualisation is not part of this decision. `collapsed` is what keeps a large tree cheap, which is also why it is browser state.
- Keyboard access (`role=treeitem`, `aria-level`, arrow navigation) is part of the component, not a follow-up: an admin surface that cannot be keyboard-driven is not shippable.
- Free canvas and force graph editors are deliberately out of scope. When one of them is decided, it becomes its own node, not a `tree` knob.