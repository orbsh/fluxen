# 0067 — A container's area has one owner

Status: **Accepted** (2026-12-13).

**See also:** ADR 0020 — the container's two fields (`children`, `items`); ADR 0005 — the action vocabulary; ADR 0066 — values arrive through slots; `docs/data-areas.md` — the map of what a container draws and from where.

## Context

A container that draws content takes it from two places: `children`, written statically, and a `source`, filled by the world. Until now both could be on stage at once: `attrs.mode` (`replace`, absent and the default; `append`) decided who owned the area (ADR 0020, revised 2026-12-12). Three things were wrong with a flag on the node.

1. **`append` produces rows no action can address.** `remove`, `move` and a `patch` carrying an id scan the list slot; the static rows sit in the layout tree, so a gesture that names one of them misses and warns. One table then held two provenances and two addressing natures: keys, `window`/`step`, selection and the header ran over the merged list, while every structural action ran over half of it.
2. **The duplicate-id guard only sees the slot.** `append` refuses an id already in the slot, but a static row with that id is invisible to the guard, and `tile_keys` does not dedupe (`positions` gives a duplicate key to the first hit). Two rows with one identity reach the keyed diff — a defect the flag created, not an implementation slip.
3. **It is decided at authoring time and paid at runtime.** The layout author has to predict whether this block will later be filled. `replace` makes the static side die on the world's first write; `append` makes it immortal and untouchable. Neither is a prediction an author can make, because the answer is the producer's runtime behaviour.

So the question is not "which merge policy" but "when the world writes, who owns the area — and is that a property of the layout at all".

## The decision

1. **No merge policy.** `Merge` and `attrs.mode` are deleted from `accrete` and from the three containers (`frame`, `tiles`, `tree`). The area has one rule:

       the slot has a value → draw it
       the slot has none  → draw children (the default content)

2. **`children` is the container's default content** — the container-side counterpart of `source.default`. A node's default is written where that node's kind lives: a value node defaults a value in `source.default`, a container defaults content in `children`. `source.default` on a container is refused by the protocol check instead of being silently ignored (it was never read: `resolve_frame_source` reads the slot only).

3. **The list becomes writable whole: `rows`.** A new action replaces the rows of a list slot in one write — `{action: "rows", slot, data: [node, …]}` — and `data: []` is the clear, the verb the vocabulary was missing (`append` grows a row at a time, `remove` drops a row by an id, and nothing could end the block). Duplicate ids inside `data`, or a row whose subtree closes a slot cycle, refuse the frame at the boundary with a warn — the same boundary `append` draws.

4. **The slot's two states are two states.** `ListSlot` becomes `Option<Arc<Vec<Arc<Accrete>>>>`: `None` = never written (the default draws), `Some([])` = written and empty (nothing draws). `drop` returns the name to unwritten, so the default comes back — `rows []` and `drop` are inverses, and there is no third state to explain.

5. **A container is used statically or dynamically, never mixed.** This is a deliberate limitation, argued under Reasons; it is what removes the flag rather than replacing it with a smarter one.

## Reasons

- **One owner, one address space.** Every row the world sees, it can name: after the first write the list is the slot's rows, and `append` / `remove` / `move` / `patch` cover all of them. Static rows are not a second class of row — they are the drawing's own content, and when data takes over they are gone rather than half present.
- **Both cases are still zero-configuration.** A table written once has rows: no source, no flag, no state. A dynamic one starts as an empty container and every row arrives as an op.
- **The mixed case is not a use case — it is two update paths on the server.** If the default block stays visible while the world appends beside it, the producer has to know which rows are not its own, which it cannot see on the data plane, and the server writes two update paths: its rows, and the layout's. Used statically nothing is pushed; used dynamically the container starts empty. That choice *is* the ownership decision, so it belongs to the producer, and the producer states it by writing or by not writing.
- **A whole-list write is what makes "dynamic only" real.** Without it a dynamic container can only grow: clearing meant knowing every row's id, or `drop`ping the name — which hands ownership back to the default, the opposite of what was wanted.
- **The vocabulary stays closed and auditable.** One variant, one semantics, no union-shaped payload, which is ADR 0005's own criterion for the action set.

## The retired alternative: `attrs.mode` (replace | append)

What it was: a field on `frame`, `tiles` and `tree` that said whether the static side takes part once a source is bound — `replace` (absent) let the slot own the area, `append` drew `children` first and the slot's content after it (ADR 0020, revised 2026-12-12; the rule was also written into `docs/data-areas.md`).

Why it went: it is a second composition mechanism next to the action vocabulary, and the two disagree about what a row is. The two defects in Context are consequences, not bugs to patch: `append` cannot be repaired without either giving the layout tree an id-addressable row space (a second address space for one list) or preloading the static rows into the slot (see the first item under Why not). `replace` cannot be repaired at all — its behaviour is now the rule, unnamed.

What survives from it: the merge is computed while rendering and never written into the slot (ADR 0020 §9). That is why `children` is a fallback rather than a seed — a renderer that preloaded its own rows would be a third writer to the data plane, and could not tell its rows from the world's on the next write, the next redraw or a replay.

Where the policy is recorded now: this ADR. ADR 0020 keeps the two fields and the row templates and points here for the ownership rule.

## Why not

- **Seed `children` into the slot at mount.** The renderer becomes a writer to the data plane: two nodes reading one slot would each seed their own `children` into it, a replay would replay the world's rows on top of a seed it cannot distinguish, and every redraw would re-add the static rows (ADR 0020 §9).
- **Put the default in `source.default` and drop `children`.** A default under the binding leaves the container's body as a literal: `patch` can no longer address into it (`/children/…` disappears), no structural tool sees it, and it makes a subtree a value. `children` stays where content is written.
- **Address the static rows too (a local tombstone set).** Removal would become overlay state that must survive redraws and be replayed, a move across the seam has no storage at all, and the two provenances would be permanent — a second address space for one list, which is the defect rather than its fix.
- **A `kind` on `set` instead of a new action.** A list's payload is an array and a data slot's is one node, so one tag would carry a union-shaped payload; `drop`'s `kind` exists for a different reason (one name can live in several tables, so the name cannot say), whereas here the action already names the table. A closed vocabulary prefers a distinct variant.
- **Keep `append` for the "fixed part + dynamic part" shape.** The fixed part is content, not a row: it belongs in a sibling node — `frame(children: [header, tiles(source: rows)])` — where it takes no key, no template and no window/step.

## Consequences

- A wire field disappears; a node that still carries `mode` fails to decode (the node types deny unknown fields) instead of being ignored.
- `tiles` and `tree` build their items memo from one source; `frame`'s render has two branches instead of three.
- `ListSlot` changes shape everywhere it is read (`ctx`, `tiles`, `tree`, `hooks`, `addon`), and `rows` joins the dispatch.
- README, `docs/data-areas.md`, ADR 0020 and the PLAN move with it.
- The producer's rule of thumb: a static layout pushes nothing; a dynamic one starts empty and writes rows. Preset rows the world means to keep are written by the world — one `rows` write, after which they are addressable like any other row.

## Follow-ups

- The protocol check refuses `source.default` on the three containers.
- The schema export (`stage -- schema`) carries `rows`.
- reflux's client gains the matching verb; the SDK is where a producer's "empty container, then push" is spelled.
