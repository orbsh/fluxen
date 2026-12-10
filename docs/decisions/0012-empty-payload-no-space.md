# 0012 — A module host with an empty payload takes no space

Status: **Accepted** (2026-10-10, implemented after user confirmation).
Date: 2026-10-10
Repo: fluxen

## Background

ADR 0007's size semantics for Canvas is "size belongs to attrs": when the host renders the
node it writes `SizeAttr`'s `height/width` into the container's inline style, and the module
then builds its canvas at the container's size. Chart has the same shape, with size through a class
(ADR 0009). The two share `mount_module`.

In the shape of "text and images mixed in one box, content arriving as a stream", this semantics
exposes a consequence: a row is fixed at the moment of append, so **the model has not arrived and its ground is
already taken**. In the product_intro demo of the time (merged into `examples/walkthrough.py` on 2026-10-10) this showed as, after one box
opened, a 640×420 and a 720×460 patch of blank hanging between the two paragraphs of text
(user, 2026-10-10: "the box has a fixed size, I want it to grow dynamically", choosing "the model area
takes no space at first and only unfolds when the payload arrives"). The text itself is dynamic — while a bubble keeps growing as typing
streams — and the only fixed thing was the sized module host.

ADR 0007 had in fact already defined the other half of this semantics: the
host's existing criterion is "empty slot / no payload =
`{}`, an empty map is a legal 'no data yet'". This ADR extends "no data yet" from **payload
semantics** to **space semantics**, without inventing a concept.

## Decision

**An empty data region = no space.** A module host going through
`mount_module` occupies no space while its payload is empty; when the payload first becomes
non-empty it unfolds to the node's size.

1. **The criterion (what "empty" is)**: the value the host synthesizes for a missing/empty slot — `Null` or an empty map
   (`Value::Object` with zero entries). Non-empty means "has data". When the node's inline default is
   non-empty, behaviour is word for word as today, **zero change to the wire shape** (no field added, no serde change).
2. **The form of taking no space**: the container's inline style is set to `display: none`; with data,
   `SizeAttr::size_style()` is written back. Do not borrow the `hide` class — `.f` and `.hide` on the same div measurably
   suppress each other (recorded in Pitfalls), and inline style has no such ambiguity. Chart has no SizeAttr, but hiding
   works there too: **the rule does not fork on "where the size comes from"**, one criterion for canvas and chart.
3. **Reactive, not remounted**: visibility and size are reactive bindings on the **container's
   attributes**, not writes to the `layout` root tree (writing the root tree re-renders the whole row and remounts every module host
   in it; measured, §13). The module's mount path — NodeRef on_load → import → contract check → mount, and the three-state
   `data-module-mounted` guard — is untouched word for word. When the payload arrives the container goes from hidden to visible with its size
   in place, and the module's own ResizeObserver → `resize()` takes over the redraw: import does not rerun, the
   GL context is not lost, already-loaded assets are not re-downloaded.
4. **Payload reactivity**: the existing payload closure reads once at mount (`get_untracked()`); a
   **subscribed boolean derivation** (empty/non-empty) has to be added to drive the container attributes; that is this ADR's only
   new mechanism, and still zero new vocabulary.

## The alternatives not taken

- **"Mount only on the first non-empty payload"**: it reaches "takes no space" as well, but it means lifting the payload subscription outside
  on_load's async block and letting it drive mounting, which amounts to restructuring the three-state guard (the part ADR 0007 tripped over most
  during implementation). And resize is a ready-made leg of the module contract, so the gain is zero and the risk not
  commensurate.
- **Add a `grow`/`defer` switch to attrs**: the existing vocabulary is enough (empty = none); a switch
  would express the same semantics twice — against the "closed vocabulary" orientation.
- **Work around it in how the example is written (append the text first, append the model row once the payload arrives)**: that is going back
  to four boxes, which is exactly the problem this ADR is about.

## Consequences

- That demo (now `examples/walkthrough.py`; one box that also carries a chart, a summary and a review table):
  when the box opens there is only the first paragraph's position; shoe payload arrives → the box grows to 640×420 → second paragraph →
  splat payload arrives → another 720×460. That is "it unfolds only when the payload arrives".
- `examples/yaml/13.canvas.3dbrowser.yaml` gets the same behaviour for free: two canvas rows
  bound to slots, payloads set by later frames in the same file; now they take no space from the moment of mount and only unfold when the payload
  arrives.
- `00.radar.yaml` (chart bound to the slot `trend`): the chart host likewise goes from empty to filled — when the row appears the chart's
  ground takes no space first, and the `set` of `trend` unfolds it. This is a direct corollary of the criterion on Chart,
  not a special case; if "the chart should take space first" is ever wanted, that is redrawing the criterion and a separate decision.
- **Mounting at a degenerate size** (the only risk point; measured, harmless): the module mounts while the container is hidden, and
  client size is 0 at that moment. 3dbrowser's `resize` is complete (canvas 1×1 → 640×420);
  splatviewer's `resize()` is a no-op, but GS3D observes the container itself, and measured canvas
  0×0 → 720×460. Both modules recover from a degenerate size through resize, and need no module-side fix.
- A producer who wants "an empty box of fixed size" does that by sending a non-empty payload (for example
  `{"assets": {}}`: a map with entries is non-empty), not by adding a switch.
- Documentation drift (recorded here; historical ADRs are not rewritten): ADR 0007 decision 1 still writes
  `Canvas.attrs` as `Option<ClassAttr>`, while the implementation moved to `SizeAttr` (with height/width) long ago — 0007
  was not updated with the implementation.

## Update (2026-10-14) — the mount timing is superseded by ADR 0015

After the user set the rule "js libraries must load lazily" on 2026-10-14, two places in this ADR were superseded (mechanism, reasoning and
measurements in ADR 0015):

- **Decision 3**'s "the module's mount path — NodeRef on_load → import → contract check → mount — is untouched"
  no longer holds: import + contract check + mount are triggered by **the first non-empty payload**, and an empty payload = zero
  import. This ADR's "takes no space" therefore extends from the container style to module loading.
- **"The alternatives not taken", item 1** ("mount only on the first non-empty payload") was adopted. At the time it was judged "zero gain,
  risk not commensurate" — the gain counted only as "takes no space", and resize already delivered that leg for free. What was re-judged is exactly that account:
  the gain became "the library is not downloaded" (the bytes of three.js / G2 / wasm), no longer zero.
- Decision 1's criterion (`Null` / a zero-entry map = no data yet) and decision 2's display form do not change; the mount marker is still
  the only state source, with one semantic tightened: "pending" (in flight) is not resent.
- The two observations this ADR originally made re-measure the same under the new shape: unfolding still does not remount (the GL context is not lost), and
  the container still recovers from a degenerate size through the module's own ResizeObserver (measured canvas 320×240 after the payload arrives).