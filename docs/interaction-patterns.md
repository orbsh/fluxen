# Interaction patterns

For whoever draws into a view: what an application's surface is made of, what happens in order between a person acting and something appearing, and which decisions belong to the application rather than to the renderer. It is not the accrete syntax manual (that is `external-integration.md`) and it describes no particular application — only the shape.

The premise behind every section: **the renderer holds no business logic.** It executes operations; it does not interpret actions. "The message I sent appeared" and "submitting the form showed a line of notice" therefore cannot be inferred by a client, and cannot be optimistically inserted by one either: a client does not know that a message is a row, which list that row goes in, or what it looks like. **Display logic belongs to the application; mechanism belongs to the renderer.**

## 1. A base view, and a series of operations on it

What this library gives an application is **an operable base view**: one view first — a surface to act on — and everything afterwards is a series of operations against it (`create`, `set`, `append`, `move`, `remove`, `patch`). That is what the name Accretes: the view accumulates, it is not rebuilt per change.

How the base view reaches the client has nothing to do with accrete:

- Over a socket, the natural shape is to push it when the connection opens — there is no "request" to speak of; the connection is the start.
- A conventional application can just as well keep the base view in a file and send it when the user asks for the home page.
- Nor is the socket required anywhere else: the base view can carry a link, and following it requests ANOTHER view that replaces the current one. Replacement is an operation, not a new mechanism.

Equally outside the view is **who produces the operations** — one process, several controllers, several services; where they are spread changes nothing about the view. The view answers to the shape of an operation, not to the shape of the organisation producing it.

Three invariants hold regardless of all of the above:

- **A slot name is a sentence the base view's author wrote** ("my surface reads here"), so only that author can say whether it is true — which is why names are declared by whoever serves the base view and never guessed by whatever draws into it.
- **The base view is not modified by the operations** — operations address slots and rows that it declares, and a name it never wrote is an error, not a new slot.
- **Row identity lives in the data** (`data.id`), so operations are idempotent against the row they name rather than against a position that may have moved.

## 2. One exchange, five steps

The order below is the order of a message in a conversation, which is one case of the shape:

1. **The client sends an event.** The payload carries what the person did (the text), and — if it wants a drawing — that preference alone. It names no slots: the application serves the layout, so the application is the one that knows what its list is called.
2. **The application turns the act into a fact first.** It writes it down, and that write is where the id of this exchange is minted. Without this step, everything spoken afterwards has no ground.
3. **The application speaks before it works.** First a receipt (`{turn}` — the thing that lets a client tie the sentence it sent to the answer that follows), then ONE batch: append the person's bubble, keyed `<turn>_0`. The reply's bubble is `<turn>_1`, created with its first content rather than at the open — bubble ids count up (`_2`, `_3` for anything that owns a bubble of its own, a confirmation form say), and an empty bubble that a failed turn never fills is not left on screen.

The id has to travel INSIDE the payload, not only beside it: what a host hands a client is the payload (`{ev, args}`), so an id written next to `data` never arrives. A drawing carries it as row identity (`data.id`) and addresses its patches by that same id (`{slot, id, path}`), so two exchanges in flight patch their own bubbles and cannot interleave.
4. **Only now does the work start.** Each piece of the answer only patches the region step 3 created; nothing re-draws the stage.
5. **The end is said.** `done`, or `error` with its reason. A failure does not undo step 3: the person's sentence staying on screen is the truth.

A button or a form is the same case: a click sends an event, the application answers with operations (perhaps only appending a line of notice). No step of it is something a client could have completed on its own.

## 3. Container shape belongs to the application

Rows share one list; what distinguishes them is a value the row carries — a `selector` (`user` / `assistant`, and a name of its own for anything else that earns a bubble). The list's item template matches on it and decides the container: end-aligned and accented for the person, stretched and plain for the answer. That decision **belongs to the layout**, which the application serves; the frames carry rows and selectors, never class lists.

Row identity lives in the data (`data.id`), a reusable layout lives in `tiles`'s `children` (ADR 0020), and arrangement lives in that node's own fields — `window`, `step`, `dir`, `overflow` (ADR 0099; formerly `wrap`), plus `header.side` and `follow` (ADR 0024, ADR 0031 §4). The application decides what a row is and what it holds; the renderer decides how those rows are arranged and how they enter and leave.

## 4. One field, several ways to send it

A field does not send. It has no exit of its own — its loom decides when a value leaves and where it goes (ADR 0032 §2) — and what the field does say about itself is `source` (what it shows) and `kind` (what kind of field it is: `number`, `bool`, `text`, `password`, one declaration for the element and the parse). Nesting is what lets one input answer two different questions at once:

```yaml
loom (sink: {dest: message}, submit: [enter, button])              # the message: Enter, once
  loom (tag: mention, sink: {dest: mentions}, submit: [change])    # the suggestions: every keystroke
    input (tag: q)
```

The inner loom packs on every keystroke and sends the mention outward for autocompletion; the outer one packs on Enter and sends the message. Neither knows the other exists, and the input did not need a mode switch — it needed two looms around it. Timing resolves to the nearest loom that declares it (ADR 0032 §3), so a change never reaches the outer loom and a send never multiplies: if the inner declared `enter` too, Enter would go to the inner only. If the outer object should be flat instead of nested under the inner loom's `tag`, the outer loom sets `attrs.flatten: true` (ADR 0072); the inner keeps its own exit and only the outer shape changes.

Clearing follows the same geography: the loom that sent decides for every field it packed, the nested ones included (ADR 0032 §6), so the outer loom's `reset: clear` is what empties the box when the message leaves — the inner one, which keeps its value on each keystroke by design, never has to be told.

The cost is stated plainly, because it is the price of the choice: **every input that leaves the page sits inside a loom** — one chat box is `loom > input`, with the field's `tag` as the key. What that buys is one rule instead of two ("the loom is the exit") and one place where sending is decided, which is also where the rest of it lives: how many sends are left (`attrs.sends`), what the fields become afterwards (`attrs.reset`), and any check that has to run on the way out. A widget that grew its own sink would need each of those re-invented beside it. The full loom mechanism — field walk, nearest-loom triggers, packing/nesting/flatten, reset, counts, busy and prefilling — is in [loom](loom.md).

## 5. What a frame deliberately does not carry

- **How long a row stays, whether it fades, whether the list pins to the newest row.** Those are the renderer's vocabulary (ADR 0024); the application only sends rows.
- **Type names like "notice", "banner", "chat bubble".** They are combinations of values, not types (ADR 0024 §8).
- **A local optimistic insert.** See the premise: a client does not know what the thing should look like.

So "does the person see the message they sent" is answered by: yes, because the application sent that row the moment they sent it — not because a client guessed.

## 6. What this asks of an application

1. Write the fact first, speak the drawing after — otherwise the drawing claims something without ground.
2. Speak the drawing BEFORE working — otherwise a slow call looks like "nothing happened after I sent it", and a failed one looks like "I sent it and it vanished".
3. Key every frame of one exchange with the same id (a turn's `turn`), so a client can hang the rest of that exchange on the row it already has.
4. Speak only what a person needs to read (gravity ADR-0010: a tool call's arguments and result stay in the log; at most a title and a status reach the screen).

## 7. Touch: hold to enter, drag to preview, lift to commit

A finger has no hover, so "enter the write shape" gets a different verb: rest on the value for a quarter of a second. Read as a rule, the device only changes how the edit is entered and when it is committed; the shape being edited does not change (ADR 0120).

- **Enter on a hold, not on contact.** A press that moves past a small slop before the deadline is the list scrolling; a press that stays still past 250 ms opens the input surface. Writing on contact would make every scroll attempt edit a value.
- **The surface opens above the touch point and follows the finger.** The finger covers what is below it, and the touch sensor and display share that layer: a control drawn under the fingertip can be neither seen nor touched. Every gesture-driven input (slider, stepper, colour field, and future ones) has a preview surface 12 px above the current touch point, tracking every move (not frozen at the hold point) and clamped inside the viewport edges so it never leaves the screen. The read shape keeps its place; the surface is a top-layer card that never enters the row's layout.
- **A drag is a preview; lifting is the commit.** While the finger moves, the row and the surface show the value that would be written; nothing leaves the client. Lifting writes the field once; cancelling restores the previous value. A completed hold swallows the compatibility click, while a quick tap keeps its ordinary click (the colour panel still opens on a tap).
- **The whole row is the target for a one-dimensional value.** Horizontal motion maps across the row width (or a fixed unit per step for a stepper), not a four-pixel slider thumb. A native range input must be kept from taking its own touch action at contact, or the value jumps before the hold is decided.
- **Multiple channels fold into a two-dimensional gesture over the same panel.** Horizontal motion edits the active channel, vertical motion highlights/selects one (the colour field's L/C/H); the 45-degree diagonal boundaries classify each movement segment (`|dx| >= |dy|` horizontal, steeper vertical) so horizontal drags do not flip channels on vertical drift. The touch surface shows the same colour panel as the pointer path, only placed above the finger. Four stacked sliders would take half the screen; the fold is revisited if the channel count changes.
- **Touch is read per pointer event.** Hybrid devices switch between finger and mouse; the pointerType of the event decides which path runs (ADR 0079), never a boot-time device flag. Capability CSS (`@media (pointer: coarse)`, `.touch-edit`) only sizes targets and protects the gesture space.
