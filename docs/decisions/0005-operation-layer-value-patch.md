# 0005 — The operation layer is two data shapes, `Value` and `Patch`

Status: **Accepted** (2026-09-29).

**See also:** `docs/why-not-json-render.md` — the address shape a `Patch` carries (a plane, then a pointer), against json-render's one document.

## Background

The downlink `Content` has four actions today (create/tmpl/set/join), and updates rest on join +
`Method` (Replace/Concat/Delete) **positional merging**: `merge.rs` pairs children level by level
with `zip_longest`, and `source.default` merges by strategy. A review found three problems:

1. **Granularity too coarse.** To change one value deep down, the frame must carry the whole prefix
   from the root to the target (zip needs a placeholder at every level); a token stream re-sends the
   whole prefix every frame, at O(tree) bandwidth.
2. **Positional addressing is fragile.** Children are paired by index, so the moment the layout gains
   or loses a sibling, every old frame is off — a structural defect, not an implementation problem.
3. **Merging does not cover everything.** `merge` handles `source.default` and children only;
   **attrs take no part in merging at all**: changing one class means re-sending the whole tree.

At the same time the `data` table's two addressing channels have proven sound: Set's event name (a
named slot replaced whole) and join's row id (same id merges into the same row). Only "locating
inside the tree" is coarse.

The fluxora producer is archived, this protocol has no external consumer, and a one-time cut with no
compatibility layer is allowed.

## Decision

Data takes two shapes, and the actions are redrawn by shape into five:

```rust
#[serde(tag = "action")]
enum Content<T> {
    Create(T),                      // replace the layout root whole
    Set(Influx<T>),                 // replace a named slot whole (clear = replace with an empty value)
    Append(AppendOp<T>),            // put one row into a list slot: position decides where (default 0 = end)
    Remove { slot, id },            // delete a row from a list slot
    Patch(PatchOp),                 // point update by path
    Empty,
}

struct AppendOp<T> {
    slot: String,                   // the list slot's name
    position: i64,                  // where it lands; 0 = end, that being the default, and 0 is not written into the frame
    data: T,                        // the row; identity in data.id (empty string = positional row)
}

struct PatchOp {
    slot: String,                   // slot name; "" = the layout root
    id: Option<String>,             // anchor to a list row
    path: String,                   // JSON Pointer (RFC 6901), relative to the anchor
    op: PatchKind,                  // Replace | Append
    value: serde_json::Value,
}
```

- `PatchKind::Replace` replaces the value the pointer hits; `Append` appends (string concatenation /
  array push) — taking over Concat's token-stream role, but acting on an explicit path instead of
  recursing the whole tree.
- Pointer syntax is tightened to RFC 6901: an array index accepts only `0` or `[1-9][0-9]*` (`03`,
  `+3` are parse errors, not another index), and `~` may only be followed by `0`/`1` (`~2` is a parse
  error). The empty pointer `""` means the whole node when read (`get_at("")` returns the whole
  value) and is refused when written — writing a whole node is `set`, which does not go through a
  pointer. One syntax covers both directions (`ui_core::hooks::extract` on the read side also treats
  `""` as identity).
- The table is decided by `(slot, id)`: `id` present → an anchor to a list row; `slot == ""` → the
  layout root; everything else → a named data slot.
- `Method`'s field and `merge.rs`'s positional merge go away along with join's merging role.
- Path miss: `tracing::warn` and drop that entry (a frame may arrive before its create; dropping is a
  legal degradation and the log keeps it observable).
- Append's id uniqueness defence: when a row with the same id already exists in the list slot, refuse
  that frame and `tracing::warn` (join's old "merge the same id" role has moved to patch; a duplicate
  append would produce two rows with one id, and keyed render identity would collide; refusing keeps
  the error at the boundary instead of leaving it to the render layer).
- **Append's landing is given by `position`**: `0` = end; a positive number counts in from the
  **tail** (`+1` = before the last, `+len` = the head); a negative number counts in from the
  **head** (`-1` = the head). Indices always count in from **this operation's own anchoring end** —
  append anchors at the tail, so a positive number therefore walks towards the head; the direction is
  deliberate (the opposite sign of "an insertion anchored at the head": one thing should not share
  one set of signs under two anchoring ends). Out of domain (`+len+1` and above, `-len-1` and below)
  **refuses the entry and warns**, with no clamping — clamping would put the row where the caller did
  not ask. Note it is one off from `Vec::insert(i)`: there `i` is an array index, whereas this number
  is the nth position counted from the anchoring end. The parse rule is `content::append_index`, in
  the same crate as the wire field: defined once, shared by the renderer and every language SDK, not
  written once per side. Its default is 0, and 0 is not written into the frame — a value carrying no
  information takes no bandwidth.
- Field-level addressing is implemented in the Value domain: `apply_patch` round-trips the anchored
  subtree through `Accrete ↔ serde_json::Value` — the pointer acts on the Value directly, and the
  patched value is deserialised back; on failure (say `attrs/class` given a non-array) the whole
  patch rolls back + warn and the node keeps its old value (the patch's atomicity rests on the type
  system, not on hand-written per-field setters). The pointer vocabulary naturally matches the wire
  frame's field names (one serde shape), with no second path syntax.

### move: moving a row already in the list to another position (added 2026-11-24, the same round as ADR 0039)

`Content` gains one action, `Move(MoveOp { slot, id, position })`: the row is already in the list and
only its position changes. Until then, reordering meant "delete everything and insert it back", and
if the intermediate state rendered, the row node was really gone (focus, animation and scroll
position with it).

- **`position` uses `append`'s notation, but counts the list with the row lifted out**: `0` = end, a
  positive number counts in from the tail, a negative number counts in from the head; the parse is
  `content::move_index(len, position)`, `len` being the current row count, and the domain is `len - 1`
  positions, one fewer than `append`'s.
- **Why "with the row lifted out" decides**: both countings are self-consistent in prose (count
  before the delete, count after), and one frame lands in two different places under the two
  readings, so the implementation and the human reader would necessarily be two. The reader looks at
  the list after this row has left, so that is what counts.
- **Domain**: the row must be in the list; if it is not, warn and refuse — the same boundary as
  `append` refusing a duplicate id; a `position` out of range is refused by the renderer, not clamped.
- **`position` is always written into the frame** (`0` too): `append`'s `0` is its default (the end),
  whereas for `move` the end is only one landing among several, and leaving it out reads as "no
  opinion" — this action has no other opinion to give, so absence is a decode error.
- **A landing equal to the current position writes no signal**: writing the slot once would re-render
  a keyed list for nothing.
- **The row node is reused, and the renderer catches focus**: the list is keyed (`data.id`), so while
  row identity is unchanged the node is not rebuilt; but a DOM move is still "take out, put back",
  and focus is lost on that beat, so the focused element and the caret are noted before the move and
  restored on the next frame (`ctx.rs`'s `Typing`/`resume`), and only restored when nobody has taken
  focus in between. The test: with a ten-row list, move the last row to the front — the frame holds
  one `move`, and that row's input is still the same node, its content and caret intact.
- **Knock-on**: `content::Content`'s action set goes from seven to eight, and `stage -- schema` exports
  `move` with it; downstream, reflux has landed `wire.move(slot, id, position)` and
  `Slot.move(id, position)`, and the ceiling stated in `reflux/docs/ideas/reactive-signals.md` §7,
  "the wire has no move", is lifted with it.

## Reasons

- **Frame size decouples from tree size**: a patch frame is always path+value, regardless of how deep
  the target sits or how many siblings it has; a token stream is back to O(1) per frame.
- **Addressing rides the two proven channels**: named slots and row ids stay; only "inside the tree"
  moves from positional pairing to an explicit pointer; JSON Pointer is a standard format an AI can
  generate directly, with no private item syntax.
- **An attrs update goes from impossible to one patch**: `path: "/attrs/class"` + replace.
- **The action is the semantics**: append/remove exist only for lists, patch only for a fixed point,
  and each action variant is auditable on its own, which matches the existing stance of the
  closed-enum gatekeeper.

## Why Not

- **Keep join+Method (positional merging)**: it ties "append a row" and "merge inside the tree" into
  one action, and the tied part is exactly where the three problems come from. fluxora is archived;
  compatibility buys nothing, only sunk cost.
- **CRDT / diff-style automatic merging**: every slot has a single authoritative producer (the gateway
  dispatches in order), so there is no concurrent-write case; bringing in vector clocks would be
  paying tax on a constraint that does not exist.
- **The full RFC 6902 JSON Patch (add/remove/move/copy/test)**: the vocabulary must be closed and
  AI-checkable, Replace/Append cover every known case (change a value in place, token stream), and
  the other ops would be reserved for "someone else might use them", not "we will".
- **Global path addressing (no id anchor)**: a list row already has an id channel, and an absolute
  pointer that crosses list indices drifts with streaming appends (the Nth row changes at any
  moment); an id anchor makes a path inside a row independent of row order.
- **A separate "insert by position" action**: a positional insert is "where this row goes", not an
  independent update semantic. Giving it an action of its own would put two nearly synonymous append
  paths in the vocabulary (which one to use would always need explaining) and would encourage
  producers to address lists by position — the very fragility this ADR is meant to root out. When a
  middle insert is needed, use `append`'s `position`; when a whole stretch must be reordered, `set`
  the list whole; when a field inside a row must change, `patch` with the `id` anchor. `move` is not
  a counterexample to this rejection: it produces no row, it changes the position of one already
  there.
- **Clamping an out-of-range position to the boundary**: clamping puts a row silently where the
  caller did not ask, which is a silent degradation; refuse + warn stops the error at the boundary.

## Mitigations

- The producer is responsible for pointer validity: a layout refactor must refactor its frame
  generator with it; prefer an id anchor + a short in-row path over a long absolute pointer.
- A miss is not silent: the warn log carries slot/id/path and can be watched on the mirror side.
- The migration is closed inside this repository (examples + stage + ui), with no external
  coordination cost.

## Follow-ups

Deleting `Content::Tmpl` and minijinja, and introducing the "json component" (a fixed skeleton + tiny
interpolation), are separate decisions with their own ADR (0006); this ADR takes no position on them.