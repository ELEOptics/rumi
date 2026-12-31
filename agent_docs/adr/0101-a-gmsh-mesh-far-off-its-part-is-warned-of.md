# ADR-0101: a Gmsh mesh that lies far off its part is warned of

Status: accepted (2026-12-30, by the user, with its limit of 1/8 of the radius)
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

The table has the meshes as Gmsh made them. 21 of the 22 quadratic ones are folded too, because an element that spans that much of a curve
folds over (ADR-0099). rumi now repairs a folded mesh (ADR-0100), by making curved edges straighter, and that takes it farther off the part.
`fixtures/` has 38 such meshes. Before the repair 8 of them lie farther off than 1/8 of the radius, and after it 23, of 9 parts.

## Decision

**rumi compares every mesh it makes with Gmsh with the part, and warns.** It compares the mesh that the run keeps, so after a repair. `rumi-step`
reads the same STEP file. Each boundary face of the mesh is measured against the surface of the part's face that its corner nodes lie on:
at the middles of the edges, at the triangles' centroids, and on a Tet10 also where a bent edge lies farthest off. A repair never moves a
corner node.

The nodes can lie on several faces of the part. Then it is a face whose own vertices are all among them, for Gmsh puts a node on nearly
every vertex, and that no other face of the mesh was surely made on; of several, the one with the most vertices. If there is none, or they
are equal, it is the one the triangles are closest to.

- **Told** is a face with a point farther off than 1/8 of the surface's smallest radius of curvature there (`MESH_OFF_RADIUS`), unless
  the distance is within `MESH_CHORD`, 0.01 mm. A cone that ends in a point is judged by the radius of its base.
- **The text** says how many faces that is, which is the farthest off, by how much, at which radius and where, and what would follow it:
  `elements_per_turn` 12, which refines the round faces only, or an element size for the whole part. It leaves out the first when the mesh was
  made with it, and says to leave out a `min_size_mm` that is above the size it names.
- **What could not be compared is said too**: a STEP file that `rumi-step` can't read, or a face that lies on none of the faces it read.

*Amended by CR [#3646] (the user's approval is open): where the default of `min_size_mm`, `size_mm` / 100 with `elements_per_turn` (CR [#3597]), is above that size
too, leaving it out would not help, so the text says how small a `min_size_mm` to give instead.*

The text is in the `warnings` of the `mesh`, `thermal_steady` and `thermal_transient` results, in the `inspect` report and on stderr. The
comparison is made once, when the mesh is. A run with something to say keeps it in `mesh_notes.json`, after the text of a repair if there was one, and
a reused run says it again. The mesh is never refused: a result may not depend on that face, and only the user can know.

**With `hex_solids`** (ADR-0088) the solver gets another mesh than Gmsh's: hexahedra replace the lenses. That mesh is compared, once it is made, with
the STEP file of its Gmsh run, and the `hex-lenses` run keeps the texts in `off_part.json`. The result has those instead of the Gmsh mesh's, whose
worst face may be on a lens that is gone. The barrel's side of a tie is a face between two solids, so it is not compared. The text does not name
the in-house mesher, which takes no `hex_solids`. A lens of hexahedra is never told itself: `rumi-parts` refuses a cap of 45 degrees or more, and the mesher
puts at least 8 cells round the axis, so the farthest its faces can lie off is about 0.09 of the radius. A lens that lacks a
feature of its solid can have a face that lies on no face of the STEP file, and the text names it as not compared.

**Why 1/8.** A circle of six elements is told (0.134), and one of seven is not (0.099). Both rows of the table have a gap there, and so do the 38
repaired meshes: 15 are at 0.117 or less, and 23 at 0.208 or more.

- 1/16 would add 9 of the 331 meshes, and would never let go of one part: `nist_ctc_03` has a face that stays at 0.117 at every size down
  to 2.5 mm, with 205,628 elements. Nobody could follow the advice.
- 1/4 would miss `bolted_joint` at 5.3 and 11 mm, where a solid loses 7 % of its volume.

**Why the text names 12 elements to a turn.** With it 23 of the 30 `linear` meshes of `fixtures/` that are told could be made, and none of
them was far off, with 5 times the elements (median). The other 7 failed, or took Gmsh over 40 s, so the text also names a size. Of the 23
repaired meshes that are told, 17 could be made with it, and none of those was far off. On the other 6 Gmsh failed.

**Why the size is half the radius.** Gmsh's elements come out longer than the size asked for. With finer steps on five parts (275
meshes), a face was first told at a size of 0.74 to 1.48 times its radius, and a ball already at 0.63. At half the radius of the face that was
farthest off, that face was no longer told in any of the 28 meshes that could be made. At half the smallest radius, no face was, in any of 6.
The same holds for the 16 of the 23 repaired meshes that could be made at that size within 5 minutes: that face was no longer told. In 6 of them
a face with a smaller radius still was, for which the text names a second size.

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
- A freeform face with very many knot spans takes long and much memory: one of 120 by 120 control points took 3 s in all, and one of 300 by 300
  took 16 s and 620 MB, where a plain part takes under a second. Most of that is the points a search for the nearest point can start
  from, 8 to a span each way. Fewer were tried and taken back: on a face folded like fins, of 45 spans or more, the search then ended on
  the wrong fold, and the face was called not compared.
- Nothing limits how long the reader may take, so one that never ended would hold a mesh that is ready. It was done with each of the 77 STEP files
  in `fixtures/`, the fetched ones included, within 2.8 s.
- No run id changes, and neither does what rumi exchanges with Gmsh (`agent_docs/oracles/gmsh.md`). A run from an older rumi has no note, so
  `inspect` can't say it about one; `mesh` makes such a run again.
- `rumi-mesh-gmsh` now depends on `rumi-step`, `rumi-brep` and `rumi-nurbs`.
- With `hex_solids`, the command line shows both comparisons on stderr: Gmsh's mesh is made first, and its texts are out before the lenses are
  replaced. A line after them says that they are of that mesh. The other results have the mixed mesh's only.
- A repaired mesh can have two warnings. The first comes with every repair, however small, and says which nodes moved. The second comes only past
  the limit above, and says what would follow the part.
- A mesh from an older rumi that is made again and gets this warning has one file more. ADR-0100 has results that were built on such a run refused
  as `stale_run`, and that holds here too, though the mesh itself is the same.

## Considered

- **Comparing volumes**, with the part's volume from Gmsh. It changes `mesh.py`, and with it the exchange with Gmsh and the id of every Gmsh
  run. And it misses what cancels out: `nist_ftc_07` at 14 mm is twice the radius off on some faces, and its volume is right to 0.03 %.
- **Going by the distance alone** where the nodes lie on several faces of the part. A groove that runs out in a flat face at both ends can lose
  every node below that face. Its triangles then lie in the flat face exactly, and the worst loss of all goes untold: that happened in 13 of
  18 meshes of such grooves and beads.
- **How far a middle node lies from its straight edge.** It needs no STEP file, but only a quadratic mesh has middle nodes.
- **Naming `quadratic` as the way out.** Of the 30 `linear` meshes of `fixtures/` that are told, 28 are folded in `quadratic` at the same
  size, and 23 are still far off the part once they are repaired.
- **Repeating the Gmsh mesh's text for a mesh with `hex_solids`**, as the repair's is. It can name a lens's face that the mesh no longer has, with
  that face's radius and size.
- **Always letting Gmsh refine round faces** (`elements_per_turn` as a default). It would change every mesh and its run id, and 7 of the 30
  meshes above could then not be made. It does not cure every fold either: of the 38 quadratic meshes with one, 25 could be made with 12 to a
  turn, and 2 of them were still folded for a displacement.

[#3597]: https://github.com/ELEOptics/rumi/issues/3597
[#3646]: https://github.com/ELEOptics/rumi/issues/3646
