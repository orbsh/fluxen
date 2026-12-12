# Forms: one value, several controls, one exit

A form here is a `loom` around fields. A field is an `input` or a `picker` that carries a `tag`; the tag is
its name inside the loom and the key it packs under. A field has **no exit of its own** — no sink, no send
on Enter, no clearing — because sending, clearing and counting are the loom's (ADR 0032). This document is
the map of that node pair: what a field can be, where its value comes from, and what leaves.

## One field, several modes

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

`min` / `max` are not optional: a slider must state which numbers it accepts, so "a slider with no interval"
cannot be written. `step: 0` reads back as continuous, because HTML rejects `step="0"`. A non-empty
`candidates` is the rows; only an empty one falls to the `options` slot — two sources, one shape, never
merged. `labels` is the pairing itself: index 0 is `false`, index 1 is `true`, so "can't say it fully"
is not a shape that exists.

A number picker has three optional extras, and each one changes the control without changing the node:

    unit     the sign that stands for one step — given, the interval is drawn as notches (five stars)
             instead of a track; a ladder has to land on whole numbers, so its step is 1 unless stated
    tint     the colour of the control and of the run it lights — one colour, because the chip and the
             rungs are the same control; a plain CSS colour, so it can follow a token the page has
    quick    the head becomes a toggle: one click drops the value and keeps it, the next puts it back;
             the kept value is this control's own memory, never sent anywhere

`type: color` is the same node again: what it picks is an `L C H` triple, packed as one string, so the picker and the value stay one thing and nothing downstream learns a colour picker was involved.

What all of it packs follows one rule — **the field's kind shapes the empty value, and nothing else does**:

    number (either node)   a number, or null when nothing was written
    bool   (either node)   false
    everything else        ""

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