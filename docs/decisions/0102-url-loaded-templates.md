# 0102 — URL-loaded template definitions before the first frame

Status: **Accepted** (2026-12-24). Closes the URL-loaded templates item in ADR 0098's open list.

## Context

Templates are registered by `tmpl` actions (ADR 0037/0080/0083), which means a page that wants a
shared template definition must first receive a frame carrying it. A page may want to reuse a
template file across pages (or hold the definitions in an authored file), loaded before the
producer's first page frame arrives. Loading it in page JS would duplicate registration logic and
could race the transport; CSS is not part of a template and stays in the stylesheets (ADR 0098).

## Decision

1. **`mountFluxen(target, options)` takes `templates: URL | URL[]`.** Each URL is fetched and parsed
   as JSON while the mount is still being prepared, before the transport session exists. Accepted
   responses are one template definition `{name, params?, data}`, an array of definitions, or
   `{templates: [...]}`. Definitions are appended in URL order and then file order; later
   definitions replace an earlier one with the same name, the same last-writer rule the `tmpl`
   action has. An HTTP error, non-JSON body or definition without `name`/`data` rejects the mount
   loudly (no page is mounted).

2. **The renderer's raw `mount(element, options)` accepts `templates` as already-loaded
   definitions.** The boot stays synchronous; it does not fetch URLs. `Opts.templates` is a list
   of `InfluxTmpl` definitions (the same shape as a `tmpl` action's payload), so a host with its
   own loader can pass the same data, and `host.js` owns the network/session layer (ADR 0040/0045).

3. **Validation is a mount error, not a warning.** `Boot::resolve` checks every node definition
   with the same `Templates::register` used at `tmpl` time before `mount_to` runs; a bad node tree
   makes `mount` reject with the definition's name. Op-template bodies are stored as given
   (ADR 0083) and fail only when an instance expands, matching `tmpl`. No half-mounted page is
   left behind.

4. **Registration happens before any frame is consumed.** `Ctx::register_template` is the single
   path shared by a `tmpl` action and preloaded definitions. `boot` calls it immediately after
   `Ctx::new` and before the host seams/reactive frame consumer can run. A frame pushed
   synchronously from `transport.subscribe` already sees a template loaded from the URL.

5. **No wire or CSS change.** The template files are node/op data only; CSS stays in the
   stylesheets. `templates` is a mount option (host layer), not an action or protocol field, so
   `PROTOCOL_VERSION` does not move.

### Rejected alternatives

- **Fetch templates in the page and send `tmpl` frames first.** Every page repeats the ordering
  problem and can still race the first page frame; the option belongs to the mount, which already
  owns the moment before frames flow.
- **Fetch URLs inside the wasm `mount`.** The raw mount is synchronous and network I/O belongs to
  the host session layer; putting fetch there would force an async entry point on every raw host.
- **Put CSS in the template file or inject a stylesheet.** ADR 0098 keeps CSS in the stylesheet;
  a template is data and layout only.
- **Accept YAML template files.** The action wire is JSON already; a second parser at the mount
  boundary adds a format to maintain for authored files without a consumer requirement.
- **Treat a failed template fetch as a warning with an empty template table.** A missing URL is a
  configuration mistake; silently mounting without the definitions turns it into a later blank
  render with no cause.

## Consequences

- A page can write `mountFluxen(el, {templates: "/templates/chat.json", ...})` (or a list) and
  have definitions registered before the first frame; missing/bad files fail at mount with the URL
  or template name in the error.
- Raw hosts can pass the same definitions through `mount` if they own fetching; `#{fluxen}`
  automatic start has no option channel and stays template-free until it receives `tmpl` frames.
- The first browser probe mounts with a frame pushed synchronously in `transport.subscribe`,
  renders the URL-defined `stamp`, loads a second URL whose `hello` overrides the first, and
  rejects a missing URL without mounting; Node/Rust settings tests cover option parsing,
  node-template validation and op-template acceptance.
