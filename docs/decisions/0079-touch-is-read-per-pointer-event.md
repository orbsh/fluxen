# 0079 — Touch is read from each pointer event, not detected by the host at boot

Status: **Accepted** (2026-12-18).

## Context

After ADR 0078 introduced the shared pointer gesture layer, a question arose: the drag sources call `gesture::is_touch(&ev)`, so should the host decide once whether the page is on a touch device and pass that as a mount option instead? The intent is to avoid a per-event check and to let `host.js` own the decision. The alternative needs a device-level signal — `(pointer: coarse)`, `navigator.maxTouchPoints`, `'ontouchstart' in window` or a user-agent string — chosen when the page mounts.

## Decision

Touch is a property of the event, not of the device or the page session. `gesture::is_touch` reads `PointerEvent.pointerType == "touch"` once at `pointerdown`; the result is stored in `PressDrag.touch`, and every later step of that press (slop rule, long-press threshold, `touchmove` suppression, ghost lift) reads the stored flag. Frame and tree call it only when creating the press; the drag-start branch reuses `PressDrag.touch` for the ghost. Pen is deliberately not treated as touch: it has hover and fine precision, so it follows the mouse rule.

The host does not detect touch and gets no such option on `mount`. `crates/ui_leptos/host.js` is the wasm mount and upload-adapter module (ADR 0074); input recognition belongs to the renderer. `mount` also validates options strictly (`deny_unknown_fields`), so a host-provided `isTouch` would become a second, unverified source of truth that every host would have to populate and keep in sync with the browser's real events.

Device-level detection is inaccurate where it matters. `(pointer: coarse)` describes the primary pointer, `maxTouchPoints` is positive on touchscreen laptops, and `'ontouchstart'` is present on devices with a touchscreen even while a mouse is in use. On a hybrid device (touchscreen laptop, tablet with trackpad, phone with Bluetooth mouse) a boot-time flag makes the whole session use one input rule while the user switches between finger and mouse. `pointerType` changes per event and gets every one of those interactions right without any configuration. The `@media (pointer: coarse)` block in `trait.css` is a separate concern — hit-target sizing for the primary pointer, evaluated by CSS — while gesture recognition stays on the event's pointer type; `any-pointer: coarse` is available if hybrid hit sizes are wanted later.

Addons follow the same rule within their own input handling: `forcegraph` checks `event.pointer_type() == "touch"` to track fingers and enable two-finger pan/zoom; `3dbrowser` does not need the type check at all because it distinguishes by pointer count (one pointer orbits, two pan/pinch) and keeps the mouse right button separate.

## Consequences

- No new `mount` option, no host-side capability probing, and no state that can disagree with the event stream. Hybrid devices work per interaction.
- The check is one string comparison per pointer press, not per move; the cost is negligible and the decision is the browser's authoritative one.
- Tests drive touch through CDP's touch emulation (which emits `PointerEvent.pointerType == "touch"` and turns on `(pointer: coarse)`); there is no separate touch test path in fluxen to keep in sync.
- If a host ever synthesizes pointer events whose `pointerType` does not match the real input (remote streaming, replay), the clean override is an explicit input-mode declaration at that adapter boundary, not a device-detection guess. No such option exists today.
