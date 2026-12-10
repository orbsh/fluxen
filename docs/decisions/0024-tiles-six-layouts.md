# 0024 — `tiles` has six arrangements: one batch of rows, walked differently

Status: **Accepted** (2026-10-31, landed in code at the same time). **The node is already named
`tiles`, and the six axes have landed as its `window` / `step` / `dir` / `wrap` fields**
(ADR 0031 §4) — the name `attrs.view` no longer exists, and what follows describes the end state.

## Background

An admin screen needs a sentence that can be said to a person: when a save is refused, a line of
text has to appear somewhere on the screen, stay a moment, walk away by itself, and take up no
layout. The shape of that need is "a notice area", but making a notice component out of it is the
wrong direction — what is actually reused is **how rows are arranged**, not the purpose "notice":
the home page banner wants the same batch (one at a time, fade in, swap to the next, can be held
down), and the chat stream wants the other end (all of them stacked, scrollable, following the
tail).

So the question is not "do we want a notice component" but that `tiles` knew one arrangement only:
`attrs.scroll: bool`.

There is also a ruling from above (2026-10-31): **the server sends messages only; how long they
show and what effect they use belong to the UI**. So a frame carries no duration and no
description of an effect — those are the renderer's vocabulary, not part of the wire protocol.

## The decision

1. **No new container type.** What `tiles` holds that is invariant is "slot → keyed row → row
   template" (row identity, merge, position index), and the six axes below are all ways of moving
   the same rows. A separate carousel type would be the row mechanism copied a second time, and
   the two copies would diverge sooner or later. These axes grow on `tiles` itself: `window` (how
   many rows at once), `step` (who advances), `dir`, `wrap` (ADR 0031 §4).

2. **Six axes, defaults equal to the old behaviour.** `layout` (adaptive flow / fixed N / exclusive
   one row), `direction` (vertical / horizontal), `enter` (none / fade / translate), `scroll`
   (none / bar / indicator / arrow), `play` (newest / rotate, `every` milliseconds), `pause`
   (off / click / hover). The six defaults together are exactly the existing behaviour, so an old
   frame that writes no `view` behaves identically: no wrapper node added, no timer created, no
   class name added. The old `scroll: true` is kept and read as `scroll: "bar"`.

3. **The slot is the truth; view only decides which rows show.** Rotation, hiding and the window
   delete no rows: the list loses nothing, history is kept. When rotation passes the last row it
   goes to `None` (nobody), not back to the first — a message already spoken should not come back
   by itself every so often. So "the notice area empties by itself once it has played" needs no
   delete action at all.

4. **Entry and exit are CSS's business, hence no clock outside the renderer.** The exclusive layout
   stacks all rows in the same grid cell, the current row is opaque, and showing/hiding goes
   through an `opacity` transition — a fade-out needs nobody to keep the node around a moment
   longer. Entry is a one-shot `animation`. One measured lesson: if the entry animation carries
   `fill-mode: both`, it pins its own frame's `opacity: 1` for good, overriding the "a non-current
   row has opacity 0" rule, and every queued row shows — `both` has to go.

5. **The clock is in the renderer; rotation is a queue.** `set_interval(every)` advances the index,
   following the order in which rows were spoken: a second row arriving while the first is being
   read queues behind it — a queue is a queue, and queue-jumping happens in one case only: the area
   is empty (nobody is reading) and there are unread rows, then the first unread row is served at
   once. When rotation passes the last row it goes to `None`, not back to the first: a message
   already spoken should not come back by itself every so often. `pause: click` holds rotation,
   `hover` likewise. When a row is removed (`remove`) the cursor resets to zero — the position
   index is renumbered by the deletion, and the pointer should not sit in the middle of a list
   whose shape has changed.

6. **One knob for direction.** The frame says `view.direction`, and the renderer lands it as
   `attrs.horizontal` (the field `use_common_css` has been reading all along). Pushing a second
   class name would let `.f.col`'s weight win, and what the frame says and what the class name says
   would each tell their own story.

7. **"Following the tail" lives only at the intersection of three conditions**: `scroll: bar` +
   vertical + adaptive. The chat stream's old behaviour should not leak onto an exclusive
   rotation's `tiles`.

8. **A notice is not a type, it is a set of values.** The floating area (`.toast`) +
   `layout: exclusive`, `enter: fade`, `scroll: none`, `play: rotate`, `pause: click` is the notice
   area; a banner likewise, only with `enter: translate` and a longer `every`. There is no
   "notice" species in the renderer.

## Addendum 2026-10-31 (second batch, same day): what `scroll` says, and paging

The `scroll` axis used to affect only "follow the tail" and not the container itself — a frame
still had to write the `scrolly` class itself to really scroll. Now it decides the **scrolling
craft** the container offers: `bar` is that old class (existing frames already wrote it by hand, so
behaviour is unchanged), `none` / `indicator` / `arrow` all clip (`noscroll`), because a paging
`tiles` cannot scroll under its own controls.

`indicator` / `arrow` land as paging controls: the number of dots = the number of pages (exclusive:
one row per page; fixed: `count` rows per page), the current page highlighted; the arrows grey out
at both ends. A click changes the local window only, no uplink — the same rule as rotation; every
click is `stopPropagation`ed, because `pause: click` hangs on the same container and paging is not
pausing. `adaptive` offers no paging (it has no "page" to speak of).

The same batch fixed a real defect: `exclusive` + `play: newest` showed nothing when nobody had set
a cursor. A frame that says "one row at a time, follow the newest" has to show the last row,
otherwise it is a blank nobody can explain. Now "which row is on stage" is answered by one function
(`stage_row`), shared by the row's own visibility, the dot's lighting and the window start
(`window_start`, `fixed` only) — the three cannot each tell their own story.

## Addendum 2026-10-31 (third batch): duration is a value, the tail has two directions

**Duration**: two axes, `enter_ms` / `leave_ms`, defaulting to the 350ms already in the CSS. The
renderer does not compute animations itself — it only writes these two numbers as the container's
custom properties (`--enter-ms` / `--leave-ms`), which the CSS reads with `var()`; a frame that
says nothing gets no property at all (not an empty one as a placeholder). Measured (real browser,
real venue): a frame saying `enter_ms: 1200, leave_ms: 900` gives an `exclusive` row a computed
`animation-duration` of 1.2s and a `transition-duration` of 0.9s, with the two variables on the
container at `1200ms` / `900ms`; a frame that says nothing has no `style` attribute on the
container.

**The tail has two directions**: the follow rule used to be tied to vertical, while a "tail" was
always just "one end of the scroll axis". Now `bar` + `adaptive` follows, and `direction` picks the
axis: pin `scrollTop` vertically, `scrollLeft` horizontally. The injected script picks one triple
(position / content length / viewport length) by axis, and both directions share one "grow and catch
up, follow only at the tail" logic instead of one copy each. Measured: a horizontal bar of 3 long
rows squeezed to 40px wide gives `scrollLeft == scrollWidth - clientWidth == 1849`; each added row
then pushes the tail to 1888 / 1926 / 1965, with `scrollLeft` keeping up every time.

At this point none of ADR 0024's six axes is left undone.

## Addendum 2026-11-26: in a wrapping column, "stretch" stretches that row

In a `tiles` with `dir: col` + `wrap`, each wrapped **row** has its own size along the cross axis
(the width): a row is sized by content by default, and `align-content` decides whether it eats the
container's remaining width. `ac-start` is "does not eat" — the row is only as wide as its widest
block. So an `as-stretch` tile stretches **that row**, not the column: an example that hung a chart
in the chat stream therefore got a 98px image card in a 730px column, while every part of the card
said "stretch" and nothing looked wrong.

The chat stream's `tiles` uses `ac-stretch`: the row eats the whole column, and only then does the
block that wants stretching reach column width; blocks at the edges (`as-end` / `as-start`) are
unaffected — alignment belongs to each block, the container only decides how wide the row is.

Why the lesson is recorded here: this is **two correct things stacked into a wrong one** (the tile
says `as-stretch`, the container says `ac-start`, each right on its own), and the picture is merely
"small" — it raises no error. Read the container's `align-content`, not only the element's
`align-self`.
