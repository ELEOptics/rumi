# ADR-0023: Triplet optical faces are tagged with phos-core interface indices

Status: accepted
Date: 2026-10-12

Plan: #453 (Lens assembly run), milestone M1, outcome O5. Accepted by the user on #454 (the `rename` option).
Builds on ADR-0011 (an existing expected value changes only with an ADR) and ADR-0022 (the triplet fixture).

## Context

`CONVENTIONS.md` says optical surfaces are tagged `opt:<surface_id>` where `surface_id` "matches the phos-core
surface id". The triplet fixture numbered its six optical faces `opt:1` to `opt:6` along +Z, while phos-core's
Cooke triplet (`models/src/example/cooke_triplet.rs`) numbers its interfaces from 0: the first lens surface is
interface 0 and the aperture stop is set on interface 2 (`set_aperture_stop(config, 0, 2)`). Interfaces 0 to 5 are
the lens surfaces; interface 6 is the image plane. The two numberings differ by one, so a consumer matching tags
to interfaces would be off by one on every face.

## Decision

The triplet's optical faces are tagged `opt:<phos-core interface index>`, 0-based: `opt:0` to `opt:5` along +Z.
Interface 6, the image plane, is not a face of the triplet and is untagged; no `opt:6` exists. `CONVENTIONS.md`'s
"phos-core surface id" is read as this 0-based interface index; its text is not edited here (it is Core and the
reading needs no new wording).

ADR-0022's area table and the `11-quirks.md` facet-sag entry (#424) were measured under the old names and keep
them (an accepted ADR and an append-only file are not rewritten). Wherever they say `opt:k`, the face is now
`opt:k-1`: ADR-0022's `opt:1` to `opt:6` are `opt:0` to `opt:5`. `11-quirks.md` carries one appended line saying so.

## Consequences

- Tags match phos-core's interface indices with no offset to remember.
- ADR-0022's table and the #424 quirk read one lower than today's names; this ADR is the map.
- Revisit if phos-core renumbers its interfaces: the tags follow its indices, so the fixture, its faces file and
  the test's expected tags change with it.
