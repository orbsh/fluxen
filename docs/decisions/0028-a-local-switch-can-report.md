# 0028 — A local switch can report

Status: **Accepted** (2026-11-18).

## Background

Navigation is a `picker`: the options are the islands' names, a click writes the local value slot
`page`, and `tiles` subscribes to the same slot to switch the page. Nothing leaves the network on the
way — fast, and nobody is waited on.

But the venue therefore never learns which island the person walked to. And "call only the island
being looked at" (lazy connect) needs a trigger: without one, laziness has no entrance and can only
degrade to "call every island" or "the island that was there at page load".

Two roads lie here:

```
A  keep the local switch entirely, drop laziness    delete island uplink + LastIsland + single-island connect
B  keep laziness, report once on click             one more beside the local switch; the venue notes it and calls that booth
```

B. The reason is not saved traffic but that **"which island was last" has to be remembered by the
venue**: a purely local switch naturally cannot cross devices, and this is the same person on two
machines doing the same thing. Laziness itself saves N-1 booths' connect and drawing, which is no
small thing.

## Decision

`Sink` gains one optional field:

```json
{"dest": "page", "scope": "local", "report": "island"}
```

This exit therefore says: **this click produces two events** — one lands in the local slot (the page
switches at once), one goes to the venue (under the event name `report` gives). Both events come from
one interaction, and which goes first needs no convention; both carry this click's value, and each
destination disposes of it: the local slot wraps it into an `Outflow` per ADR 0010 and stores it, the
remote side takes the value as the event's `data`.

The event name comes from the frame — the framework does not know the word "island", only "who else
this interaction should tell".

**It sits on `local`, not on a new node or a new `kind`.** Local and remote are two destinations of
one click, belonging to one binding; another `kind` would suggest the two could be chosen apart,
whereas the remote event only has meaning once "the local one has already changed".

So the declaration space has three states, and a frame may pick any one of them:

    local only          the click changes only the local value, nothing leaves the network (the normal page switch)
    local + report      the click changes the local value and sends one remote event too (walking into an island for the first time)
    dest                the click sends only the remote event, locally nothing moves (the existing shape, ADR 0023)

`report` is optional: without it the behaviour is not one character different from before — these are
two densities of one binding, not two features.

## Consequences

- A frame can declare "local switch + report", and the venue side needs no new downlink channel.
- prism's `island` uplink handler accepts two payloads: a bare value (the renderer) and `{booth: ...}`
  (programs).
- Lazy connect has its trigger, and ADR-0019's "switching never leaves the network" becomes "the first
  visit to an island leaves it once, afterwards it does not".