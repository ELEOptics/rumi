# ADR-0093: a gap in the file is a warning, not a refusal

Status: accepted (2026-12-23, the user on CR [#3432], "Approve all" and "Warn clearly everywhere", relayed by the director; the
`tests-changed-approved` label is for the five tests below)
Date: 2026-12-23

Supersedes point 3 of ADR-0045's Decision ("The mesher is the gate"). Its other points stand.

## Context

In some files an edge does not lie exactly on the face it borders. `read` keeps such an edge and records the distance as its tolerance
(ADR-0045). `rumi-mesh-surf` then refused any face with an edge or vertex tolerance over the chord, which kept three of the 33 fetched
NIST parts out: ctc_04 ap242-e1, ftc_07 ap242-e2 and ftc_11 ap242-e2, with gaps of 0.02 to 0.05 mm. The user decided on [#3426]: "No,
rumi should not refuse files whose own gaps are larger than the allowed chord error. We should import those too".

Taking the refusal out is not enough. A triangle at such an edge has corners that are off the face already, which no finer mesh
changes, so its sag never meets the chord and the insertion loop fills the face with points up to its budget (ftc_07 ap242-e2 and
ftc_11 ap242-e2).

## Decision

1. **A gap's size refuses nothing.** An edge or vertex of a face whose tolerance is over the face's chord is a *file gap*. The face is
   meshed, and `file_gaps` lists its gaps. The `mesh-surf gap` error is gone.
2. **A triangle at a file gap is measured with its corners put back on the face** (E4-05 step 6 (b), File gap). Beside a piece of such
   an edge that is too short to split, the limit is the chord plus the gap, and the normals at the piece's two ends are not compared. So a
   triangle at a file gap is within the chord plus the gap of the face; every other triangle keeps today's limits, and a face with no
   file gap keeps its mesh bit for bit.
3. **No mesh of such a file is silent.** `rumi-mesh-inhouse` warns on stderr before it meshes, names the gap in the error when the mesh
   fails, and keeps the warnings in the run, so that a reuse repeats them; the `mesh` tool's result has them as `warnings`. When the gap is over the element
   size the warning adds that the file may have been read wrongly.

No constant is added.

### Existing tests this ADR changes (ADR-0011)

Each expected the refusal. Their names stay, so that ADR-0011's check can follow them.

| Test | File | Change |
| -- | -- | -- |
| `a_face_over_the_chord_is_refused_and_meshes_under_a_wider_one` | `rumi-mesh-surf` `tests/gap.rs` | at a chord of 0.001 mm it meshes, passes `Check::SURFACE`, and `file_gaps` names the same face and edge; the half at 0.1 mm stays |
| `meshing_at_the_advised_chord_passes_the_gap_gate` | `rumi-mesh-surf` `tests/gap.rs` | at 0.0005 mm it meshes with a gap listed; at the advised chord none is listed |
| `seam_free_faces_mesh_watertight` | `rumi-mesh-surf` `tests/seam_free.rs` | `beyond_far` takes the same checks as the other files |
| `a_widened_apex_vertex_is_refused` | `rumi-mesh-surf` lib | `file_gaps` names vertex 3 |
| `the_refusal_names_the_largest_tolerance_across_faces` | `rumi-mesh-surf` lib | `file_gaps` has face 1, edge 3 first |

`a_flipped_oriented_edge_is_refused_by_the_gap_gate` does not change: `read` refuses that file.

## Consequences

- ctc_04 ap242-e1 and ftc_11 ap242-e2 mesh. ftc_07 ap242-e2 gets a surface, and `mesh-tet` then refuses it for two points that
  coincide, which has its own roadmap row (`ftc07-points`).
- A file that is read wrongly, with gaps of millimeters, is no longer stopped by the mesher. A 10 mm cube with one edge pulled 0.3 mm off
  meshes, at a poor angle; at 3 mm the volume mesher fails. The warning and the error text are the guard, not a refusal.
- A caller of `rumi-mesh-surf` alone gets no warning unless it calls `file_gaps`.

## Considered

- **Add the gap to the limit of every triangle at the edge.** Simpler, but it lets a triangle there curve away from the face by more
  than the chord, which the gap does not call for.
- **Allow shorter pieces on such an edge.** They would follow the file's noise, which CR [#3377] stopped.
- **Loosen the whole face to the gap.** It makes the face coarser far from the edge as well.

[#3377]: https://github.com/ELEOptics/rumi/issues/3377
[#3426]: https://github.com/ELEOptics/rumi/issues/3426
[#3432]: https://github.com/ELEOptics/rumi/issues/3432
