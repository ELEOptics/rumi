# ADR-0101: a Gmsh mesh that lies far off its part is warned of

Status: proposed (built in the pull request that adds this file, as the task of 2026-12-26 asked; merging it accepts it)
Date: 2026-12-26

## Context

Gmsh puts the nodes of a mesh on the part and joins them with straight edges, or in a quadratic mesh with edges of one bend. Where an
element is as large as a small round feature, it cuts the feature off. `nist_ftc_11` is a ring whose rims are half-rounds of 1.5 mm
radius. With `linear` elements of 3.2 mm its mesh has lost 16 % of the part's volume, and `mesh` said nothing. The in-house mesher splits
its elements until they follow the surface (`MESH_CHORD`), so only a Gmsh mesh can be like this.

To see how common it is, rumi meshed 60 parts with Gmsh at up to three sizes each: the 43 in `fixtures/` that Gmsh can mesh, and 17 more
from NIST and Thorlabs. The measure is the largest distance between the mesh's surface and the part's, as a share of the part's radius of
curvature at that place.

| | Meshes | Farther off than 1/8 of the radius | The least of these | The most of the others |
| -- | -- | -- | -- | -- |
| `linear` | 166 | 71, of 27 parts | 0.134 | 0.065 |
| `quadratic` | 165 | 22, of 9 parts | 0.141 | 0.122 |

Of the 22 quadratic meshes 21 are refused already, because an element that spans that much of a curve folds over (ADR-0099). So this is
about `linear` meshes, which that refusal names as one way out.

## Decision

**rumi compares every mesh it makes with Gmsh with the part, and warns.** `rumi-step` reads the same STEP file. Each boundary face of the
mesh is measured against the surface of the part's face that its corner nodes lie on: at the middles of the edges, at the triangles'
centroids, and on a Tet10 also where a bent edge lies farthest off.

The nodes can lie on several faces of the part. Then it is a face whose own vertices are all among them, for Gmsh puts a node on nearly
every vertex, and that no other face of the mesh was surely made on; of several, the one with the most vertices. If there is none, or they
are equal, it is the one the triangles are closest to.

- **Told** is a face with a point farther off than 1/8 of the surface's smallest radius of curvature there (`MESH_OFF_RADIUS`), unless
  the distance is within `MESH_CHORD`, 0.01 mm. A cone that ends in a point is judged by the radius of its base.
- **The text** says how many faces that is, which is the farthest off, by how much, at which radius and where, and what would follow it:
  `elements_per_turn` 12, which refines the round faces only, or an element size for the whole part.
- **What could not be compared is said too**: a STEP file that `rumi-step` can't read, or a face that lies on none of the faces it read.

The text is in the `warnings` of the `mesh` result, in the `inspect` report and on stderr. The comparison is made once, when the mesh is. A
run with something to say keeps it in `mesh_notes.json`, and a reused run says it again. The mesh is never refused: a result may not
depend on that face, and only the user can know.

**Why 1/8.** A circle of six elements is told (0.134), and one of seven is not (0.099). Both rows of the table have a gap there.

- 1/16 would add 9 of the 331 meshes, and would never let go of one part: `nist_ctc_03` has a face that stays at 0.117 at every size down
  to 2.5 mm, with 205,628 elements. Nobody could follow the advice.
- 1/4 would miss `bolted_joint` at 5.3 and 11 mm, where a solid loses 7 % of its volume.

**Why the text names 12 elements to a turn.** With it 23 of the 30 `linear` meshes of `fixtures/` that are told could be made, and none of
them was far off, with 5 times the elements (median). The other 7 failed, or took Gmsh over 40 s, so the text also names a size.

**Why the size is half the radius.** Gmsh's elements come out longer than the size asked for. With finer steps on five parts (275
meshes), a face was first told at a size of 0.74 to 1.48 times its radius, and a ball already at 0.63. At half the radius of the face that was
farthest off, that face was no longer told in any of the 28 meshes that could be made. At half the smallest radius, no face was, in any of 6.

## Consequences

- The warning does not say that a mesh is good. One that is merely coarse is not told: seven elements round a bar lose 13 % of its section,
  and a lens of `triplet.step` loses 9 % of its volume at 7.7 mm.
- The surface between two bonded solids is not compared, because a mesh does not list it among its faces. `triplet.step` is the only part in
  `fixtures/` where it is curved, and no mesh of it lies more than 0.008 radii off there.
- A cone's tip that a STEP file writes as a freeform patch is judged by the radius at each place, so it would be told at almost any size.
  None of the 60 parts has one.
- The advice can be expensive. At 3.2 mm the mesh of `nist_ftc_11` that is told has 2,175 elements. It takes 23,523 with 12 to a turn, and
  60,344 at the size the text names, which holds for the whole part.
- The STEP file is read while Gmsh works. That took longer than making the mesh for 1 of the 331 meshes. Comparing took 2 ms (median) and at
  most 1.5 s, on a busy computer.
- Nothing limits how long the reader may take, so one that never ended would hold a mesh that is ready. It was done with each of the 77 STEP files
  in `fixtures/`, the fetched ones included, within 2.8 s.
- No run id changes, and neither does what rumi exchanges with Gmsh (`agent_docs/oracles/gmsh.md`). A run from an older rumi has no note, so
  `inspect` can't say it about one; `mesh` makes such a run again.
- `rumi-mesh-gmsh` now depends on `rumi-step`, `rumi-brep` and `rumi-nurbs`.
- If ADR-0100's repair is built, the folded meshes open, and this check says how far off the part they are.

## Considered

- **Comparing volumes**, with the part's volume from Gmsh. It changes `mesh.py`, and with it the exchange with Gmsh and the id of every Gmsh
  run. And it misses what cancels out: `nist_ftc_07` at 14 mm is twice the radius off on some faces, and its volume is right to 0.03 %.
- **Going by the distance alone** where the nodes lie on several faces of the part. A groove that runs out in a flat face at both ends can lose
  every node below that face. Its triangles then lie in the flat face exactly, and the worst loss of all goes untold: that happened in 13 of
  18 meshes of such grooves and beads.
- **How far a middle node lies from its straight edge.** It needs no STEP file, but only a quadratic mesh has middle nodes.
- **Naming `quadratic` as the way out.** 24 of the 30 `linear` meshes of `fixtures/` that are told are refused as folded in `quadratic` at the
  same size.
- **Always letting Gmsh refine round faces** (`elements_per_turn` as a default). It would change every mesh and its run id, and 7 of the 30
  meshes above could then not be made. It does not cure every fold either: of the 38 quadratic meshes with one, 25 could be made with 12 to a
  turn, and 2 of them were still folded for a displacement.
