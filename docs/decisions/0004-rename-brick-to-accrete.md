# 0004 — Rename `brick` to `accrete`

Status: **Accepted** (2026-09-26).
Repo: fluxen

## Background

`brick` was named at project start mainly for alphabetical order (a leading b pins it to the top of the crates tree), not for meaning.
The review found the metaphor and the thing misaligned: a brick assumes it stays put once placed and composes without limit; what this crate actually means is a closed vocabulary + pure data + streaming accumulated updates (Concat/Replace/Delete, tokens
following frames into the same row). The sorting motive was given up on purpose, which left the name with only its semantic reading — and the rename with only gains.

Candidates walked: glyph (closed vocabulary / mutable data pair, but no accumulation over time), splat (Gaussian splatting,
clone/split/prune is isomorphic to merge semantics, register too jokey), blob (overlapping into a graph pair, but
"binary large object" owns the mindshare in storage circles), mosaic+tile two layers (accumulation and composition pair,
but Mosaic names the whole and not the element, and tile is too generic), acre (the shortest spelling of accretion).

## Decision

The name is `accrete` (verb: to grow by accretion — matter gathering under gravity).

Reason: it is the only candidate that puts "keeps accumulating updates" in the leading position; every other name needs documentation
to make up the difference. It also divides the worldview cleanly with the project name fluxen: fluxen handles the field (flux = flow, the mechanism),
accrete handles the growth of matter (accretion, the result) — two words on one axis each, cause and effect rather than
synonyms (mechanism words such as field/induction/polar repeat fluxen and were all excluded).

Known costs (accepted):
- It looks like concrete (a high-frequency word in the Rust community) — discussions of "a concrete type" in our documents need to be
  told apart by context; the crate's own meaning (a UI element set) does not actually overlap.
- A verb used as a collective noun has a grammatical rough edge — `parse_kdl_to_accretes` reads awkwardly in the plural; the
  function name keeps that shape, accepted.
- The bare name `accrete` on crates.io is taken by a planet-generation library — workspace path dependencies do not care;
  if it is ever published, the name is `fluxen-accrete`.

## Consequences

- Mechanical rename across the repo: crate directories (brick→accrete, brick_macro→accrete_macro),
  types (Brick/Accrete, BrickOps→AccreteOps, ClassifyBrick→ClassifyAccrete),
  the attribute macro (#[ui_brick]→#[ui_acrete]), functions (render_brick→render_accrete and so on).
- Zero change to the wire format: node type values (`text`/`frame`/`tiles`…) carry no crate name, serde tags stay put,
  so the rename is non-breaking.
- The CSS colour name firebrick stays (the word contains the old name; protected explicitly during the rename).
- Crate-name references in the historical ADRs (0001/0002/0003) and in the README are brought in line as accrete
  (the standing "greps stay truthful" rule: an ADR's status and background prose is not rewritten, references to code
  identifiers are); the wiki's fluxora document domain (flex-ui.md and others) describes the fluxora-era design and is
  updated separately.