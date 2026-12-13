# 0067 — A container's area has one owner

Status: **Accepted** (2026-12-13; revised the same day — a list's default is cast into the slot at its first draw, not read beside it).

**See also:** ADR 0020 — the container's two fields (`children`, `items`) and §9, which this revises; ADR 0005 — the action vocabulary; ADR 0058 — a slot's life, now the empty form of `set`; ADR 0066 — values arrive through slots; `docs/data-areas.md` — the map of what a container draws and from where.

## Context

A container that draws content takes it from two places: `children`, written statically, and a `source`, filled by the world. Until now both could be on stage at once: `attrs.mode` (`replace`, absent and the default; `append`) decided who owned the area (ADR 0020, revised 2026-12-12). Three things were wrong with a flag on the node.

1. **`append` produces rows no action can address.** `remove`, `move` and a `patch` carrying an id scan the list slot; the static rows sit in the layout tree, so a gesture that names one of them misses and warns. One table then held two provenances and two addressing natures: keys, `window`/`step`, selection and the header ran over the merged list, while every structural action ran over half of it.
2. **The duplicate-id guard only sees the slot.** `append` refuses an id already in the slot, but a static row with that id is invisible to the guard, and `tile_keys` does not dedupe (`positions` gives a duplicate key to the first hit). Two rows with one identity reach the keyed diff — a defect the flag created, not an implementation slip.
3. **It is decided at authoring time and paid at runtime.** The layout author has to predict whether this block will later be filled. `replace` makes the static side die on the world's first write; `append` makes it immortal and untouchable. Neither is a prediction an author can make, because the answer is the producer's runtime behaviour.

The flag is gone (decision 1). Its first replacement was a single rule for every slot — the slot draws while it holds something, `children` draw while it holds nothing. That rule is right for a value and wrong for a list, and the difference is not a matter of taste:

    a value has no increments — the only relation the world can have to a default is to override it
    a list has increments    — and the natural relation is to add after the default

Applied to a list, "the slot draws while it holds rows" means the world's **first** append takes the whole area: appending one row silently deletes the default rows. Mixed updating then only works by copying `children` into the slot first, by hand, which is exactly the work a renderer should not be making an author do.

## The decision

1. **No merge policy.** `Merge` and `attrs.mode` are deleted from `accrete` and from the three containers (`frame`, `tiles`, `tree`). Nothing replaces it on the node: the relation between a drawing's default and the world's rows is carried by the **verb**, not by a field.

2. **A default's semantics follow the slot's kind.**

       single value   the default is read while rendering (`source.default`) and never written into the slot.
       list           at the container's first draw, `children` are cast into the slot as rows — `Arc`
                      clones, no deep copy — and from then on the slot *is* the list.

   Both slots end up with one home. A value reaches it by never having a second one; a list reaches it by handing its default over once. `set []` writes that home empty, so a cast list draws nothing; the empty form of `set` drops the entry, which makes the area uncast, and the next draw casts again.

   In the component set this is `tiles` and `tree` (list slots) casting, and `frame` (a data slot) reading its default: `frame`'s area holds one tree, so its default has nothing to be extended by.

3. **`set` is one action with three forms, decided by the payload's shape.** No second action, no kind field:

       data: {type: …}      one node → the data table
       data: [{type: …}]    the rows of a list slot, `[]` included — a whole-table write
       data: null / absent  the name leaves every table, so the default draws again

   A whole-table `set` **takes the area**: the slot is cast without the drawing's rows, so a container that should end up with only the world's rows needs no special layout — it is written once and the default is not in it. `rows` (a list written whole) and `drop` (a name ending) are not separate actions: the first is `set` landing in the list table, the second is the empty form of the same verb. `SlotKind` goes with `drop` — a name is a name, and ending it ends it.

   `append` follows the same principle at its own scale: the verb says *add*, the shape says *how many* — `data: {type: …}` is one row, `data: [{type: …}, …]` is a batch. A batch lands contiguously, in wire order, from one landing spot, and it is one write: the list is copied and diffed once instead of once per row. An empty batch adds nothing and is not an error.

4. **A list slot carries one bit: cast or not.** `None` is "not cast" — nothing has spoken for the area, so the drawing's `children` will. `Some(rows)` is "cast", rows possibly empty. There is no third state, and no flag says who wrote what: after the cast there is one table and one key space.

       slot absent                        → first draw casts children, then draws the slot
       append arrives before the draw     → first draw splices the cast rows at the front, then draws
       set (whole table) or set []        → cast without the drawing's rows
       set with no data                   → entry dropped, uncast; the next draw casts again

5. **`children` belong to one drawing.** A slot name is a public address and the world may write it from anywhere, but a list's default is the drawing's own rows — so a container that draws a shared or dynamic list declares none. Two drawings of one list are two views of one table, differing in `items`, not two sets of starting rows. The first container to cast a name is its source; a second one binding a cast name draws the slot and its own `children` are ignored, with a warning recorded where "who wrote this name" is already recorded (`reflux dests`, `/status`). That warning is a guard against a mistaken layout, not a routing rule.

   `children` are rows that exist, not a placeholder for "no rows yet". A container that would show an empty state when the list is empty has nothing to put there: a cast slot with zero rows draws nothing, and an empty state is its own node (or its own slot) — never a member of the list. Writing a prompt as a row is how a layout ends up with "drop a file here" sitting above the files.

6. **Cast rows belong to the slot.** A redraw with the same `children` does not cast a second time — that is what lets state survive a page turn. A changed layout does not retro-edit rows already cast: the default is a fact of the moment it was cast, not a value computed per frame. To re-author the rows, `set` them.

## Reasons

- **One dataset, one home — and casting is how a second home is avoided.** The objection to mixing was never that the layout may carry initial rows; it was that two write paths and two read paths stay alive behind them. Casting ends that after one draw: the initial rows become the slot's rows, every later write and every analysis sees one table. The layout writes the opening state, the world writes the rest, and the renderer keeps no seam. A dataset with two natural streams therefore has a shape that needs no workaround: a chat's history is cast from `children` (or pushed as one batch), and each new message is appended after it. A container that must show only the world's rows is written whole by the world once.
- **Values and lists differ in what an update *is*.** A value's default has one possible fate — being overridden — so copying it into the slot would buy nothing and cost a bit. A list's default has two — being extended or being replaced — and `append` and `set` name them. The asymmetry is the primitives' own, not a special case bolted onto one of them.
- **Casting removes both defects at the root.** The rows the world appends and the rows the drawing declared end up in one table with one key space, so `remove`/`move`/`patch` address everything, the duplicate-id guard sees everything, and `children` can no longer hide an id from it. Nothing is left to patch afterwards.
- **`set` by payload shape, and `append` by cardinality.** The shape is the intent: one node and a list of them cannot be confused in this vocabulary, because a data slot always holds one node and a list slot always holds rows. A `kind` field would restate what the payload already says, and a separate `rows` action would be a second name for the same verb (ADR 0005's own objection to near-synonyms in the action set).
- **The vocabulary stays closed and auditable.** Eight actions, each with one meaning; no union-shaped payload carrying a discriminator for something the payload already knows.

## The retired alternatives

**`attrs.mode` (replace | append).** A field on `frame`, `tiles` and `tree` that said whether the static side takes part once a source is bound — `replace` (absent) let the slot own the area, `append` drew `children` first and the slot's content after it (ADR 0020, revised 2026-12-12; the rule was also written into `docs/data-areas.md`). It was a second composition mechanism next to the action vocabulary, and the two disagreed about what a row is; the two defects in Context are consequences, not bugs to patch. What the field tried to say per node is now said per verb: `append` extends the area, `set` takes it.

**`rows` and `drop` as their own actions.** `rows` replaced a list's rows whole; `drop` (ADR 0058) ended a name and carried a `kind`. Both are spellings of `set`: an array payload already says "rows", and an empty payload already says "end this name". Folded in rather than kept, because three verbs for one write is how a vocabulary starts needing a table to explain itself.

**"The slot draws while it holds rows, otherwise `children`" — for lists.** This ADR's first form. It treats a list's default as a value's: the first append takes the area and the default rows vanish, so static-plus-incremental is only reachable by an author copying rows into the slot by hand. Kept for values, where there is nothing to extend.

## Why not

- **Compute `children ++ slot rows` at every render.** That is the retired `append` mode with a new name, and it keeps two provenances forever: the default rows stay unaddressable (no `remove`, no `move`, no id-carrying `patch` reaches them), and keys come from two places, so a default row and a world row can carry one id into the keyed diff. Every consumer of row identity — focus restore, drag, positional addressing — would need to know which plane it is on.
- **Pad the rows with provenance inside one table.** A `(plane, id)` key is the same two key spaces, moved one layer down and paid on every lookup instead of once per container.
- **Address the static rows too (a local tombstone set).** Removal would become overlay state that must survive redraws and be replayed, a move across the seam has no storage at all, and the two provenances would be permanent — a second address space for one list. Casting dissolves the seam instead of describing it.
- **Put the default in `source.default` and drop `children`.** A default under the binding leaves the container's body as a literal: `patch` can no longer address into it (`/children/…` disappears), no structural tool sees it, and it makes a subtree a value. `children` stays where content is written.
- **Never write the slot while drawing (ADR 0020 §9).** That rule is what the retired mode rested on, and it is what made a default unable to become a row. Casting is a write during a draw — bounded to one per container, guarded by the bit, and the only write a drawing ever makes.
- **Refuse a second caster outright.** It is a legitimate authoring mistake with an obvious reading (the first caster's rows are the truth), so it warns instead of failing the frame — the same treatment the wire gives a stale `mode` field's neighbours.

## Consequences

- The renderer writes the store on a container's first draw. The write is idempotent (the cast bit), keyed to one container, and repeated draws of the same layout write nothing.
- `ListSlot` returns as `Option<ListSlot>`: `None` = uncast, `Some(rows)` = cast. This is not the "two kinds of empty" the previous revision removed — the two states differ in what the drawing does, and both are observable in one place (the container's body), not carried through writes.
- A second container on a cast name warns once per slot name; the warning names the slot, the casting container's layout path and the number of rows frozen.
- `tiles`, `tree` and `frame` build their items memo from the slot alone in both branches — the memo does not concatenate two sources. `frame`'s render keeps one branch per state (cast / uncast).
- A layout version that changes a container's `children` does not change an already-cast slot: the drawn rows are the old ones until a `set`. Diagnosed by the same warning (row count differs from the cast).
- ADR 0020 §9 is revised: the merge is no longer "computed while rendering and never written"; a list's default is computed once, at the first draw, and written. The reason §9 gave — a preloaded row cannot be told from the world's on the next write or a replay — is answered by the bit and by the cast rows being the slot's rows.
- `content::Content` keeps `SetOp` (three forms by payload shape) and `AppendOp` (one row or a batch); `SlotKind` / `DropOp` stay deleted.
- README, `docs/data-areas.md`, ADR 0020 and the PLAN move with it.
- The producer's rule of thumb changes: a static list is written in `children` and stays appendable; a list that must be exactly the world's rows is written once with `set`.

## Follow-ups

- The protocol check refuses `source.default` on the three containers in a layout (unchanged: a container's default is content, not a value).
- reflux's client gains `set`'s list and empty forms; its ingest check refuses a batch carrying one id twice, since after a cast the default rows are addressable and collidable.
