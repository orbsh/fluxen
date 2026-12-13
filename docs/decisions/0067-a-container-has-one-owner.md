# 0067 — A container's area has one owner

Status: **Accepted** (2026-12-13).

**See also:** ADR 0020 — the container's two fields (`children`, `items`); ADR 0005 — the action vocabulary; ADR 0058 — a slot's life, now the empty form of `set`; ADR 0066 — values arrive through slots; `docs/data-areas.md` — the map of what a container draws and from where.

## Context

A container that draws content takes it from two places: `children`, written statically, and a `source`, filled by the world. Until now both could be on stage at once: `attrs.mode` (`replace`, absent and the default; `append`) decided who owned the area (ADR 0020, revised 2026-12-12). Three things were wrong with a flag on the node.

1. **`append` produces rows no action can address.** `remove`, `move` and a `patch` carrying an id scan the list slot; the static rows sit in the layout tree, so a gesture that names one of them misses and warns. One table then held two provenances and two addressing natures: keys, `window`/`step`, selection and the header ran over the merged list, while every structural action ran over half of it.
2. **The duplicate-id guard only sees the slot.** `append` refuses an id already in the slot, but a static row with that id is invisible to the guard, and `tile_keys` does not dedupe (`positions` gives a duplicate key to the first hit). Two rows with one identity reach the keyed diff — a defect the flag created, not an implementation slip.
3. **It is decided at authoring time and paid at runtime.** The layout author has to predict whether this block will later be filled. `replace` makes the static side die on the world's first write; `append` makes it immortal and untouchable. Neither is a prediction an author can make, because the answer is the producer's runtime behaviour.

So the question is not "which merge policy" but "when the world writes, who owns the area — and is that a property of the layout at all".

## The decision

1. **No merge policy.** `Merge` and `attrs.mode` are deleted from `accrete` and from the three containers (`frame`, `tiles`, `tree`). The area has one rule:

       the slot holds a value → draw it
       the slot holds none  → draw children (the default content)

2. **`children` is the container's default content** — the container-side counterpart of `source.default`. A node's default is written where that node's kind lives: a value node defaults a value in `source.default`, a container defaults content in `children`. A `source.default` on a container **in a layout** is refused by the protocol check instead of being silently ignored (it was never read: `resolve_frame_source` reads the slot only). A `set` / `append` / `tmpl` payload is not a drawing: a container there may carry a value default on purpose, which is how a module's data rides in a slot (ADR 0059).

3. **`set` is one action with three forms, decided by the payload's shape.** No second action, no kind field:

       data: {type: …}      one node → the data table
       data: [{type: …}]    the rows of a list slot, `[]` included
       data: null / absent  the name leaves every table, so the default draws again

   `rows` (a list written whole) and `drop` (a name ending) are not separate actions: the first is `set` landing in the list table, the second is the empty form of the same verb. `SlotKind` goes with `drop` — a name is a name, and ending it ends it.

   `append` follows the same principle at its own scale: the verb says *add*, the shape says *how many* — `data: {type: …}` is one row, `data: [{type: …}, …]` is a batch. A batch lands contiguously, in wire order, from one landing spot, and it is one write: the list is copied and diffed once instead of once per row. That is what makes batching worth doing — a producer's own batching, or a server's — and it is why a dataset with several arriving groups (history, then notices) needs no whole-table `set` between them. An empty batch adds nothing and is not an error.

4. **There is one kind of empty.** `ListSlot` stays a plain shared snapshot; `[]`, `null` and "nobody wrote it" are one state, because the drawing fills all three with its default. No flag distinguishes them, and no second empty state has to be explained. A consequence, stated plainly: **clearing a container that carries defaults brings those defaults back.** That is what "the world has no data here" means, not a gap to patch — a container that should end up with only the world's rows is declared empty in the layout (decision 5).

5. **A container is used statically or dynamically, never mixed.** This is the consequence of one home per dataset (Reasons), not a prohibition the renderer enforces: splitting a dataset across `children` and the slot is expressible, and nothing refuses it.

## Reasons

- **One dataset, one home — and what mixing costs.** A container's content comes from the drawing or from the world, and the two are never merged for you (decision 1). Splitting one dataset across both is expressible, and it is a trade rather than an error: the initial block goes into `children` when the layout is written, later rows are pushed through the slot. The producer then pays in two write paths — one inserts into the layout, one pushes into the slot — and in two read paths, because every analysis that needs the whole dataset has to merge the two sources into a single view. Where the data is mostly static and only occasionally updated, paying that can be the deliberate choice. What the decision narrows to is smaller than "never mix": the renderer keeps one owner per area, so the world's first write takes the area and a later update is the whole list rather than its tail. A dataset with two natural streams fits either side of that line — a chat: the history and the messages arriving now. The history can be the layout's own, in `children`, and then an update is one `set` carrying the whole list; or the history can be pushed first (`set` with the array, or one `append` carrying the batch) and each new message appended after it. What does not exist is static history plus appended messages: the first write takes the area, history included.
- **One empty state.** Two kinds of emptiness would mean a bit carried across every write and every replay, plus a rule explaining what differs — with no user-visible difference beyond "the default comes back or does not". "The default draws whenever there is no data" is the smaller rule and the one an author expects.
- **`set` by payload shape, and `append` by cardinality.** The shape is the intent: one node and a list of them cannot be confused in this vocabulary, because a data slot always holds one node and a list slot always holds rows. A `kind` field would restate what the payload already says, and a separate `rows` action would be a second name for the same verb (ADR 0005's own objection to near-synonyms in the action set). `append` keeps the verb's meaning and takes only the count from the shape, so the two actions' payloads stay one rule: `{…}` or `[…]`, read by the verb they belong to.
- **The vocabulary stays closed and auditable.** Eight actions, each with one meaning; no union-shaped payload carrying a discriminator for something the payload already knows.

## The retired alternatives

**`attrs.mode` (replace | append).** A field on `frame`, `tiles` and `tree` that said whether the static side takes part once a source is bound — `replace` (absent) let the slot own the area, `append` drew `children` first and the slot's content after it (ADR 0020, revised 2026-12-12; the rule was also written into `docs/data-areas.md`). It was a second composition mechanism next to the action vocabulary, and the two disagreed about what a row is; the two defects in Context are consequences, not bugs to patch. `replace` survives as the rule, unnamed. What survives from its surrounding decision: the merge is computed while rendering and never written into the slot (ADR 0020 §9), which is why `children` is a fallback rather than a seed.

**`rows` and `drop` as their own actions.** `rows` (this ADR's first draft) replaced a list's rows whole; `drop` (ADR 0058) ended a name and carried a `kind`. Both are spellings of `set`: an array payload already says "rows", and an empty payload already says "end this name". Folded in rather than kept, because three verbs for one write is how a vocabulary starts needing a table to explain itself.

## Why not

- **Seed `children` into the slot at mount.** The renderer becomes a writer to the data plane: two nodes reading one slot would each seed their own `children` into it, a replay would replay the world's rows on top of a seed it cannot distinguish, and every redraw would re-add the static rows (ADR 0020 §9).
- **Put the default in `source.default` and drop `children`.** A default under the binding leaves the container's body as a literal: `patch` can no longer address into it (`/children/…` disappears), no structural tool sees it, and it makes a subtree a value. `children` stays where content is written.
- **Address the static rows too (a local tombstone set).** Removal would become overlay state that must survive redraws and be replayed, a move across the seam has no storage at all, and the two provenances would be permanent — a second address space for one list, which is the defect rather than its fix.
- **Keep a `kind` on `set`.** One tag would carry a union-shaped payload (object or array) *and* restate what the payload already says. `drop`'s `kind` existed for a different reason — one name can live in several tables, so the name could not say — and with one kind of empty that reason expired with it.
- **Keep `append` mode for the "fixed part + dynamic part" shape.** The fixed part is content, not a row: it belongs in a sibling node — `frame(children: [header, tiles(source: rows)])` — where it takes no key, no template and no window/step.

## Consequences

- A wire field disappears; a node that still carries `mode` fails to decode (the node types deny unknown fields) instead of being ignored.
- `tiles` and `tree` build their items memo from one source, empty included; `frame`'s render has two branches instead of three.
- `content::Content` loses `Rows` and `Drop` and gains `SetOp` (a `Value` payload); `SlotKind` / `DropOp` are deleted. Dispatch routes `set` by payload shape and refuses a malformed payload with a warn.
- `AppendOp.data` is a list of rows on both sides of the wire; one row is written as itself, so a single append's frame is unchanged. Dispatch inserts the whole batch with one `splice`, checks duplicate ids across batch and list in one pass, and runs the cycle check once for the batch — one slot write and one diff instead of N.
- ADR 0058's mechanism is now the empty form of `set`; the rule it states — a slot's life is the drawing that asked for it — stands unchanged.
- README, `docs/data-areas.md`, ADR 0020 and the PLAN move with it.
- The producer's rule of thumb: a static layout pushes nothing; a dynamic one starts empty and writes rows. Preset rows the world means to keep are written by the world — one `set` carrying the whole list, after which they are addressable like any other row.

## Follow-ups

- The protocol check refuses `source.default` on the three containers in a layout.
- reflux's client gains `set`'s list and empty forms; the SDK is where a producer's "empty container, then push" is spelled.
