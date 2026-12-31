# ADR-0100: rumi repairs a folded element of a Gmsh mesh itself

Status: accepted (the user's "Repair them", 2026-12-26)
Date: 2026-12-26

## Context

ADR-0099 refuses or warns of a Gmsh mesh with a folded Tet10 element. That covers 38 of the 122 quadratic meshes that rumi makes of the
parts in `fixtures/`. What the message advises instead is often far costlier (the in-house mesher), no sure cure (a smaller size) or much
less accurate (linear elements). ADR-0097 names a repair as the condition for ever making `quadratic` the default.

Gmsh has a repair of its own, the setting `Mesh.HighOrderOptimize`. It was measured against a simple one that rumi does after reading
the mesh: while an element is folded or close to it, halve the bend of its curved edges.

![One face of a folded element, before and after rumi's repair](0100-fold.png)

*One face of element 2,320 of `triplet.step` at 3.9 mm, in its own plane. The part's rim (dashed) bulges past the thin element's other side.
What the repair costs is the gap to the dashed line: here 0.25 mm, or 0.06 of the mesh size, the largest on this mesh.*

### What each repair does to the 38 folded meshes

| Repair | Cleared | Gmsh aborted | Boundary nodes | Same request, same mesh | Processor time, without the aborted |
| -- | -- | -- | -- | -- | -- |
| none (until now) | 0 | 0 | on the surface | yes | 11.8 s |
| Gmsh's setting 1 | 36 | 2 | on the surface, but for one to three nodes in 3 meshes, off by up to 0.77 mm | no | 426 s, worst mesh 196 s |
| Gmsh's setting 2 | 37 | 1 | the same, for two nodes in 2 meshes, off by up to 0.68 mm | no | 558 s, worst mesh 192 s |
| Gmsh's setting 3 | 5 | 0 | on the surface | not checked | 48 s |
| rumi's own | 38 | does not apply | 3.4 % of them moved (median), by 0.06 of the mesh size (median of each mesh's largest move) | yes | 11.8 s, and 0.7 s for the repair |

- **Gmsh's repair gives another mesh each time.** Three runs of the same request differed by up to 0.045 mm on `triplet.step`, also with
  Gmsh held to one thread. The mesh without it was identical each time. rumi names a run by its inputs, so that a request always means one result
  (ADR-0010).
- **rumi's own moves nodes off the surface**: 6,929 boundary nodes in the 38 meshes, by at most 0.35 of the mesh size. The largest move in
  a mesh is 0.06 of the mesh size (median). Making those edges straight, as in a linear mesh, would take 0.12, and no node moves farther than
  that would move it. Corner nodes never move, nor does the middle of an edge that no folded or nearly folded element has.
- Setting 2 also moves nodes of meshes that have no fold, corners included. Setting 1 changed 3 of 84 such meshes.
- `optimize("HighOrder")`, run only on a folded mesh, aborted Gmsh on `triplet.step`; so did both settings with
  `Mesh.HighOrderFixBoundaryNodes`.

### Accuracy of what is then solved

Error against a quadratic mesh of 1.5 mm (`triplet.step`) and 1.1 mm (`boss.step`), neither of which folds; clamped on one face, under gravity
and a uniform heating.

| Mesh | `triplet.step` 3.9 mm, displacement | first frequency | `boss.step` 2.7 mm, displacement | first frequency |
| -- | -- | -- | -- | -- |
| linear | +4.1 % | +15.9 % | +4.4 % | +36.0 % |
| quadratic, not repaired | refused | refused | −1.3 % | refused |
| Gmsh's setting 1 | +0.3 % | +1.4 % | −1.3 % | +6.0 % |
| Gmsh's setting 2 | +0.3 % | +1.4 % | −1.3 % | +5.9 % |
| rumi's own | +0.3 % | +1.3 % | −1.3 % | +7.1 % |

`nist_ctc_03` is a thin part where up to 8 % of the elements fold. With rumi's repair its displacement approaches 11.0 mm from below as the
mesh gets finer: 3.6 mm at an element size of 50 mm, 9.3 at 20, 10.4 at 10, and 11.0 at 6 and 5.

`fixtures/mirror` has no fold at any size measured, so a repair of folded meshes only leaves it as it is. Setting 2 used on every mesh changes
its error against the closed form from 0.4719 % to 0.4726 % at 10 mm, and by less at 5 mm.

### How close to folded an element may stay

A repaired element must have det J above some share of its straight element's. All of these shares clear the 38 meshes. The last two columns
are for `boss.step` at 2.7 mm. On `triplet.step` the share changes neither.

| Share | Nodes moved, all 38 meshes | Highest tensile stress | First frequency |
| -- | -- | -- | -- |
| 0.001 | 5,084 | 47.4 MPa | +6.5 % |
| 0.01 | 5,182 | 19.4 MPa | +6.6 % |
| 0.03 | 5,707 | 7.6 MPa | +6.9 % |
| **0.1** | 6,929 | 7.6 MPa | +7.1 % |
| 0.3 | 9,301 | 7.6 MPa | +7.4 % |
| 0.5 | 13,046 | 7.4 MPa | +8.0 % |

At 0.01 and under, an element stays so nearly folded that its stress shows a peak that isn't there (Gmsh's own repair gives 8.0 MPa). Above
0.1, more nodes leave the surface and nothing gets better.

## Decision

**The mesh step repairs a mesh that Gmsh folded.** It does so when an element is folded for a displacement, a frequency or the stress at the
nodes (ADR-0099). Every other mesh is left bit for bit as it is.

In a repaired mesh, each element has det J above a tenth of its straight element's everywhere, by its Bernstein coefficients
(`TET10_REPAIRED`). As long as one hasn't, the mid-edge nodes of its curved edges each move half the way to the midpoint of their edge,
where that is more than `COINCIDENT`. A straight element passes, so this ends. In 4 of the 38 meshes `removeDuplicateNodes` leaves two edges
with one mid-edge node. An edge that moves such a node first gets a copy of its own, so that the other edge keeps its shape.

The repair comes after `rumi-validate`'s checks, so a mesh that is wrong in another way stays refused. That matters: at 1.4 and 0.58 mm Gmsh
fills the wedge that is cut out of `wedge.step` instead of the part. That mesh is folded too, and a repair would make it one that solves. The
repaired mesh has to pass the same checks again.

**The result says so.** A warning gives how many nodes moved, the largest move, the faces they left and how far off each face its farthest node is.
Faces with a name of their own, such as `opt:0`, come first, and at most ten are named. A flat face isn't among them: a node on its rim
moves within it. The distance is an estimate, from the plane that touches the curved triangle at the node. For the 210 faces that the
warnings of the 38 meshes name, it is 0.97 to 1.06 of the distance to the CAD surface. It can be too large at the smooth rim of a fillet,
which a node hardly leaves: on three parts made to try that, 5 of 314 nodes are 0.002 to 0.022 mm off, and the estimate is 0.009 to 0.053.

The warning is in the results of `mesh`, `thermal_steady` and `thermal_transient`, in the `inspect` report, and on stderr. ADR-0064 rejected
moving nodes for the in-house mesher, since a node moved off the surface without a word can't be told from one on it. Here the user is told,
and the in-house mesher stays the one that never does it.

**The run keeps what Gmsh wrote.** `mesh.msh` is Gmsh's, and a new file, `mesh_notes.json`, holds the warning and the share that the mesh was
repaired to (`repaired_to`). Whoever opens such a run gets the repaired mesh: `read_run` repeats the repair to that share, which always
gives the same mesh. So a later change of `TET10_REPAIRED` leaves existing runs as they are. A change to the repair itself would not, and
would need a mark of its own in that file.

**A run from before this decision keeps its mesh.** It has no `repaired_to`, and what was solved on it was solved on the mesh as Gmsh made
it. ADR-0099's refusal and warning hold for it, and now also say to start again from the mesh step. The proposal had rumi repair every mesh
it reads. Then the mesh under an old result would have changed without a word.

**What was built on the old mesh is out of date once the part is meshed again.** `mesh.msh` stays the same then, so `rumi-jobs` now also
notices when an upstream run was made again with one file more (spec E2-04). An old thermal run is refused as `stale_run`, and an old report
or solution is not reused.

## Consequences

- No quadratic mesh that rumi makes of these parts has a fold left, and all 38 pass every check. The displacement and every export were solved
  on all 38 (one face held, gravity and uniform heating). `modal` found the first frequency on 34. On the other four it did not converge, which
  is a limit of the eigensolver. `nist_ftc_09`, at three sizes, fails in the same way with all edges straight. On `nist_ctc_03` at 99 mm the mode
  is found, but rounding keeps its eigenvalue from settling to `MODAL_EIGENVALUE`.
- The repair takes 0.1 to 0.2 s on the largest of these meshes (83,448 elements), both when the mesh is made and when its run is opened.
- `mesh.py`, the protocol in `agent_docs/oracles/gmsh.md` and every run id stay as they are. A program that reads `mesh.msh` itself sees the
  folded mesh, and in 4 of the 38 it has 1 to 24 nodes fewer than rumi's.
- The 12 meshes that gave a displacement before now give a slightly different one, under the same run id: on `boss.step` at 2.7 mm the largest
  displacement changes by 0.07 %. The two are never mixed: an old run keeps its mesh until the part is meshed again, and what was built on it is
  out of date from then on.
- A small curved feature is a little flatter than the part, by the distances in the warning. Someone who needs that face exact uses the
  in-house mesher or a smaller size.
- The refusal of ADR-0099 also stays for a mesh that the repair can't clear; none is known.
- `quadratic` can become the default (ADR-0097). That is a separate decision.
- These tests of ADR-0099 expected the refusal or the milder warning, and now expect the repair:
  - `rumi-mesh-gmsh`, `tests/folded.rs`: `a_part_gmsh_folds_is_refused_at_the_mesh_step` (now `a_part_gmsh_folds_is_repaired_at_the_mesh_step`),
    `a_part_folded_at_a_node_is_meshed` and `the_warning_is_on_stderr_when_the_mesh_is_made_and_reused`.
  - `rumi-mcp`, `tests/folded.rs`: `a_part_gmsh_folds_is_invalid_mesh_at_the_mesh_step` (now
    `a_part_gmsh_folds_is_repaired_and_each_result_says_so`) and `a_part_folded_at_a_node_warns_and_solves_a_displacement`.
- Revisit if Gmsh's repair becomes repeatable, or if a repaired face turns out to matter in an analysis.

## Considered

- **Gmsh's own repair, only on folded meshes.** It keeps nearly every node on the surface, and is as accurate. It gives a different mesh each
  time, aborts on 1 or 2 of the 38, takes minutes on some, and changes the oracle protocol and the id of every Gmsh mesh run.
- **Writing the repaired mesh into the run.** Opening it would then need no repair. But the run would no longer hold what Gmsh gave, and rumi
  has no writer for that format; it would save a tenth of a second.
- **No repair.** ADR-0099 alone: honest, and nothing to build. A third of these meshes stay partly or wholly unusable in `quadratic`.
