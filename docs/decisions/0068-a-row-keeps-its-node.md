# 0068 — A row keeps its node

Status: **Accepted** (2026-12-13).

**See also:** ADR 0020 — the container's two fields and how `items` draws a row; ADR 0067 — a list's default is cast into the slot at the first draw, which is what makes a row's identity an address rather than a position; `docs/data-areas.md`.

## Context

A drawn list changes in two independent ways, and they want opposite treatment:

    the row set      append, remove, move, a fold — a row appears, leaves, moves, or is hidden
    a row's content  a patch, a slot write — the same row, other bytes

Rebuilding every row on every pass handles both in one line, and pays for it in the DOM: focus, the scroll position, an open panel, a mounted module host all live in the nodes, and a rebuilt node is a different node. The cost is invisible in a screenshot and immediate to a person typing.

`tiles` already avoided it: `leptos::tachys::view::keyed` on the slot's keys, a per-row `Owner` so a row's memos outlive an outer pass, and a per-row `Memo` so a content change redraws one row. `tree` did not — and had a second defect in the same place: it drew through `rows_view()` (the call, not the closure), so a tree was drawn once and never read `roots` or `collapsed` again. A tree that cannot fold and never shows a written slot is not a performance problem; it is a tree that does not work.

## The decision

1. **Identity is the row's address.** A slot's row is keyed by the key the slot gave it (`tile_keys`: the row's `id`, or a key minted once per row on arrival); a tree's row is keyed by its **path**, which is what its twisty, its drag payload and its `move` already name. The diff runs on that key, so a row that did not change keeps its node — and its focus, its scroll, its open panel.

2. **Content is a per-row memo.** One pass produces a table — the rows in drawing order, the same rows by path, and the check states one look gives (`tree::Table`). Each row owns a `Memo` that reads its own entry out of that table and fills in what only the container knows (a tree row's `open`, its check `state`). A row whose value compares equal is not redrawn; a row whose value changed is redrawn under the same key. That is what `Row: PartialEq` is for.

3. **The container subscribes by passing the closure, not its result.** `.child(rows_view)` is reactive; `.child(rows_view())` is a single draw. The second is how a container ends up unable to update at all.

4. **`For` is not the tool here.** It re-runs `children` only for keys that are new, so a row whose content changed under a stable key keeps showing the old content — the exact update (2) exists to serve. `For` is for items that do not change while they exist; the row list is not that, so the containers use its lower layer directly.

## Consequences

- A fold hides a subtree and the rows that remain are the nodes they were: the marked row's `data-*`, the focused row, the scroll position all survive.
- A `patch` redraws one row and nothing else; an `append` builds one node and leaves the rest alone.
- A row without an id cannot be keyed, and the tree already drops such rows (a row with no path cannot be placed). `tiles` mints a key per arrival instead, so a row without an id is still addressable as long as it lives.
- Per-row owners are load-bearing: the keyed diff does not dispose the owners of rows that did not change, which is why a row's memos outlive an outer pass and why they must be created under the row's own owner.

## Errata

Fixed in the same change and belonging to the same rule: `hidden()` treated a row as its own ancestor (`closed.contains(&path[..end])` matched the row itself), so folding a node removed the node. A closed row hides what is under it, never itself.
