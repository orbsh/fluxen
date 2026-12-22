# 0084 — Fluxen owns its protocol version; the connection agrees on it once

Status: **Accepted** (2026-12-22).

## Problem

A fluxen binary frame currently starts with one byte: `acc::VERSION`. That byte is the acc format's
frame version, but fluxen has been using it as its own action-protocol version. Every fluxen
action-schema change therefore had to bump acc upstream (ADR 0080 listed those bumps: v2
`SetData`, v3 `stamp`, v4 `Records`, …), even when acc's value model, schema grammar and
collection encoding did not change at all. The ownership is inverted: acc is an independent format
with its own framing contract; fluxen is a consumer with its own closed action vocabulary.

The byte is also paid per frame: every value carries the same connection-level fact. A frame's
protocol version does not vary from frame to frame, and carrying it per frame invites per-frame
version detection that does not belong in the codec.

## Decision

1. **acc keeps its version; fluxen owns its own.** `acc::VERSION` stays 10 and describes only the
   acc encoding. Fluxen defines `content::PROTOCOL_VERSION` (11 for the stamp-schema change; its
   own counter from here on). A fluxen action-schema change moves fluxen's counter, never acc's.
2. **No version byte in a fluxen frame.** A binary frame is only the acc encoding of the action
   list or `Outflow`; a JSON frame is only the JSON encoding. Version is connection state, not
   payload. `decode_auto` per frame retires: the connection fixes its codec (`?codec=acc|json`
   today), the page decodes with that codec, and no frame is sniffed for a format or version.
3. **The connection agrees on the version once.** When the socket opens, the client sends one
   tiny outer-protocol ping frame carrying the decimal protocol version as a short UTF-8 text
   message (e.g. `11`, two bytes; no JSON object and no `Outflow`). The server strips this frame
   before the business layer, checks the version, and closes the connection on a mismatch. The
   main server path answers from its own supported version; the framework never retries a
   mismatched handshake. The server-side reply (if any) is likewise outside the action list.
4. **`host.js` exposes the version through a handshake hook.** The wasm library exports
   `protocol_version()` (`content::PROTOCOL_VERSION`); `host.js` reads it from the wasm glue and
   passes it in the context of a `hooks.handshake` callback (the context also carries the
   connection facts the host needs). The built-in transport uses that context to send the ping
   frame; a custom transport can use the same context to perform its own handshake. The hook is
   invoked once per socket open, including reconnects.
5. **Static HTTP blobs need no version field.** Cached `.acc` bytes are content-addressed: a
   different protocol version produces different frame bytes and therefore a different hash. The
   `/_reflux/frame` 302 table and the blob mapping are server-owned; if a server serves several
   fluxen versions it maintains that mapping itself. No version marker is added to the cache
   metadata, path or response convention.
6. **Cleanup of the mistaken v11 landing.** Because the previous change forced an acc release for
   a fluxen-only change, the acc `v0.11.0` tag is withdrawn, `acc::VERSION` returns to 10 and the
   acc crate version returns to 0.10.3. Fluxen's published `v0.7.12` implementation is withdrawn
   and re-cut with this scheme; reflux's unpublished 0.6.8 follows.

## Consequences

- `acc` is untouched by fluxen action changes. Fluxen's binary frames are byte-for-byte the acc
  value encoding, with no prefix; all fluxen goldens lose their first byte and the devtools
  decoder no longer checks one.
- The first client→server frame on every connection is the short version ping; the server strips
  it before decoding actions. Reconnect sends it again. A wrong or missing handshake is a
  connection error, not a bad action.
- `host.js`/wasm gain the protocol-version export and `hooks.handshake` context; the transport
  hook receives the same version through the boot and does not guess it.
- Static cache hashes change; old blobs are simply never referenced again by the new server's
  redirect table. No cache migration is required.
- ADR 0080's per-frame version byte and per-frame `decode_auto` statements, and ADR 0083's
  `acc::VERSION` 10 → 11 statement, are superseded by this record.
