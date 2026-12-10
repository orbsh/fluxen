# 0015 — Component libraries loaded on demand: load only what is used

Status: **Accepted** (2026-10-14, implemented after the user's ruling).
Date: 2026-10-14
Repo: fluxen

## Background

The user's rule of 2026-10-14: "js libraries must load lazily; do not load one when the editor
component is not in use" "the canvas libraries do not look lazy either? three.js should load only
when the splat player loads".

Three load paths measured at the time (each with its evidence):

1. **The application bundle itself is clean**: `rg 'esm\.sh|three'` over `dist/index.html` +
   `ui_leptos-*.js` hits 0 — a module's library never enters the application bundle, and `assets/`
   being copied into dist by copy-dir does not mean it is loaded.
2. **But the laziness stopped at the "node" level**: the host did `import(url)` right in
   `NodeRef on_load`, independent of the payload (ADR 0012's "an empty payload takes no space" only
   set the container to `display:none`); the module then pulled its library at **module top
   level** — splatviewer's top-level `await import(three@0.170.0)` + `await import(GS3D)`,
   3dbrowser's top-level `const runtime = init()` starting the wasm fetch immediately. So a canvas
   host with "a slot bound, no payload yet" had already pulled three.js down
   (`examples/walkthrough.py` is exactly "append the row first, set the payload later").
3. **mermaid was the only library that really travelled with the page**: one line in `index.html`,
   `<script src="/assets/mermaid.min.js">`, 2666850 B raw / 771617 B gzip (measured here with
   `gzip -c`), downloaded and parsed on every page open even when the whole tree held no diagram
   node. Its bytes later left git: `mermaid@11.6.0/dist/mermaid.min.js` is byte-identical to
   upstream (sha256 `3a93016a…`), so the Dockerfile fetches it by version + sha256 instead
   (2026-11-26, the same treatment as G2 / Monaco).

ADR 0012's "alternatives explicitly not taken" carries exactly this entry (**"mount on the first
non-empty payload"**), and the reason then was "zero gain, unequal risk" — the gain counted only as
"takes no space", and the resize leg already came free. This ADR re-rules that accounting: once
"load on use" becomes an **independent** requirement (byte count, first paint, not pulling
MB-scale dependencies for nothing on a constrained network, heavier libraries such as a code editor
still to come), the gain is no longer zero, and the cost is exactly the thing named back then
(moving the mount moment out of on_load into the payload subscription) — this ADR pays it.

## Decision

**One criterion at three layers: a library is not downloaded before "the component really needs
it".**

1. **Host layer** (`mount_module`, shared by canvas/chart): `import` + contract check + `mount`
   move from `NodeRef on_load` to the **first non-empty payload**. Empty payload = zero imports,
   zero downloads — ADR 0012's "takes no space" extends from container styling to module loading.
   The mount marker is still the **single source of state** (written on the host element's
   attribute, so a rebuild re-running on_load does not start it twice): no marker = never started →
   start; `"pending"` = in flight; `"true"` with module-written content still in the container =
   alive.
   - One tightening of the guard's semantics: the old implementation only blocked `"true"`, so the
     comment "an in-flight mount is not started twice by a rebuild" was not true at the time — a
     `"pending"` marker got mounted again. It now closes on the comment's semantics: in flight is
     not re-sent.
   - The old path "mounted fine but the content was wiped by an in-place rebuild (tachys rewrites
     the host's children by view)" stays: clearing the marker = treat it as never mounted, and the
     watcher remounts with the current payload.
2. **Module layer** (3dbrowser / splatviewer): the library download moves from **module
   evaluation** to `mount()` — splatviewer's top-level `await import` folds into `ensureLibs()`,
   3dbrowser's top-level `init()` into `ensure()`. The module contract is unchanged (still the four
   exports mount/update/resize/unmount); what changed is only "this file being imported ≠ the
   library being downloaded" (the host layer already pushed the import out to a non-empty payload).
3. **diagram's mermaid**: the `<script>` preload in `index.html` retires; a script is injected on
   first mount instead — gated by a global promise (instances share one download, the browser
   caches by URL), the same shape as the g2chart module's `ensureG2`. mermaid is a UMD global and
   cannot take 0007's module channel (that is the "separate item" ADR 0009 §4 records), so
   injecting a script is its equivalent.

No new construct, and no field on the wire: the criterion (what "empty" is) is ADR 0012's
`payload_is_empty` (`Null` or a map with zero entries), and the display form is still inline
`display: none`.

## The alternatives not taken

- **A `lazy`/`eager` switch on canvas/chart**: the same semantics said twice, and "should this
  preload" has no second legitimate answer — the opposite of what a closed vocabulary is for.
- **Tighten the module side only (top level → mount)**: does not solve it — "the node exists" still
  equals "import the module", and an empty-payload host pulls the module down all the same.
- **Tighten the host side only (module top level untouched)**: the host no longer imports, but the
  moment an import happens the library is pulled at module evaluation; only both together make
  "load on use".
- **Wrap mermaid as a module on 0007's channel**: diagram is a native component, not a module host;
  introducing a module wrapper for one UMD global is more construct than gain.
- **prefetch / `<link rel=modulepreload>`**: that changes "when the download starts", not "whether
  it happens".

## Consequences

- The first paint no longer has an unconditional 2.7MB mermaid download; when a diagram node
  appears it is still the same file and the same single download (shared across instances).
- `examples/walkthrough.py`: **zero requests** when the splat canvas row arrives; only when the
  `intro_car` payload set arrives does splatviewer start → three.js + GS3D → truck.ksplat.
  3dbrowser is the same.
- chart is the same except in timing: the band is still in place when the row arrives (its size
  from CSS, ADR 0009), and **the G2 library download is pushed out to the spec's arrival**. That
  timing change is accepted on purpose — "load on use" outranks "start the download when the row
  arrives".
- A host whose payload is forever an empty map: never downloads, never mounts, the container stays
  `display:none` (ADR 0012) — exactly the wanted semantics; a producer that wants "an empty box of
  fixed size" still sends a non-empty payload (e.g. `{"assets": {}}`).
- **A precedent for future components**: libraries like a code editor (Monaco and such) must ride
  0007's module channel (`url` → ES module), may not enter the application bundle, and may not be
  `<script>`-preloaded in `index.html`; the host layer already guarantees "the node exists ≠ the
  library downloads", the module layer "being imported ≠ the library downloads".
- Documentation fallout: ADR 0012 gets an Update pointing here (decision 3's mount path and "not
  doing" item 1 are superseded); ADR 0009 §4's mermaid entry is closed. ADR 0007's body stands as a
  historical record.
- Landing and the gate are in `docs/PLAN.md` §21.