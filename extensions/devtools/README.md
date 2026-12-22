# Fluxen acc inspector (Chrome DevTools extension)

A DevTools panel that captures a tab's WebSocket frames and decodes the fluxen `acc` wire
(ADR 0080): downlink action lists (`Vec<Content<Accrete>>`) and uplink `Outflow` frames are shown
as JSON, while `?codec=json` text frames stay readable as before.

## Why this lives in fluxen

The extension is a Fluxen protocol inspector, not a generic acc viewer: its decoder is typed by fluxen's closed vocabulary (`Vec<Content<Accrete>>`, `Outflow`), its summary columns read `action`/`dest`, and it skips `?codec=json` text frames. `decoder/` is a small Rust crate that depends on the `acc` crate from its own repository (`~/world/acc`, pinned by git; acc ADR-0005) plus fluxen's `accrete` and `content`, and is compiled to `acc_decoder.wasm` (ADR 0080: "a browser-side decoder reuses the same Rust codec compiled to wasm — a second JS implementation of the format is the drift risk"). The generic decoder for acc's self-describing layers (value bytes, typed record batches) lives in acc's `crates/acc-wasm` instead; a viewer that cannot decode fluxen's declared frames belongs there, not here.

The wasm ABI is hand-rolled (no wasm-bindgen): `alloc`, `release`, `decode(ptr, len, mode)` and
`decode_value(ptr, len)`; the reply is length-prefixed JSON `{ok, value}` / `{ok, error}`.

## Layout

| File | Role |
|---|---|
| `manifest.json` | MV3 manifest: `devtools_page`, service worker, MAIN-world hook + isolated-world bridge content scripts, `'wasm-unsafe-eval'` CSP |
| `devtools.js` / `devtools.html` | registers the "Fluxen acc" DevTools panel |
| `hook.js` | page MAIN world, `document_start`: wraps `window.WebSocket` (all sent/received frames) **and** `window.fetch` (frame-shaped request/response bodies, e.g. reflux's static/HTTP deployment: GET cached frame blobs, POST uplinks); binary as byte arrays, text as strings; payloads over 2 MiB are flagged truncated. A followed redirect reports the final URL (e.g. `/_reflux/frame/...` 302 → `/cache/<hash>.acc`), with `entry` and `redirected: true` in the detail pane |
| `bridge.js` | isolated world: relays `window.postMessage` traffic to the background worker |
| `background.js` | service worker: per-tab ring buffer (last 400 messages) fanned out to open panels |
| `panel.html` / `panel.css` / `panel.js` | the panel: frame list (direction / codec badge / bytes / summary), filters, JSON tree, copy JSON, raw hex on errors; light/dark follows DevTools via `chrome.devtools.panels.themeName` |
| `decoder.js` | loads `acc_decoder.wasm` and wraps its ABI |
| `decoder/` | Rust source of the wasm (`cargo build --release --target wasm32-unknown-unknown`) |
| `acc_decoder.wasm` | prebuilt decoder (committed so "Load unpacked" works without a build) |
| `build.sh` | rebuilds `acc_decoder.wasm` from `decoder/` |
| `test/decoder.test.mjs` | Node test for the wasm decoder (golden downlink/uplink frames + error paths) |

## Build and load

```
./extensions/devtools/build.sh          # after changing the pinned acc or fluxen's content/accrete crates
node extensions/devtools/test/decoder.test.mjs
```

Open `chrome://extensions`, enable Developer mode, choose **Load unpacked**, and pick
`extensions/devtools`. Open DevTools on any page, select the **Fluxen acc** panel. Frames sent
before the panel opens are already in the per-tab buffer (last 400).

## How a frame is decoded

- Text frame: `JSON.parse`; shown as a tree when it parses, as raw text otherwise.
- Binary frame: byte 0 is the acc version byte (`0x0a`). Anything else is reported as "not an acc
  frame" with the first byte and a hex preview — there is no magic number to sniff.
- A binary frame that starts with `0x0a` is decoded in AUTO mode: the action-list root first,
  then the uplink `Outflow` root (the panel knows the expected root by direction, and AUTO also
  copes with a directionless capture). The decoded JSON has the same shape as `stage decode`.
- `acc` itself carries no field names or schema; the wasm carries the schema, because it is the
  typed Rust decoder. There is no vocab file to ship or refresh.

The hook observes every WebSocket on the inspected tab (not just fluxen's `/channel`) and every
`fetch` whose body looks like a frame (binary first byte `0x0a` for acc, or JSON that parses to an
action list / `Outflow {dest, …}`); HTML/JS/CSS and boot config are skipped. This is how the
static/HTTP deployment decodes too: its GET frame blobs are text JSON action lists, and its POST
uplinks are acc binary requests with acc binary action-list responses — the panel marks them
`GET`/`POST` with `via: http …`. XHR uploads are file bytes, not frames, and are not captured.
The hook is page-side API interception (not a network-interface tap and not fluxen-internal): any
page code sending frames through `WebSocket` or `fetch` is seen. Nothing leaves the browser —
there is no network request and no storage. The UI follows DevTools' light/dark theme
(`chrome.devtools.panels.themeName`, polled) and falls back to `prefers-color-scheme` in a tab.
