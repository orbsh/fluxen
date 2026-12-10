# 0016 — A code editor component: Monaco rides the module channel, saving is an uplink

Status: **Accepted** (2026-10-14; implemented 2026-10-15, the gate all green — see
`docs/PLAN.md` §22). The node type has been removed by ADR 0025 — `editor` is now `canvas` +
`url: /assets/editor/index.js`, not a kind of node.
Date: 2026-10-14
Repo: fluxen

## Background

User, 2026-10-14: "implement the editor component (monaco, the code as a parameter, send a submit
event on save)".

Use: in a coding agent's front end, make "the code the agent produced" readable and editable where
it sits — review, tweak, send back in one click, without switching to a local IDE. This is exactly
the case the previous ADR 0015 named when it set its criterion ("load on use"): Monaco is a
heavyweight and must never be pulled down at page load.

Measured here (2026-10-14):

- `monaco-editor` 0.55.1's npm tarball is 13 677 219 B (sha1
  `e74c6fe5a6bf985b817d2de3eb88d56afc494a1b`, matching the registry); unpacked, `min/` is 16 MB
  (`dev/` 28 MB, `esm/` 31 MB, the rest 6 MB).
- The make-up of `min/vs` (the AMD build): `loader.js` 39 848 B, `editor/editor.main.js` 79 052 B,
  `editor.api-*.js` 3 669 759 B, `editor/editor.main.css` 308 989 B, `nls.messages.js.js` 104 KB,
  the per-language tokenizers (4–20 KB files scattered in the root, e.g. `python-*.js` /
  `rust-*.js`), `assets/{editor,css,html,json,ts}.worker-*.js` = 252 KB / 1.03 MB / 693 KB / 383 KB
  / 7.01 MB.
- What the first paint really has to download (basic-language python as the example): `loader` +
  `editor.main` + `editor.api` + `editor.main.css` + tokenizer + `nls.messages` + `editor.worker` ≈
  4.5 MB raw.
- Network (direct from this machine): **jsdelivr / unpkg unreachable** (`http_code 000`; just like
  the Dockerfile's note on unpkg, proxy only), **esm.sh reachable** (200), **npm registry
  reachable** (tarballs download).

## Decision

1. **Component shape**: a new `Editor { id, url, attrs: SizeAttr, source, sink }` (wire tag
   `editor`, `has_id = "true"`). attrs takes the size family (as canvas/diagram do — an editor
   must have a definite height); `url` carries a serde default pointing at our own wrapper module
   (the same case as chart → g2chart; overriding it is explicit when swapping the rendering
   implementation / CDN).
2. **Data slot ("the code as a parameter")**: `source`, payload =
   `{"code": <source>, "lang": <Monaco language id>}` (an inline `default` or a slot; streaming /
   editing goes through the existing `set`/`patch` pointers); saving goes through `sink`. **No new
   node-level field**: the module only receives the data slot, so a `lang` placed in a node field
   could not get through to it — that is a shape constraint of ADR 0007's contract, not a
   trade-off. The criterion is
   `payload_is_empty`: `{}`/`Null` = no data yet → takes no space (ADR 0012), `{"code": ""}` is "an
   empty editor is present" (a map with an entry is non-empty).
3. **Rendering**: Monaco **goes through ADR 0007's module channel** (not a native component, not in
   the application bundle, not preloaded in index.html), and the library downloads inside `mount()`
   (ADR 0015: module evaluation pulls no library) — gated by `ensureMonaco()`.
4. **The save uplink**: the wrapper module binds Ctrl/Cmd+S on the editor and in the callback does
   `host.send("submit", CBOR({code, lang}))` → the existing uplink
   (`ctx.send(ev, Some(node_id), value)`), the same leg as a form's `kind: submit`, zero new
   mechanism. The target name is fixed
   as `submit` (the same word as button/`loom`); no second exit field is introduced.
5. **Delivery shape: a vendored AMD subset** (recommended). Reasons: jsdelivr/unpkg are unreachable
   directly from this machine (the user's real machine may go through a proxy, but fluxen's e2e and
   container image should not depend on an unreachable path); the AMD build + same-origin workers
   need no configuration (`editor.worker` and the tokenizers come from the same origin, no
   CDN-worker blob/CSP fiddling); it is the same standing precedent as g2chart (`g2.min.js`
   version-pinned + sha256 + image assembly).
   Landing: `crates/ui_leptos/assets/monaco/` (gitignored; the recipe is in the wrapper module's
   header comment + the Dockerfile unpacks the npm tarball and verifies its **sha1**); measured
   here, the tarball is 13 677 219 B / sha1 `e74c6fe5a6bf985b817d2de3eb88d56afc494a1b` (matching
   the registry), and the unpacked `package/min/vs` is byte-identical to the local assets tree
   under `diff -r` — the numbers this ADR records are the assembly itself.
   **Pruning = delete the four worker files only**, `vs/assets/{css,html,json,ts}.worker-*.js`
   (1.03 + 0.69 + 0.38 + 7.01 ≈ 9.12 MB; ≈ 6.3 MB left): they are requested only when lang is set
   to typescript/css/html/json, and the review case wants tokenizer highlighting.
   A measurement on 2026-10-15 corrected the other half of the original recipe: the four
   contributions under `vs/language/**` and the four `monaco.contribution-<hash>.js` blocks in the
   root **must not be deleted** — `editor.main.js`'s define header lists `../monaco.contribution-*`
   (all four) along with `../basic-languages/monaco.contribution` and `../workers-*.js` as eager
   dependencies, so deleting them makes editor.main fail to load; they are themselves only 2–5 KB
   defaults/config blocks, and the weight is the worker bodies. Keep `editor.worker` (the core
   worker, which plaintext/basic languages go through) + all basic-language tokenizers.
   Measured after pruning (2026-10-15, pruned tree + headless chromium on a fresh profile, see the
   §22 gate): highlighting comes from basic-languages' monarch as before (`monaco.editor.tokenize`
   yields types like `keyword.ts` / `attribute.name.css` / `tag.html` / `string.key.json`, and
   `.mtk*` spans colour the DOM); language services are unavailable as expected (A/B on the same
   document: with the workers present ts/css/json each produce 2 diagnostic markers, with them
   pruned 0 within 6s, while `getTypeScriptWorker()` still resolves — the failure is not exposed
   through the API). The failure surface is **not at the network layer**: the worker is fetched by
   `importScripts` inside the blob shell `workers-*.js`, and both the page resource table and CDP
   Network show zero 404s; the cost is one
   `Uncaught NetworkError: … importScripts … failed to load` per pruned language plus one Monaco
   warning, `Could not create web worker(s). Falling back to loading web worker code in main thread`.
   Restore: unpack
   `package/min/vs/assets/*.worker-*.js` from `monaco-editor-0.55.1.tgz` back over
   `assets/monaco/vs/assets/`.

## The alternatives not taken

- **Pull Monaco straight from the esm.sh CDN** (precedent = splatviewer's three.js): zero bytes in
  the image, no build, but ① Monaco's ESM build makes you wire the workers yourself
  (`new Worker(url,{type:'module'})` + esm.sh-transpiled worker entry), a much larger configuration
  surface than AMD; ② it bets the rendering capability on a CDN unreachable directly from this
  machine, the opposite of the fluxen image's "self-contained and reproducible" stance. Kept as an
  option: `url` is a node field, so switching CDN is one frame's change.
- **A native component with Monaco eval-injected**: on 04-02 chart already moved from eval
  injection to the module channel (ADR 0009); an editor is heavier still and there is no reason to
  go back; and the module channel satisfies ADR 0015's loading criterion by construction.
- **`code`/`lang` as node-level fields with the host composing the payload**: that amounts to
  adding a transformation mechanism inside `mount_module`'s payload closure (slot values would have
  to be wrapped too), breaking the "payload = the data slot as it stands" invariant for one new
  component.
- **Saving through a new exit field** (the `sink.submit.event` style): button's and `loom`'s
  `submit` already show a fixed word suffices; adding a field means saying the same semantics
  twice.
- **A diff view (side-by-side)**: not this time (the user asked for the editor + save only); the
  renderer is Monaco, so adding `sink.diff` or the like later is a fresh decision and no field is
  reserved for it.

## Consequences

- Wire surface: one new variant (`type: "editor"`) + one crate struct; old frames are unaffected
  (serde rejects unknown tags anyway, which differs from "adding a field").
- Loading surface (per ADR 0015): no editor node → not a byte pulled; a node whose payload has not
  arrived (slot bound, empty payload) → zero imports in the host; payload arrives → only then is
  the wrapper module imported, and Monaco is pulled only when the module mounts. Measured chain
  (2026-10-15, the python and rust paths): `loader` → `editor.main` → the four
  `monaco.contribution-*` + `basic-languages/monaco.contribution` → `editor.api-*` → `workers-*`
  (the worker shell) → `editor.main.css` → tokenizers; **`editor.worker-*.js` was requested on
  neither path** (the core worker is pulled only when a feature needs it).
- Image surface: the Dockerfile assembles `assets/monaco/` from the npm tarball (version pin + sha1
  verification), the same mode as `assets/g2chart/g2.min.js`; the image grows by ≈ 6.3 MB (after
  pruning the four workers, measured 15 700 863 B − 9 118 165 B), and the browser fetches only the
  parts it uses. The assembly step prunes by the same rule (`cp -r min/vs`, then delete these four
  files, and assert exactly one `*.worker-*.js` remains — a glob that stops matching fails the
  build), so the tree in the image is byte-identical to the pruned `assets/monaco/vs` here.
- Uplink surface: the stage console shows `event: submit` + the node id + `{code, lang}` in its
  `<-` block; a producer (prism/gravity and the like) writes the file back or files a review on
  that basis.
- Relation to existing components: `mount_module` is shared (canvas/chart/editor, three hosts, one
  path); editor and canvas differ only in the url default and the wrapper module (the same relation
  as chart and canvas).
- Landing and the gate are in `docs/PLAN.md` §22.