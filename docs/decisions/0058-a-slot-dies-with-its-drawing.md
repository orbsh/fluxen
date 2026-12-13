# 0058 — A slot's life ends with the drawing it belongs to

Status: **Accepted** (2026-12-08). **Form superseded 2026-12-13** by ADR 0067: `drop` is the empty form of `set` (a payload that says nothing), and the renderer no longer carries a `kind` per name. The rule this ADR states — a slot's life is the drawing that asked for it, so the name must be able to end — stands.
Date: 2026-12-08
Repo: fluxen

## Background

All three slot tables live on `Ctx` and are named by what they hold: `data` (written by `set`),
`list` (written by `append`/`remove`/`move`), `vals` (a bare `Value`). A slot is created **the
first time it is referenced** — `slot_for_list` / `slot_for_data` / `slot_for_value` miss, so they
hang `RwSignal::new(...)` under the root Owner and memoize it into the table; the outer map is read
with `get_untracked`, so a change in the key set disturbs no reader. Watching is Leptos reactivity:
a component reads its per-slot signal, and a write wakes only the components that read it. The host
has a separate seam (`hooks.slots` + `pending` + `drain_slots`) that merges by name and calls back
outside this frame.

There is no deletion path in this mechanism: the tables only grow. Every page turn on a page (the
SDK `remove`s the old rows, then `append`s into new names) leaves an empty entry behind; a
session's entry count is its number of navigations. The rows are gone, the keys remain, and that is
not "the SDK forgot to withdraw" but that the wire has no operation that lets a key leave.

## Decision

**Add an operation that drops a slot:
`{"action": "drop", "slot": "<name>", "kind": "list" | "data" | "value"}`.**

- `kind` must be explicit: the same name can exist in different domains at once (the three tables
  are independent), and guessing deletes from the wrong table.
- The semantics are "this name leaves the table". A later reader builds a fresh empty one by the
  "first reference" rule — exactly the state a new drawing wants.
- The name belongs to the SDK: it created the slot name, so only it knows when the name dies. The
  rendering side infers nothing (it does not scan the tree to guess "which slots the new tree still
  references" — today the tree references through `source.slot`, tomorrow there may be sinks and
  template expansion, and a missed scan silently clears a slot someone else is using).

## Consequences

- A drawing's slots end with that drawing: on a page turn the SDK sends `drop` for the list slots
  its version created, and the entry count is capped at "the number of slots in the page" instead
  of growing with navigations.
- The reverse test `a_drop_ends_a_slots_life` in `crates/ui_core/src/ctx.rs` pins the semantics:
  after `drop` the table has no such name, and reading it again is empty.
- Each of the three tables has **its own** producer, because each knows who asked for the name:
  `list` belongs to the SDK's `tiles` (rows and names end together), `data` to the binding kinds
  (field bindings, regions, the page's own `set` slots), `vals` to the `scope: local` sources and
  sinks in the tree (effector records the names it drew and sends `kind: "value"` on a page turn).
  The ability to delete a key has nothing to do with the domain, so `drop` is one verb and `kind`
  only says which table to knock on.