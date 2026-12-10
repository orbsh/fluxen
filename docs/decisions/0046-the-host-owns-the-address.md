# 0046 — The host owns the address

Status: **Accepted**. `lib.rs` follows it: boot only assembles the address parameters the host hands in and no longer reads the query string of `document.location`; `host` and `protocol` remain the source of defaults for address assembly — `settings::ws_url`'s `secure` derives wss from `protocol` — which is not a configuration source. The single gate test in `settings.rs` was rewritten and passes, `cargo test -p ui_leptos` green. On the automatic path `data-codec` is still written by the page's own snippet (ADR 0045 §2).

## Problem

The boot in `crates/ui_leptos` reads `?token=` and `?codec=` from `document.location` (`query_of`,
`lib.rs:187`), and merges them "opts first, address as fallback" (`settings.rs:56`, `:89`). Neither
conclusion holds:

- It put **the host's policy** inside the renderer: where the token comes from (the address, storage, or the server injecting it into the page when it issues one) and which codec to use are an agreement between the host and its server, on which the renderer has no opinion to offer;
- It shipped **half an implementation**: it read the token but never wrote one back and did not know `ui:token` (`transport-ws` has no storage code), so "a refresh is still the same device" looked like the renderer's business while nobody did it.

## The decision

Boot takes only `mount(el, opts)`:

- `codec` and `token` come from the host explicitly; the defaults stay `cbor` / no token;
- new `query: Record<string, string>`: the host hands in the parameters to carry on the WS address (the ones beyond `path`), and boot only concatenates and escapes, interpreting no key name;
- reading the query string is removed outright (`query_of` deleted); `host` and `protocol` still take location as the default for address assembly (the assembly itself is the pure function `settings::ws_url`). The query string of the page address is the host's fact from now on.

## What it costs

- The host has to write those few lines itself (read the address/storage → pass the parameters). reflux already has that layer (`www/static/reflux.js`); prism's deployment page needs it added — it never had it, so this is not a new burden, only an implicit dependency made explicit.
- Compatibility: `?token=` no longer works in the address. The release notes must say so and give a version window.

## Why not "the renderer manages storage too"

Storage is the host's session policy (localStorage, cookie, memory, none). The moment the renderer touches it, it must answer expiry, multiple tabs, cross-origin — questions it has no context to answer. **The renderer provides the opening, the host provides the opinion** — the same line as ADR-0040 (the transport is one runtime hook) and ADR-0045 (the page boots us by calling mount).