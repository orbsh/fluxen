# 0014 — Layer portal

Status: **Accepted** (2026-10-10, implemented after user confirmation). **The two node types `layer`/`portal` are folded into `panel`** (ADR 0030: the two axes of four cells); what follows is written against the final `source`/`sink`.

## Context

ADR 0013 grew `overlay`/`dismiss` on Float for a login modal, but the scrim was still **declared inside the message row**: in the DOM it hangs inside the bubble subtree and escapes only through `position: fixed`, so a transform / filter / contain anywhere in the ancestry traps it; and the mismatch is essential — the button opening the modal lives in one message while the scrim belongs to the application shell. User, 2026-10-10: "the modal backdrop really does exceed the current component's scope", "you could consider a transport component like vue's, mount a global scrim layer with a slot (roughly like case, plus some control logic), and show/hide it through a Local variable".

## The decision

**Rendering position is separated from content: the application explicitly declares a full-screen `layer` as the mount point, and `portal` renders its children into it; visibility is decided by the layer's payload slot (empty = not shown).**

1. **wire**: two new variants, omit them and the old behaviour stands (no impact when unused), the schema follows automatically.
   - `layer`: `{ id, attrs: { class?, selector?, dismiss? }, source: { slot, scope?: local }, children }`. `attrs` keeps only `dismiss`; the scrim (fills the viewport, blurs the background, blocks what is behind) is the layer's default form, not a switch.
   - `portal`: `{ attrs: { to: <selector> }, children }`. It owns the rendering position and nothing else — it does not touch visibility, does not touch the scrim.
2. **The mount point is declared explicitly** (user's choice, 2026-10-10): the application writes the layer into the skeleton (usually at the root, a sibling of pages), and portals point at it with `to`. The renderer adds no "fixed logic" and holds ADR 0007's position (zero fixed rendering logic in the core). When the target element does not exist the portal does not render + warns (fail-loud); the layout re-resolves the target on every change — the mount point may appear after the portal.
3. **Visibility = is the payload empty** (reusing ADR 0012's "empty is absent"): slot empty → the layer is not shown and takes no space; not empty → fills the viewport + scrim, content = children. No new boolean switch; "clearing the slot = closing" comes free.
4. **Geometry inline, scrim through CSS**: the geometry (`position: fixed; inset: 0; height: 100vh; z-index`) is inlined on the layer host (the same display inlining as ADR 0012; on this machine's headless chromium the height of `fixed` + `inset: 0` does not expand, see PLAN §16); blur/tint go through `.layer::before` in `trait.css` (the utilities layer — it is core semantics, not the custom.css layer; the layering-order defect was fixed on 2026-10-10, PLAN §19), and the CSS path really works now.
5. **dismiss is this page's transient state**: clicking the layer itself (`e.target === e.currentTarget`, i.e. the blurred area rather than the modal content) **clears the bound slot** — shown or not was already one rule, "is the slot empty", so clearing closes it and no second masking state is invented; with the slot empty the next write is necessarily a new value, so "same value is not written" (ADR 0011) does not block a reopen by mistake. It writes the `vals`/`data` tables only, never the wire protocol. Hence dismiss needs a slot binding: a layer with an inline default has no slot to clear, so it only warns. The equality logic moved over from float.rs.
6. **A page change does not take the modal with it**: the layer is a sibling of pages, so switching page does not destroy it — exactly what "hanging in the message row" could not give (today a page change loses it).

## Consequences

- Float's `overlay`/`dismiss` are **withdrawn** (user, 2026-10-10: "withdraw"); ADR 0013 is marked superseded by this ADR. The login example (`examples/yaml/17.login.yaml`) becomes a layer as mount point + a trigger row writing the slot open (the input's Enter — a button recognises only `kind: submit` and does no ordinary glow), with the modal content written in the trigger row and carried into the layer by a portal — that example covers the teleport head-on (nothing renders in place, the content lands in the layer), so no separate portal example is opened; for the measurement see docs/PLAN.md §20 item ④.
- The content has two spellings, either one: write it directly in the layer's children (the thinnest), or write it near the trigger and teleport it with a portal (when content and trigger are coupled, as in the login example).
- Both shapes (with and without the new fields) pass a round trip through the real codec — the wire is the contract. The gate is docs/PLAN.md §20.