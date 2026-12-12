# 0044 — A socket that says it is alive, and what to do when it does not

Status: **Accepted** (2026-11-25, revised 2026-12-09). The transport keeps a dead window and a retry
schedule; it no longer asks anything on the wire (§2). The ordering rule in §4 is the part to read before
changing either side's numbers.

---

## 1. The problem: a page cannot tell "idle" from "gone"

Three failures, one shape:

- A laptop sleeps with the page open. On wake the WebSocket is half-open: the browser has not noticed, no
  `close` event has fired, and every uplink lands in the void.
- A NAT or a proxy drops the mapping. Same thing, slower: the socket stays "open" for minutes.
- A dev restarts the server. The page keeps rendering a live-looking page that will never be updated again,
  and the only way out is a manual refresh.

The server side already has answers (`reflux` pings at 10 s and reclaims devices silent for 30 s), but a
client cannot see any of that: **a browser cannot send a WebSocket `ping` from JS or wasm**, and the pong is
answered by the network stack, not by the page. `gloo`'s `WebSocket` exposes `open` / `message` / `close` /
`error` and nothing else. So the client's knowledge of its own link is exhausted the moment the connection
opens — a page that stops receiving cannot say that it stopped, and no local machinery can make it.

## 2. Decision: a window and a schedule, and no question

What the built-in `LiveWs` keeps:

- **A dead window.** Silence past `dead_ms` means the link is gone: the client closes the socket *itself*
  rather than waiting for `close`, because a half-open connection will not produce one. The window is a number
  the page states about **its own traffic** — a page whose producer pushes on change is silent whenever nothing
  changed, so a window cannot be a default the framework picks. Absent means no window at all.
- **A retry schedule**: 500 ms doubling to a 10 s cap, jittered downward by up to 20 % so a fleet recovering
  from one restart does not knock in lockstep. The first retry is fast enough to feel automatic (a dev
  restarts the server); the cap is the longest a page should take to notice the server is back, because a
  minute of waiting is polite to a server that is down and rude to a reader whose server came back ten seconds
  ago.
- **A bounded outbox**: uplinks written while the socket is down are queued and flushed on open, at most 256
  frames — a page that was offline for a minute must not replay a minute of typing into a fresh session.

What it does not keep, and why: **no probe.** Until 2026-12-09 this transport asked "are you there" by
sending an uplink whose `dest` was `__ping__`, answered by the host with `__pong__`. That put two names into a
vocabulary that exists to carry the producer's events, and every host had to know them — `stage` grew an
answer branch, the decode paths grew a filter, and `content` exported the two constants with an
`is_transport_frame` scan. Liveness is not a wire concern of this framework: the conversation on that socket
belongs to the host, so a page that needs proof of life says so **in its own event**, and its host answers with
its own event, in its own namespace (reflux says `reflux:hello`, prism says `location` — docs/why-not-json-render.md §5). The
framework exports no such name and filters none.

The whole policy is one object in the mount options — `mount(el, { policy: … })`, ADR 0045 — not one knob per
place, because these numbers are one decision:

```js
await mount(el, { policy: { dead: 10000,
                            retry: { base: 500, max: 10000, jitter: 20 } } });
await mount(el, { policy: { retry: false } });      // one connection, then `closed`
```

`dead` is the silence that counts as gone (`0`, the default, keeps no window), `retry` a switch or a schedule.
Absent means the defaults above; unknown keys and unparseable JSON are **mount errors that name themselves** —
a page quietly running a different policy than its code says is the failure this section exists to prevent. A
page with retry off is a single-session page, and the transport says `closed` instead of pretending it is about
to come back.

## 3. Who retries

Retry belongs to whoever owns the socket, and there are exactly two owners:

- **Hook mode** (`window.fluxenTransport`, ADR 0040): the host wrote the transport, so the host retries. The boot
  does not wrap a hook in our backoff loop — it cannot know whether the hook's `emit` is a socket, an SSE
  stream, or a queue.
- **Default mode**: `LiveWs` owns the socket, so `LiveWs` retries. This is why ADR 0040 §3's "the framework
  never retries" still holds: the `Transport` trait has no retry, and `Ctx` has no retry; the retry is in the
  transport implementation, one layer below the framework and invisible to it.

The framework's contract is unchanged either way: a closed transport means a page that stays and a connection
that does not. What the page *renders* is the host's business — both hosts re-send on connect.

## 4. The server's own ping, and the order of giving up

The server's **protocol-level ping** (a WebSocket control frame) is unaffected and stays the server's: the
browser answers it in the network stack, so a page whose main thread is busy for seconds is still considered
alive by the server, which no page-level code could achieve. The client no longer has a matching application
question of its own; it only has a window.

Two clocks judging one link can still disagree in a way that produces duplicates, so the ordering rule stands
and is now the only thing to get right:

- If the server gives up **first**, it reclaims a device whose page is about to reconnect, and the page has no
  way to know: it sits on a socket the server considered dead.
- If the client gives up **first by a wide margin**, the server holds the abandoned device for the whole
  window, and after the reconnect there are two devices for one page — duplicated sends, duplicated state.

So: **the client gives up first, and the server's window is a few client windows long.** Today that is client
10 s dead (when a page declares a window at all) vs server 30 s dead / 10 s ping
(`reflux.app.App(heartbeat=10.0, dead_after=30.0)`). The server refreshes `last_seen` on any byte, which now
means the page's own traffic — its `hello`, its events — rather than a heartbeat the framework sent on the
page's behalf.

## 5. What it costs

- Nothing per idle window: no frame, no answer, no branch in either server for a probe that never comes.
- A page that wants to notice a dead link must say so itself — that is one event it writes, one handler its
  host registers, and the honest owner of the question.
- A page with no dead window can sit on a half-open socket until the browser reports `close`. That is the
  trade: a framework cannot both refuse to invent an event and promise to notice silence.
- A page-level global for tests: `window.__fluxenConn = {state, attempts, framesIn, framesOut, dropped,
  lastInbound}` (`lastInbound` is absolute, so a reader computes the silence against its own clock). Not API —
  it is how a browser test can see the socket's own opinion.

## 6. What this is not

- **Not a resync protocol.** The page keeps what it has; the host re-sends what the page needs on connect. A
  framework that replayed state would have to keep the state.
- **Not a heartbeat.** The framework owns neither end of a liveness conversation: the server pings at the
  protocol layer, the page speaks its own words at the application layer, and nothing in between is named.
