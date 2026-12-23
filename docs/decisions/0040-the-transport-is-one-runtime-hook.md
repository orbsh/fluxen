# 0040 — The transport is one runtime hook, not a second artifact

Status: **Accepted** (2026-11-25; revised 2026-12-22 — the built-in transport is gone). Implemented:
`crates/ui_leptos/src/hook.rs` (the read-and-wrap, with missing/malformed as a mount error) and
`crates/ui_leptos/host.js`'s `sessionTransport` (the default JS socket, with the retry that §3 hands to
whoever owns it — see ADR 0044).

---

## 1. The problem: a host that needs a transport we do not ship

`Transport` is two methods (`emit`, `on`) over raw bytes. But the only way to use
something other than our WebSocket is to write a **Rust** boot: implement the trait and copy `mount()`'s assembly
(the renderer's boot: reading its settings, the codec, `Ctx::new`, `mount_to`, the uplink handle) — 169 lines, every host, every time.

The transports people actually ask for are the ones a browser `WebSocket` cannot express: POST + SSE, a socket
shared with the rest of the page, auth headers, retry and backoff policies the host already owns, an existing
client library, HTTP/3. Every one of those lives naturally in the host's **JavaScript**.

So the question: how does a JS host take over the transport without forking the boot?

## 2. The tempting wrong answer: a second artifact

Compile `ui-core` into a "core wasm" that exports a `#[wasm_bindgen]` surface and let JS boot it. Rejected, for
four reasons that all outlive the first release:

- **It does not actually move the boot out of Rust.** `Ctx::new` must run inside the Leptos executor (`mount_to`'s
  closure; calling it earlier panics with "before a global executor was initialized"). So the exported entry point
  *is* a boot: it creates the reactive root, mounts it, publishes the page handle. JS would own the transport, not
  the boot — the same thing the hook gives, plus an ABI.
- **An ABI is a version contract.** Every core change that touches the exported surface (or the byte-passing shape)
  breaks every JS boot written against it, and the two artifacts have to be released in step.
- **The codec would have two homes.** `content::codec` encodes and decodes in Rust; a JS boot either receives the
  exported codec (another ABI) or reimplements it (two implementations of one wire, drifting).
- **Two artifacts, two test matrices.** The same source built twice, the same gates run twice, two release flows —
  and the artifact is not small: the whole bundle is 2.86 MB of wasm today, and the boot is only 185 lines of it,
  so the second artifact is the second 2.86 MB.

And the only thing a second artifact buys over the hook is third-party boot writers — a consumer nobody has.

## 3. Decision: one required hook, read once, before mount

The artifact stays one. The boot looks for the hook in `options.transport`, then in a global before it builds
anything:

```
window.fluxenTransport = {
  emit(bytes: Uint8Array): void        // one uplink frame, already encoded
  subscribe(push: (bytes: Uint8Array) => void): void   // the boot hands you the sink; you push every downlink frame
}
```

Present → the boot wraps it as a `Transport` and mounts. Missing or malformed → mount error. Since 2026-12-22
there is no built-in transport to fall back to: the `transport-ws` crate, `LiveWs` and the `TransportConfig`
in the boot are deleted; the JS session in `fluxen-host.js` (`mountFluxen` → `sessionTransport`) is the default
host's implementation of this hook (WS, reconnect, dead window, policy).

Rules, all of them deliberate:

- **Read once, at mount.** The transport is chosen before `Ctx::new`, because `Ctx::new` consumes it. There is no
  "swap the transport later": replacing a transport under a live reactive root means replaying state we do not keep.
- **Bytestream only.** The hook moves bytes. `ActiveCodec` still lives in Rust and still comes from
  `mount(el, {codec})` / `?codec=` (default `acc`); the boot encodes uplink and decodes downlink. A hook that also
  chose the codec would make "wrong bytes, blank page" the default failure.
- **Missing or malformed is a mount error**, named in the console. Fluxen opens no socket of its own, so there is
  no fallback to hide behind.
- **No reconnect inside the framework.** The framework retries nothing: `Transport` has no retry and `Ctx` has
  none. Retry belongs to whoever owns the socket — the host's transport (ADR 0044); the default host's
  `sessionTransport` implements the schedule. What the framework does on a closed transport is what it does on a
  closed socket: the page stays, the connection does not.
- **The uplink handle comes back from `mount()` whoever carries the bytes.** Page code does not know which
  transport is running; the handle is the same leg into `Ctx::send`.

## 3.1 What happened to the default path

Through 2026-12-22 the default path was a Rust socket inside the boot (`LiveWs`): a dead window the page
declares, reconnection with backoff, no probe (ADR 0044 §2). Revision: that socket was deleted together with
`transport-ws` — the renderer has no socket. The default host's socket lives in `fluxen-host.js`'s
`sessionTransport` (same dead window, same backoff, same 256-frame backlog, same `policy` object on
`mountFluxen`), handed to the boot as the `transport` hook. ADR 0044's numbers moved with it.

## 4. What it costs

- **One crossing per frame each way.** Downlink: JS → wasm. Uplink: wasm → JS. Every host uses the hook now:
  there is no stock path, and that is the price of the renderer not owning a socket.
- **A public contract.** `window.fluxenTransport` is documented API with a test, and the field is read in the
  boot, which is a place that used to be entirely ours.
- **The gates run against real transports.** The default host's `sessionTransport` is the harness's transport;
  a tiny in-page loopback covers the hook path.

## 5. What this is not

- **Not "bring your own server".** The host still speaks this document's wire: the same action list down, the same
  `Outflow` up. The hook changes who carries the bytes, not what they mean.
- **Not a retry/backoff framework.** See §3.
- **A change for every host (2026-12-22).** Prism and reflux used to mount the stock boot with no hook; with the
  built-in socket gone both supply one — reflux through its own socket transport, prism through its own session,
  the default host through `fluxen-host.js`'s `sessionTransport`.
- **Not the "core + own boot" row.** That row is a host that links `ui-core` and writes its own boot in Rust; this is
  a host that keeps our boot and supplies only the transport hook. Two rows — the table in `external-integration`
  names both.