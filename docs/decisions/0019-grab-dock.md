# 0019 — The two roles of a drag: grab (the source) and dock (the drop target)

Status: **Accepted** (2026-10-28; landed in accrete and ui_leptos, the browser gate is next
round). **The two node types `grab` and `dock` do not exist today**: the drag source and the drop
target both live on `frame` (`attrs.draggable`, `attrs.accept` + `sink`, ADR 0034); the text below
is written with the terminal-state nouns.

## Background

The need is that moment in a liquefying document where "you hold a message and drag it aside and
it leaves the main river to become a small stream of its own"
(`~/.hermes/wiki/liquefaction.md` §Interface). The renderer cannot express it today.

The uplink face has five places only: `input`/`textarea` on Enter, `picker` on an option click, a
`form`'s submit button, `host.send` from the `canvas`/`chart`/`editor` modules, `forcegraph`'s
`node-click`. Rows of `tiles`, `text`, the `panel` header — none of them can send up; a drag
inside `forcegraph` is camera and node physics, a release under the threshold counts as a click
and the drag itself is not reported.

So "a drag" has nowhere to be expressed in the vocabulary. It is not some component's local state
— other nodes sit between the source and the drop target; nor is it "some element class missing
an attribute" — an attribute is decoration, and what is wanted here is a role (a place something
can be dropped on, a thing that can be picked up).

ADR 0008 §5 laid one down: "transient interaction inside a component (hover/focus/drag): no
cross-component consumer, enters no slot, belongs to a signal inside the component, the wire does
not know it." That holds under the premise of **no cross-component consumer**. A pin has a
consumer — the producer builds a stream from it — so it is an event; and its transient part (who
is flying, where it lands) is cross-component for the first time. This ADR is therefore at once a
classification and a point exception to 0008 §5.

## Decision

Two new root variants (both wrapping), plus one page-level drag session inside the renderer.

1. **`grab` (the source)**: four fields — `id`, `kind`, `payload`, `children`. No `attrs`, no
   `source`/`sink`: it is a wrapper that **adds no style and takes no space** (no padding, border
   or background, and it consumes no extra size — `children` gives all of it), and it says two
   things only: this thing can be dragged away, and this is its cargo.

   - `payload` is the cargo itself, any JSON, going into the uplink frame as it is; `kind` is the
     cargo label, for a drop target to match on.
   - `id` is **row identity**: `tiles`' keyed diff uses the row node's own id and falls back to
     the positional key `#{idx}` without one, so deleting a row in the middle rebuilds every row
     behind it and loses local state. grab is a styleless wrapper and can be a row's root node,
     so the id lives here. The renderer **does not borrow an id for it from a child**: that
     would create two nodes with one id, and row operations that address by id
     (`append`/`remove`/`patch`) would point at nothing definite from then on — identity can
     only come from the producer.

   The name says the role (a thing that can be picked up), not the gesture.

2. **`dock` (the drop target)**: `children` = what has already been dropped (the producer appends
   the pinned stream into it afterwards); `attrs: DockAttr { class, selector, expand, accept }`:

   - `expand` is a closed enum: `reveal` (default: a thin strip at rest, expanded while a drag is
     in flight) / `reserved` (always holds its place). Absent is not written to the wire.
   - `accept` is which `grab.kind`s it takes: absent = takes all (no need to write it when there
     is one drop target only); written, it is a closed-set comparison, and cargo with no `kind`
     matches no drop target that wrote `accept` — dropping it there is as if nothing was dropped
     (no emit, no highlight).

   The exit is written `sink: { dest, scope? }` — **the target name and the drop target's
   identity are defined on this side**, so several docks are distinguishable by nature: a
   different event name is a different drop target, and the frame's `id` says which dock received
   it. The name says the place.

3. **One uplink frame, emitted by `dock`**:
   ```
   Outflow { event: <the dock's event name>, id: <the dock's id>,
             data: { id?: <the grab's id>, kind?: <the grab's kind>, payload?: <the grab's payload> } }
   ```
   Empty means absent (ADR 0012). **Nothing inside `data` is renamed**: `grab.id` is called `id`.
   The `id` on the frame's outer layer belongs to the emitting node (the drop target) and `data`
   is a free object, so the two do not collide — the name the far side sees is the name that was
   sent, and the backend need not define two sets of fields for one thing.
   Three reasons the drop target emits: the drop event lands on the dock's DOM anyway, so the
   emit sits in the very function handling it and needs no cross-component callback; the frame's
   `id` convention is "the emitting node's own id", so it equals the drop target, which lines up
   with the side where the host registered by event name; "what was dragged here" is cargo, not
   an address, so it goes into `data` (`forcegraph`'s `node-click` is already the same shape: all
   entity information in `data`).
   A `Local` binding writes the same wrapper into the slot as the uplink does (ADR 0010), so the
   whole chain can close on the front end alone.

4. **Page-level drag session (`Ctx.drag`, in this page's memory only, not on the wire)**:
   `dragstart` puts that `grab` node itself into the session (no parallel structure is made — a
   copy and the original will disagree sooner or later), `dragend` clears it; `dock` decides by
   its own `accept` in `dragenter`/`dragover` and calls `preventDefault` (blocking only one of
   the two still makes the browser treat this release as "not droppable", and the drop never
   fires at all); `drop` takes the cargo out of the session, assembles and sends the frame,
   clears the session. A drop target need not register itself in the session — the drop event
   lands on its DOM, so its own handler has the id and the event name; the session only needs
   "who is flying, carrying what". This state enters no slot: it is the browser's fact, not the
   producer's tree, and there can only be one.

5. **Three states and the geometry**: at rest (`reveal` = thin strip, `reserved` = a held place)
   / a drag in flight (`dock-armed`, expanded globally so one sees "this can take it" first) /
   hovering over it (`dock-over`, highlight only). A zero-width box has no hit area, so "expand
   only once the drag reaches the area" cannot be done to the letter; the correct order is
   `dragstart` expands globally, hover only highlights. The expansion grows in an overlay
   (`.dock-panel` absolutely positioned) while the drop target's own held width does not change —
   otherwise the content under the cursor moves. The class name is the only thing that changes
   with the drag state; the subtree is built once (a rebuild would lose scroll and local state).

6. **Payload discipline**: `payload` is a literal snapshot the producer writes; the renderer does
   not check it against any slot — consistency is the producer's orchestration duty (as with
   `input`'s default and value). So a streaming row carries small keys first, and big values stay
   on the producer's side to be fetched there.

7. **A grab is not shared across a list**: `tiles`' row template is only a shell — the template's
   own `children` are replaced wholesale by that one row node, so all a template can keep is
   shell information like the type and attrs. To have both a grab and text inside one row, they
   live inside the row node, or the grab itself is the row's root node. The mechanism and the
   pitfall of "a leaf type as a template silently swallows the row" are in ADR 0020.
   A grab therefore does not enter the template and is not shared by every row; identity and
   cargo differ per row by nature, and there is no "look for identity among the inner children"
   search either.
   One price, accepted: less template reuse, and the layout travels with every row (the row
   content had to travel anyway; the increment is just each grab's id/kind/payload).

## Consequences

- Root variants 30 → 32: the `struct` + the `enum Accrete` arm + `ui_leptos` dispatch + three
  macro derives (`AccreteOps`/`ClassifyAccrete`/`ClassifyAttrs`); the schema follows
  automatically (`stage schema` needs no hand edit) and old frames are unaffected (a new arm).
  `grab` takes no fallback id (a synthesised `grab-N` would not enter a frame), `dock` does (it
  sends frames, so a frame's `id` is never empty).
- The drag session is new: the first **cross-component** transient state in the renderer. It is
  on `Ctx` (`Ctx.drag`), its boundary is written in the field's comment (a session only, it
  writes no slot and is not on the wire), and there can be only one — two components each
  keeping their own drag state is the opposite of this design.
- Two web-sys features enter the workspace (`DragEvent`/`DataTransfer`; without the latter
  `dataTransfer` cannot be obtained and Firefox will not start a drag either).
- The source side has no styling (it is only a wrapper); all styling is on the drop target: four
  `.dock*` rules in `trait.css`.
- Regression sample: `examples/yaml/21.drag.yaml` (two grab rows as row roots + two docks: a
  reveal one taking `message` and sending `pin`, a reserved one taking `note` only).
  `cargo test -p accrete` covers the wire shape on both sides (defaults not written to the wire,
  the closed enum rejecting out-of-domain values); `cargo check -p ui-core` (host and wasm32 once
  each) covers dispatch. The browser layer — one real drag, exactly one frame, `data`'s three
  optional keys, the class added and removed, a non-matching drop target staying silent — hangs
  in reflux's gate suite or gets a suite of its own; fluxen has no CDP gate itself, and this
  limitation is recorded as it is.

## Rejected alternatives

- **The container-attribute route** (add a `drop` attribute to `frame`/`tiles`/`group`): it would
  have to be added to every container to compose, and every container that needs no drag carries
  one more piece of semantics; an attribute is a closed whitelist too, so one variant is saved at
  the price of n places of semantics and of judging "can this container take a drop at all". Role
  typing is Accrete's existing shape (that route has today arrived at `frame`'s
  `attrs.draggable`/`attrs.accept`, ADR 0034).
- **Reuse the exit with a `drag` key** (leaving the vocabulary alone): `source`/`sink` keys are a
  component's own semantics (slot/dest/scope/path) and drag is not the semantics of any one
  component class; and every render function would have to read it again, which is dearer than
  one variant.
- **A producer-drawn canvas module**: that is repainting the whole information flow oneself —
  `tiles`' trailing scroll, text selection and accessibility are all lost, and a module cannot
  see drop targets outside itself.
- **A DOM marker per row, with page script doing the work** (the framework-runtime route): pushes
  the renderer's own capability out to every consumer to write again, and identity has to be read
  back out of the DOM (reading it back is a guess, not the tree). A component instance's closure
  already holds the identity and the payload; there is no need to leave the DOM and come back in.
- **grab borrowing an id from a child**: taking the first child's id when the wrapper has none
  looks convenient, but it actually creates two nodes with one id (the child still holds it), and
  list row operations address by id — from then on it points at nothing definite. Identity can
  only be given by the producer, on the row's root node.
- **A shared grab in the template** (the first draft's idea): the template is shared, so static
  cargo would be shared by every row; the remedy is "take identity from the enclosed children",
  which is an internal lookup and has to answer questions like "how many elements are in there".