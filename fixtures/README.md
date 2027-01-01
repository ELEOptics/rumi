# Fixtures

Every fixture records its source and how it was made (`agent_docs/testing/README.md`, Fixture layout).

## `step/`

| File | What | Source | Made with |
| -- | -- | -- | -- |
| `bar.step` | box 10 × 10 × 100 mm at the origin, mm units, 6 faces (O1, plan #4) | `bar.geo` | Gmsh 4.15.2 (`pip install gmsh==4.15.2`), 2026-09-26 |
| `two_slab.step` | 10 × 10 × 30 mm solid `metal` under 10 × 10 × 20 mm solid `glass`, touching on z = 30 mm, mm units; solids named by their `PRODUCT` lines, faces unnamed (O1, plan #60) | `two_slab.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-10-05 |
| `two_slab.faces.json` | face map for `two_slab.step` (`crates/rumi-mesh-gmsh/README.md`): `glass:top` at (5, 5, 50) mm, `metal:bottom` at (5, 5, 0) mm | the slab geometry above | by hand, 2026-10-05 |
| `bolt/bolted_joint.step` | two 40 x 40 x 10 mm plates, `plate_bottom` (z 0 to 10) under `plate_top` (z 10 to 20), each with a 5 mm radius clearance hole about (20, 20), clamped by one bolt of 4 mm shank radius as two solids meeting on z = 5 inside the bottom plate's hole: `bolt_head` (head of 8 mm radius, z 20 to 24, and the shank above z = 5) and `bolt_nut` (the shank below z = 5 and the nut of 8 mm radius, z -4 to 0); mm units; solids named by their `PRODUCT` lines (plan #3304, #3309). Own directory: tests count the files of `step/` | `bolt/bolted_joint.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-12-16 |
| `bolt/bolted_joint.faces.json` | face map for `bolted_joint.step`: `plate_bottom:bottom` at (5, 5, 0) mm, the face the thermal run holds | the joint geometry above | by hand, 2026-12-16 |
| `sphere.step` | solid sphere of R = 10 mm centred at the origin, mm units, one face; the solid named `sphere` by its `PRODUCT` line (O3, plan #133) | `sphere.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-10-06 |
| `sphere.faces.json` | face map for `sphere.step`: `sphere:outer` at (0, 10, 0) mm, off the OCC seam (y = 0, x > 0) and the poles (±z) | the sphere geometry above | by hand, 2026-10-06 |
| `triplet.step` | barrel and three convex-spherical lenses, mm units; solids `barrel`, `lens1`, `lens2`, `lens3` by their `PRODUCT` lines. Each lens has its Cooke bbox's rim radius and z range (box radii of the untrimmed optical surfaces, not the Cooke's lenses: its rims are r 12.43, 6.526, 9.81 against the Cooke's 9.500, 5.000, 7.500, and its Lens 2 is convex where the Cooke's is biconcave; `12-cad-healing.md`, "Lens 2 at the micrometre scale"), a planar annular flat on its seat side bonded to a coplanar barrel shoulder, and its rim 0.5 mm clear of the bore (O1, O2, plan #422) | `triplet.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-10-11 |
| `triplet.faces.json` | face map for `triplet.step`: `opt:0` ... `opt:5`, phos-core's interface indices (ADR-0023), the optical faces in order along +Z, each at (0, a/2, z) mm, computed by `triplet.py` (off the OCC seam) | `triplet.py` | `python3 triplet.py`, 2026-10-12 |
| `overlap3.step` | solids `a` and `b`, 10 mm cubes overlapping 5 mm in x and uncut, and `c`, a 10 mm cube apart with the highest tag, mm units, named by their `PRODUCT` lines; shows a dropped solid's name must not return on a fragment piece (CR #672, plan #659) | `overlap3.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-10-14 |
| `cutters.step` | solids `bar` (30 × 10 × 10 mm), `knife` (10 mm slab across `bar`'s section at x = 10 to 20) and `core`, a 2 mm cube inside `knife`, mm units, named by their `PRODUCT` lines; cutting `core` by `knife` consumes it and `bar` by `knife` splits it in two (#676, plan #659) | `cutters.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-10-14 |
| `gap.step` | 10 mm cube, mm units, 6 faces, 12 edges: the top face a bicubic `B_SPLINE_SURFACE_WITH_KNOTS`, its four rim edges `B_SPLINE_CURVE_WITH_KNOTS`, the rest planes and lines (the shape of `bspline_cap_step` in `crates/rumi-step/src/topology.rs`); the `VERTEX_POINT` at (0, 0, 10) moved 10 µm to z = 10.01, a 10 µm gap to the two B-spline edges that meet there. `rumi-step` `read` reads it and lists the moved corner in `widened` (ADR-0045); OCCT reads one closed cube of volume 1000 mm³ (O3, plan #1208) | `gap.py` | `python3 gap.py`, 2026-10-29 |
| `boss.step` | 20 x 20 x 5 mm plate with a cylindrical boss (R = 5 mm, 10 mm tall) on its top face, mm units, one `PRODUCT` named `boss`; the boss's top rim filleted at 1 mm (convex, a `TOROIDAL_SURFACE` of major 4, minor 1) and its foot filleted at 1 mm (concave, major 6, minor 1). OCCT reads 10 faces, 19 edges, volume 2786.0005 mm³ (O1, plan #1366) | `boss.py` | `python3 boss.py`, Gmsh 4.15.2 Python API, 2026-10-29 |
| `rational.step` | 10 x 10 x 10 mm box (z = 0 to 10) topped by a rational biquadratic patch over the 10 mm square, mm units, one `PRODUCT` named `rational`; the 3 x 3 net has the points at (5, 0) and (5, 5) lifted to z = 13, weights `[1,2,1, 1,2,1, 1,1,1]` (rows in y). The top face is a `RATIONAL_B_SPLINE_SURFACE`, its rim edges include a `RATIONAL_B_SPLINE_CURVE`. OCCT reads 6 faces, 12 edges, volume 1086.4861 mm³ (O3, plan #1366) | `rational.py` | `python3 rational.py`, Gmsh 4.15.2 Python API, 2026-10-30 |
| `ring.step` | ring of inner radius 9 mm, outer 12 mm, 2.5 mm long about +z from z = 0, mm units, one `PRODUCT` named `ring`: 4 faces (2 planes, 2 cylinders with OCC's seam edges); the generated `rumi_parts::Ring` of the same size is compared with it as `rumi_step::read` gives it (`crates/rumi-parts/tests/seam_free.rs`) | `ring.py` | `python3 ring.py`, Gmsh 4.15.2 Python API, 2026-12-09 |
| `Cooke Triplet Barrel Demo.step` | Onshape export of a Cooke triplet in its barrel (E1-07). Unhealed it does not mesh: Lens 2's rim fails with `PLC Error`, Lens 1 and Lens 3 overlap the barrel, and no lens shares a face with it (`agent_docs/knowledge/12-cad-healing.md`, Defect table). With its heal map it meshes Lens 1 and Lens 3 in the barrel (plan #659, ADR-0022); the STEP is kept as is | Onshape export, by hand | Onshape, before 2026-10 |
| `Cooke Triplet Barrel Demo.heal.json` | heal map for the Cooke STEP: drop `Lens 2` and `Image Plane`, cut the barrel by `Lens 1` and by `Lens 3` | `agent_docs/knowledge/12-cad-healing.md` | by hand, 2026-10-13 |
| `Cooke Triplet Barrel Demo.faces.json` | face map for the Cooke STEP: `opt:0`, `opt:1` (Lens 1) and `opt:4`, `opt:5` (Lens 3), ADR-0023's numbering along +Z, each at the mid-aperture point (table below) | the STEP's own faces | Gmsh 4.15.2 `getClosestPoint`, 2026-10-13 |
| `<stem>.oracle.json` (`bar`, `two_slab`, `sphere`, `triplet`, `overlap3`, `cutters`, `gap`, `boss`, `rational`, `apex`, `octant`, `seam_fillet`, `closure_gap`, `band`, `band_skew`, `beyond`, `beyond_far`, `pole_row`, `hex_prism`, `cut_hole`, `ring`, `Cooke Triplet Barrel Demo`) | what `rumi_mesh_gmsh::step_import` recorded for the matching `.step`: per volume its faces, edges, degenerate edges, `bbox` and `tessellation_bbox`; the free curves; the Gmsh and OCCT versions. `rumi-step`'s tests read them | Gmsh 4.15.2's `occ` kernel, `summary.json` as recorded | `step_import`; re-recording: `agent_docs/oracles/gmsh.md`, "step_import" |
| `<stem>.mass.json` (the same stems) | OCCT's mass properties per volume from `step_import`: `area` (mm², the sum over its faces), `volume` (mm³), `centroid` (mm). A sibling of `.oracle.json`, which stays untouched | Gmsh 4.15.2's `occ` kernel (`getMass`, `getCenterOfMass`), `mass.json` as recorded | `step_import`; re-recording as for `.oracle.json`, copying `mass.json` |
| `<stem>.props.json` (the `.oracle.json` stems except `gap`, `boss`, `rational`, `apex`, `octant`, `seam_fillet`, `closure_gap`, `band`, `band_skew`, `beyond`, `beyond_far`, `pole_row`, `hex_prism`, `cut_hole` and `ring`, which have no Onshape part) | Onshape's mass properties per part, keyed by STEP product name: `volume_mm3`, `area_mm2`, `centroid_mm`. The oracle of O5 (plan #965); `rumi-step`'s `mass_properties_match_onshape` reads them | [the comment on plan issue #965](https://github.com/ELEOptics/rumi/issues/965#issuecomment-6387889158), values as posted | Onshape API via `tools/oracle-onshape/mass.py` (#1026, #1035), transcribed 2026-10-24 |

Regenerate, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
gmsh bar.geo -0 -o bar.step -format step
```

The STEP header carries a timestamp, so a regenerated file differs in its `FILE_NAME` line only.
Committed `bar.step`: SHA-256 `431f3117501a11df3034dbf89c481f7382e7aa768819c782e016450c276de946`.

`two_slab.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 two_slab.py
```

Gmsh writes no entity names to STEP (spike #62), so the script renames the `PRODUCT` lines after
`gmsh.write` and pins the `FILE_NAME` timestamp: a regenerated file is identical byte for byte.
Committed `two_slab.step`: SHA-256 `b5dc4abc0a40cc7837f37a312b8fa4bedcf437b8084359944190c296716d41ad`.

`bolt/bolted_joint.step`, from `fixtures/step/bolt/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 bolted_joint.py
```

Same renaming and `FILE_NAME` pin as `two_slab.py`. Committed `bolted_joint.step`: SHA-256 `dcf40a7c626911a4a86a7083088e3f437ba2147713b1757ce946bc24fd8df924`.

`sphere.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 sphere.py
```

As `two_slab.py`: the script renames the lone `PRODUCT` to `sphere` and pins the `FILE_NAME` timestamp.
Committed `sphere.step`: SHA-256 `47635a6b3679cb51530f45233f3648459513b3a33aa0866f952312479214bcda`.

`triplet.step` and `triplet.faces.json`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 triplet.py
```

As `two_slab.py`: the script renames the `PRODUCT` lines and pins the `FILE_NAME` timestamp; it also writes the
face map. Committed `triplet.step`: SHA-256 `70564846dbefa789312d6420f29c1c90aaba23b32e4d96042e0d550555ccbb23`.
Committed `triplet.faces.json`: SHA-256 `8785ddabcc4964ddd9590bc6b0232b10d2e821febd0a72402556d94c983aa10e`.

`overlap3.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 overlap3.py
```

As `two_slab.py`: the script renames the `PRODUCT` lines and pins the `FILE_NAME` timestamp.
Committed `overlap3.step`: SHA-256 `babfc88d172d2cff46809ed33a5c9a2299e47cdb122ff4d222bbaad94051f275`.

`cutters.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 cutters.py
```

As `overlap3.py`. Committed `cutters.step`: SHA-256 `e3bd83ce68625e548474c069696ea908d5914bf4a96b8d4721232c705dce5a59`.

`gap.step`, from `fixtures/step/`:

```sh
python3 gap.py
```

The script writes the Part 21 text itself (no Gmsh needed) with `FILE_NAME` pinned: a regenerated file is identical byte for byte.
Committed `gap.step`: SHA-256 `faa8a57db1c15d54c1e9c62edbc45b9320990d26f38584e913471153b67e4004`.
`gap.oracle.json` and `gap.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`boss.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 boss.py
```

As `sphere.py`: the script renames the lone `PRODUCT` to `boss` and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte.
Committed `boss.step`: SHA-256 `3e6fe35081e4e3668eb3580262c7be46548ea45c0366acac7c7901bec70aae73`.
`boss.oracle.json` and `boss.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`rational.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 rational.py
```

As `boss.py`: the script renames the lone `PRODUCT` to `rational` and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte.
Committed `rational.step`: SHA-256 `fa72580b6c527fcad7a1cb22be514d4fcd9193644fab531a8c8778170bb4635f`.
`rational.oracle.json` and `rational.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`apex.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 apex.py
```

A solid cone with radius 0 at its placement (the apex at the origin) growing to 5 mm at z = 10 mm (`addCone(0, 0, 0, 0, 0, 10, 0, 5)`); Gmsh writes a `CONICAL_SURFACE` of radius 0 (plan #1569, O2). As `boss.py`: the script renames the lone `PRODUCT` to `apex` and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte.
Committed `apex.step`: SHA-256 `4e63191892a1e4a3e82514d98169fbdaef8646f9b4e6da8abdec20d55572cdb4`.
`apex.oracle.json` and `apex.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`cone/apex_wide.step`, from `fixtures/step/cone/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 apex_wide.py
```

As `apex.step`, a solid cone with its apex at the origin, but growing to 10 tan(60 degrees) mm (17.32 mm) at z = 10 mm (`addCone(0, 0, 0, 0, 0, 10, 0, 10 * tan(60 degrees))`), so its half-angle is 60 degrees and its outward normals tilt 30 degrees from its axis: a cone's apex inside E4-05 step 4's 45-degree chart limit (row pole-face, `crates/rumi-mesh-surf/tests/cone_apex.rs`). In its own directory because the tests that read every file of `fixtures/step/` count them. The script renames the lone `PRODUCT` to `apex_wide` and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte.
Committed `cone/apex_wide.step`: SHA-256 `1d38f2165ce7f32f32b594c66549dc5440251fc04412ae79f77b99e82071a1a0`.

`cone/frustum.step` and `cone/countersunk.step`, from `fixtures/step/cone/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 truncated.py
```

Cones cut off before their apex, whose face OpenCASCADE closes with a seam edge used twice (#3526, `crates/rumi-step/tests/cone_seam.rs` and `crates/rumi-mesh-inhouse/tests/cone_seam.rs`). `frustum` is a solid cone of radius 10 mm at z = 0 and 5 mm at z = 10 mm (`addCone(0, 0, 0, 0, 0, 10, 10, 5)`). `countersunk` is a 30 x 30 x 8 mm plate (x, y in -15..15, z from 0) with a through hole of radius 3 mm and a countersink widening from radius 3 mm at z = 4 mm to 7 mm at z = 8 mm. The script renames each file's lone `PRODUCT` and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte. No `.oracle.json` or `.mass.json`: both have closed forms.
Committed `cone/frustum.step`: SHA-256 `5af0e11b99ad81bd41527b72c08e78c8c6602a4d0ce239e3217479f06bc55fba`.
Committed `cone/countersunk.step`: SHA-256 `29fb3ea540ed1a65bf74f65505620041fa86de42bf6c861f8b8a0ba410ffaae9`.

`closed/loft.step`, `closed/pipe.step`, `closed/dome.step`, `closed/loft_hole.step` and `closed/ellipsoid_hole.step`, from `fixtures/step/closed/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 closed.py
```

Solids whose curved side is one B-spline face that closes on itself, with a seam edge OpenCASCADE writes (#3560, `crates/rumi-step/tests/own_seam.rs` and `crates/rumi-mesh-inhouse/tests/own_seam.rs`). `loft` runs through circles of radius 10 mm at the origin and 6 mm at (4, 0, 10). `pipe` is a disk of radius 2 mm at the origin swept along the quadratic Bezier (0, 0, 0), (0, 0, 10), (0, 10, 20). `dome` is a half ball of radius 10 mm (`addSphere(0, 0, 0, 10, -1, 0)`) scaled by 0.7 in y and 0.5 in z. `loft_hole` is `loft` less a cylinder of radius 1 mm from (0, 0, 5) along +x, across the seam; its volume has no closed form, and the script prints OpenCASCADE's, 2021.1405 mm^3. `ellipsoid_hole` (#3601) is a ball of radius 10 mm scaled as `dome` is, less a cylinder of radius 1 mm from the origin along +x, across the seam; its read is refused. The script renames each file's lone `PRODUCT` and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte. No `.oracle.json` or `.mass.json`: three have closed forms, one is refused, and no test sweeps this folder.
Committed `closed/loft.step`: SHA-256 `1d473b8ec90e21f9530ab3e587f226447cf95f0bf804b29252ef575101c4cd63`.
Committed `closed/pipe.step`: SHA-256 `d1b5a88b3ef6dd585d65375a9f66ca5826d75ec64b6300163b0b564e28f4ec8d`.
Committed `closed/dome.step`: SHA-256 `abe77801f86ef428e0efc38a6fc9ab9a4970909feaf55a15e45ec22ad82b8b33`.
Committed `closed/loft_hole.step`: SHA-256 `38e1d75e0e09b4058ced8f18c16f1a961260164615cb4660f7ae4bfbc047c116`.
Committed `closed/ellipsoid_hole.step`: SHA-256 `7dac4b951bd292a90f6afeb3f44b19407ea1fed2973c00c665d915db30f12a8f`.

`thin/thin_plate.step`, from `fixtures/step/thin/` with the Gmsh venv's `bin` on `PATH`:

```sh
gmsh thin_plate.geo -0 -o thin_plate.step -format step
```

A 120 x 120 x 2 mm plate at the origin (`Box(1) = {0, 0, 0, 120, 120, 2}`, OpenCASCADE), 6 planar faces: a wall 2 mm
thick, 60 times thinner than it is wide (row graded-surface, the thin-wall cap; `crates/rumi-mesh-inhouse/tests/thin_wall.rs`).
In its own directory because the tests that read every file of `fixtures/step/` count them (`rumi-step`'s
`no_mass_residual_rises` holds one figure per solid there). Made with Gmsh 4.15.2, 2026-12-19; the `FILE_NAME`
timestamp is not pinned, so a regenerated file differs in that line.
Committed `thin/thin_plate.step`: SHA-256 `5ff6942b5ba30bb0e47306695af6a39a6668d01bdf142791f2faf799566528f9`.
`thin/thin_plate.oracle.json` and `thin/thin_plate.mass.json` are `summary.json` and `mass.json` of `step_import` run on
it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`: one volume, 6 faces, 12 edges, area
29,760 mm², volume 28,800 mm³, centroid (60, 60, 1) mm.

`thin/sheet.step`, from `fixtures/step/thin/` with the Gmsh venv's `bin` on `PATH`:

```sh
gmsh sheet.geo -0 -o sheet.step -format step
```

A 360 x 360 x 0.3 mm sheet at the origin (`Box(1) = {0, 0, 0, 360, 360, 0.3}`, OpenCASCADE), 6 planar faces: a wall 1,200
times thinner than it is wide, too thin for the thin-wall cap to help at 30 mm (row graded-surface;
`crates/rumi-mesh-inhouse/tests/thin_wall.rs`). Made as the plate, 2026-12-22; its `FILE_NAME` timestamp is not pinned either.
Committed `thin/sheet.step`: SHA-256 `16bb8312327647a7e6ab6bb60514bffccc05d4d98731682e5cc8361fcf2e993d`. `thin/sheet.oracle.json` and
`thin/sheet.mass.json` are recorded as the plate's.

`thin/thin_fin.step`, from `fixtures/step/thin/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 thin_fin.py
```

Two solids touching on x = 0: `block`, 10 x 10 x 10 mm on x = -10 to 0, and `finned`, a 5 x 10 x 10 mm slab fused with a
fin 0.5 mm thick and 20 mm long at its foot, 6 and 8 planar faces (row graded-surface, the thin-wall cap on bonded solids;
`crates/rumi-mesh-inhouse/tests/bonded_thin_wall.rs`). The fin's bottom continues the slab's, so the wall lies next to the
edge x = z = 0 the solids share. As `two_slab.py`: the script renames the `PRODUCT` lines and pins the `FILE_NAME`
timestamp, so a regenerated file is identical byte for byte. Made with Gmsh 4.15.2, 2026-12-22.
Committed `thin/thin_fin.step`: SHA-256 `ac3e26b58d0124d99701eceeb5212721ce92947ee41c0bfaeb79e16d57210a71`.
`thin/thin_fin.oracle.json` and `thin/thin_fin.mass.json` are recorded as the plate's.

`octant.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 octant.py
```

The sphere octant x, y, z >= 0 of radius 5 mm at the origin (`addSphere(0, 0, 0, 5, 1, 0, pi/2, pi/2)`): a spherical patch with a vertex at its pole (0, 0, 5) and three planar quarter-discs (plan #1752, O2, case A). As `apex.py`: the script renames the lone `PRODUCT` to `octant` and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte.
Committed `octant.step`: SHA-256 `8e036ab2350c624496fa6c206fddc2056e6344b7aa6d51fba783f98d711e5027`.
`octant.oracle.json` and `octant.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`seam_fillet.step`, from `fixtures/step/`:

```sh
python3 seam_fillet.py
```

A solid of four faces (the circular segment under a cylinder fillet) whose cylinder face is the fillet face #2953 of NIST FTC 7 ap242-e2, with that file's numbers: radius 0.06 mm, 4.5 mm long, 6 edges (two lines, two circles, two degree 5 `B_SPLINE_CURVE_WITH_KNOTS` longer than their vertices), vertices at `u = 0` mid-loop, running from -22.5 to +22.5 degrees. Its two flat caps and the plane of the chord are our own, and the declared uncertainty is the file's 0.127 mm (plan #1752, O3, case B, CR #1803). `rumi_step::read` refuses it `LoopNotClosed` (face #173, gap 0.0395 mm) until case B reads; OCCT reads one volume of 6.4e-4 mm³. The script writes the Part 21 text itself (no Gmsh needed) with `FILE_NAME` pinned: a regenerated file is identical byte for byte.
Committed `seam_fillet.step`: SHA-256 `9d91a4448ef9eb497b65bb35689578314ad039af88505af7b9ff10b4688997a8`.
`seam_fillet.oracle.json` and `seam_fillet.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`closure_gap.step`, from `fixtures/step/`:

```sh
python3 closure_gap.py
```

A quarter cylinder (x, y >= 0, radius 5 mm, 10 mm tall) of five faces whose cylinder face has the 4-edge loop of NIST FTC 11 ap242-e2's refused face: two cubic `B_SPLINE_CURVE_WITH_KNOTS` arcs (the fitted path) lying up to 2.5e-3 mm outside the cylinder, above the 1e-3 mm edge tolerance and within the declared 5e-3 mm, the bottom arc starting 2.79e-3 mm along the arc from the vertex the vertical line ends at, so the fitted loop misses closing by 3.1e-3 mm (plan #1752, O3, case C). `rumi_step::read` refuses it `LoopNotClosed` (gap 3.1e-3 mm) until case C reads; OCCT reads one volume of 196.399 mm³. The script writes the Part 21 text itself (no Gmsh needed) with `FILE_NAME` pinned: a regenerated file is identical byte for byte.
Committed `closure_gap.step`: SHA-256 `54a5334d9a9719d4fe90d6c9e46e90e543749d9e87293e47a3aa5e52f7afeea5`.
`closure_gap.oracle.json` and `closure_gap.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`beyond.step` and `beyond_far.step`, from `fixtures/step/`:

```sh
python3 beyond.py
```

A 10 mm cube declaring a distance accuracy of 5e-3 mm, its top face a plane and its top edge from (0, 0, 10) to (10, 0, 10) a cubic `B_SPLINE_CURVE_WITH_KNOTS` whose two inner control points are raised normal to the face, so the curve peaks at 0.75 of the raise above it: 7.5e-3 mm (1.5 times the declared value) in `beyond.step`, 1.5e-2 mm (3 times) in `beyond_far.step`. The other eleven edges are `LINE`s ending on their vertices. `read` and `read_healed` read both and report the edge (O4, ADR-0041, ADR-0045). OCCT reads one volume of 1000.083 mm³ and 1000.167 mm³. The script writes the Part 21 text itself (no Gmsh needed) with `FILE_NAME` pinned: a regenerated file is identical byte for byte.
Committed: `beyond.step` SHA-256 `1e828d54e5b694186bd776ed201c2d12d700c3698912b1b5092d5b9d74cf3e80`, `beyond_far.step` SHA-256 `48a84bbbdaba62fca80475894439905241b4e7430c114b668a2d01316309bef0`.
`beyond.oracle.json`, `beyond.mass.json` and the `beyond_far` pair are `summary.json` and `mass.json` of `step_import` run on them (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`band.step`, from `fixtures/step/`:

```sh
python3 band.py
```

A cylinder (radius 5 mm, about 10 mm tall) of three faces: a rational `B_SPLINE_SURFACE_WITH_KNOTS` band (degree 1 x 2, closed in `v`, eight arcs) bounded by two `FACE_BOUND`s of one closed edge each (ellipses, since both caps tilt by atan(0.05 / 5)), no `FACE_OUTER_BOUND`, no seam edge, as the bands of NIST CTC 2 ap203 (plan #1752, O3, case D, CR #1803). `rumi_step::read` refuses it `OuterBound` (face #163), CTC 2 ap203's refusal, until case D reads; OCCT reads one volume of 777.27 mm³. The script writes the Part 21 text itself (no Gmsh needed) with `FILE_NAME` pinned: a regenerated file is identical byte for byte. Eight arcs, not the minimum four: with four, OCCT's mass of the band is off by 0.069 mm in the centroid x; with eight, 0.0054 mm (for the untilted form).
Committed `band.step`: SHA-256 `819a4f72819f4248038c3e36e7440e43d0f4e0976621bb3aed64c6d7a9aa9381`.
`band.oracle.json` and `band.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`band_skew.step`, from `fixtures/step/`:

```sh
python3 band_skew.py
```

`band.py` with the skew lines, a copy so that `band.py` stays untouched (plan #1914, O3, case G, CR #1941): the same cylinder of three faces, but the band is 14 mm tall (rows at `z` = -2 and 12, so both rims lie inside the surface in the ruled direction) and the rims' vertices sit at 0.6 and 1.2 rad round the closed direction, neither at its end, as NIST CTC 2 ap203's bands do. OCCT reads 3 faces and 4 edges (the seam, and a split of the second rim) and one volume of 777.48 mm³. `rumi_step::read` reads it since #1843 (`band_skew_matches_the_oracle`). No Gmsh needed; `FILE_NAME` is pinned.
Committed `band_skew.step`: SHA-256 `8ecdd031e00d2c547bc5a037b6ebfa6603415a52982c3182d517889ebdbfa27f`.
`band_skew.oracle.json` and `band_skew.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`pole_row.step`, from `fixtures/step/`:

```sh
python3 pole_row.py
```

A square pyramid (base 10 x 10 mm at z = 0, apex (0, 0, 10) mm, 333.3 mm³) modelled on NIST CTC 2 ap242-e2 face #2891: its four sides are degree 1 x 2 `B_SPLINE_SURFACE_WITH_KNOTS` (unit weights; OCCT 7.8 drops the form without the rational part) with a collinear middle control column, so they are flat but not classed as planes by `fit_from`, and their `u = 0` row is collapsed onto the apex. One apex edge is a cubic `B_SPLINE_CURVE_WITH_KNOTS`; the base is a plane (plan #1914, O2, case F). `rumi_step::read` refuses it with `Nurbs` ("singular Jacobian at (0, 0), a pole or an apex") from the 8-sample `interpolate` loop, as it does CTC 2 ap242-e2, until case F is mapped; OCCT reads one volume of 333.33 mm³. The script writes the Part 21 text itself (no Gmsh needed) with `FILE_NAME` pinned: a regenerated file is identical byte for byte.
Committed `pole_row.step`: SHA-256 `9b259130a045115d475bf93d8f77f66ebf865b166bf3a72b8618c5d48d530fab`.
`pole_row.oracle.json` and `pole_row.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`hex_prism.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 hex_prism.py
```

The hexagonal prism of `surf.py`'s `build_hex` (plan #2351, M1, O1): the hexagon (+-10, 0), (+-5, +-8.75) mm extruded 10 mm (z = 0 to 10), 8 planar faces, one `PRODUCT` named `hex_prism`; OCCT reads one volume of 2625 mm³. As `boss.py`: the script renames the lone `PRODUCT` and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte.
Committed `hex_prism.step`: SHA-256 `bbf7f485df331f65c36f39bf19f334ea4eb6093d09cdb66b27b5e82469817d22`.
`hex_prism.oracle.json` and `hex_prism.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

`ring.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 ring.py
```

OCC's cut of a 9 mm cylinder from a 12 mm one, both 2.5 mm long from z = 0. As `hex_prism.py`: the script renames the lone `PRODUCT` and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte. OCCT reads one volume of 4 faces and 6 edges, 494.8008 mm³ (π (12² − 9²) 2.5).
`ring.oracle.json` and `ring.mass.json` are `summary.json` and `mass.json` of `step_import` run on it alone (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.
Committed `ring.step`: SHA-256 `4b028a7b41be8500419443f827e4b47ab30e4e33700a38551f4fb3c06c961026`.

A new `fixtures/step/*.step` is read by every test that sweeps the folder, and three need a line for it: `rumi-step`'s
`counts_follow_the_rule` reads its `<stem>.oracle.json` (record it alone: copy the file to an empty directory and run
`record_oracle` there, so no other record is rewritten), `rumi-step`'s `curve_free.rs` `BASE_RESIDUAL` wants each
solid's mass residual against `<stem>.mass.json`, and `rumi-mesh-surf`'s `seam_free.rs` `AREAS` wants each full-turn
cylinder face's area. Run `cargo test -p rumi-step -p rumi-mesh-surf` before pushing it.

`cut_hole.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 cut_hole.py
```

Two cylinders R = 10 mm, 10 mm tall, each with a radial through hole of radius 2 mm at z = 5 (plan #2664, M1, O6): `over_seam` (axis at the origin) has its hole along x, across the cylinder face's seam angle (0 rad); `clear` (axis at x = 40 mm) has its hole along y, a quarter turn from it. OCCT reads two volumes of 4 faces each, 8 and 6 edges, volumes 2891.5 and 2891.6 mm³. As `boss.py`: the script renames the `PRODUCT` lines and pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte.
Committed `cut_hole.step`: SHA-256 `a1c0d9da23acf397077a039817948d861d7747f87315dae0926ed9a75650c1b0`.
`cut_hole.oracle.json` and `cut_hole.mass.json` are `summary.json` and `mass.json` of `step_import` run on it (`agent_docs/oracles/gmsh.md`, "step_import"), the Gmsh venv's `bin` on `PATH`.

### `step/defects/`

Files with one seeded defect, in a subdirectory so that the globs over `fixtures/step/*.step` do not read them.

`surface_swap.step`, from `fixtures/step/defects/`:

```sh
python3 surface_swap.py
```

`nist/nist_ftc_11_asme1_rb.stp` with the plane face #115's surface reference set to the cylinder #72, its neighbour across edge #80 (plan #2278, O4; the first defect of plan #1994's `seed.py`). The face keeps its loops and every edge keeps its curve and vertices, so the 3D gap is zero. The script reads the NIST file and replaces one line, so a regenerated file is identical byte for byte. No Gmsh needed.
Committed `surface_swap.step`: SHA-256 `7051e4d712874b9b2e9e38a581fee91b784e9b924feec7a17ce7c2081037c915`.

### `step/review-2298/`

Four valid solids for `crates/rumi-step/tests/review_2298.rs` (the review of PR #2298), in a subdirectory so that the
globs over `fixtures/step/*.step` do not read them; they have no `.oracle.json` or `.mass.json`, the tests compare
against closed forms. All four, from `fixtures/step/review-2298/`, the Gmsh venv's `bin` on `PATH`:

```sh
python make.py
```

- `wedge.step`: a sphere of radius 5 mm with a 90 degree wedge removed, so its spherical face is a 270 degree lune
  between two meridians that meet at both poles. SHA-256 `6c53b3e4855eb6b1777f02179871f2b60981c8d6d79609e02f3d10e1dd7217d2`.
- `groove_above.step`, `groove_below.step`: a cylinder of radius 10 mm with a ring groove (a torus of major radius
  10.5 mm, minor 1 mm) and a radial hole of radius 0.25 mm drilled into the groove 0.5 mm above or below its bottom,
  so the groove is one torus face across tube angle pi with an inner loop. SHA-256
  `727533905e53b96d069a0fa04cfe4b969153145a1081ad818cf1c15541986457` and
  `aec1d5c2978562f56e86e31c9fb18c2489db306845bcb0d6c2df3d0cf5e1a2b5`.
- `oblique.step`: a cylinder of radius 10 mm cut by a 45 degree plane whose normal's azimuth is 0.3 rad, so the wall's
  upper rim is an ellipse whose top is off the seam. SHA-256 `3cc086ee20693275032a23ae85d0bc353c76f2e1cf44e48758d5318aaca4b3e7`.

The FILE_NAME timestamp is pinned, so the files regenerate byte for byte.

### `step/nist/`

Eight geometry-only AP203 files of the NIST MBE PMI test cases (ADR-0034), each with `<stem>.oracle.json` and
`<stem>.mass.json` recorded by `record_oracle` (Gmsh 4.15.2, OCCT 7.8.1): `cargo run -p rumi-mesh-gmsh --example record_oracle -- fixtures/step/nist` with the Gmsh venv on `PATH`. Unmodified copies from the archive's `AP203 geometry only/` directory. `inhouse.baseline.json`: each model's outcome on the in-house mesher at a twentieth of its bounding box's diagonal under 90 CPU seconds, or at its own size under `sizes` with the rule that sets it (ftc_09 at 1 × its thinnest wall, 1.76784 mm: CR #3319, ADR-0080), the baseline of `crates/rumi-mesh-score/tests/committed.rs` (row AZ, R11); raise a model's outcome when it improves, never lower one (ADR-0011).

| File | What | Source | Terms |
| -- | -- | -- | -- |
| `nist_ctc_01_asme1_rd.stp`, `nist_ctc_03_asme1_rc.stp`, `nist_ctc_05_asme1_rd.stp`, `nist_ftc_06_asme1_rd.stp`, `nist_ftc_07_asme1_rd.stp`, `nist_ftc_09_asme1_rd.stp`, `nist_ftc_10_asme1_rb.stp`, `nist_ftc_11_asme1_rb.stp` (2,034,597 bytes together) | NIST's CTC and FTC test parts, geometry only | `NIST-PMI-STEP-Files.zip` from https://www.nist.gov/document/nist-pmi-step-files, 13,976,599 bytes, sha256 `8fa78429e6d8d9b0d7681d223b6aa9ec98c3772185c55b1a0e3679b21c181911` (downloaded 2026-10-30) | Published for use without any restrictions. Acknowledgement (the archive's `README.txt`): "The STEP AP203 and AP242 files were generated from the CTC and FTC CAD models used in the NIST MBE PMI Validation and Conformance Testing project." Not reference-quality STEP: NIST says they may carry syntax errors. |

## `bar/`

The constrained bar with `"export": "regions"`: requests and recorded exports carrying a region's nodes, cells,
fields, peak tensile stress and the supports' reactions (roadmap row `export-fields`, ADR-0062). Layout and
closed forms in [`bar/README.md`](bar/README.md).

## `bond/`

A bonded elastomer disc (roadmap row `interface-layers`, ADR-0067): the scripted part, its face map, and the solid
disc between rigid plates whose apparent modulus checks Gent and Lindley's formula and the bond layer's `k_n`. Its
case, the formula and the measured refinement are in [`bond/README.md`](bond/README.md).

## `disc/`

A disc in diametral compression (roadmap row `loads-by-face`; R13's disc, read back from the export): the
scripted part with two flats, the requests (a pressure on one flat, the other held) and the recorded export with
`sigma_Pa` on every face. Its table, closed form and commands are in [`disc/README.md`](disc/README.md).

## `mirror/`

The flat mirror of the STOP chain's first run (roadmap row `mirror-under-load`, ADR-0060): the scripted part, the
requests of its three cases and their recorded exports, which phos-core and Phos read. Its table and commands are
in [`mirror/README.md`](mirror/README.md).

## `heat_load/`

The heat load phos-core writes for rumi (phos-core ADR-0034, R96 plan 4): phos-core's hand-worked document, copied
unchanged, and the slab it was written for, whose `thermal_steady` run takes the document's `power` and
`heat_source` as they stand. Its table and case are in [`heat_load/README.md`](heat_load/README.md).

## `lens_seat/`

Lens 1 of `step/triplet.py` on the lower section of its barrel, from the barrel's bottom to `CEIL1` (6 mm): the
default of `rumi-mesh-inhouse`'s lens-on-barrel Tet10 test (`tests/tagged_step.rs`; the user, 2026-12-09), the
whole barrel of `triplet.step` being its opt-in. Every value is `triplet.py`'s, so the seat annulus and the two
circles where the solids meet are the triplet's. Two `PRODUCT`s, `barrel` and `lens1`; the script renames them and
pins the `FILE_NAME` timestamp, so a regenerated file is identical byte for byte. Outside `step/`, so `step/`'s sweeps do not read it.
From `fixtures/lens_seat/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 lens_seat.py
```

Committed `lens_seat.step`: SHA-256 `33cdb27a2295e0861f7771d0411b3a2c7b9e0952e1bf3985f085bb7efb21809f`.

## `repro/`

Frozen inputs that reproduce a defect bit for bit. Text format: `n <x> <y> <z>` a node, each coordinate the `f64`'s bits as 16 hex digits; `t <tag> <a> <b> <c>` a triangle of the tag; `s <genus> <tag>...` a shell. `crates/rumi-mesh-tet/tests/surface/mod.rs` reads them (`read_dump`). A shrunk repro (row AZ, `tools/shrink/README.md`) is a `.stp` with its failing solid's `.txt` and a `.repro.json` record.

| File | What | Source | Made with |
| -- | -- | -- | -- |
| `cooke4-0.01.txt`, `cooke4-0.0105.txt`, `cooke4-0.011.txt` | the surface of solid 4 (the cone) of `step/Cooke Triplet Barrel Demo.step` at chord 0.01, 0.0105 and 0.011 mm, on which `rumi_mesh_tet::recover` ends in `NoProgress` on main 70517c21 (spike #2635, plan #2746 O1). sha1: `2c17d8a1057fb1b59f2f3f3220b46d3702a9d965`, `a7f5cd0c4b0d68b1e3d77bb19677f601cd6dbd44`, `e0a0d300fed79eb15af054ed62582bd3ff2fef2e` | `rumi_mesh_surf::mesh` on main 70517c21, `IMPORT_COOKE`, `Params::default()` with `chord` set | the dump of #2635's harness (`n`/`t`/`s` lines as above), 2026-12-02 |
| `triplet-2816.stp`, `triplet-2816.txt`, `triplet-2816.repro.json` | #2816: the barrel of `step/triplet.step` cut to 12,239 of 59,628 bytes, one solid left; the in-house mesher refuses it at 5 mm with `refused:mesh-tet`, 4 interior faces not locally Delaunay, as it does the whole triplet. `.txt` is that solid's surface at 5 mm (the tet stage alone fails the same way, 139 s of CPU in release); `.repro.json` its record (`crates/rumi-mesh-score/tests/repro.rs`). From row `restore-flatten` (CR #3223, E4-08 step 1's split rounds) it meshes, as the whole triplet does at 5 mm, and its record says `pass` (ADR-0078). sha1: `90aeee34c45a3f9d7a4e33cdbeecd98a7baf9e23`, `fb7dc7b7e52bbc9d6fddab079ca95ee69cad35ba`, `fd58d1086991958b09184d85f7bae5745a10005a` | `step/triplet.step` | `tools/shrink/shrink.sh` (shrinkray 26.9.13.0), stopped by hand at 12.2 kB after 14.7 h when each pass cut tens of bytes; `rumi-mesh-score dump <stp> 5 <prefix>`, 2026-12-10 |
| `ftc09-e1-acirc-16.9.txt` | #3294: the surface of NIST `ftc_09` ap242-e1 (the fetched corpus, `fetched/nist/nist_ftc_09_asme1_ap242-e1.stp`) at 0.05 × its diagonal, 16.9088614691218 mm, under #3294's direction A-circ (mesh-surf's chord read, `scratch/r3294-FA.patch` on branch `scratch/ftc10-F`), 12,843 nodes, 1,353,834 bytes. With step 6.0's patches recomputed in each of E4-08 step 1's split rounds, `recover_split` ends in `NoProgress` on edge (12970, 12997) of brep:19; with them carried (ADR-0056) it recovers. sha1: `da3bb9f326d5d065a5b4f9608f9f451839683556` | `fetched/nist/nist_ftc_09_asme1_ap242-e1.stp` | `rumi-mesh-score dump <stp> 16.9088614691218 <prefix>` on carved-flip 2613e3b2 with the A-circ patch applied, 2026-12-18 |
| `stc08-e3-cut264-19.3.txt` | CR #3294 (E4-07 step 6.2 (5)): NIST `stc_08` ap242-e3 (the fetched corpus) cut to brep:264's neighborhood, its surface at 19.301101028289303 mm (the model's 0.05 × diagonal) under #3294's directions F and A-circ, 3,738 nodes, 375,714 bytes. The cut keeps the box x 126.478 to 163.019, y −13.676 to 45.928, z 23.4 to 57.4 (brep:264's extent grown by 17 mm), one solid. brep:264, the flat strip at z = 40.4, is brep:28 there. Without E4-07 step 6.2 (5)'s facet rounds (e0811e51) `recover_split` refuses it, `UnrecoverableFacet`; with them five points split its outline and it recovers. sha1: `c7d278e6d36f07e91356f3ce24cc0219f50b6b8c` | `fetched/nist/nist_stc_08_asme1_ap242-e3.stp` | Gmsh 4.15.2 Python API, `occ.importShapes` then `occ.intersect` with the box, written as STEP; then `rumi-mesh-score dump <stp> 19.301101028289303 <prefix>` on `scratch/fa-m3` 0f6f83fc (carved-flip with the F and A-circ patches), 2026-12-18 |
| `ctc03-rc-cut138-29.7.txt` | The user's "(A) Split inside the facet" (E4-07 step 6.2 (5), 2026-12-20): NIST `ctc_03` rc (`fixtures/step/nist/`) cut to brep:138's neighborhood, its surface at 29.745 mm (the model's 0.05 × diagonal) under the thin-wall cap prototype at k = 3, 2,802 nodes, 279,014 bytes. The cut keeps the box x −245 to −195, y 425 to 440, z 0 to 75 (brep:138, the plane y = 434.0098 mm, and face 16, 1.2725 mm across the wall at y = 432.737 mm), one solid. brep:138 is brep:45 there. Without the subfacet split `recover_split` refuses it, `UnrecoverableFacet { nodes: [64, 430, 945], tag: "brep:45" }`, after one facet round splits its one encroached outline subsegment: face 16's nodes lie inside its triangles' diametral spheres, under the facet. With the split, points inside the facet recover it. sha1: `744f6650b68030a538e530e647e609e34a58ae00` | `step/nist/nist_ctc_03_asme1_rc.stp` | Gmsh 4.15.2 Python API, `occ.importShapes` then `occ.intersect` with the box, written as STEP; then `rumi-mesh-score dump <stp> 29.745 <prefix>` with `PROTO_THIN=3` on `scratch` 0c77453f (#3378's head d8f0c2bd with the thin-wall cap prototype), 2026-12-20 |

## `tie/`

| File | What | Source | Made with |
| -- | -- | -- | -- |
| `block_a.step` | box 10 × 10 × 50 mm, z 0..50, mm units, one solid; block A of the tied bar (plan #3227), the master side | `blocks.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-12-14 |
| `block_b.step` | box 10 × 10 × 50 mm, z 50..100, mm units, one solid; block B of the tied bar, the slave side. Meshed apart from A, so their z = 50 faces do not match | `blocks.py` | Gmsh 4.15.2 Python API, 2026-12-14 |

Regenerate, from the repository root (the script pins the `FILE_NAME` timestamp: a regenerated file is identical byte for byte):

```sh
tools/oracle-gmsh/.venv/bin/python3 -I fixtures/tie/blocks.py fixtures/tie
```

Committed `block_a.step`: SHA-256 `9ebb1e0ab4dcd27d28f5a84a32fec248c5c9abe63f6e40ce679a76b54a6a7383`.
Committed `block_b.step`: SHA-256 `d497b8187791825b4cc14ca5d63c9010dbdf58ed33938920e290041a8f71c080`.

## Cooke optical faces (before any heal)

Read from the unhealed STEP with Gmsh 4.15.2 by the script below (run it from a directory outside the repo as
`python3 -I probe.py "<path>/fixtures/step/Cooke Triplet Barrel Demo.step"`, the Gmsh venv's `bin` on `PATH`). A face's STEP-order entity tag is in the first column.
A_CAD is `gmsh.model.occ.getMass(2, tag)`. The rim radius a and rim z are the mean over `gmsh.model.getValue` of
points on the face's boundary curves (their radii spread by 0.003 mm, so a is given to 1 µm); the apex is
`gmsh.model.getClosestPoint(2, tag, [0, 0, zq])` for axis points beyond each end. A `getBoundingBox` of a
BSpline face is its control box, wider than the face (Lens 1's reads r 12.18), so a is not taken from it. The sag
is s = |rim z - apex z| and the sphere through rim and apex has R = (a^2 + s^2) / (2 s). The probe point is
`getClosestPoint(2, tag, [0, a/2, z_sphere])` rounded to 1e-6 mm, inside the trimmed face (`isInside`) and the only
surface within `PROBE`. Its distance to the sphere through rim and apex is the last column: all are far below
`FACET_SAG` (0.04 mm), so O2's bound holds.

| Tag | Face | A_CAD (mm²) | a (mm) | rim z (mm) | apex z (mm) | R (mm) | probe point (mm) | off the sphere (mm) |
| -- | -- | -- | -- | -- | -- | -- | -- | -- |
| `opt:0` | Lens 1, 2 | 297.970369 | 9.498 | 2.1554 | -0.0012 | 22.0 | (0, 4.748798, 0.519372) | 0.0018 |
| `opt:1` | Lens 1, 3 | 283.461435 | 9.498 | 3.1554 | 3.2492 | 481 | (0, 4.749182, 3.225423) | 0.0003 |
| `opt:4` | Lens 3, 6 | 177.023019 | 7.499 | 15.3706 | 15.0268 | 81.9 | (0, 3.749304, 15.11375) | 0.0011 |
| `opt:5` | Lens 3, 5 | 184.640350 | 7.499 | 16.3706 | 17.9697 | 18.4 | (0, 3.74897, 17.581427) | 0.0019 |

`probe.py`:

```python
import math, sys
import gmsh

STEP = sys.argv[1]
TAGS = {"opt:0": 2, "opt:1": 3, "opt:4": 6, "opt:5": 5}
PROBE = 1e-3  # rumi-core::tolerance::PROBE (mm)

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
gmsh.model.add("probe")
gmsh.model.occ.importShapes(STEP)
gmsh.model.occ.synchronize()
occ, m = gmsh.model.occ, gmsh.model
print("gmsh", gmsh.__version__)

def rim(tag):
    pts = []
    for _, c in m.getBoundary([(2, tag)], oriented=False):
        lo, hi = m.getParametrizationBounds(1, abs(c))
        n = 64
        for i in range(n):
            t = lo[0] + (hi[0] - lo[0]) * i / n
            pts.append(m.getValue(1, abs(c), [t]))
    a = sum(math.hypot(p[0], p[1]) for p in pts) / len(pts)
    z = sum(p[2] for p in pts) / len(pts)
    return a, z

def apex(tag, rim_z):
    best = None
    for zq in (rim_z - 100.0, rim_z + 100.0):
        c = m.getClosestPoint(2, tag, [0, 0, zq])[0]
        r = math.hypot(c[0], c[1])
        if best is None or r < best[0]:
            best = (r, c[2])
    return best[1]

print("tag | surface | A_CAD | a | rim z | apex z | R | probe point | off sphere | faces within PROBE | inside")
for name, tag in TAGS.items():
    A = occ.getMass(2, tag)
    a, zr = rim(tag)
    za = apex(tag, zr)
    s = abs(zr - za)
    R = (a * a + s * s) / (2 * s)
    zc = za + R if zr > za else za - R  # sphere centre on the axis
    # the sphere's z at y = a/2, then the face's closest point to it
    zsph = zc + (-1 if zr > za else 1) * math.sqrt(R * R - (a / 2) ** 2)
    q = m.getClosestPoint(2, tag, [0, a / 2, zsph])[0]
    q = [round(v, 6) + 0.0 for v in q]
    off = abs(math.dist(q, [0, 0, zc]) - R)
    n_near = sum(1 for _, t in m.getEntities(2)
                 if math.dist(m.getClosestPoint(2, t, q)[0], q) < PROBE)
    inside = m.isInside(2, tag, list(m.getParametrization(2, tag, q)), True)
    print(f"{name} | {tag} | {A:.6f} | {a:.3f} | {zr:.4f} | {za:.4f} | {R:.3g} | "
          f"(0, {q[1]:.6f}, {q[2]:.6f}) | {off:.4f} | {n_near} | {inside}")
gmsh.finalize()
```

It prints (A_CAD, a, rim z, apex z and R match the table exactly; the probe-point and distance columns are
reproduced to 1e-4 mm, not to the last digit: the table's probe points came from an earlier run of this probe whose
sphere-point step was not kept, and they differ by at most 4e-5 mm; each is still inside its face, the only surface
within `PROBE`, and off the sphere by the distances shown):

```text
gmsh 4.15.2
tag | surface | A_CAD | a | rim z | apex z | R | probe point | off sphere | faces within PROBE | inside
opt:0 | 2 | 297.970369 | 9.498 | 2.1554 | -0.0012 | 22 | (0, 4.748827, 0.519378) | 0.0018 | 1 | 1
opt:1 | 3 | 283.461435 | 9.498 | 3.1554 | 3.2492 | 481 | (0, 4.749208, 3.225422) | 0.0003 | 1 | 1
opt:4 | 6 | 177.023019 | 7.499 | 15.3706 | 15.0268 | 81.9 | (0, 3.749324, 15.113751) | 0.0011 | 1 | 1
opt:5 | 5 | 184.640350 | 7.499 | 16.3706 | 17.9697 | 18.4 | (0, 3.748993, 17.581422) | 0.0019 | 1 | 1
```
