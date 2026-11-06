# Boundary recovery on Cooke-like surfaces: what Gmsh does, what the literature says, a candidate for step 6

Last verified: 2026-11-05 (Gmsh 4.15.2 from `tools/oracle-gmsh/.venv`; `recover` in release at the plan [#1310] branch head).

Work item [#1598] (plan [#1310] M2, CR [#1565], user's request on [#1566]). Clean room (ADR-0002): Gmsh was observed only through its
output files, run as a separate `python3` process; Gmsh, TetGen, OpenCASCADE and Netgen source were never read. The
papers are permitted sources (section 3 lists what was and was not read). No change to `recover`, spec E4-07 or ADR-0038.

## 1. Result in five lines

1. Cooke solid 2 is two flat 128-gon caps (`brep:1` at z = 60.276746 mm, `brep:2` at z = 60.176746 mm) on a 0.1 mm
   rim of 256 triangles. The "near-cospherical patch" of the issue is a sphere-fit artifact: the 128 nodes of a cap are
   cocircular, so any sphere through that circle fits (residual 3.6e-14). The 256 nodes together are exactly
   cospherical (residual 4.5e-13), as the nodes of any cylinder are.
2. What `recover` fails on is not the cosphericity and not the mismatch between the top and bottom triangulations. It fails when a
   flat cap is triangulated by a fan: its chords are up to 36 mm long on a 0.1 mm slab. Every triangle edge is a
   constraint to `recover`, and a chord across a cocircular cap is never strongly Delaunay (section 4.3).
   A lens cap and a slab grid with short edges are recovered with 2 and 19 Steiner points.
3. Gmsh (Delaunay and HXT, surface held fixed) preserves every input triangle on all ten scenarios and puts every added
   point in the volume. That is partly forced by how the surface was fixed (section 2.2), and the counts mix
   recovery points with refinement points.
4. The literature solves this by treating a coplanar patch as one facet. Only the patch outline is a constraint, Steiner points go
   on segments only, and the facet is recovered by cavity retetrahedralization without Steiner points (Si 2015 section 4;
   Shewchuk 1998 and 2008). The input triangulation inside a patch is then not kept (Diazzi et al. 2023 section 6.3 says so).
5. Candidate for step 6: section 5. It is not run here.

## 2. Part 1: black-box probes

### 2.1 Scenarios and how to rebuild them

All generators are in `/tmp/rk-study/` on MacMini2 (`gen.py`, `gen2.py`), outside the tree. Format of a scenario file: node
count, nodes `x y z`, triangle count, triangles `tag i j k` (outward, counter-clockwise from outside).

| Scenario | Parameters | Why |
| -- | -- | -- |
| `schon-p30`, `schon-m30` | Schönhardt prism: bottom triangle radius 1 at z = 0, top triangle rotated by +30 deg (p) or -30 deg (m) at z = 1, each side quad split by the diagonal that makes the prism non-tetrahedralizable (p) or not (m) | the textbook case with no Steiner-free solution (George 2003 section 3.1) |
| `disc-fan-N{16,32,128}` | N-gon on a circle of radius R = 18.1727 mm, thickness h = 0.1 mm; top cap a fan from node 0, bottom cap a fan from node N/2; 2N rim triangles | Cooke solid 2's shape: flat cocircular caps, opposed fans |
| `disc-same-N128` | as above, both caps fans from node 0 | removes the mismatch between caps |
| `disc-zig-N128` | top cap a zigzag strip, bottom a fan from node 0 | other cap triangulation |
| `disc-fan-N128-jit{1e-2,1e-4,1e-8}` | as `disc-fan-N128`, node radius multiplied by 1 + j * u, u uniform in [-1, 1] (numpy `RandomState(7)`, top then bottom) | breaks the cocircularity |
| `slab-n20` | 20 x 20 node grid, side 36.35 mm, thickness 0.1 mm, one diagonal per grid square (top and bottom diagonals differ) | a thin slab with 2D-Delaunay-friendly caps |
| `lens-R32.88` | biconvex lens: rim radius 18.1727 mm, cap sphere radius 32.88 mm, rim thickness 0.1 mm, ring spacing 0.94 mm; surface is the convex hull of the cap nodes (`scipy.spatial.ConvexHull`) | the near-cospherical patch the issue asked for, with the node spacing and radius of Cooke solid 2's caps |
| `cooke-2` | Cooke solid 2's surface mesh from `rumi_mesh_surf::mesh`: 256 nodes, 508 triangles, tags `brep:0` (rim, 256 triangles), `brep:1` and `brep:2` (126 each); minimum edge 0.1 mm, median 0.92 mm, maximum 36.35 mm; cap triangle minimum angle 1.28 deg | the real input |

Needle-fan: the N-gon fans are the needle-fan faces (chords from 0.8 mm to 36 mm).

### 2.2 How Gmsh was run

`gm4.py`: one plane surface per input triangle, every curve `setTransfiniteCurve(.., 2)` and every surface
`setTransfiniteSurface`, so the 2D stage can only reproduce the triangle as it is; then `generate(3)` with
`Mesh.Algorithm3D` = 1 (Delaunay) or 10 (HXT). `probe4.sh` runs it; `an.py` reads the `.msh` (version 2.2, ASCII) back and compares it with the input.
Measures: input nodes found in the output, input triangles that are boundary faces of the output tets, added nodes
(classed as on an input edge, inside an input face, off the surface, or in the volume), shortest edge, negative tets.
`Mesh.MeshSizeFactor` = 1000 changed nothing (`pr5.log`).

Two cautions. (a) With every curve fixed at 2 points Gmsh cannot add a point on a segment or in a face, so "0 on the
surface" is forced, not observed. What is observed is that Gmsh still succeeded on all ten scenarios. (b) The counts mix
recovery points and refinement points (the size field comes from the surface edges): the lens gets 1612 and 2257
points while `recover` needs 2. They are upper bounds on what recovery needs. An earlier route, `classifySurfaces` and
`createGeometry`, remeshes the surface and so measures nothing about recovery; it was dropped.

### 2.3 Probe table

`recover`: release build, `perl -e 'alarm 600; exec @ARGV'`, no protected tags unless stated. Time is wall time. `-` means no run.
"600 s" is the alarm (exit 142), not a result.

| Scenario | Delaunay: kept, added, time, min edge | HXT: kept, added, time, min edge | `recover` |
| -- | -- | -- | -- |
| schon-p30 | 8/8, 1, 0.001 s, 1.12 | 8/8, 1, 0.001 s, 1.12 | OK, 1 Steiner, 0.00 s |
| schon-m30 | 8/8, 0, 0.000 s, 1.13 | 8/8, 0, 0.000 s, 1.13 | OK, 0 Steiner |
| disc-fan-N16 | 60/60, 3, 0.005 s, 0.1 | 60/60, 1, 0.043 s, 0.1 | ERR `surface edge (123, 124) (tag bot) is still missing at the Steiner point cap`, 19.84 s |
| disc-fan-N32 | 124/124, 2, 0.006 s, 0.1 | 124/124, 1, 0.042 s, 0.1 | ERR `no progress: a Steiner point on edge (67, 316) (tag side) falls on an existing node`, 19.00 s |
| disc-fan-N128 | 508/508, 15, 0.20 s, 0.0226 | 508/508, 4, 0.76 s, 0.1 | 600 s; protected `top,bot`: ERR `no progress ... edge (264, 333) (tag side) falls on an existing node`, 137.33 s |
| disc-same-N128 | 508/508, 48, 0.63 s, 0.0219 | 508/508, 4, 0.26 s, 0.1 | 600 s |
| disc-zig-N128 | 508/508, 8, 0.41 s, 0.0219 | 508/508, 20, 2.3 s, 0.0519 | 600 s |
| disc-fan-N128-jit1e-8 | 508/508, 60, 0.56 s, 0.0219 | 508/508, 2, 1.41 s, 0.1 | 600 s |
| disc-fan-N128-jit1e-4 | 508/508, 50, 0.04 s, 0.0217 | 508/508, 2, 0.80 s, 0.1 | 600 s |
| disc-fan-N128-jit1e-2 | no tets: `Invalid boundary mesh (overlapping facets)` | no tets: `HXT 3D mesh failed` | ERR `Steiner point on 0-123 cannot be inserted`, 325.34 s (the fan on a non-convex polygon is probably not a valid surface; discard) |
| slab-n20 | 1596/1596, 112, 0.13 s, 0.1 | 1596/1596, 19, 2.5 s, 0.1 | OK, 19 Steiner, 0.06 s |
| lens-R32.88 | 4860/4860, 1612, 0.23 s, 0.1 | 4860/4860, 2257, 0.28 s, 0.1 | OK, 2 Steiner, 0.26 s |
| cooke-2 | 508/508, 33, 0.33 s, 0.0398 | 508/508, 210, 4.7 to 6.3 s, 0.0415 | 600 s; protected `brep:1,brep:2`: 600 s |

**2026-11-05, after [#1710] (b2702d2):** the `recover` column above is the pre-#1710 measurement and its rows stay as dated. With #1710's
patch, segment and cavity-facet steps, `recover` (release) returns disc-fan-N16, N32 and N128 with 0 Steiner points (3.6, 6.4 and 38 ms), and all five
Cooke solids with 0 Steiner points (8.94 s), where the table shows errors and 600 s alarms. This is the prediction of section 5 (0 Steiner points on the rim). The numbers are from #1710's commit body, not re-measured here.

Zero negative tets and equal volume (to six digits) on every Gmsh run that produced tets. Logs: `/tmp/rk-study/pr4.log`,
`pr5.log`, `probe-jit.log`, `recout/*.log`, `rec2-unprot.log`.

### 2.4 What the probes show

- Gmsh recovers all ten, in 0.3 s (Delaunay) and up to 6 s (HXT) on the real input, with every input triangle kept and extra
  points only in the volume. The volume points are Steiner points that never touch the input surface, which is the
  interior-Steiner alternative, not a segment or facet split.
- The size of the Gmsh point sets does not track the difficulty for `recover`: 1612 points on the easy lens, 33 on the failing
  Cooke solid. Delaunay (4.15.2) and HXT disagree by an order of magnitude either way. Point counts say little.
- `recover` succeeds on schon, slab and lens, and fails on every fan disc, from N = 16 up. N = 16 and 32 fail in 19 to 20 s
  with an error, N = 128 does not finish in 600 s.
- The failing variable is not the mismatch between caps (`disc-same` fails), not the triangulation family (fan, other fan, zigzag
  all fail), and not exact cosphericity (jitter 1e-4 and 1e-8, radial; 1e-8 mm is far below any tolerance, 1e-4 relative is 1.8e-3 mm).
  The variable left is the cap's edge-length distribution: long chords on a 0.1 mm slab. The lens and slab, with edges near 0.9 mm
  and caps that are 2D-Delaunay, pass. This is an inference from six scenarios, not a proven cause; one more run would settle it:
  a disc whose caps are a 2D Delaunay triangulation with interior nodes, which is not built.
- The earlier measurements ([#1551], [#1563]: every rule splits along a missing edge's own length; missing edges fall to about 100 then
  climb; the shortest split reaches 1e-6 to 1e-5 mm; 85 to 95% of splits Steiner-to-Steiner on `brep:2`) fit that reading: the missing
  edges are chords of a cap, and splitting a chord puts a node inside the cap circle, which encroaches the next chords.

## 3. Part 2: literature

PDFs are in `~/rk-study/lit/` on MacMini2 (placed by the user, [#1613]). Text was extracted with `pypdf` (`uv run --with pypdf python -I`).
Read in primary form: Si 2015; George, Borouchaki and Saltel 2003; Shewchuk 1998 and 2008; Cohen-Steiner, Colin de Verdiere and Yvinec 2004 (abstract,
sections 1 to 2.1 only). Read through alphaXiv: Marot and Remacle (arXiv 2008.08508) sections 1 and 5.2; Diazzi et al. (arXiv 2309.09805) sections 3.2 to
3.5, 4.1, 4.6, 6.3. **Not read:** Si and Gärtner 2005 (the PDF's font encoding extracts as noise; its content is taken from Si 2015 section 4 and
Diazzi sections 3.3, 3.4, 4.6, and every claim about it below carries that second-hand label); Cheng, Dey and Shewchuk 2012 ch. 5 (not provided);
Marot, Pellerin and Remacle 2019 (not fetched). The two extra files the user supplied (`CSC 160.pdf`, `CSC8499_Dissertation_LisaLi.pdf`)
are unrelated (a MATLAB text and a colour-constancy dissertation).

| Method | Where | What it does | Termination argument | Matches the probes? |
| -- | -- | -- | -- | -- |
| Si 2015 (TetGen), segment recovery | section 4.1, Fig. 11 | Delaunay of the vertices; each missing segment is split at a point chosen by a reference-point rule (three rules, by whether the end points are acute) so no short edge appears; only segments get Steiner points | every subsegment length is bounded below by a positive value depending on the input only (stated; the proof is in Si and Gärtner 2005, not read). Si 2015 section 4.4 says a polynomial bound on the number of Steiner points is open | Not what `recover` does: `recover` splits chords and interior edges too |
| Si 2015, facet recovery | section 4.2, Fig. 17 and 18; correctness 4.3 | a facet is a polygon; its missing region is a set of coplanar subfaces; the tets crossing it are removed, the cavity is split by the facet into two, each is tetrahedralized by a Delaunay of its vertices, no Steiner point | Lemma 4.4 (both cavity tetrahedralizations succeed) and 4.5 (the result is a CDT) give Theorem 4.6, under Assumption 4.2 (no five cospherical vertices, met by symbolic perturbation). Cost O(f v^2 log v), Theorem 4.7 | Yes: a flat cap is one facet, so chords are never constraints |
| Shewchuk 1998 (the CDT Theorem) | abstract, section 1; 2008 sections 1.1, 1.2, 5, 6 | if every segment is strongly Delaunay, a CDT with no Steiner points exists; so splitting segments is enough | an existence proof by growing simplices vertex by vertex (1998 section 2; 2008 section 5.2); 2008 section 6 removes the genericity assumption by weight perturbation | Yes: it says why facets need no Steiner points. The cap rim edges are strongly Delaunay (section 4.3), the chords are not |
| Diazzi, Panozzo, Vaxman, Attene 2023 | sections 3.2 to 3.5, 4.4, 4.6, 6.3 | Si's algorithm with exact implicit Steiner points; fixes a gap in TetGen's cavity expansion (the two half-cavities can overlap across the facet; section 3.5, Fig. 4) with gift-wrapping when the expansion fails (section 4.4) | converges by Si and Gärtner 2005 for the segments and the facets; gift-wrapping is used only when the expansion fails, so it does not affect the guarantee (section 4.6). 100% of 4408 models | Yes, and section 6.3 is the key: "a PLC may still have coplanar triangular faces that form a non-Delaunay 2D triangulation and, in these cases, we cannot guarantee a conformal connectivity while still being constrained Delaunay" |
| George, Borouchaki, Saltel 2003 | sections 5.1 to 5.3, 6 | Delaunay of the boundary nodes; insert the intersection of each missing edge, then each missing facet, with the current mesh ("partition"); then remove the inserted points by relocating each one in the visibility kernel of its half-ball ("elimination") | by construction: each constraint is crossed by finitely many current edges and faces, each crossing is inserted once; elimination removes one point at a time (section 5.3); no bound on the points of the partition. They report numerical failures on coarse, anisotropic surfaces (section 4) | partly: the input surface is kept exactly, and the partition points are the only ones near the surface; but the cap chords are still crossed, many times |
| Cohen-Steiner, Colin de Verdiere, Yvinec 2004 | sections 1, 2.1, 2.2 (protecting balls) | a conforming Delaunay triangulation: Steiner points on segments and in facets, protected areas around edges and vertices, Ruppert-style refinement elsewhere | refinement terminates outside protected areas because the protected area adapts to the local geometry (abstract; proof in their section 3, not read) | This is the rule family [#1563] measured. It splits facet interiors, which a CDT does not need |
| Marot and Remacle (HXT) | sections 1 and 5.2 | empty mesh, boundary recovery, refinement, improvement; boundary recovery in Gmsh and HXT is "TetGen's implementation" | none stated for recovery. Their conclusion proposes a Growing SPR Cavity as a last resort for constrained facets | Their claim (Gmsh 4.6, 2020) would put Gmsh on Si's algorithm. The probes cannot confirm it (section 2.2 a) |

The probes agree with the CDT family (Si, Diazzi) on one point: the cap needs no Steiner point once it is a facet. They cannot
tell whether Gmsh does that or adds interior points, because the surface was held fixed.

## 4. Why the Cooke caps break edge-by-edge recovery

1. Every edge of `brep:1` and `brep:2` is a segment to `recover`. A cap with 126 triangles has 125 interior chords, up to 36 mm.
2. A segment of a flat cocircular cap is strongly Delaunay iff a sphere through its end points has no other vertex on or inside it.
   A rim edge of the cap is: a sphere centered far above the cap through its two end points meets the cap plane in the circle on the edge as diameter, which holds no
   other cap node (neighbours subtend 177.2 deg), and the nodes below the plane are outside because they are farther from the center. A chord
   is not: every circle through its two end points crosses the cap's circumcircle only there, so one arc of cap nodes lies inside it. (The argument is hand-made and unproven in code.)
3. So the only segments that cannot be strongly Delaunay are interior chords, and their splits create nodes inside the cap circle, which then encroach
   other chords. Splitting along the segment's own length (every rule [#1551] and [#1563] tried) gives a cascade without a floor.
4. Si 2015 treats the cap as one polygon facet: the chords do not exist, the rim segments are already strongly Delaunay, and the facet step
   adds no point.

## 5. Candidate for step 6 (wording for spec E4-07)

Not run. Preconditions: steps 1 to 5 as in the spec; exact `orient3d`, `insphere_sos` from `rumi-predicates`.

**6.0 Patches.** A patch is a maximal set of triangles that share a face tag, are connected through shared edges, and have all vertices exactly coplanar
(`orient3d` = 0; `PLANAR_SNAP` of [#1394] applies if the spec keeps it). Edges inside a patch are not constraints. A patch has an outline (its boundary edges, with holes). Every edge
between two patches, or between a patch and a non-coplanar triangle, is a segment. A triangle in no larger patch is a patch of one.

**6.1 Segment recovery.** While some segment is not an edge of the Delaunay tetrahedralization (with symbolic perturbation): split it by Si's reference-point rule
(Si 2015 section 4.1; the vertex that encroaches the diametral ball and maximizes the circle radius is the reference point; acute-vertex types as in the paper),
insert the point, requeue the two halves and any segment the point encroaches. Steiner points are on segments only.
*Termination:* the subsegment lengths are bounded below by a constant that depends on the input (Si and Gärtner 2005, via Si 2015 section 4.1). The Steiner count has no polynomial bound in the literature (Si 2015 section 4.4).

**6.2 Facet recovery.** For each patch, while a patch outline polygon is not a union of faces of the tetrahedralization: take its missing region, remove the crossing tets, split the cavity by the
patch plane, tetrahedralize each half by Delaunay of its vertices (with symbolic perturbation), expand the cavity when a boundary triangle is missing, and fall back to gift-wrapping with
`insphere_sos` when the two half-cavities would overlap (Diazzi sections 3.5, 4.4). No Steiner point.
*Termination:* Si 2015 Lemmas 4.4 and 4.5, Theorem 4.6, given that after 6.1 every subsegment is strongly Delaunay (Theorem 4.3 = Shewchuk's CDT Theorem) and symbolic perturbation stands in for Assumption 4.2.

**6.3 Output.** `Recovered` reports, per patch, the triangles that now represent it. The patch outline, plane, tag and area are exact; the triangulation inside a patch is the algorithm's (for a flat cap, whichever
the facet step produces), not the input's. A Steiner point lies on a segment; the tags of its two halves are those of the segment.

**What is given up, and the alternative.** Keeping the input triangles of a patch needs more than the CDT family gives (Diazzi 6.3). If a consumer needs the input triangulation kept, the options are (i) interior Steiner points near the patch, as the Gmsh runs show is possible (all ten probes), at the price of
the unbounded counts of section 2.3, or (ii) George's partition and elimination (section 3), whose guarantee is by construction but whose numerical failures are documented. This study does not say which is cheaper; no such code was run.

**Prediction to test first (not measured).** On `disc-fan-N128` and `cooke-2` step 6.0 to 6.2 should add 0 Steiner points on the rim (the rim edges are strongly Delaunay,
section 4). If it adds many, section 4 point 2 is wrong and the study's conclusion fails.

## 6. Not done

- No Gmsh run with free curves or free surfaces, so whether Gmsh splits segments or faces is open.
- No run of the candidate. The 2D-Delaunay-cap disc of section 2.4 was not built.
- Si and Gärtner 2005, Cheng, Dey and Shewchuk 2012 ch. 5, Marot, Pellerin and Remacle 2019: not read in primary form.
- Caplan (arXiv 2608.15176), read by an earlier run of this item, was not re-read and is not cited.

[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1394]: https://github.com/ELEOptics/rumi/issues/1394
[#1551]: https://github.com/ELEOptics/rumi/issues/1551
[#1563]: https://github.com/ELEOptics/rumi/issues/1563
[#1565]: https://github.com/ELEOptics/rumi/issues/1565
[#1566]: https://github.com/ELEOptics/rumi/issues/1566
[#1598]: https://github.com/ELEOptics/rumi/issues/1598
[#1710]: https://github.com/ELEOptics/rumi/issues/1710
[#1613]: https://github.com/ELEOptics/rumi/issues/1613
