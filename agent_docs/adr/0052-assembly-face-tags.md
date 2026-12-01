# ADR-0052: In an assembly an untagged face is `brep:<k>:<i>`

Status: accepted
Date: 2026-11-30

Plan: [#2470] (volume mesher), milestone M2, work item [#2484]. Extends ADR-0032; does not supersede it.

## Context

ADR-0032 tags an untagged B-rep face `brep:<i>`, `i` being `FaceId::index()` in the one `Brep` that was meshed. It is
silent on several `Brep`s. In an assembly (`triplet.step`: barrel and three lenses) every solid has a `brep:0`, so the
tags collide, and a mesh face tag must name one face. Where two solids are bonded, some faces are interior and have no
exposed triangle at all.

## Decision

In a mesh of more than one solid, an untagged face `i` of solid `k` is tagged `brep:<k>:<i>`: `k` is the solid's
index in `StepModel::solids`, `i` is `FaceId::index()` in that solid's `Brep`. A mesh of one solid keeps ADR-0032's
`brep:<i>`. A face with a given tag keeps it, as in ADR-0032. A face bonded over its whole area (all its triangles
shared with another solid) has no tag, and the indices keep their gaps: `brep:1:3` stays `brep:1:3` whether or not
`brep:1:2` exists. A model of more than one solid with a duplicate product is refused (`NotImplemented`):
regions are keyed by product, so two solids of one product would share a region.
Like ADR-0032's, the tag is stable for one read of one file; a consumer must not store it.

## Consequences

- Every exposed face of an assembly has a distinct tag; the tags of a one-solid mesh do not change.
- A consumer cannot count faces from tags: gaps are normal.
- `CONVENTIONS.md`, Meshes, gains the line.
- Revisit when the B-rep gains stable face ids, or when STEP face names (E3-09 v2) replace the generated tags.

## Verdict

M2 of plan [#2470] tested the decision on `two_slab.step` and the triplet (barrel and three lenses), both meshed as one
bonded mesh: the tags do not collide, and the slab tags match the STEP file's own face order
(`crates/rumi-mesh-inhouse/src/lib.rs`, unit tests; `tests/r6.rs`). Go (user, [#2658]).

Decision as built: unchanged.

[#2470]: https://github.com/ELEOptics/rumi/issues/2470
[#2484]: https://github.com/ELEOptics/rumi/issues/2484
[#2658]: https://github.com/ELEOptics/rumi/issues/2658
