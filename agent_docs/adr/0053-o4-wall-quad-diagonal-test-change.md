# ADR-0053: O4's untouched-face check accepts a wall quad on its other diagonal

Status: accepted (the user, 2026-11-30, on [#2640], CR [#2639]). The edit changes an existing assertion, so PR [#2492] needs the human's `tests-changed-approved` label (ADR-0011); the label is the user's to add.
Date: 2026-11-30

Plan: [#2470] (volume mesher), milestone M2, work item [#2642] (CR [#2639]). Changes one assertion in
`crates/rumi-mesh-inhouse/tests/r6.rs`, `triplet_assembly_meets_r6`, part (b). Both O3 and O4 stay `#[ignore]`d
([#2486] unskips them).

## Context

Spec E4-09, as changed by CR [#2614], lets a wall quad carry its other diagonal. On `brep:0:9` that moves a
triangle's centre 8.7e-3 mm off its face, and the old check (every exposed triangle's centre within `tol` of the
solo face) refuses it.

## Decision

For a face no bond touches (the old guard on the count assertion), the centre check and the count assertion are
replaced by one comparison against the solo surface. A face a bond touches keeps the centre check unchanged.

| Part | Old | New |
| -- | -- | -- |
| Every exposed triangle of the tag | `lies_on(centre, own)` within `tol` | for an untouched face, not asked; a touched face keeps it |
| Untouched face, count | `assert_eq!(got.len(), tris.len())` | removed |
| Untouched face, triangles | none | the tag's triangles are the solo surface's, node for node and with the same winding, except quads that carry their other diagonal: the lost and gained triangles pair off two for two, each pair the same four nodes and the same directed outline edges, every one in exactly one pair |

Nodes are matched to the one solo node within the existing `tol`; none or several fails. No tolerance is added.
The pairing is written in the test file, apart from `lib.rs`'s `same_but_swapped_quads`.
`the_untouched_face_check_allows_only_swapped_quads` tests it on literal lists.

## Consequences

- Stricter on every other triangle: a moved node, a missing or extra triangle, a flipped winding or a re-fanned
  polygon now fails, where the old check passed anything within `tol` of the face and counted triangles.
- Considered and rejected: widening the centre bound to `MESH_CHORD`. It passes a triangle 9 um off its face.

[#2470]: https://github.com/ELEOptics/rumi/issues/2470
[#2486]: https://github.com/ELEOptics/rumi/issues/2486
[#2492]: https://github.com/ELEOptics/rumi/pull/2492
[#2614]: https://github.com/ELEOptics/rumi/issues/2614
[#2639]: https://github.com/ELEOptics/rumi/issues/2639
[#2640]: https://github.com/ELEOptics/rumi/issues/2640
[#2642]: https://github.com/ELEOptics/rumi/issues/2642
