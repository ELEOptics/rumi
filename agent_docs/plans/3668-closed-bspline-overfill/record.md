# #3669: the overfilling shapes meshed through

With the cause removed the torus and the elliptic cylinder mesh and pass every check. **The leaning pipe's surface
finishes, but the volume mesher refuses it** (`mesh-tet: patch with least triangle [2441, 3672, 4738] (tag brep:1)
cannot be recovered as one facet`): the plan's switch signal. The elliptic cylinder gets 3.5 times the round one's tets,
over the row's bound of twice. Gmsh meshes all five parts.

## How measured

MacMini1 (12 cores, 16 GB), 878f48ce with `probe.md`'s probe, release build, 3 mm, linear, 2026-12-31. Every cell is
from a logged run. "Removed" is `RUMI_FIX=skip`: a triangle bad by angle only takes no point when its circumcentre is
outside its circle in the plane.

- Runs went three side by side while another user's build loaded the Mac (load average 10 to 23). The in-house time is
  CPU seconds (user + system) of one process: read, mesh, checks. Gmsh's time is the wall seconds the scorer reports for
  its call, under the same load. Neither was timed alone.
- The "Face" and "Surface" columns are all about the one face named, not the whole boundary (the caps' smallest angle
  is often lower), in the surface stage's mesh, before the volume mesher (`be_vol surface`; Gmsh's rows, its mesh).
  Face points are that face's distinct boundary nodes. The torus's volume mesh has two triangles more on its boundary
  (12,984, 106 under 20) than its surface stage (12,982, 105).
- "Under 20" and "surface angle" are read after step 6's flip pass; the plan's counts of thin triangles (1,293 on the
  pipe's side, 191 on the torus) are the refinement loop's, before it.
- Tets are linear. "Smallest dihedral" is over all tets. The checks are index, orientation, conformity, watertightness,
  manifoldness and euler; "6/6" means all ran and none was violated.
- References (mm³): pipe 203.980 (OpenCASCADE), torus `126 pi^2` = 1243.570, elliptic `150 pi` = 471.239, round
  `250 pi` = 785.398, holed elliptic 455.752 (#3595). `closed/pipe` 288.473 is Pappus on its fixture's definition
  (`fixtures/README.md`): disk area `4 pi` times the Bezier path's length.

## The table: 3 mm, default chord

| Part | Run | Face: triangles, points | Surface: under 20, smallest angle | Tets | Volume (of reference) | Smallest dihedral | Checks | Time |
| -- | -- | -- | -- | -- | -- | -- | -- | -- |
| leaning pipe | main | 1 (side): over budget at 181,290 triangles, 90,697 points | not measured: no surface | not measured: refused, `face 1: over its insertion budget of 100000` | not measured: no mesh | not measured: no mesh | not run: no mesh | 3.32 CPU s |
| leaning pipe | removed | 1: 9,140, 4,636 | 621, 1.51 | not measured: **refused by `mesh-tet`** (above) | not measured: no mesh | not measured: no mesh | not run: no mesh | 4.05 CPU s |
| leaning pipe | Gmsh | side (`gmsh:2`): 72, 41 | 1, 18.52 | 69 | 135.484 (66.4 %) | 6.46 | 6/6 | 0.19 s |
| torus | main | 0 (whole): over budget at 177,476 triangles, 89,519 points | not measured: no surface | not measured: refused, `face 0: over its insertion budget of 100000` | not measured: no mesh | not measured: no mesh | not run: no mesh | 9.02 CPU s |
| torus | removed | 0: 12,982, 6,491 | 105, 3.58 | 180,634 | 1239.970 (99.71 %) | 24.99 | 6/6 | 7.49 CPU s |
| torus | Gmsh | 278, 139 | 0, 34.73 | 325 | 1067.483 (85.8 %) | 13.80 | 6/6 | 0.20 to 0.34 s |
| elliptic cylinder | main | 0 (side): 69,178, 34,802 | 9,390, 0.00 | 2,803,044 | 470.670 (99.88 %) | 5.48 | 6/6 | 200.95 CPU s, 3.8 GB peak |
| elliptic cylinder | removed | 0: 4,037, 2,089 | 132, 0.50 | 85,449 | 470.506 (99.84 %) | 14.58 | 6/6 | 4.22 CPU s |
| elliptic cylinder | Gmsh | side (`gmsh:1`): 168, 97 | 0, 37.84 | 347 | 455.919 (96.75 %) | 16.19 | 6/6 | 0.19 s |
| round cylinder | main | 0 (side): 1,942, 1,021 | 0, 22.07 | 24,387 | 783.970 (99.82 %) | 27.46 | 6/6 | 0.65 CPU s |
| round cylinder | removed | 0: 1,942, 1,021 | 0, 22.07 | 24,387 | 783.970 (99.82 %) | 27.46 | 6/6 | 0.67 CPU s |
| round cylinder | Gmsh | side (`gmsh:1`): 276, 157 | 0, 42.29 | 911 | 774.759 (98.65 %) | 14.42 | 6/6 | 0.19 s |
| `closed/pipe` | main | 1 (side): 4,844, 2,454 | 0, 21.84 | 55,047 | 287.216 (99.56 %) | 29.51 | 6/6 | 1.91 CPU s |
| `closed/pipe` | removed | 1: 4,844, 2,454 | 0, 21.84 | 55,047 | 287.216 (99.56 %) | 29.51 | 6/6 | 1.89 CPU s |
| `closed/pipe` | Gmsh | side (`gmsh:2`): 98, 54 | 0, 38.78 | 111 | 225.155 (78.1 %) | 6.75 | 6/6 | 0.20 s |

In-house, the elliptic cylinder is `under-bar` too (a tet under 15 degrees), on main (5.48) and with the cause removed
(14.58); the scorer calls every other in-house mesh in the table `pass`.

Gmsh's mesh is the same with and without `RUMI_FIX=skip` (the scorer ran both: same nodes, tets and angles). On the
leaning pipe, torus, round cylinder and `closed/pipe` the scorer calls it `under-bar` (a tet under 15 degrees); on the leaning
pipe, torus and `closed/pipe` its volume is far off, and on the leaning pipe, torus, elliptic cylinder and `closed/pipe` it
warns that the mesh lies far off a face.

## Which face takes the points, and why

Step 6's 3D-angle rule gives a triangle under 20 degrees its 3D circumcentre, placed in the plane of the face's
triangulation, which is scaled by one number per direction for the whole face. The log counts how often the placed point
is outside the triangle's own circle there, so that inserting it does not remove the triangle. "Asks" are summed over all
passes, so a triangle that stays is counted again.

| Part | Face | Main: placed outside the circle | Last logged pass | Removed: outside, last pass |
| -- | -- | -- | -- | -- |
| leaning pipe | 1, the side | 163,670 of 254,222 asks | 40,172 of 61,398 | 1,293 of 1,293 |
| torus | 0, the whole surface | 522,110 of 965,024 | 24,263 of 42,738 | 191 of 191 |
| elliptic cylinder | 0, the side | 265,744 of 539,078 | 6,193 of 12,040 | 167 of 188 |
| round cylinder | 0, the side | 0 of 322 | none | 0 |
| `closed/pipe` | 1, the side | 0 of 406 | none | 0 |

The other faces of these parts have no such point. That the miss comes from the face's local stretch or skew differing
from the mean scale is the plan's explanation: stretch and skew were not measured per shape.

## Also

Both cylinders at a chord of 0.04 mm:

| Part | Run | Side: triangles, points | Surface: under 20, smallest angle | Tets | Volume (of reference) | Smallest dihedral | Checks | Time |
| -- | -- | -- | -- | -- | -- | -- | -- | -- |
| elliptic | main | 4,437, 2,322 | 412, 0.00 | not measured: refused, `mesh-tet: points 1372 and 1558 coincide` | not measured: no mesh | not measured: no mesh | not run: no mesh | 0.55 CPU s |
| elliptic | removed | 1,422, 760 | 37, 7.05 | 24,030 | 468.871 (99.50 %) | 25.85 | 6/6 | 0.79 CPU s |
| round | main | 468, 259 | 0, 25.05 | 3,766 | 779.700 (99.27 %) | 29.90 | 6/6 | 0.11 CPU s |
| round | removed | 468, 259 | 0, 25.05 | 3,766 | 779.700 (99.27 %) | 29.90 | 6/6 | 0.11 CPU s |

The elliptic cylinder with a 1 mm hole (#3595), cause removed only: side (face 0) 3,590 triangles, 1,884 points, 69 under
20, smallest surface angle 7.20; 82,312 tets; volume 455.098 (99.86 %); smallest dihedral 25.24; 6/6; 2.88 CPU s. It
was not run on main here: #3595 records it refused there (`points 8060 and 8809 coincide`, on 374149b4).

## The row's bounds, with the cause removed

| Bound | Result |
| -- | -- |
| No face over 10,000 points | **Met** on all five: the largest is the torus's 6,491 (the leaning pipe's from its surface alone) |
| Every check passing | **Not met**: the leaning pipe has no volume mesh. Met by the torus, the elliptic cylinder, both controls and the holed cylinder |
| Elliptic cylinder at most twice the round one's tets | **Not met**: 85,449 to 24,387 is 3.50 times (surface 4,346 to 2,146 triangles, 2.03 times). At 0.04 mm, 24,030 to 3,766 is 6.38 times |

## Not measured

- Why the volume mesher cannot recover the leaning pipe's side, and whether its thin triangles are the reason.
- Per-face stretch and skew.
- Times with the Mac otherwise idle.

# #3670: the candidate rules compared

**Candidate C meets all three of the row's bounds; candidate A misses two. C is what the CR (#3672) proposes.**
Its costs: `rational.step`'s smallest dihedral falls from 15.5 to 9.9 degrees (`pass` to `under-bar`), and it often
turns the angle rule off early on a face that is still being refined for the chord.

## The candidates

| Name | `RUMI_FIX` | Rule, for a triangle bad by angle only |
| -- | -- | -- |
| main | unset | its 3D circumcentre, placed in the plane (spec as written) |
| A | `skip` | no point when the placed circumcentre is outside its circle in the plane |
| C | `stop` | after 3 passes in a row (any kind) in which the count of thin triangles did not fall, no point and no boundary-piece ask for the rest of that triangulation |
| centre | `centre` | the centre of its circle in the plane, always |
| miss-centre | `miss-centre` | the centre of its circle in the plane, only where the placed circumcentre is outside that circle |

The issue asks for the last two only if A and C both miss a bound. C does not; they were run anyway (one build holds
all of them) and are here because they bear on the choice. Chord-bad triangles are placed as on main under every one.

## How measured

MacMini1, 878f48ce with `probe.md`'s probe, release build, 3 mm, linear, 2026-12-31, three runs side by side.
Cooke Lens 1 is meshed as `r6.rs` does (1 mm, `IMPORT_COOKE`, that solid alone). Triangles are the meshed boundary's
(after the flip pass), tets linear, "smallest" the smallest dihedral over all tets. The main and A cells for the
pipe, torus, cylinders and `closed/pipe` are #3669's logs. Every volume mesh listed passed all six mesh checks.
Both tables read the volume mesh's boundary, or the surface stage's mesh where there is no volume mesh (the torus under
A: 12,984 here, 12,982 in #3669's surface columns).

## The parts

Each cell: triangles / tets / smallest dihedral in degrees.

| Part | main | A | C | centre | miss-centre |
| -- | -- | -- | -- | -- | -- |
| leaning pipe | refused, budget | refused, `mesh-tet` (facet) | 6,580 / 90,493 / 6.91 | 22,210 / 610,956 / 11.03 | refused, `mesh-tet` (Steiner point on a node) |
| torus | refused, budget | 12,984 / 180,634 / 24.99 | 12,066 / 151,376 / 21.22 | 13,438 / 200,506 / 26.02 | 13,482 / 199,377 / 19.32 |
| elliptic cylinder | 70,392 / 2,803,044 / 5.48 | 4,346 / 85,449 / 14.58 | 3,452 / 45,278 / 15.87 | 4,346 / 76,318 / 25.30 | 4,780 / 86,226 / 25.92 |
| round cylinder | 2,146 / 24,387 / 27.46 | same | same | 2,146 / 24,378 / 28.04 | same |
| `closed/loft` | 2,746 / 30,982 / 25.91 | same | same | 2,754 / 29,929 / 26.06 | same |
| `closed/pipe` | 4,952 / 55,047 / 29.51 | same | same | 4,952 / 55,025 / 28.50 | same |
| `rational.step` | 2,112 / 47,679 / 15.51 | 1,314 / 18,852 / 24.25 | 1,202 / 14,942 / 9.93 | 1,424 / 25,209 / 26.42 | 1,386 / 20,601 / 25.12 |
| Cooke Lens 1 | 1,702 / 9,714 / 29.30 | same | same | same | same |
| `closed/loft_hole` | 5,426 / 134,918 / 25.69 | not run | 5,226 / 121,315 / 25.25 | not run | not run |

Surface of the face that takes the points: triangles under 20 degrees, smallest angle (final boundary).

| Part | main | A | C | centre | miss-centre |
| -- | -- | -- | -- | -- | -- |
| leaning pipe, side | no surface | 621, 1.51 | 508, 0.05 | 118, 0.07 | not measured |
| torus | no surface | 106, 3.58 | 172, 1.92 | 4, 5.78 | 4, 13.20 |
| elliptic, side | 9,390, 0.00 | 132, 0.50 | 136, 0.44 | 0, 20.01 | 0, 20.00 |
| `rational.step` face 2 | 154, 0.20 | 19, 6.87 | 27, 0.78 | 0, 20.05 | 0, 20.29 |

C's volumes: pipe 203.074 (99.56 % of 203.980), torus 1239.890 (99.70 %), elliptic 470.417 (99.83 %). Wall: 7.6, 5.4
and 1.7 s.

![Surface meshes at 3 mm, thin triangles in red: rational.step today and under C; the elliptic cylinder, leaning pipe and squashed torus under C](rules.png)

The meshes themselves (`probe.md`, The picture). Look at `rational.step`'s curved top: fewer triangles under C, with the thin ones left at its edge.

## The other B-spline fixtures, main and C

From `fixtures/step/`, 3 mm, run 2026-12-31 for #3675. Each cell: boundary triangles / tets / smallest dihedral. C
changes none; every mesh passed all six checks with the same volume under both.

| Fixture | main | C |
| -- | -- | -- |
| `band` | 2,214 / 25,355 / 28.66 | same |
| `band_skew` | 2,194 / 24,793 / 29.55 | same |
| `gap` | 152 / 386 / 30.09 | same |
| `pole_row` | 90 / 131 / 30.11 | same |

Two more closed B-spline fixtures have no mesh under either, for reasons the angle rule does not reach:
`closed/dome` is refused by the surface mesher (`not implemented: rumi_mesh_surf::mesh: sized pole face wider than its
chart`), and `closed/ellipsoid_hole` by the STEP reader (`Unsupported { entity: "BOUNDED_SURFACE", id: 34 }`; its
refused read is what the fixture is for, `fixtures/README.md`).

## The row's bounds

| Bound | A | C | centre | miss-centre |
| -- | -- | -- | -- | -- |
| No face over 10,000 points | met | **met** (largest 6,033, torus) | **missed** (pipe side 10,975) | met where measured |
| Every check passing | **missed** (pipe) | **met** | met | **missed** (pipe) |
| Elliptic at most twice the round cylinder's tets | **missed**, 3.50 | **met**, 1.86 | **missed**, 3.13 | **missed**, 3.54 |

The plan's switch signal also names a smaller smallest angle on a compared fixture: C does that on `rational.step`
(15.51 to 9.93) and, slightly, `closed/loft_hole` (25.69 to 25.25). No compared fixture gets over a tenth more tets.

## Beyond the bounds

- C on the leaning pipe at other sizes: meshes at 2, 2.5, 3.5 and 4 mm too (91,122, 94,457, 88,060 and 99,735 tets;
  smallest 17.19, 9.39, 11.42, 14.55). `centre` meshes all four as well, with 447,925 to 714,357 tets.
- Chord 0.04 mm under C: elliptic 14,692 tets (smallest 8.74, `under-bar`), round 3,766: 3.90 times (A: 6.38).
- The holed elliptic cylinder under C: 66,886 tets, volume 455.036 (99.84 %), smallest 20.94, `pass`.
- **When C stops.** The count also "does not fall" while it is zero, or rising as the face is refined for the chord.
  The stop in the last triangulation of each face (the one that makes its mesh; `surf-*-stop.log`):

  | Face | Points at the stop | Thin triangles | Chord-bad open | Thin count, last rounds |
  | -- | -- | -- | -- | -- |
  | torus | 1,897 | 24 | 2,553 | 4, 0, 6, 20, 24 |
  | `rational.step` face 2 | 224 | 5 | 229 | 0, 0, 3, 5 |
  | elliptic, side | 1,367 | 91 | 354 | 9, 14, 37, 91 |
  | leaning pipe, side | 608 | 87 | 663 | 22, 40, 56, 87 |

  Earlier, discarded triangulations stop elsewhere (the torus's first at 901 points with no thin triangle). With the
  angle rule off (`RUMI_FLOOR=0.01`, run for #3675) the torus's surface has 12,056 triangles against C's 12,058 (both
  read before the volume mesher, which makes C's 12,058 the 12,066 of the parts table: 4 more boundary points), and
  `rational.step`'s face 2 has the same 909 triangles, 27 thin, smallest 0.78 degrees as under C (13,400 tets, 9.89
  degrees; C 14,942, 9.93). So on such a face C is close to having no angle rule. How often this happens on the corpus
  is not measured.
- **A variant that ignores rounds with no thin triangle gains nothing** (`RUMI_FIX=stop-nonzero`, run for #3676; such a
  round neither counts nor becomes the count the next is compared with). On the elliptic cylinder and the leaning pipe
  the triangles, tets and smallest dihedral are C's. The other two (the same build gives C's numbers under `stop`):

  | Part | Rule | Boundary triangles / tets / smallest dihedral | Thin, smallest angle | Last triangulation stops at |
  | -- | -- | -- | -- | -- |
  | torus | C | 12,066 / 151,376 / 21.22 | 172, 1.92 | 1,897 points, 24 thin |
  | torus | variant | 12,044 / 151,362 / 18.43 | 170, 1.80 | 1,902 points, 26 thin |
  | `rational.step` | C | 1,202 / 14,942 / 9.93 | 27, 0.78 (face 2) | 224 points, 5 thin |
  | `rational.step` | variant | 1,230 / 15,053 / 9.94 | 30, 0.78 (face 2) | 397 points, 16 thin |

  Both rules pass every mesh check on all four. `rational.step`'s last triangulation does stop later (thin 0, 3, 5, 10,
  16), and the part stays `under-bar`.

## The pipe's refusal

With the angle rule off (floor 0.01 degrees, on main and under A) `mesh-tet` still refuses the leaning pipe:
`no progress: a Steiner point on edge (3144, 3306) (tag brep:2) falls on an existing node`. So the leftover thin
triangles are not the only thing it cannot take; C's surface meshes with 508 of them (smallest 0.05 degrees). Why
`mesh-tet` refuses some of this pipe's surfaces and not others is unknown.

## Tests and the NIST tier, main and C

| Suite | main | C |
| -- | -- | -- |
| `rumi-mesh-surf`, all tests | 154 pass | 154 pass |
| `rumi-mesh-inhouse`, all tests | 221 pass | 221 pass |
| its two ignored tests, on the fetched tier (`graded_stc08`, `round_cap`) | pass (12.22 % of tets under 25 degrees) | pass (12.20 %) |
| `rumi-mesh-score --test committed` | pass | pass |

No test, expected value or baseline outcome moves. NIST parts, tets and smallest dihedral:

| Part | Outcome (both) | main | C |
| -- | -- | -- | -- |
| ctc_01 | pass | 1,868,037, 19.5 | 1,860,705, 22.9 |
| ctc_03 | under-bar | 397,262, 13.9 | 397,679, **12.4** |
| ctc_05 | under-bar | 2,446,101, 11.3 | 2,360,814, 13.4 |
| ftc_06 | under-bar | 3,290,382, 9.8 | 3,290,953, 11.3 |
| ftc_07 | over-budget | no mesh | no mesh |
| ftc_09 | pass | 680,574, 25.3 | 679,350, **22.5** |
| ftc_10 | pass | 5,584,524, 15.5 | 5,545,876, 21.4 |
| ftc_11 | pass | 381,952, 17.1 | 382,930, 21.7 |

#3438 (the spline fillet on ftc_10) is not settled by this: the tier records no face angle.

## Not measured (#3670)

- `centre` and `miss-centre` on the tests and the tier; `centre`, `miss-centre` and A on `closed/loft_hole`.
- The tests of other crates that mesh in-house (`rumi-cli`, the MCP servers), and `rumi-mesh-score`'s other tests.
- A stop that does not latch (one that can restart). `stop-nonzero` (#3676) on the tests, the tier and the other parts.
- #2831's unsized run under a candidate: every candidate acts only in the sized loop.
