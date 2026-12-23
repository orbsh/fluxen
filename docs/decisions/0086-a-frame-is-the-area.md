# 0086 — A frame is the area: content, head, explicit open and place

Status: **Accepted** (2026-12-23)
Date: 2026-12-23
Repo: fluxen

## Context

`frame` was the always-present content box (children or a data-tree `source`), while `panel` was an
appear/disappear area with two axes (`place: inline|anchor|viewport`, and whether a `shown` slot or a
local switch decided presence). That left two nodes that are both "an area with children", split by
whether it can appear/disappear. The split also lacked a real disclosure: `panel inline` had no
head/body distinction (collapsed showed only an icon, with all children as body), so "collapsed shows
one summary line, expanded shows everything" had no expression. Visibility was inferred from a slot
being non-empty ("empty means absent"), which conflates content value with region presence: an empty
list or empty text is valid content, and a non-empty body can be hidden.

The form question exposed the same shape from another side: a field shell (label on the border,
control and error hint below) is just an always-present head/body box. If a box can have a head and a
body and can be always present, `frame` and `panel` are two spellings of one area.

## Decision

1. **`frame` is the only content/area node. `panel` is removed** (no compatibility alias, no
   `shown`). `frame` gains:
   - `head`: optional single node, always visible (summary line, trigger, or field label). `source`
     replaces the body only, never the head.
   - `open`: optional explicit body visibility. Absent = always shown. Literal `true`/`false` = fixed.
     `{toggle: false|true}` = local switch with initial state. `{slot: …}` = boolean read channel.
     Visibility is never inferred from body emptiness.
   - `attrs.place: inline | anchor | viewport` plus the old panel attrs (`direction`, `dismiss`,
     `width`, flattened `pos`) moved into `FrameAttr`.
2. **Body** is `children` by default, or a `source` data tree when the slot holds a node. `source`
   (content) and `open` (state) are two named channels on one node; ADR 0065's rule is one address
   per channel name, not one per node (already true on `addon`, `input`, `upload`, `picker`).
3. **Head and body roles**:
   - `inline`, no `open`: plain frame (unchanged path); with `head`, a headed shell (field label).
   - `inline` + `{toggle: …}`: disclosure — collapsed shows only the head line, expanded shows head
     and all of the body.
   - `inline` + `{slot: …}`: conditional in-flow area; head optional.
   - `anchor` + stateful `open`: popup; requires `head` (the trigger/anchor).
   - `viewport` + `{toggle: …}`: drawer (head is the trigger, `direction` the edge);
     `viewport` + `{slot: …}`: modal (head optional and inert; `dismiss` clears the slot).
4. **Closed body stays mounted**, hidden (`display: none` or out of the top layer): drafts, scroll
   positions, focus and local state survive collapse/reopen, and hidden bodies keep receiving slot
   writes so opening shows the latest value.
5. **Head interaction**: a fixed/inert head is static content; a local toggle head flips the local
   state; a bound head is producer-controlled — pressing it on an open float may clear the slot
   (unless the press lands in an editing field), it never opens a closed bound area.
6. **Validation**: `anchor` requires a head and a stateful open; `viewport` requires a stateful open
   (local requires a head, bound may omit it); overlays have no drag/drop/sink (keep those on the
   plain inline frame or a child frame of the body); `dismiss`/Esc/outside only apply to overlays.

## Why Not

- **Keep `frame` and `panel` separate**: both are areas with children; the only remaining difference
  is optional head/open/place. Two nodes duplicate class/style/children/source handling and still
  need a new disclosure node for "collapsed shows a summary line". The split was historical, not an
  orthogonal axis.
- **Merge into `panel` and retire `frame`**: `frame` is by far the most common node and owns data
  binding/source, layout, drag and sinks; making every frame carry a panel's name/placement speaks
  the exceptional case as the default. Keep the common name, and keep the common path free of new
  wrappers.
- **Infer visibility from the body slot being empty** (`shown`): wrong ontology — empty content is
  still content; hiding must be an explicit state that is independent of content, and both readings
  should be able to come from a slot. `open` is that explicit state.
- **Unmount the body when closed**: loses input drafts, scroll and focus and rebuilds child state on
  every open; the top-layer anchor already kept it mounted. Hidden-mounted is one rule for all places.

## Consequences

- The common frame's declaration is unchanged: `type: frame`, `attrs`, optional `source`, `children`,
  `sink`, drag; absent `head`/`open`/inline place takes the old `frame.rs` path with the same DOM and
  class list. The new struct fields are optional; runtime adds one option check per node, while a
  disclosure/popup drops the outer `panel` wrapper (one node, one body mount) instead of two nodes.
- One node fewer in the wire vocabulary (`panel` gone, `Open`/`Place`/`ToggleOpen` added); old
  `panel` frames no longer decode. Existing examples and docs move to `frame` with `head`/`open`.
- A field shell is now a plain frame with a head and no `open`: label on the border, body is the
  control plus (optionally) a small hint text below.
- A frame's `head` subtree participates in loom field walking, template expansion and slot-cycle
  collection exactly as its children do (walked before the body).
- `ADR 0030` is the historical record of the retired panel model; ADR 0065's named-channel rule
  stands and is what makes `source` + `open` legal on one node.
