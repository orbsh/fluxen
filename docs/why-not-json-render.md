# Why not json-render: a frame is not a document

json-render (vercel-labs, Apache-2.0) is one front-end approach to generative UI: a **catalog** is declared in zod (`defineCatalog`, each component with its own props shape, optional named slots, and a description written for the model), so the model can only emit a spec constrained by that catalog — a flat element table `{root, elements: {key: {type, props, children[], visible, repeat, on}}}`; the renderer realises the spec as components of the host framework, today covering React, Vue, Svelte, Solid, React Native, plus non-DOM targets such as PDF, email, chat cards and terminal. State is **one document**, addressed absolutely from the root with JSON Pointer (`$state` reads, `$bindState` two-way, `$computed` / `$template` / `$cond` evaluated on the render side, `repeat` iterating an array, `visible` showing or hiding by path); streaming goes through **SpecStream** — one RFC 6902 JSON Patch per line, the path pointing inside the spec object (`/elements/card-1/props`), the renderer drawing as it receives.

It solves a problem adjacent to fluxen's, but not the same one. json-render's place is **inside a host application**: that spec, that state, those event handlers all live in one JS context; the framework renders, the application owns everything else, and "the application" is the owner of the state. fluxen's place is **on the far side of the producer**: the page is driven by remote booths, only frames reach the renderer, and the renderer asks nothing, calls nothing back, shares no memory, and does not know which process the next frame comes from. Move the viewpoint from "insert an AI card into an existing front end" to "several producers drive one page, frames are the only input", and that approach's premises fail one by one (§1–§5). §6 is the two side by side, §7 the address shape on its own, since that is the part most often asked about.

The decisions this document argues for live in the ADRs — the operation layer and its patch (ADR 0005), the write channel and the loom (ADR 0032), the three tables (ADR 0047), one region one instance (ADR 0045). Here is why the neighbouring approach was not adopted, and where the two are not interchangeable.

## 1. Coordinates live in named tables, not on a global tree

json-render's state coordinates are absolute pointers counted from the root: `/user/profile/name`. One document has one root, so when several producers write one page, isolation can only rest on a prefix convention — whose path starts with what, who prevents collisions — all of it coordinated outside the document.

fluxen's tables are **named after what they hold** (`data` holds display nodes, `list` holds rows, `vals` holds bare values), and the slot name is the first segment of the coordinate system: `set` swaps a slot, `patch`'s `path` runs only inside that slot (or inside one row's `id`), `append` / `remove` / `move` go by row identity. **A region is a name**: two producers each write their own slots, and there is no shared root to collide on. The only global write is `create` — it swaps the layout root, and the layout belongs to the page: one page per drawing, and when the page turns, the names the previous drawing called end with it (ADR 0058).

The consequence at the call site is short paths against a name the page already owns:

    json-render    /elements/card-3/props/text
    layout root    slot:""      + /children/2/children/1/source/default
    named slot     slot:"chat"  + /children/1/source/default
    one row        slot:"list"  + id:"m-7" + /value/default

`frame(source=ctx.slot("chat"))` draws that slot and `ctx.slot("chat")` writes it: the name appears once in the layout and once in the handler, and a patch inside it does not have to re-walk the page to find the subtree it means. A pointer from the root is a second, parallel description of the layout, which drifts silently whenever the page's static structure is edited; `slot:"chat"` survives an edit above it.

## 2. The wire carries operations, not document patches

RFC 6902's six operations are add/change/delete on a JSON document (`add` / `replace` / `remove` / `move` / `copy` / `test`): it can say "the value at this position changed", and it cannot say "this row moved but its node must not be rebuilt" or "this slot name dies with the drawing it belongs to". Neither of the last two is document structure; both are UI lifecycle.

accrete's eight actions (`Content` in `crates/content/src/lib.rs`, `empty` being the default empty arm) name that lifecycle: `create` (swap the root), `set` (write a slot — one node, a list of rows, or nothing at all; the payload's shape says which, ADR 0067), `patch` (change one value in a slot or a row, `op: replace | append` — this is how the typewriter sends only the new characters), `append` / `remove` / `move` (row-level add, delete and reorder by key), `tmpl` (a registered stamp + variables). The renderer therefore need not infer intent from a document diff: the intent is in the verb. The payoff is concrete and measurable — a reorder is one `move`, a keyed list reuses row nodes, focus and scroll position are caught by the renderer (the measurement in ADR 0005).

## 3. A write is not a binding: one submission, and which call it belongs to is explicit

`$bindState` is control-level two-way binding: every keystroke writes into the shared document. For a form embedded in a page that is convenient; for a dynamic form that pops up at any moment inside a streaming conversation it has two problems — every keystroke moves global state, and "which form instance this submission belongs to" is not a question the document can answer.

fluxen splits read and write into two shapes: `Source` reads only, `Sink` writes only; a field itself **has no exit**, only a `tag` (its name); the exit is owned by the `loom` — `submit` (`enter` / `button` / `change`), `reset` (what the field becomes after a send), `sends` (how many more sends this loom allows; a count quota, not a rate limit). On trigger the loom **packs every field inside it that carries a `tag` into one object** and sends it, together with its own `id` (this submission's instance), as one frame to `dest`. So "the Nth approval form in a conversation stream" is one object with an identity on the wire, not N writes.

## 4. The renderer does not enter the host's build chain

json-render is a family of front-end libraries: the renderer is a component inside the host framework, so every extension of the vocabulary or the styling means the host project recompiles, rebundles and realigns versions.

fluxen's renderer is its own wasm (release 3.25 MB, dev 12.7 MB, `crates/ui_leptos/dist`), with its own stylesheet and class tokens, the vocabulary compiled in, and fine-grained reactivity with no virtual DOM. The producer emits frames only: `acc` (the schema-driven binary encoding, ADR 0080) is the default codec, JSON is accepted too (decided by the first byte, `content::codec`). The same frame lands on the same DOM in any browser, and no front-end project needs to exist on the producer's side.

## 5. A region is an instance, and the channel goes with the instance

Mixed deployment is the norm: a floating chat window in the bottom right connected to a conversation backend, a live status strip in the navigation connected to a monitoring backend — two regions that do not know each other, and therefore have no common uplink to take. This is not a problem to solve, it is configuration: `mountFluxen(el, options)` (fluxen-host.js)'s `host` / `path` / `codec` / `policy` are **per-mount** parameters, and its session transport opens its own socket in each mount, so two regions are two WS to two backends directly, with no gateway splitting traffic in between. Measured: two mounts pointing at the WS backends `127.0.0.1:8801` and `:8802`, and 0.4 s later each region had drawn its own backend's picture (`["from-8801", "from-8802"]`).

So both shapes hold, depending on whether the backend is one: **one backend driving several regions** → one instance, several slot names (the isolation of §1 exists for this — one sort, one page turn); **several backends each driving one region** → one region one instance, one channel. Regions and channels correspond one to one, and the page does not care how many channels there are.

"Protocol decoupled from channel" in implementation is three sub-protocols, each speaking for itself:

- **Rendering**: one mount, one channel, draws one tree. All of §1–§4's argument sits at this layer, unchanged by a line.
- **The page-level sub-protocol** (whole-page actions such as `hello` / `nav`): it once went through `window.fluxen.send` — a handle the renderer published on window, where **a later mount overwrote an earlier one**, which put the page-level sub-protocol parasitically on one rendering channel and crossed the wires as soon as the screen split in two. Landed: `mount(element, options)` **returns** this instance's handle (`{ send(event, data) }`) and writes nothing to `window` any more; since the socket moved to the host session (`fluxen-host.js`), the session's `open` hook is handed that same handle on every socket open. So the page-level sub-protocol is the page's own business: it speaks through `mount`'s return value, or opens a channel of its own.
- **Stamps**: `TMPL` was a process-level registry in `ui_core`, so two instances registering the same stamp name collided. A stamp is this drawing's vocabulary and travels with `Ctx`.

One more page-scoped fact of the same kind: `mirror_config` wrote the options out as `<html data-*>`, and the stylesheet reads them from the document root — two regions with different skins would overwrite each other. Landed: the switch now maps onto **that instance's mount element**, the 44 `html[data-*]` occurrences in `trait.css` are narrowed to `[data-*]`, and the scrollbar rule pair now gives `scrollbar-*` on the instance root (both properties inherit and cover every scroll container in the subtree). Measured, one option slot per instance: A given `sketch`, B given `density`, the result is A with `data-sketch` and an ink-line scrollbar, B with `data-density` and no sketch, and neither attribute on `<html>`; clearing A's options removed the attribute and the ink line together, B untouched.

Ruling (2026-12-09): **mixed deployment is supported as "one region, one instance, one channel"**, with the page-level sub-protocol separate from rendering and no gateway splitting traffic. All three landed: the stamp table moved to `Ctx` (`ctx.tmpl`, so two instances registering the same stamp name cannot see each other); configuration mirroring and the ink line are written on the instance's mount element; the page handle became `mount()`'s return value (`window` no longer has `fluxen`). Consumers changed in their own repos accordingly: reflux's `start()` takes the handle `mount()` returns, prism's page uses it to send `location`.

## 6. Side by side, item by item

| dimension | json-render | fluxen |
| --- | --- | --- |
| position | one renderer inside a host application (one front-end component) | a terminal: a whole page, or one region of an existing page (`mount(el, options)`) |
| state coordinates | one document + JSON Pointer from the root | the three `data` / `list` / `vals` tables + a pointer inside a slot / a row `id` |
| streaming | SpecStream: RFC 6902 patches as JSONL, pointing inside the spec | eight UI actions: `patch{op: append}` typing, `move` reordering, `tmpl` stamps |
| input | `$bindState` control-level two-way binding | `Source` read / `Sink` write separated, `loom` packs one submission |
| runtime | the host framework (React / Vue / Svelte / Solid / RN) | its own wasm + its own stylesheet; `acc` or JSON frames |
| target | one card, one form, one email, one chart | one page (or several regions) with all its regions and interactions |

## 7. The address shape, on its own

Two datapoint shapes say "change this one value": one address space, or two. json-render takes the first, this renderer the second — and `ctx.root` is where the first is still available.

**One level.** Every patch is a pointer against the whole spec, so a path is as long as the nesting is deep: `/elements/list-1/children/0`. What the address names is **position**: an element id in a table, an array index in `children`. That suits a producer that holds the document: a model sees the whole spec, so the document is the only coordinate system it has, and it can emit paths without knowing any names.

**Two levels.** Here the outer part is the plane — the layout root (`slot: ""`), a named slot, or one row (slot + `id`) — and `path` runs inside the node it resolves to:

    ctx.root.patch("/children/0/children/1", node)            the layout root (one-level shape)
    ctx.slot("chat").patch("/children/2", node)               inside a named slot
    ctx.slot("list").patch("/value", v)  with id="m-7"        inside one row, by identity

Both are equally expressive; `slot:""` plus a long path is the same statement as a slot plus a short one. The differences that are not cosmetic:

- **Identity vs index.** A row is addressed by `id`, so a move does not invalidate an address and two producers patching different rows never race on a position. json-render's arrays are indices — `children/0` means "whatever is first now" — which is fine for a document one producer owns and a bad address for a list several writers append to.
- **Bounds.** A patch inside `chat` cannot address `sidebar`, even by a typo, because the plane name resolves first.
- **Types.** Each plane states what it holds (nodes, or bare values), so the meaning of a pointer is known before it is followed; a pointer cannot silently reinterpret a tree as a value.

**What a patch cannot reach.** The value plane (`vals`) has no remote half: it is written by the page's own sink with `merge: true` (`scope: local`), never by the producer. So "the server changes a value by path" is spelled as a node patch — replace the node holding the value, or the node rendering it — not as a write into `vals` (ADR 0066 §6). A producer filling a static template says `ctx.root.patch("/children/…/source/default", "华东")`; one filling a subtree draws the subtree from a slot and writes the slot.

**Streaming.** json-render streams patch lines while the spec is still being written, and the client applies each as it arrives. A patch here has the same granularity — one node (or one value) at one path — so a streaming producer is expressible without changing the wire; today's producers hold the whole record, which is a property of those programs, not of the address shape.

## What it costs

These choices are not free, and what was paid for them has to be written down:

- **The terminal has one implementation.** What can draw today is one terminal, the browser DOM (§4's wasm and stylesheet). That is **only one implementation now**, not that the seam allows only one: `accrete` / `content` / `transport` know neither the framework nor the DOM (`crates/stage` is a native binary on the same crates), and ADR 0002's closing condition is "the render model stays inside zero compile-time structure and does not require the DSL to carry runtime handles" — a second terminal that satisfies it passes review. `docs/ideas/gpui-host.md` records the price of that road: `ui_core` is not reusable (`components/` and `widgets/` are leptos + `web_sys`, and `ctx.rs`'s four tables are built on `RwSignal` / `Owner`), the five mounting kinds of vocabulary (`addon` / `g2chart` / `editor` / `diagram` / `forcegraph`) each need an implementation on the native side, and the styling channel (`variant` → class → stylesheet) disappears. json-render's multiple targets are one catalog producing several terminals; fluxen's second terminal needs a `ui_gpui` written first — the two are not the same thing.
- **No client-side expressions.** `$computed` / `$template` / `$cond` — evaluation on the render side — fluxen does not have: how a value is computed belongs to the producer, and the renderer draws only what it receives. That is deliberate (an evaluator is a second language), but it does give up one convenience.
- **A producer has to speak a protocol.** Eight actions, three tables, two channel shapes — that is an SDK's worth of work (reflux is that SDK). A json-render producer only has to emit JSON.
- **Embedding into an existing application means accepting its boundary.** It can embed: the entrance is the factory `mount(element, options)` (ADR 0045) plus the host session in `fluxen-host.js` (`mountFluxen`: host, path, codec, extra query, option slot, socket policy, upload adapters, transport); mixed deployment is several instances on one page, one region one channel (§5). The stylesheets (`trait.css`, plus the page's own overlay loaded after it) and the class tokens are still brought in by the host page; the renderer injects nothing itself.
- **The artifact is served by the host.** 3.25 MB of wasm plus a stylesheet that travels with the version is published by the host; json-render is an npm dependency, which the host's bundler was doing anyway.

## What was rejected, and why

- **Embed json-render as the render layer, wrapping it in a shim.** Its state is held by the host application by default, while fluxen's host is a remote process; join the two and every region has to invent a synthetic root path — exactly the coordination §1 exists to remove.
- **Use RFC 6902 as the wire's operation set.** To express "move a row without rebuilding it" and "a name dies with its drawing", the renderer would have to infer from document diffs; a patch saves bytes over the whole tree, but still leaves the intent in the path, and guessing is the last thing the renderer should do.
- **Speak JSON only.** `acc` is the default binary codec: schema-driven, fewer bytes for the same payload; JSON is kept so that debugging and hand construction remain possible, not as the main road.
- **Make the renderer adapt to the host's front-end project.** Then every vocabulary extension needs a host rebuild, and the producer can promise nothing about the final rendering.
- **Give up the plane name and patch absolutely only.** Workable through `ctx.root`, but then every producer re-describes the page's structure in paths, rows lose their identity to indices, and a typo in a long path reaches a sibling that never declared a channel.

## Consequences

- The criterion is not "who is stronger" but **who owns the state, and where the intent comes from**: state with the producer, intent in the verb, is fluxen; state already inside this React/Vue tree with the UI merely a projection of it is json-render — on that side it is smaller and more correct.
- This record therefore draws a boundary too: for every requirement of the shape "insert an AI-generated card into an existing web application" the right answer is the json-render family, not stuffing fluxen in; only for "several producers, frames the only input, and no front-end build allowed" does this state and operation protocol come into play.
- The address shape (§7) is where the two are most often compared, and the one place they cannot be reconciled: a plane name carries identity and bounds a pointer cannot reproduce, and a document carries names no producer had to know. Both exist here, on purpose, one of them as the escape hatch.