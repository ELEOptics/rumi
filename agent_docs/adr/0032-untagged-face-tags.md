# ADR-0032: The mesh tag of an untagged B-rep face is `brep:<face index>`

Status: accepted
Date: 2026-10-24

Plan: #1077 (Surface mesher), milestone M2; spec E4-05. Accepted at M2's demo
(#1135, see Verdict).

## Context

`CONVENTIONS.md`, Meshes, says mesh face tags are `rumi-brep` face tags, never renumbered. `rumi-step` sets no tags:
`Face::tag` is `None` on every fixture, and the Cooke's optical tags (`opt:<n>`) are made by a later step, so a
surface mesh of a fixture would have no tag to carry. The volume mesher and the field export need every boundary
triangle to belong to a face.

## Decision

A face whose `Face::tag` is `Some` keeps it. A face with `None` gets `brep:<i>`, where `i` is `FaceId::index()` in the
`Brep` that was meshed. The id is stable for that `Brep` (one read of one file), not across a re-read, an edit or a
different `Brep`: a consumer must not store it. A tagged face whose tag equals a generated one is an error
(`Error::Failed`), never a merge. Two faces with the same given tag put their triangles under one key (tags are
opaque).

## Alternatives

- Refuse an untagged face with `Error::NotImplemented`: meshes no fixture until E3-09 v2 (STEP names), and the plan's
  walking skeleton, the bar, has six untagged faces.
- Gmsh's `gmsh:<surface id>`: names the Gmsh path's entities, and the B-rep has no such id.

## Consequences

- Every fixture meshes with a tag per face; the face-tag count equals the B-rep face count.
- E3-09 v2 (face names from STEP) replaces the generated tag with the given one without a mesher change.
- `CONVENTIONS.md`, Meshes, gains the line.
- Revisit when the B-rep gains stable face ids.

## Verdict

M2 of plan #1077 tested the decision on the bar, whose six faces are untagged: the surface mesh has one tag per
face, `brep:0` to `brep:5` (`crates/rumi-mesh-surf/tests/fixtures.rs`, `bar_is_watertight_and_exact`, asserts the tag
count equals the face count). Go (user, #1135).

Decision as built: unchanged; #1126 builds the collision set from the untagged faces' generated tags only, as the
Decision says.
