# 0001 — UI transport is WebSocket by default, with HTTP kept as an extension point

Status: **Accepted** (2026-09-12).

## Background

fluxen needs a channel between the UI and the server: the server pushes layout commands
(`content::Content`'s Create/Set/Join/Tmpl), the UI reports user events (`content::Outflow`). The
transport is abstracted as the `transport::Transport` trait (`emit` out, `on` in, at the byte-stream
level), and any implementation can plug in.

A user may want plain HTTP instead of WebSocket: map an event to a path and POST what the store
emits; the server→UI direction can take SSE continuously, or fetch the data from the backend when a
user action triggers it and put it back in Accrete form. A default implementation and its trade-offs
have to be decided.

## Decision

Implement WebSocket by default (the `transport-ws` crate); do not implement HTTP — keep only the
extension point at the trait level.

## Reasons

The downlink direction decides the trade-off. A server's pushes to the UI (Create sets the whole
layout, Set writes data, Join merges a list) are a continuous, two-way stream driven by server state
changes. Carrying that over HTTP leaves only two roads:

1. SSE downlink + POST uplink — two independent channels, which is to reassemble by hand the single
   full-duplex connection WebSocket already has, and to solve reconnection, message order and codec
   negotiation oneself (what one `?codec=` parameter on the ws upgrade handshake does in one go, HTTP
   splits across two endpoints and manages twice).
2. Pure polling / request-response — usable for read-model cases (a user action triggers, fetch the
   data once, turn it into Accrete and put it in the store), but unnatural for push-shaped commands:
   either realtime is lost, or it degenerates into long polling.

One WebSocket connection covers both directions, and codec negotiation and session semantics (the
sender of `Message<T>`) all hold inside one channel. That is why it is the default.

HTTP's correct place is the "read-model extension point": request/response fetches (POST an event → a
JSON reply → turn it into Accrete and into the store) need no persistent connection, and HTTP is then
simpler. The `Transport` trait's byte-stream-level abstraction (`on` returns a stream) lets an SSE
implementation hang off it, but that implementation waits for a real need.

## Consequences

- `transport-ws` is a default dependency of both UI crates; swapping transport means replacing the
  `Rc<dyn Transport>` implementation at the assembly point (`mount()` / `STATUS`).
- When an SSE/HTTP implementation lands later, the uplink path mapping and the downlink SSE frame
  assembly are its own to carry; the trait does not change.
- Under wasm's single-thread constraint, `Transport`'s methods do not require `Send` (`emit` returns
  a boxed future, `on` returns a `LocalBoxStream`).