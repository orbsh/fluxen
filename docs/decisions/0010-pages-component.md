# 0010 — The Pages component: an id dictionary and one event wrapper shape

Status: **Accepted** (2026-10-01; landed 2026-10-02, e2e passing). **The node name is merged into
`tiles`** (ADR 0031 §4: `window` says how many rows show, `step` says who advances them); the text
below is written against the terminal-state `tiles`.

## Background

The real data shape of tab/channel navigation is two distinct pieces of data: menu items (short
label + id) and page content (a whole Accrete subtree). The first draft of 15.tabs.yaml bound
both to the same local value and the user judged it useless — page content can never equal the
id that was clicked.

The right model (fixed by the user 2026-10-01): the picker emits an event object (e.g.
`{"event":"channel::select","data":"2"}`) into a slot; Pages subscribes to that slot, extracts a
key by `path` (`/data`), and keeps a dictionary keyed by id inside itself (reusing the existing
discipline of list row `id` — row identity lives in the data); whichever key matches is the page
shown. The lookup happens in Pages' private state and introduces no new addressing syntax: the
path is static and the string pulled out is the dictionary key.

The unifying rule for payload shape (same round of rulings, amending ADR 0008's Local branch):
**the shape of event data is defined by the event, not by the destination**. The payload of an
uplink frame has always been a wrapper object (`Outflow {event, id?, data}`); were a local
destination allowed to write a bare value, the same event rebound from `kind: event` to
`kind: local` would have to change shape, and subscribers (path, Pages keys) would break with
it. So Local and Event carry the same wrapper object and the routing only decides where it
goes. That is what makes path mean something: the payload is structure and the consumer takes
it apart by field.

The `display` option came from a real need: switching pages has two semantics, "lose state" and
"keep state" — the chat page's scroll position, a form draft, a canvas's GL context; hiding the
DOM keeps all of it, unmounting and rebuilding loses all of it.

## Decision

### 1. One emit payload shape (amends ADR 0008 §2)

`Ctx::emit`'s Local branch no longer writes a bare payload but the wrapper object, the same shape
as the uplink:

```json
{"event": "<event name>", "id": "<emitting node id, optional>", "data": <payload>}
```

Where the event name comes from: `Event { event }` uses its event name; the `Local` variant gains
an optional field `event: Option<String>`, absent = the slot name (the slot is the channel). This
is the ADR's only wire field addition (`Local` goes from `{slot, path?}` to
`{slot, path?, event?}`, and path is still a subscriber-side field, ignored on the emit side).
Event/Field/Submit behaviour is unchanged. Example picker frame: `kind: local, slot: page` emits
`{"event":"page","data":"2"}`; an explicit `event: "channel::select"` emits
`{"event":"channel::select","data":"2"}`.

No new mechanism on the subscriber side: `kind: local, slot: page, path: /data` is existing
semantics (tracked slot read + static pointer extraction), used directly by Pages, titles and
other readers.

### 2. A new Accrete variant, Pages

```rust
Tiles {
    id: Option<String>,
    attrs: Option<TilesAttr>,
    source: Option<Source>,    // where page rows come from: the `list` table, the slot name is the dictionary key
    window: Option<Window>,    // how many rows show at once (`{size: 1}` is "one page")
    step: Option<Step>,        // who advances (`{slot: page}` is advanced by another value slot)
}
```

Two channels, one direction each (ADR 0039):

- `source` (the `list` table): where page rows come from. A row = any Accrete node, its `id` is
  the dictionary key (reusing `tiles`' key discipline: a row without an id falls back to the
  positional key `#{idx}`). The server feeds pages one by one with the existing
  `append`/`set`; `patch` can touch one page's subtree alone.
- Which one is selected: a node has one `source` and one `sink`, so this is not the node's second
  key but another value slot that `step: {slot: page}` points at — the menu writes its click
  into that slot (`sink: {dest: page, scope: local}`), this node reads it tracked and extracts
  the key by `path`; `path` absent = the whole value (the extracted value is turned into a
  string as the key; not a string = warn + no switch).

Missed key = warn + blank (aligned with miss-warn-drop); signal never written = blank.

### 3. display semantics

- `render` (default): mount only the matching row, the rest are not mounted at all. Switching
  pages saves memory; subtree state (scroll/input/GL) is lost with the unmount.
- `dom`: every row stays in the DOM, unmatched rows get the class `hide` on their container
  (`display:none`). All state is kept — the chat page scrolls back to where it was, the canvas
  is not rebuilt; the price is that every row's render and memory stay resident, chosen by the
  producer.

Filling the space (an extra ruling during implementation, 2026-10-02, same `frame`/`tiles`
pattern): the container is `f` + `col` (entering the use_common_css type table, overridable by
its own attrs.horizontal), the matched page is wrapped in `page f` and takes the remaining
space; a hidden page carries no `f` — `.f` and `.hide` on the same div conflict (measured:
display computed back to flex), so the mutual exclusion is built into the class switch.

The dictionary is maintained in the render layer (`RwSignal<HashMap<String, Accrete>>` derived
from the `list` table, not a wire concept) and has nothing to do with the three tables on Ctx
— `data` / `list` / `vals` are still those three (`slot_for_data` / `slot_for_list` /
`slot_for_value`), and no more are added.

### 4. Example and verification

- 15.tabs.yaml rewritten into the honest shape: the menu = rows of short labels in a list slot;
  the pages = another batch of rows with distinct content (home = a text block, docs = a form,
  about = sample chat rows); the picker `sink: {dest: page, scope: local}`; `tiles` is
  `source: {slot: pages}` + `window: {size: 1}` + `step: {slot: page}`; the title uses the same
  path to demonstrate "one event, two readers".
- Tests: a unit test of the emit wrapper shape (Local with and without event, id passed
  through); unit tests of Pages key extraction and the miss warn; DOM evidence for both
  display modes (dom mode: switch away and back, the scroll-position probe survives).
- The three gates + e2e (stage driving directly).

### 5. Explicitly not done

- Routing/history sync (the address bar): still the separate later unit of ADR 0008 §5.
- Key templates/dynamic path: the lookup is in Pages' private dictionary and the addressing
  syntax needs no complication.
- Multiple signal sources/priority for Pages: one value, one picker, two keys fixed.
- `tiles`' positioning/scroll API (scroll-to a row): not added before there is a real need.

## Consequences

- ADR 0008's Local slot shape becomes the wrapper object (wire compatibility note: the
  already-released 14.local_routing example and the e2e records have a bare value in the local
  slot — the example changes in the same pass this ADR lands; decoding old `kind: local` wire
  frames is unaffected, what changes is the runtime shape of the slot content, which is exactly
  why the subscriber's `path` semantics only now has a stable object to point at).
- `Local` gains an optional `event` field (additive, backward compatible).
- The closed vocabulary gains one variant (pages); schema/serde follow automatically from the
  single source of truth.
- "Event → slot → take it apart by key" becomes the whole shape of inter-component wiring:
  menus/carousels/detail panels are all re-skins or subsets of Pages, and there is no longer a
  fake example where "the same text is both menu and content".