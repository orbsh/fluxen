# Forms: one value, several controls, one exit

A form here is a `loom` around fields. A field is an `input`, a `picker` or an `upload` that carries a `tag`; the tag is its name inside the loom and the key it packs under. A field has **no exit of its own** — no sink, no send on Enter, no clearing — because sending, clearing and counting are the loom's (ADR 0032). This document is the map of that node pair: what a field can be, where its value comes from, and what leaves. The complete loom mechanism — the field walk, trigger ownership, packing, nesting and flatten, reset, counts, busy and prefilling — lives in its own document: [loom](loom.md).

## One field, several modes

This section is about a single node's `kind` — appearance and domain. The composition story, where one
*control* is several behaviours assembled from parts, is the next section.

Both nodes have a `kind`, and the two `kind`s answer different questions (ADR 0050). The distinction is the
whole design:

    input     one behavior ("put a value in a cell") in several forms — memory: one behavior, six looks
    picker    three components sharing one name (menu, slider, switch) — vocabulary: one name, three things

**`input`'s `kind` is an appearance.** `text` / `number` / `password` / `bool` / `button` / `submit`. No
range lives here: an interval is not a form, it is something the "drag along a track" component has. Two
consequences worth knowing:

- An empty number box packs **`null`**, not `0`. "Not written" and "written as 0" are different to a person,
  and `0` is a value — the field must not decide for the person the first time it is drawn.
- What the box shows is the person's **draft**, not the spelling of the parse result. Typing `18` into a box
  bound straight to the parsed value gives `1.0` back after `1`, the cursor jumps to the end, and `18`
  becomes `1.08`. The draft is a local signal, replaced by an outside write only when the parsed value and
  the draft disagree.
- `−` / `+` sit left and right of the number box: a click is a discrete action and lands at once. An empty
  box pressed once gives `0 ± 1` — empty is "not written", and pressing a button writes a number.
- Orientation is not a variable of `input`: writing has one direction. It belongs to `picker`, whose act is
  enumerating.

**`picker`'s `kind` is a component, and its domain comes with it.**

    (absent)                                          menu
    kind: text                                        menu; rows from the `options` slot
    kind: {type: text, candidates: [solid, dashed]}    menu with the vocabulary in the frame
    kind: bool                                        switch, no words
    kind: {type: bool, labels: [关, 开]}                switch saying its two words (index 0 = false)
    kind: {type: number, min: 0, max: 64, step: 1}     slider; `step` absent = continuous
    kind: {type: number, min: 1, max: 5, step: 1, unit: star}   ladder: five notches, one per step
    kind: {type: color}                               a colour field (ADR 0052)
    kind: {type: datetime, lang: zh|en, range?, precision?}   a date-time field (ADR 0085; RFC 3339 text)

`min` / `max` are not optional: a slider must state which numbers it accepts, so "a slider with no interval"
cannot be written. `step: 0` reads back as continuous, because HTML rejects `step="0"`. A non-empty
`candidates` is the rows; only an empty one falls to the `options` slot — two sources, one shape, never
merged. `labels` is the pairing itself: index 0 is `false`, index 1 is `true`, so "can't say it fully"
is not a shape that exists.

**A menu's shape is in `attrs` (ADR 0049, ADR 0075).** `expand` folds the rows behind the current
choice, `dir` picks a column of rows or a `row` of buttons, `multiple` allows several keys, and
`pill: true` draws the menu as one horizontal capsule with a sliding thumb (segmented control — a
shape of the same menu, same candidates / options / single key, not a second kind). A pill is
single-choice and always open: `pill` with `multiple`, `expand` or a column `dir` is refused at load
(`pill_conflict`), as is `pill` on a non-menu kind. A host class tunes the slide with
`--pill-duration` (`var(--motion-duration)`, default 180ms) and `--pill-easing` (`var(--motion-easing)`, default ease); reduced motion shortens it.

**A folded menu opens at a two-axis `direction` spot (ADR 0097).** `attrs.direction: {h, v}` places the open menu relative to its trigger (`h: left|center|right`, `v: top|center|bottom`; default `{h: left, v: bottom}`). `{h: left, v: top}` opens above and flips the trigger arrow; `dir` remains the option flow. A custom popup body (not just option rows) is `frame(place: anchor)` with the same spot; a standalone picker needs no frame wrapper.

**A menu can carry `items` row templates (ADR 0090).** `items` is a selector-indexed template list like `tiles`: a nested `{type: picker}` is the hole where the option row goes (its `attrs.class` lands on the row root), and without a hole the option row is appended after the template's own children. It applies to menu rows (the standing menu and an opened folded menu), not the folded readout or `pill` segments; the row's `id` stays the selection key. Put fixed chrome such as an action column in the template outside the hole; reserve its space with a fixed size / `visibility: hidden` (not `display: none`) so revealing it on hover or `:focus-within` does not shift the row. Clicks that start inside a `button`/`a`/`input`/`select`/`textarea` in the template act on that control and do not choose the row. Row-specific actions that need the current row key stay in the row content; the shared template has no row context. More than one hole or a leaf template root warns and draws the row untemplated.

**Picker menus are keyboard-navigable and Tab stays in the field (ADR 0107).** A menu picker's root is focusable: Tab / Shift+Tab move an `.active` row across the options (wrapping; a folded picker opens on the first Tab), Enter opens a closed folded picker or chooses the active row, and Escape still closes a folded one. Text-like inputs consume Tab too: with no candidates a multiline field inserts a literal tab and a single-line field swallows the key. A menu picker placed inside an input's `children` template is that input's **candidate list (autocomplete)**: it has no loom field, Tab / Shift+Tab move its active row while DOM focus stays in the editable control, and Enter (only when a row is active) or a click accepts the row by writing its visible label into the input's value through the normal change path. Row clicks prevent `mousedown` focus loss; active rows clear after accepting and on typing. A picker in a sibling floating panel is an ordinary standalone picker, not tied to the input.

**A number picker has three optional extras, and each one changes the control without changing the node:**

    unit     the sign that stands for one step — given, the interval is drawn as notches (five stars)
             instead of a track; a ladder has to land on whole numbers, so its step is 1 unless stated
    tint     the colour of the control and of the run it lights — one colour, because the chip and the
             rungs are the same control; a plain CSS colour, so it can follow a token the page has
    quick    the head becomes a toggle: one click drops the value and keeps it, the next puts it back;
             the kept value is this control's own memory, never sent anywhere

`type: color` is the same node again: what it picks is an `L C H` triple, packed as one string, so the picker and the value stay one thing and nothing downstream learns a colour picker was involved. `slot.placeholder` may carry the default triple: while `slot.value` is empty the colour face shows that default as a ghost (muted literal, translucent dashed swatch) and the root carries `data-state="unset"` / the face `is-unset`; an explicit value equal to the placeholder after displayed rounding is `is-default` (solid value + muted dot); any other explicit value is `is-custom` (solid value + primary dot). Without a placeholder the empty face keeps the old `—` look.

`slot.placeholder` on a menu picker names the default option key (for example `solid`). A folded picker with no value renders that option's row as a muted ghost in its trigger (`data-state="unset"`, trigger `is-unset`) instead of `—`; an explicit value equal to the default key is `data-state="default"` with a muted dot, and any other explicit key is `data-state="custom"` with a primary dot. Without a placeholder the empty trigger keeps `—`.

`type: datetime` is the date-time field (ADR 0085). `lang` chooses the calendar's words (`zh` default / `en`), `precision` chooses the granularity from day to second (`date` / `hour` / `minute` / `second`, default `second`), and `range: true` draws two side-by-side panels (start and end). Its value is RFC 3339 text — one string for a point, `[start, end]` for a range. The `kind` is the declaration that the field is a date-time; a strict RFC 3339 parser checks the text (a full date `YYYY-MM-DD`, or a full timestamp with `Z`/`±HH:MM`), and anything malformed is empty, not a guessed date. A click opens a top-layer calendar (a header with inline SVG chevron buttons for year and month — double chevron for year, single for month, independent of fonts; the selected-or-today date with its weekday, a weekday row, a six-week grid); when precision is finer than a day, clicking a day also opens a time panel of scrollable single-choice hour / minute / second wheels. A pick writes the field and sends immediately; a point at `date` precision closes on the day click. A range's empty value is `[]`, a point's is `""`.

What all of it packs follows one rule — **the field's kind shapes the empty value, and nothing else does**:

    number (either node)   a number, or null when nothing was written
    bool   (either node)   false
    upload                 null, or [] with `multiple`
    everything else        ""

**`upload` is the third field node.** It picks files, shows per-file progress and error, and packs a
reference — never the bytes. Its value is one record `{name, size?, type?, value?}` (`null` when
empty), or a list of records with `multiple` (empty `[]`); `value` is whatever the host's
`hooks.upload` function returned. The bytes are the host's business: `mount(el, { hooks: { upload:
(file, { id, signal, onProgress }) => Promise } })` carries them (FormData POST, raw PUT, presigned
object store, anything), the renderer never sees an endpoint. While an upload is in flight the
enclosing loom refuses to submit; a re-pick aborts the previous batch; a failure keeps the old value
and prints the message. `reset: clear` writes the node's own empty (`null` / `[]`), not `{}`.

**Label-bearing controls compose their label as nodes (ADR 0077).** `upload`, `button` and `link` take `children`; when present (non-empty) the nodes are rendered inside the clickable element — the `upload-choose` button, the `<button>`, the `<a>`. The string channel (`placeholder` on `upload`, `source` on `button`/`link`) remains the fallback when `children` is absent or empty. Icon plus text is a small composition, not a new attribute: `children: [{type: text, source: {default: "↑"}}, {type: text, source: {default: "Upload"}}]`, optionally inside a `frame` with `flex ac gap`. For a dynamic label, put a `frame` with `source` in `children`; `upload.source` stays the file record value and is never a tree. The label is a fragment of the control, not a content area (ADR 0077; `docs/data-areas.md`).

**An input carries a layout template inside its box (ADR 0082).** `input` takes `children`; the nodes render inside the field's box as layout, not value — `source`/`tag` still hold the typed value and children never enter packing or `reset`. A nested `{type: input}` node is the hole where the real editable control goes: it is a position token, not a second field (its own `source`/`tag`/`kind`/`multiline`/`emit`/`placeholder` are ignored), its optional `attrs.class` lands on the control's root element, and the template may nest `frame` rows/cols — e.g. `[icon, hole, button]` in one box. No hole keeps the old layout (children before the editable element = implicit trailing hole); more than one hole is a declaration error (logged, field not drawn). The template is static layout — don't put the hole in a `frame` whose `source` replaces its children. A runtime tag list is a slot-bound `tiles`/`frame` child; removing a tag is the page's composition — a chip's × is a small `loom` (`id` + `sink`, `submit: [button]`) around a `button`, sending `Outflow {dest, id, data: {}}` so the producer rewrites the slot. `30.input-template.yaml` shows the hole layout and the input-template `stack` trait (ADR 0101): mark the template root `.stack` and put the trailing controls in one nested `.stack-actions` frame; while the field box is at least `24rem` they share one row (content flexes, the action group stays in a non-wrapping row at the bottom-right), and under a `24rem` inline-size container query (the `.input-box` is the named `input-box` container) the template content stacks above the action group. Any input template can use the same pair; a shaped loom with a direct `.stack` child uses the same trait (the loom is its own box; ADR 0119), and without it the template owns its own layout. The page writes only the two classes — the container query and action-group rules live in `component.css`, not in application stylesheets. `24.compose.yaml` and `28.input-tags.yaml` show the menu and the legacy chips-before-input layout. A multiline `input` draws a `<textarea rows="1">` with `field-sizing: content`, so it starts one line high and grows with its content instead of reserving the browser's two rows; with a template, `stack` keeps the trailing controls at the bottom-right while the textarea is one line, and once the textarea wraps past one line the widget marks it `data-multiline="true"` and the action group drops below the content at any width (returning to one row when the text is short again); the box uses one uniform `0.35em` inset on all four sides and the textarea adds no vertical padding of its own, so a template row's controls sit an equal distance from the border without page padding. Enter has two independent chord knobs: a multiline `input` may name `newline: ctrl | alt | shift`, the chord that inserts a line break in place (it never reaches a loom; if both knobs name the same chord, the field's newline wins); a loom's `enter` trigger matches plain Enter by default or `attrs.enter_modifier` + Enter when set. Everything else falls through to the browser, so a multiline textarea keeps its native newline and no special fallback rule is needed. Tab never leaves a text-like field (ADR 0107): with no candidate rows a multiline field inserts a literal tab and a single-line field swallows the key; a menu picker in the template is the input's candidate list (see the picker section above).

## Several behaviours, one control

A text box that pops suggestions while you type and submits on Enter or a button is one component in most
frameworks: a `Combobox` whose props switch parts off, or a mega-component with a mode for each of the five
things it might be. The parts are not separable, because the framework's unit of behaviour is the component.

Here the unit of behaviour is the loom, and a loom is small on purpose: it gathers the fields it claims,
packs them, sends, and owns `submit` / `sends` / `reset`. That is the whole of it — so a control with
several behaviours is several looms, and the behaviours stay separable:

    loom  tag: q   submit: [enter, button]  sink: chat.send   ← the exit: what the person meant
      loom  tag: value  submit: [change]  sink: chat.suggest   ← the live read: what they type
        input  tag: q  kind: text  emit: {debounce: 250}       ← how a keystroke reaches the loom
        picker tag: pick  options: {slot: chat.rows}           ← the rows arrive from a slot
      button                                                   ← draws only inside a [button] loom

What each piece contributes, and why nothing new is needed:

- **Typing leaves on a pause.** The loom says `submit: [change]`; the *field* says how a keystroke reaches it —
  `emit: {debounce: 250}` is what an absent `emit` means, and `{throttle: ms}` is the other arm (keep moving
  while they type). The keystroke itself is never delayed: it writes the field's own signal, so the display is
  instant and only the frame waits.
- **Suggestions come back on a slot.** The producer answers by writing two slots of the page: the rows
  (`picker`'s `options`) and the presence of the list. Nothing about a suggestion is a special protocol —
  it is a write, and the picker draws what it was given.
- **Enter climbs to the owning loom.** `submit` handling walks up from the field's own loom to the nearest
  one that declares the mode, so the inner loom (which only declared `change`) lets the outer one answer
  Enter. The same walk is why a `button` is not a party to anything: it finds the nearest `[button]` loom,
  asks it to submit, and draws nothing at all when there is none.
- **Modes combine.** One loom may declare `[enter, button]`; there is no "one loom, one trigger" rule. A loom
  that says nothing is `[enter]`.

Two things a loom cannot do, and both are visible rather than hidden:

**One exit per loom.** A loom has one `sink` and one `id`, and the frame carries `{id, data}` with no "why".
So "live to the suggestion endpoint, submit to the send endpoint" is two looms — not one loom with two
destinations. Where the two sends would be indistinguishable, the composition would be guessing on the
producer's behalf at the far end of the wire.

**A nested loom is one key.** The outer object holds the inner loom's packed object under the inner loom's
`tag` (ADR 0032 §4), which is what makes nesting worth anything. So the submit payload of the sketch above
is `{q: {q: "…", pick: …}}`: name the inner loom for the composite, not for the field, and the wrapper reads
as the thing that submitted. A nested loom with no `tag` contributes nothing at all — it renders, but the
parent neither packs it nor descends into it.

**Unless the parent flattens.** `attrs.flatten: true` on the outer loom pulls the keys of its direct child
looms into its own scope instead of keeping them under the child's `tag` (ADR 0072): the same sketch then
packs `{q: "…", pick: …}`, and the inner loom keeps its own `change` exit. That is one level — a deeper
loom stays one key under the child's scope unless the child also sets `flatten`. Pulled keys share the
parent's key space: a collision (two pulled fields, or a pulled field against an own field or a nested
loom's tag) is refused at load.

The loop is closed with three nodes that already exist — `input`, `picker`, `frame` — and no node knows the
others' job: the input does not know about suggestions, the picker does not know it is a menu for a search,
and the outer loom does not know what the button is for. Turn any one of them off by deleting it; the rest
keeps working. That is what the framework's `Combobox` cannot do, and what "several behaviours, one control"
buys here.

The list floats anchored to the input: a `frame` with `head` (the input), `place: anchor` and a boolean `open`
slot is the cell that follows that slot while staying beside its head (ADR 0089). Opening is a write — the producer's, or a sink in the page —
and every way out clears the slot: Esc, a click outside, and a press on the trigger. The body stays mounted
while hidden, so the rows keep their scroll between openings. A press on the trigger while the float is
closed does nothing on purpose: the page cannot conjure a value out of an empty slot, and a local "open
anyway" bit would be the second state this cell exists to avoid.

## Where a value comes from

Two ways in, one of them literal and one live:

    source.default     a literal on the field, packed in the shape its kind names
    loom.source        an object slot, distributed by `tag` at every level (ADR 0064)

`loom.source` is the dynamic one, and it is deliberately the *same* channel for both jobs:

- Written **before** the form is used, the slot is a prefill — a record opened for editing.
- Written **while** the form is on screen, the same slot is a live update: `distribute` sets the field
  signal, the `input`/`picker` that named the tag re-renders, and the person sees the new value exactly as
  if they had typed it.

Details that make it predictable:

- The distribution descends by tag: a loom takes `object[its tag]` and repeats; a field takes
  `object[its tag]` and stops. A slot value wins over `source.default`; a key that is absent leaves the
  field as it was, so a partial record is a partial prefill, not a reset.
- A nested loom that declares its own `source` reads that address, not the parent's object — the walk
  skips it. Two regions of one form can therefore read two records.
- It never writes back: a field's typed value lives in the loom's field signal and leaves through `sink`.
  The renderer does not preload the slot, so the next write from the producer cannot disagree with a copy
  the renderer made.
- No `source` declared → no effect, no subscription, no packing at mount. A static form costs nothing.
- The slot is on the value plane (`vals`), which the page writes (a `scope: local` sink). A record arriving
  from a server is a node write, not this (ADR 0066 §6).

`refresh` publishes the packed object at mount and after each distribution, so an outer loom can pack an
inner one before anything was typed into it.

## One exit

The loom owns the uplink (ADR 0032):

    sink      where the packed object goes
    submit    when it leaves: enter / button / change — the modes combine
    sends     how many more sends this loom allows: absent or -1 = unlimited, 0 = locked from the start
              (a count quota, not a rate limit)
    reset     what the fields become after a send: keep (absent) / clear / default

On trigger the loom packs every field that carries a `tag` into one object and sends it with its own `id` —
the submission's instance — as one frame. Nesting is what makes the object's shape match the form's:
`outer > inner(tag: mention) > input(tag: q)` packs `mention`, not `q`. A field without a tag is not in the
object at all: no tag, no uplink.

## What a form does not do

- **Structure is not data-driven.** A loom fills values; only `frame` replaces content. There is no way to
  have a slot's tree distil a new field into a form.
- **No client-side validation language.** The bounds live in the control's `kind` and the control enforces
  what it can (a slider cannot leave its interval); arbitrary text is not validated on the render side —
  that is the producer's judgement when the object arrives.
- **No per-field send.** A field cannot leave on its own; the smallest thing that leaves is the loom. This
  is what gives the submission an identity, and what makes `sends` and `reset` expressible at all.
- **No second state.** There is no shadow copy of a field value outside the field signal: `source` fills it,
  the person types into it, `sink` reads it, `reset` rewrites it, and nothing else holds a copy.