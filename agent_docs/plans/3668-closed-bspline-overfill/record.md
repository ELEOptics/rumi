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
- Face points are distinct boundary nodes of the face. "Under 20" and "surface angle" are read on the final boundary
  triangles, after step 6's flip pass; the plan's counts of thin triangles (1,293 on the pipe's side, 191 on the torus)
  are the refinement loop's, before it.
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
| round cylinder | main | 0 (side): 1,942, 1,021 | 0, 20.13 | 24,387 | 783.970 (99.82 %) | 27.46 | 6/6 | 0.65 CPU s |
| round cylinder | removed | 0: 1,942, 1,021 | 0, 20.13 | 24,387 | 783.970 (99.82 %) | 27.46 | 6/6 | 0.67 CPU s |
| round cylinder | Gmsh | side (`gmsh:1`): 276, 157 | 0, 42.29 | 911 | 774.759 (98.65 %) | 14.42 | 6/6 | 0.19 s |
| `closed/pipe` | main | 1 (side): 4,844, 2,454 | 0, 20.39 | 55,047 | 287.216 (99.56 %) | 29.51 | 6/6 | 1.91 CPU s |
| `closed/pipe` | removed | 1: 4,844, 2,454 | 0, 20.39 | 55,047 | 287.216 (99.56 %) | 29.51 | 6/6 | 1.89 CPU s |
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
| elliptic cylinder | 0, the side | 265,744 of 539,078 | 6,856 of 13,311 (last with asks) | 192 of 235 |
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
