# 0023 — The uplink target is `dest`; `event` no longer appears on the UI side

Status: **Accepted** (2026-10-29, by the user's ruling).

## Background

An uplink frame used to be `Outflow { event, id?, data }`, and the word `event` had four referents
in one system:

1. **DOM events** — the page itself is full of `event` (`addEventListener`, `event.target`);
2. **the back end's events** — aura's event/stream, prism's `{ev, args}`;
3. **the channel's frame class** — ADR 0003's `ev` (already gone to the host with the envelope);
4. **the uplink landing** — which place on the back end the page delivers this interaction to.

The user's ruling, 2026-10-29: "The name `event` should not appear on the UI side any more — the
back end (Aura, say) has events of its own, and if the data coming from the front end also carries
`event` it gets muddled, and the HTML itself has `event` too."

A second ruling the same day rejected "one word for both directions": "The relation between the
uplink and the downlink, the shape of the data included, is asymmetric; they really should not
share a name." The downlink writes to a place in the page (`slot`, ADR 0022); the uplink calls a
handler on the back end, and its shape differs too (the `{…, id?, data}` wrapper vs each op's own
fields). Asymmetric, so they should not converge on one word.

## The decision

**The uplink landing is `dest` (destination).**

1. `content::Outflow { dest, id?, data }` — one uplink frame = a delivery to a target on the host.
2. `accrete::Sink { dest }` — a control's uplink target (after ADR 0039 read and write are
   separate types, and `dest` sits on `Sink`).
3. The same mould as `bind`'s grammar at the time: `kind` says "what name this string is",
   `{kind: field, field: …}`, `{kind: source, source: …}`, so `{kind: dest, dest: …}` is not a new
   form.
4. The "separate name" inside `inject` / `local` is `name?` (default = the slot name): there
   `slot` is already the channel, and one object cannot hold two `slot`s.
5. `event` retires from the UI side entirely: not in a frame, not in `ctx.emit`'s branch names.

## Why `dest` and not something else

- It holds exactly one meaning: **where the thing sent out lands**. Parallel to `slot` (a place in
  the page), not overlapping it.
- Four letters, the same length as `slot` and `kind`, so the frame's field column stays aligned.
- Rejected: `intent` (not a word this field uses, and a self-invented rename nobody had
  confirmed), `request`/`req` (implies a receipt; our uplink promises no answer), `command`
  (notifications like `name.change` are not commands), `topic` (subscription semantics, and
  `bind` had no subscription then either), `func`/`call` (describes "call what", less apt than
  "send where"), `addr` (reads more like a memory/socket address), `sink` (pairs prettily with
  `kind: source`, but `local` sitting in between breaks the symmetry), `path` (collides with
  `Local.path`), `hook` (reflux's `app.hooks` is taken by page hooks), `name` (`name?` already
  rides on it).

## Consequences

- In a frame the back end reads, `dest` is the dispatch target, and it does not share a name with
  its own domain events (aura's event).
- Breaking change, no alias: layouts with `kind: event`/`kind: uplink` and uplink frames with
  `{"event": …}`/`{"slot": …}` all stop working (no `dest` means a required field is missing, a
  decode error).
- reflux's registry is renamed along with it: `app.dests`, `reflux/dests.py`, the CLI
  `reflux dests` — what it collects IS the uplink's `dest`. The naming precedent is `app.routes` (a
  table indexed by key), not `app.uplinks` (that word names the class of frame).
