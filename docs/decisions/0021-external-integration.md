# 0021 — External integration: the host supplies transport and boot, the core never adapts itself

Status: **Accepted** (2026-10-29).

## Background

Two consumption shapes already exist:

- **reflux** (Python host): the producer builds SDK nodes and eight actions, a static shell loads the
  **pinned renderer loom**, and the page uplinks through the uplink handle `mount()` returns.
- **prism** (Rust venue, planned): the connection plane, identity and turns are all on its side, the
  front end has to go into its own binary, and it does not intend to use the pinned loom.

The earliest draft written on prism's side asked fluxen to add a layer of "prism frame adaptation"
(`{ev,args}` ↔ `Message`), making the renderer recognise the connection plane's frame shape. The
direction is backwards: fluxen is pure UI and cannot adapt separately to every consumer; `stage` is
only the server's reference implementation — its mirror does not look at content, it forwards raw frames. A
host should be that shape: speak the same frames, rather than ask the renderer to change protocol.

The motive for splitting `ui_leptos` is the same: `mount()` hardwired configuration parsing, a socket and
the page-level uplink handle next to the render core, so of "core + own boot" and "boot + own frames" only
the latter can hold, and the `fluxen` facade has nothing left to be about. (Since revised: the socket is gone
too — `transport-ws` and the built-in `LiveWs` were deleted 2026-12-22; the host supplies a transport hook,
with `fluxen-host.js`'s `sessionTransport` as the default JS session — ADR 0040, ADR 0044.)

## Decision

1. **Adaptation belongs to the host.** The fluxen core recognises no host's frame shape. A host
   supplies one implementation of `transport::Transport` and its own boot; the core offers exactly
   one seam, `Ctx::new(transport, codec)`.
2. **The wire is `content`.** Downlink is the **action list** (Accrete's eight actions, applied in
   order), uplink is `Outflow{event, id?, data}`. A host's own verbs (`connected` / `login` / `error`
   / `turn.*`) are not in this contract: they live inside the host's own envelope, which the renderer
   does not recognise — the `ev` channel (ADR 0003) goes back to the host with the envelope, see
   decision 6.
3. **boot splits out of the core.** `ui_leptos` → `ui-core` (`ctx` / `render` / `components` /
   `widgets`, no mounting/configuration, no socket) + `boot` (`mount(element, options)`, the
   `#fluxen` default target, the uplink handle; the host's transport hook is required, and
   `fluxen-host.js`'s `mountFluxen` supplies the default JS session — ADR 0040/0044/0045 revised). The
   `fluxen` facade always re-exports `ui-core`, with `boot` behind a feature.
4. **The layout is data, and it is the first view operation.** A host sends it as an ordinary `create`
   frame, with no "layout envelope"; a client needs no path for the layout different from the other
   view operations.
5. **The producer's output format is decided by the call's arguments.** E.g. gravity's turn call
   takes a `protocol` argument: `data` by default (raw deltas, for non-UI consumers), `fluxen`
   returns view frames (`append`/`set` against slots). Application knowledge stays at the producer,
   slot names do not enter the loom.
6. **The envelope belongs to the host (2026-10-29, landed).** `content::Message{ev, sender, created?, content}`
   is a host wrapper, not the wire model, and has been deleted from the core: `content` keeps only
   the actions (`Content` and the ops) and `Outflow`, `Ctx` decodes
   `Vec<Content<Accrete>>`, and the `ev` gate goes with it (that part of ADR 0003 is therefore void).
   An envelope exists where a host needs one, not one per host: prism has its own verbs (`connected` /
   `init.error` / `echo.result`) and wraps its own frames; **stage and reflux have a single verb (the
   drawing) — `ev` would only restate it, `sender` has no reader, and nobody ever wrote `created`, so
   they have no envelope** and send the action list directly. Before it landed the wire was `Message`
   — an old host sees an explicit `frame is an envelope (map), not an action list` rather than a
   silent blank.

## Ownership: `crates/` holds only what others depend on by name

There is one criterion: **will an external consumer depend on it by name?** Yes → `crates/`;
something we run ourselves with nobody depending on it → `examples/`; a debugging tool counts
separately (it is a real tool for people, not an example).

| place | crate | reason |
|:--|:--|:--|
| `crates/` | `accrete`, `accrete_macro`, `content`, `transport` (the trait) | vocabulary, wire model, the seam |
| `crates/` | the render core (`ui-core`, split out of `ui_leptos`), `ui_leptos_macro` | what a host reuses |
| `crates/` | `forcegraph` | the 3-D graph core, a core dependency |
| `crates/` | `fluxen` (the facade) | consumers depend on this one name |
| `crates/` | `stage` | **exception**: a debugging tool (mirror/console/static server), a tool for people, not an example |
| `crates/ui_leptos` | boot + host library (`mount(element, options)`, the `#fluxen` default target, the uplink handle, `fluxen-host.js`, `index.html`, trunk config, assets) | the half that ships the artifact; reflux uses the artifact and prism writes its own boot, so nobody depends on it by name |

(The former `crates/transport-ws` crate was deleted 2026-12-22: the host owns the socket — ADR 0040/0044.)

A directory name is the package name: `crates/ui_leptos`'s artifact is `ui_leptos-<hash>.js` and
`ui_leptos-<hash>_bg.wasm`, the two names reflux pins in `www/static/vendor/fluxen/`, and a rename is
a cross-repo re-pin.

`assets/` is a third class, not a fourth kind of crate: `assets/modules/*` are the page assets'
**sources** (3dbrowser is a separate wasm module workspace, the rest are zero-build JS modules), and
`crates/ui_leptos/assets/` is their **artifact** (gitignored, trunk copies the whole thing into dist).
Source and artifact sit apart because dist should not carry the modules' `Cargo.toml`.

So the line between the three is no longer "crates for consumers, examples for us" but "**code that
ships** vs **the examples that use it**": `crates/` is the release (the core, the tools, and our own
host — `ui_leptos`, boot plus `fluxen-host.js`, is in it too, as a **supporting** crate: our host, not a
target for external dependencies); `assets/` is page assets; `examples/` is only runnable examples (yaml
pages, walkthrough scripts). Putting the host in `examples/` would make it look deletable — it is the
half that ships the artifact.

## Consequences

- **Not one line of fluxen changes for prism.** prism's side gains a very small front-end crate: a
  `Transport` implementation (its `/ws` leg), a boot (its own `index.html` and wasm entry), and a
  mount of `ui-core`.
- **reflux follows the `boot` crate.** `reflux.js` uses the handle `mount()` returns; if the contract
  changes, it changes in `boot`, and reflux follows the crate.
- **The artifact is built per mount point.** The public URL is a build argument: reflux serves at the
  page root, prism at `/assets/`, and one core may have two builds. A host does not rewrite the
  artifact's links — otherwise the gateway becomes a second build system.
- **The integration note is `docs/external-integration.md` (en) and
  `docs/external-integration.zh-CN.md` (zh)**, with prism and reflux as the two instances.
- **The envelope is the host's too.** After the move the `content` crate has two things left: the
  actions (`Content` and the ops) and `Outflow`. stage, prism and reflux each have their own envelope
  and need no compatibility with one another — they align only at the action list.
- This supersedes the earlier draft of the same day, "the client adapts to prism frames" (uncommitted,
  deleted).