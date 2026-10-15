# CAD healing: what the Gmsh path does with the Onshape lens assembly

Last verified: 2026-10-11 (Gmsh 4.15.2, `tools/oracle-gmsh/.venv`; fixture `fixtures/step/Cooke Triplet Barrel Demo.step`, E1-07, a541054).
Lens radii corrected, "Lens 2 at the micrometre scale" and "Lens 2 root cause" added 2026-10-14 (plan [#659], same Gmsh and fixture).

Plan [#381] (spikes [#382], [#383], [#384], [#385], and the paper-only taxonomy [#386]). Clean room (ADR-0002): in the probes, option names and
defaults were read back from the pinned binary with `gmsh.option.getNumber`; the Gmsh reference manual (Options:
"Geometry options"; "Geometry module, OpenCASCADE kernel") is the only documentation they used. The paper-only
sections cite the OCCT user guide and the papers in `07-references.md`. Never Gmsh or OCCT source. Earlier probe, cited not
repeated: `11-quirks.md`, 2026-10-09 ([#340]) entry; [#132] comment of 2026-10-09 (five volumes, Lens 2 `PLC Error`
at curve 11 against surface 12, distances to the barrel, Lens 1 and Lens 3 overlapping the barrel wall).
That probe set `OCCFix*` after import; this one sets every import option before `gmsh.merge`.

## Pass criterion

For a lens: after the method and `occ.fragment` of the solids probed, the lens and the barrel are each one
volume, they share at least one surface, and `generate(3)` at `Mesh.MeshSizeMax` = 1 mm completes. Lens 2 is
probed alone first (`generate(3)` on Lens 2 only), then with the barrel. Interference probes use Barrel, Lens 1
and Lens 3 only. `Image Plane` and the `Curve N` free curves (curves with no adjacent surface) are removed
before `fragment`. A re-run compares pass or fail per lens and the volume and shared-surface counts, not tet
counts or entity tags.

## Probe recipe

```
d=$(mktemp -d); cp "fixtures/step/Cooke Triplet Barrel Demo.step" "$d/lens.step"
tools/oracle-gmsh/.venv/bin/python3 -I probe.py "$d/lens.step"
```

`probe.py` (below) is kept out of the tree: a `.py` under `tools/` is source to the tests-touched check, and
`tools/oracle-*/` is Core. Options are set before `merge` and read back (`MISMATCH` in the output would flag a
silently ignored option; there were none). Default values read back: `Geometry.Tolerance` 1e-8,
`Geometry.ToleranceBoolean` 0, `Geometry.OCCFixDegenerated` / `OCCFixSmallEdges` / `OCCFixSmallFaces` /
`OCCSewFaces` 0, `Geometry.OCCAutoFix` 1, `Geometry.OCCBooleanGlue` 0. Solid bboxes (mm), merged as-is:
Lens 1 r 12.43, z -0.09..4.28; Lens 3 r 9.81, z 14.79..18.04; Lens 2 r 6.53, z 8.20..11.51; Barrel r 12.03,
z -1.91..17.39; Image Plane r 18.17, z 60.18..60.28. A lens's box radius is not its size: `getBoundingBox` on a
trimmed BSpline optical face reports the untrimmed surface. Every lens edge lies within r 9.500 (Lens 1),
7.500 (Lens 3) and 5.000 (Lens 2) ("Lens 2 at the micrometre scale", below). The run takes about 35 s and printed identical pass and
fail columns on two runs.

## Defect table

| Defect | Method | Probe | Result |
| -- | -- | -- | -- |
| Lens 1 and Lens 3 overlap the barrel wall; `fragment` leaves 2 volumes for each lens and for the barrel, 64 and 25 shared surfaces, `generate(3)` fails `Invalid boundary mesh (overlapping facets)` | `Geometry.ToleranceBoolean` = 0 to 5e-4 | `grid_bool` | fail, both lenses |
| same | `Geometry.ToleranceBoolean` = 7e-4 | `grid_bool` | fail (Lens 3 one volume, Lens 1 still two; barrel one) |
| same | `Geometry.ToleranceBoolean` = 1e-3, 3e-3, 0.01, 0.05, 0.1, 0.17, 0.2 | `grid_bool` | **pass, Lens 1 and Lens 3**: one volume each, barrel one volume, 2 shared surfaces each (Lens 3 has 3 from 0.1), `generate(3)` ok. Caveats below |
| Lens 2 rim: `PLC Error` at curve 11 against surface 12, Lens 2 alone | `Geometry.Tolerance` 1e-8 to 0.2 x `OCCFixDegenerated` / `OCCFixSmallEdges` / `OCCFixSmallFaces` (none, each, all three) x `OCCAutoFix` 0 and 1, set before `merge` (70 settings) | `grid_lens2` | fail in all 70: `generate(3)` on Lens 2 alone gives the same `PLC Error` |
| Lens 2 contact: distance 0, no shared face | same 70 settings, Lens 2 + Barrel `fragment` | `grid_lens2` | fail in all 70: shared surfaces 0 in 58; the other 12 (`edges` and `all` at 1e-8 to 1e-4) share 16 or 17 and fail `generate(3)` too (below) |
| Lens 1 and Lens 3 overlap the barrel wall | `occ.cut` of the barrel by the lens (lens kept untouched), then `fragment`, `OCCBooleanGlue` 0 | `probe2.py` | **pass, Lens 1 and Lens 3**: one volume each, barrel one volume, 24 shared surfaces each, `generate(3)` ok, lens optical area unchanged |
| same | same, `OCCBooleanGlue` 1 | `probe2.py` | **pass, Lens 1 and Lens 3**: 2 shared surfaces each, `generate(3)` ok, lens optical area unchanged |
| same | `occ.cut` of the lens by the barrel, `fragment`, `OCCBooleanGlue` 0 | `probe2.py` | Lens 1 fail (lens is 2 volumes after the cut: bore core plus the ring outside the barrel; `Invalid boundary mesh`); Lens 3 pass (23 shared) |
| same | same, `OCCBooleanGlue` 1 | `probe2.py` | Lens 1 fail (`Invalid boundary mesh`, shared 0); Lens 3 fail (`generate(3)` ok but shared 0) |
| Lens 2 rim: `PLC Error`, Lens 2 alone (faces, bboxes and curve lengths printed by `probe3.py`: 10 rim "Unknown", bbox r 4.999, z 8.696..10.893; 11 and 12 the two BSpline optical faces; curve 11 is the rim's seam, the only curve with one adjacent face; curve 12 a 1.2e-4 mm edge between faces 10 and 12) | `occ.defeature` removing surface 10 (the rim face around curve 11), 12, 11 and each pair and all three | `probe3.py` | fail, all 7: a no-op (volume, 3 faces, mass and optical area identical), same `PLC Error` |
| same | `occ.cut` of a ring (r 4.995 to 7.0, z 8.0 to 11.7) from Lens 2 | `probe3.py` | pass alone: one volume, `generate(3)` ok. Trims 0.005 mm off the rim: optical area 159.209 to 159.075 mm2 (-0.08%), so the optical faces change. Same for r 4.99, 4.98, 4.95, 4.9, 4.5, 4.0 (area -0.2% to -36%) |
| same | same ring at r 4.999 | `probe3.py` | fail: `The 1D mesh seems not to be forming a closed loop` (geometry unchanged: mass and area identical) |
| same | ring that does not reach the rim seam (r 4.9 to 5.1 or to 7.0, z 9.0 to 10.5) | `probe3.py` | fail: same `PLC Error`, optical area unchanged |
| Lens 2 contact: distance 0, no shared face | `occ.getDistance` locates it at (5.0, 0, 10.892): Lens 2 surfaces 10 (rim) and 11 (optical) are within 6e-8 of barrel surface 18 (seat plane) and 1e-15 of 19 (bore, `Unknown`); Lens 2 surface 12 is 2.4e-15 from 19 and 2.08 from 18 (all printed per lens face by `probe3.py`) | `probe3.py` | located: the rim and the bore touch (distance 1e-15) and have the same bbox radius 4.999; that they are one cylinder is inferred, not measured. `fragment` does not merge them |
| same | finite glue solid (ring r 4.8 to 5.2 or 4.5 to 5.5 or 4.9 to 5.1, z 9.0 to 10.9), fragmented with original Lens 2 and the barrel | `probe3.py` | fail: lens 1 volume, barrel 3 to 4 volumes (the glue overlap is cut out of it), shared(Lens, Barrel) 1 to 2, `generate(3)` fails (`Embedded edge node ... seam edge of surface 16`, the assembly's failure) |
| same | same glue ring on a Lens 2 whose rim band was first cut to r 4.9 | `probe3.py` | fail by the criterion: lens 2 and barrel 2 volumes, shared(Lens, Barrel) 0, `generate(3)` ok. The pieces are bonded through the glue (lens-glue 4, barrel-glue 4 shared surfaces) |
| same | same glue ring on a Lens 2 cut to r 4.995 | `probe3.py` | fail: lens 2, barrel 4 volumes, `PLC Error` again |
| Combined: Barrel and Lenses 1-3 in one `fragment` | no method (control), `OCCBooleanGlue` 0 | `probe4.py` | fail: barrel 2 volumes, Lens 1 and Lens 3 2 volumes each, `generate(3)` fails (seam edge of surface 63) |
| same | barrel cut by Lens 1 and Lens 3 ([#383]) + Lens 2 rim ring r 4.995 ([#384]), one `fragment`, `OCCBooleanGlue` 0 | `probe4.py` | **fail, all three lenses**: Lens 1 and Lens 3 are 1 volume with 24 shared surfaces, the barrel is 1 volume, but Lens 2 shares 0 surfaces and `generate(3)` fails `Invalid boundary mesh (overlapping facets)` |
| same | same, barrel also cut by the trimmed Lens 2 | `probe4.py` | fail, same counts and error |
| same | same cuts, Lens 2 not trimmed (rim control) | `probe4.py` | fail: `Embedded edge node ... seam edge of surface 64`, Lens 2 shares 0 |
| Lens 1 and Lens 3 only, the two barrel cuts composed | barrel cut by both lenses, `fragment`, glue 0 | `probe4.py` | **pass, Lens 1 and Lens 3**: one volume each, barrel one volume, 24 shared surfaces each, `generate(3)` ok, optical area unchanged; the seam nodes are duplicated until `removeDuplicateNodes` runs after `generate(3)` (`11-quirks.md`, 2026-10-14 entry, [#674]) |
| Lens 2 with the barrel | ring r 4.995, no barrel cut, `fragment` (glue 0) | `probe4.py` | fail: Lens 2 and barrel one volume each, shared 0, `generate(3)` fails `Invalid boundary mesh (overlapping facets)` |
| Lens 1, Lens 3 and ring-trimmed Lens 2 | `OCCBooleanGlue` 1 | `probe4.py` | fail, all lenses: the ring cut is a no-op under glue 1 (Lens 2 optical area 159.209 to 159.21, rim unchanged), the barrel is 2 volumes, `generate(3)` fails (seam edge); Lens 1 and Lens 3 share 2 surfaces |
| Lens 1 and Lens 3 only | cuts composed, `OCCBooleanGlue` 1 | `probe4.py` | fail: Lens 1 shared 0, `generate(3)` fails `Invalid boundary mesh`. The [#383] glue-1 pass for Lens 1 does not survive cutting the barrel by both lenses |

Reading the Lens 2 rows:

- Setting `OCCAutoFix` to 0 or 1 changes nothing in any row.
- `OCCFixDegenerated` and `OCCFixSmallFaces` alone change nothing observable. `OCCFixSmallEdges` changes the
  geometry: at tolerance 1e-8 to 1e-4 the barrel splits into 2 volumes and Lens 2 shares 17 surfaces with it
  (`Two facets intersect`); from 1e-3 it shares none and fails with the `PLC Error`.
- `all` three at 1e-8 to 1e-4 gives 16 shared surfaces and still fails with the `PLC Error`. These shared
  counts are artifacts of altered geometry, not contact: the verdict is the failed `generate(3)`, and Lens 2
  alone fails every time.
- Combined with the 2026-10-09 probe (`OCCFix*` after import, `healShapes`, `OCCSewFaces`, 2D algorithms,
  sizes), no option-only method has fixed Lens 2's rim or its contact. O2 and O3 stay with `defeature`, a cut
  ring and a glue solid ([#384]).

Reading the interference cuts (`probe2.py`, [#383]):

- Solid bboxes, merged as-is (mm): Barrel r 12.033, z -1.914..17.390; Lens 1 r 12.43, z -0.091..4.279;
  Lens 2 r 6.526, z 8.202..11.507; Lens 3 r 9.81, z 14.789..18.037; Image Plane r 18.17, z 60.18..60.28.
  The lens radii are box radii, not rim radii (true rims r 9.500, 5.000, 7.500; see the probe recipe's note).
- Cutting the barrel by the lens (`occ.cut([barrel],[lens], removeTool=False)`) does not sever the barrel:
  it stays one volume for both lenses, and the lens is not touched, so its two optical BSpline surfaces keep
  their area (summed BSpline face area, Lens 1 581.432 before and 581.432 to 581.433 after; Lens 3 361.663 before, 361.664 after). The
  rim face (type `Unknown`) grows by 0.006 mm2 or less where `fragment` imprints the barrel.
- Cutting the lens by the barrel removes the part of the lens inside the barrel wall. For Lens 1 that leaves 2 volumes
  and fails (recorded then as "core plus an outer ring", from the box radius r 12.43; the rim is r 9.500, inside
  the barrel's r 12.033, so what the second volume is has not been re-probed);
  Lens 3 stays one volume. Mass of Lens 1 falls 607.14 to 606.71 (glue 0), so this direction removes lens glass.
  Prefer barrel-by-lens: it never changes a lens.
- `OCCBooleanGlue` 0 leaves 23 to 24 shared surfaces (the barrel wall and the lens rim split into many faces);
  1 leaves 2 for barrel-by-lens. Both pass. For lens-by-barrel with glue 1, `shared` is 0 (no common face found),
  so Lens 3 fails there although `generate(3)` is ok.
- The optical check used: the summed area of the lens's BSpline faces before and after, to 1e-3 mm2. The
  per-surface signature (type, area, centre of mass) is not a stable identity: `fragment` splits and
  re-parametrises faces, so an exact per-face match reports "changed" for surfaces whose area is unchanged. The
  prototype needs a better identity, such as the face's tag attribute carried through the boolean's returned map.
- Contrast with the `ToleranceBoolean` pass: barrel-by-lens needs no fuzzing tolerance and changes no lens
  geometry, so it is the first candidate for the heal on the Gmsh path. Composed with Lens 2 in the combined probe ([#385], below).

Reading the Lens 2 rim and contact probes (`probe3.py`, [#384]):

- `occ.defeature(volumes, surfaces, removeVolume)` (Gmsh reference manual, "Geometry module, OpenCASCADE
  kernel": it removes the listed faces and heals the hole by extending the neighbours) does nothing here. For
  every subset of {10, 11, 12} it returns one volume with the same 3 faces, mass 125.982 and optical area
  159.209, and `generate(3)` gives the same `PLC Error`. Removing the rim face leaves nothing to extend to: both
  neighbours are the optical faces, which do not meet. The rim is a closed surface of revolution; the defect is
  its seam curve 11 against an optical face, not a small feature.
- The cut ring passes only when it reaches the rim: r 4.995 (trimming 0.005 mm) is the loosest that works;
  4.999 fails differently (`not forming a closed loop`); rings that stay inside the rim (r 4.9 to 5.1, z 9.0 to
  10.5) leave the faces as they were and fail like the original. Every passing ring also trims the optical faces
  (area -0.08% at r 4.995). Per the plan's risk table a changed optical surface fails the item as a heal of
  the CAD faces; here it is a trim at the aperture edge (0.005 mm of an r 5 aperture), so it passes
  `generate(3)` and costs nearly no aperture. That is the answer for O2: a pass with a trim, and the
  trim must be judged by the optics, not by this item. The cut returns new faces, so the rim face tag is not the CAD one any more (face tags are not verified here).
- Contact: `occ.getDistance(3, Lens 2, 3, Barrel)` returns 0 at (5.0, 0, 10.892); testing the lens
  against each barrel surface gives barrel surface 19 (the bore, 1e-15) and 18 (the seat plane at z 10.892,
  6e-8). Per lens face (printed): faces 10 and 11 are 6.22e-08 from 18 and 1.05e-15 from 19; face 12 is
  2.44e-15 from 19 and 2.08 from 18, so the optical face 12 also reaches the bore at its edge curve 12.
  Lens 2's rim (face 10, bbox r 4.999, z 8.696..10.893) and the bore (surface 19, bbox r 4.999, z 7.858..10.892)
  have equal bbox radius and touch to 1e-15, which suggests one cylinder; the probe does not test that (a distance
  of 1e-15 is a touch, not a match of surfaces). `fragment` does not unify them (no common face).
- A glue solid that overlaps both bodies cannot satisfy "each one volume": `fragment` cuts the overlap out of
  each into its own piece, so the lens, barrel and glue each become several volumes. On the original lens
  the barrel is 3 to 4 volumes and `generate(3)` fails with the assembly's seam-edge error, so the glue adds
  no mesh that the rim `PLC Error` has not already blocked. On a lens whose rim was cut to r 4.9 the mesh
  is fine (`generate(3)` ok) and the bodies are bonded through the glue (lens-glue 4, barrel-glue 4 shared
  surfaces, no direct lens-barrel surface), so the prototype could accept pieces and tag them as bodies.
- Lens 2 and the ring cut are composed with Lens 1 and Lens 3 in the combined probe ([#385]).

Reading the combined probe (`probe4.py`, [#385]):

- The composition breaks at one pair: the Lens 2 rim ring ([#384]) against the contact. Lens 1 and Lens 3
  compose cleanly (barrel cut by both, one `fragment`, glue 0: pass), so the interference method is not
  the problem. The ring cut passes Lens 2 alone, but it trims the rim from r 5.0 to r 4.995, and the bore
  of the barrel is r 5.0: the lens no longer touches the barrel, `shared(Lens 2, Barrel)` is 0 and the
  remaining 0.005 mm gap gives `Invalid boundary mesh (overlapping facets)` at a 1 mm mesh size. So the method
  that fixes O2 removes the contact O3 asks for, which [#385]'s Approach anticipated.
- Cutting the barrel by the trimmed Lens 2 as well changes nothing (the lens is smaller than the bore, so the
  cut removes no barrel).
- The glue solid ([#384]) was not composed: it fails by itself on the original lens and bonds through
  the glue only on a trimmed lens (no direct lens-barrel surface), so the combination would still fail the
  "share at least one surface" criterion. A prototype that accepts a glue layer as the contact (tied through a
  third body) is a decision for the ADR, not a pass here.
- `OCCBooleanGlue` 1 does not compose: the rim ring cut becomes a no-op (the cut returns Lens 2 unchanged), and
  barrel-by-lens on both lenses at once loses Lens 1's shared surface. Use glue 0.
- The per-lens rows (`only Lens N`) are not about a pocket. The trimmed Lens 2 cuts no barrel, so there is
  none: the `orphan flow` block at the top of the output (barrel cut by the trimmed Lens 2 alone, Lens 1 and
  Lens 3 removed first) prints the barrel at mass 5376.267 and 14 faces before and after. What the cut leaves
  is two faces of the trimmed Lens 2 (a BSpline optical face, 29, and a r 4.995 cylinder, 44) that bound no
  volume: `getAdjacencies` is empty for both and neither is in the volume's `getBoundary` (faces 30 to 43), with
  or without `combined=False`. `generate(3)` meshes them and the cylinder overlaps the bore (`overlapping facets` on 44 against 43, the 0.005 mm gap; 43 is the bore, bbox r 4.999, z 7.858 to 10.892). The orphan
  flow and the `only Lens N` rows are different cases, with different tags. In the rows the barrel is cut by
  all three lenses and only the kept lens enters the `fragment`: `only Lens 1` and `only Lens 3` print
  `orphans=2` at glue 0 and `orphans=3` at glue 1 (a count; those rows print no tags, so that they are the same two faces is not shown), and `only Lens 2` prints
  `orphans=0` because its `fragment` consumes the Lens 2 faces before the count. They are a probe artefact:
  the rows with Lens 2 left out of the cut (`only Lens N, no Lens 2`, `orphans=0`) pass for Lens 1 and Lens 3
  at glue 0, and the `L1+L3 cut` row is the same pass. The orphan flow also tries to drop the orphans before
  `generate(3)`: `occ.remove` and `gmsh.model.removeEntities` of the surfaces, with and without `recursive`,
  leave orphans 29 and 44 in the model, and `occ.copy` of the cut volume carries 14 faces and adds two new
  orphans (59, 60). `occ.healShapes(..., makeSolids)` is ad hoc, not in `probe4.py` (one call on the whole
  model emptied it; a rebuild of the barrel without the orphans that renumbered volumes and broke the
  `fragment` after it is the earlier ad hoc run, not reproduced here). Two more attempts are ad hoc, not in
  `probe4.py`: `removeTool=True` on the cut also leaves the orphans, and hiding them with
  `Mesh.MeshOnlyVisible` fails with `PLC Error` (review M1 round 2, finding 3; plan Change log). They sit in the cut's result, so the
  prototype's cut-then-fragment step has to deal with them (`11-quirks.md`, 2026-10-11 entry).
- Result per lens at glue 0, all four bodies in one `fragment`: Lens 1 fail, Lens 2 fail, Lens 3 fail (the
  criterion's `generate(3)` is for the whole model); Lens 1 and Lens 3 with the barrel and no Lens 2: pass.

Caveats on the `ToleranceBoolean` pass (not yet a verdict for the ADR):

- `ToleranceBoolean` fuzzes the boolean: the passing runs bond Lens 1 and Lens 3 to the barrel by moving or
  merging geometry within the tolerance. The probe does not check that each lens's optical surfaces survive
  (surface lists before and after): that is [#383]'s check. `dmass` in the output (relative change of the summed
  volume mass, from `occ.getMass`) is about -1e-3 for the lenses at every setting including 0, so it is
  probably integration noise and not interpreted here; the barrel's grows from +7e-5 to +1.3e-4 above 1e-3.
- The pass starts at 1e-3 mm, below the `occ.getDistance` values to the barrel (Lens 3 0.0022 mm, Lens 1 0.160 mm,
  11-quirks [#340]). Those positive distances do not detect the overlap, and the lenses overlap the barrel wall
  and do not leave a gap: Lens 1 (rim r 9.500 against a bore of 9.498) and Lens 3 (rim r 7.500 against 7.499;
  "Lens 2 at the micrometre scale") cross the bore, and Lens 3's mass drops 350.09 to 349.82 when the barrel cuts it
  (`probe2.py` output). The lens-by-barrel mass loss is what detects the overlap. So the tolerance merges
  slivers, not gaps. Anything from 1e-3 to 0.2 mm gave the same counts apart from Lens 3's third shared surface from 0.1.
  Pick the smallest value that passes, and recheck it per file: 7e-4 already half-passes.
- Lens 2 was not in this fragment (it fails `generate(3)` with every setting).

## Lens 2 at the micrometre scale (2026-10-14)

Plan [#659] M1 drops Lens 2 in the heal map. These measurements show why, on the STEP as exported, with Gmsh 4.15.2
and `importShapes` tags. They are printed by `agent_docs/plans/659-cad-healing/figures/` (`rim_vs_bore.py`,
`lens2_facts.py`, `outline.py`; the README there has the command) and drawn in `lens2-why-no-mesh.png` beside it
([#384] comment of 2026-10-14).

- Lens radii: every edge of Lens 1, Lens 3 and Lens 2 lies within r 9.5000, 7.5000 and 5.0000. The box radii
  12.43, 9.81 and 6.53 belong to the untrimmed BSpline optical surfaces (sampled over their parameter domain:
  up to 13.43, 10.61 and 7.05), not to the lenses.
- Lens 2's contact: in the section at y = 0, the rim (face 10) lies on the bore (face 19) from z 8.696 to
  10.892. The seat plane z 10.892 meets the lens only along its top edge circle, because the optical face curves
  away below it. Rim radius minus bore radius, by `getClosestPoint` at 360 angles at one height, is +0.02 to
  +0.16 µm for Lens 2, against -1.24 to +1.58 µm for Lens 1 and -0.97 to +1.24 µm for Lens 3 (both rims wobble
  about the bore). Lens 1 and Lens 3 cross the bore, and the barrel-by-lens cut makes their shared face. Lens 2 is
  coincident to 0.16 µm, which is where `fragment` finds no common face (Defect table, "Lens 2 contact").
- Lens 2 itself: rim face 10 lies at r 4.99932 (at z 9.8), but the edges it shares with the optical faces lie at
  r 4.99996 (curve 10, top) and 4.99999 (curve 13, bottom). Its seam, curve 11 (one adjacent face), runs from
  r 4.99931 to 4.99933, 0.67 µm inside them. The seam's bottom vertex 8 and vertex 9 are 0.12 µm apart, joined by
  the 0.12 µm curve 12 (faces 10 and 12) that splits the bottom circle. Meshed alone at 1 mm, Gmsh puts one
  node on curve 12 at r 4.99999 between the two vertices at r 4.99933: a hairpin 0.67 µm deep and 0.12 µm wide.
  `generate(3)` then fails with `PLC Error: A segment and a facet intersect at point`. 4.15.2 names no entity in
  that message. The probe of 2026-10-09 named curve 11 against surface 12. That the hairpin is the segment is an
  inference.
- So Lens 2 has two separate defects, a face that misses its own edges by 0.67 µm and a rim coincident with the
  bore. The one heal that meshes Lens 2 (ring cut to r 4.995, Defect table) cuts away the bad
  rim face, and the contact with it.

## Lens 2 root cause (2026-10-14)

Probes: `agent_docs/plans/659-cad-healing/lens2-root-cause/` (`run.sh`, README), image `lens2-root-cause.png` beside
it ([#384] comment of 2026-10-14). Gmsh 4.15.2, the STEP as exported.

- Not the concave optical faces. An exact biconcave lens with Lens 2's apexes and edge heights (spheres R 19.585 and
  21.440, rim r 5.000) meshes alone at 1 mm (963 tets). Put in the real barrel, with the barrel cut by the lens and
  then `fragment` (the Lens 1 and Lens 3 heal), it gives one volume each and 3 shared surfaces, and it meshes.

- The exported rim. Read from the STEP text: the rims of Lens 1 and Lens 3 are `B_SPLINE_SURFACE_WITH_KNOTS`. Lens 2's
  is `CYLINDRICAL_SURFACE` [#37], r 4.999247 mm, axis tilted 59 µrad and 0.07 µm off the Z axis. Its two edges are
  B-spline curves on the optical faces at r 4.99808 to 4.99999. The file declares an uncertainty of 1E-8 m (0.01 µm).
  Largest gap from an edge curve to the rim face it bounds: Lens 1 0.285 µm, Lens 3 0.226 µm, Lens 2 1.253 µm. Lens 2's
  bottom vertex [#122] (r 4.999333) lies on the cylinder, 0.66 µm off its own edge curve. Lens 1's and Lens 3's lie on
  theirs. In the file, Lens 2's topology is clean (2 edges, 2 vertices). The 0.12 µm curve 12 and vertex 9 (the
  micrometre-scale section above) appear only after import. That the import splits the edge to reconcile the
  off-curve vertex is an inference.

- The contact. The bore is `CYLINDRICAL_SURFACE` [#40], r 4.999161, exactly on +Z. Rim and bore look designed
  line-to-line (both nominal 5.000) and are exported 0.09 µm apart in radius, with the rim's tilt on top. The seat
  plane is at z 10.8921326 and Lens 2's top edge at z 10.8922803 (0.15 µm). So the rim and bore are coincident but
  not identical, and `fragment` makes no common face.

- A prototype that meshes all three lenses. Of its two steps, only step 1 (the rebuild) is missing from rumi; step 2
  can be written as a `heal.json` with cuts plus `boolean_tolerance_mm: 1e-4`:

  1. Rebuild Lens 2 from its two exported NURBS optical surfaces, untrimmed (read from the STEP), and an exact coaxial
     cylinder at the bore's radius, 4.999161. The middle volume of the `fragment` is the lens.
  2. Cut the barrel by all three lenses, then one `fragment` with `Geometry.ToleranceBoolean` 1e-4 mm.
  3. `generate(3)` at 1 mm, then `removeDuplicateNodes`.

  Result: 4 regions, one volume each. Shared triangles: Lens 1 328 and Lens 3 353 (M1 at protocol v6), Lens 2 214. No
  coincident nodes. Optical areas within 0.0015 mm² of the export. Worst minSICN: barrel 0.011 at the Lens 3 seat
  (M1's barrel: 0.035, 53 elements below 0.1, now 56), and Lens 2 0.021 (one interior tet; next worst 0.32).

- The prototype's failures, which locate the defects:

  - Rim r 5.000 with the barrel cut: the cut removes nothing, and the 0.84 µm rim-in-bore ring (0.0575 mm³) stays
    as a volume shared by both bodies.
  - Rim at the bore radius with no tolerance: the topology is right (24 shared surfaces), but `generate(3)` gives
    the `PLC Error`. The lens's concave top face meets the rim 0.07 µm below the seat plane's corner.
  - `ToleranceBoolean` 1e-5: the same `PLC Error`.
  - `ToleranceBoolean` 1e-3 also meshes, but merges enough that Lens 1 and Lens 3 keep only 2 shared surfaces
    each (244 and 196 triangles). 1e-4 is the smallest tried that passes, so pick the smallest that passes, per file.

- Not checked: `read_msh` and the `rumi-validate` checkers on the prototype mesh (it is written outside `rumi mesh`).

- The user modelled all three lenses the same way in Onshape (2026-10-14), so the cylinder-versus-B-spline
  rim is the export's choice, not the model's. The user expects defects like these in most exports.

- At a 1 µm boolean tolerance (`Geometry.ToleranceBoolean` 1e-3 mm, the user's proposed default, 2026-10-14):

  - Lens 2 as exported, no rebuild: meshes as 4 regions (shared triangles 244 / 210 / 196, no coincident nodes),
    but 7 tets are near flat (minSICN < 0.01: 5 in the barrel, 2 in Lens 2; worst minDetJac 4e-14).
  - The same with `Geometry.Tolerance` 1e-3 too: `PLC Error`.
  - Lens 2 as exported at 1e-4: fails ("Embedded edge node ... seam edge").
  - Rebuilt Lens 2 at 1e-3: meshes with no near-flat tet (worst minDetJac 0.03; shared triangles 244 / 214 / 196).
  - So the tolerance makes the original lens mesh, and the rebuild makes the mesh usable. At 1 µm the 24 split
    interface faces of Lens 1 and Lens 3 merge into 2 each, with fewer, larger shared triangles.

## Why Lens 2 stays dropped at the import tolerance (2026-10-14)

Plan [#659] M1, spike [#694] (stopped), CR [#692] (accepted on [#693]) and CR [#695] (rejected per [#693]: no small fix).
Gmsh 4.15.2, boolean tolerance 1e-3 mm (`IMPORT_BOOLEAN`), size 1.0, in a standalone script.

- With `{"drop": ["Image Plane"]}` at `IMPORT_BOOLEAN`, `generate(3)` raises
  `PLC Error: Two facets intersect at point`. The Image Plane's own mesh was not the failure: Gmsh's `generate(3)`
  meshes it, and `rumi-validate` was not run on it (but see the 2026-10-14 protocol v7 line below).

- The cause is the `fragment` object, not renumbering after the drop. After the drop the volumes are tag 1
  (Lens 1), 2 (Lens 3), 4 (Lens 2) and 5 (Barrel), and `mesh.py` runs `occ.fragment(volumes[:1], volumes[1:])`,
  so Lens 1 is the object.

- Probed fragment orders:

  | Fragment order | `generate(3)` | `rumi-validate` |
  | -- | -- | -- |
  | Lens 1 first (HEAD, tag order) | `PLC Error: Two facets intersect at point` | not reached |
  | Barrel, then 1, 2, 4 (largest first) | passes | fails: `orientation: face gmsh:12 triangle 4 is wound inward` (a Lens 2 B-spline face) |
  | Barrel, then 4, 2, 1 (tags reversed) | passes (standalone only) | not run |
  | Lens 2, then 3, 1, Barrel (smallest volume first) | passes | passes |

- Why smallest-first is not taken here: it renumbers the surfaces, and 3 tests in
  `crates/rumi-mesh-gmsh/src/lib.rs` (`faces_map_name_of_a_renamed_surface_tag_is_an_error_naming_it`,
  `faces_map_name_of_an_interior_tag_is_an_error_naming_it`, `faces_map_name_of_its_own_surface_tag_is_accepted`)
  assume the `gmsh:<tag>` numbering of the tag-order object. Changing them needs an ADR and the user's
  `tests-changed-approved` (ADR-0011). Only one order of four passed both Gmsh and `rumi-validate`, so the rule is
  empirical, not a principled fix.

- The "At a 1 µm boolean tolerance" result above is not changed. It came with the Image Plane removed, the barrel
  cut by every lens and the barrel as the `fragment` object (`exp_full.py:18-25`, `run.sh:16-19`), which is the
  table's "Barrel first ... passes" row. What separates it from [#694]'s failure is the cut and the fragment order,
  not the Image Plane.

- 2026-10-14, protocol v7 with the merge on every run ([#708]): the Image-Plane-kept Cooke passes `Check::ALL` with
  Lens 2 bonded. Probe: `rumi mesh` on a scratch copy of the STEP, size 1.0, `IMPORT_BOOLEAN`, tag-order `fragment`
  (Lens 1 first), no renumbering.

  | heal.json | result |
  | -- | -- |
  | `{"drop": [], "cut": [[Barrel, Lens 1], [Barrel, Lens 3]]}`, with faces.json | passes: all 4 `opt:` names map, all six checks report no violation, shared triangles 244 / 196 / 210 |
  | `{"drop": ["Image Plane"], "cut": [same two]}` | `PLC Error: A segment and a facet intersect at point` |
  | `{"drop": ["Image Plane"], "cut": [all three lenses]}` | `invalid_mesh: orientation: face "gmsh:24" triangle 0 is wound inward` |

  The no-sidecar run (`cooke_without_heal_json_passes_every_check`) also passes. Its near-flat tets: minSICN 6e-5 in
  the barrel, 1.3e-4 in Lens 2 (8 near-flat tets). Keeping the Image Plane is what decides pass or fail under the tag
  order. Lens 2 stays dropped in this plan for the Image Plane Non-goal (it would enter the mesh as a floating,
  unbonded body a structural run cannot constrain) and the near-flat tets, not because it fails to mesh. The
  [#693] decision stands.

- So Lens 2 stays dropped in this plan; the Cooke sidecars, `cooke.rs`, O1 and O2 stay over Lens 1 and Lens 3.
  Follow-on [#696] holds the candidates (a principled order with an ADR, a reorder-on-failure retry, the rim
  rebuild) and the Lens 2 sphere-check data from CR [#692].

## Not run

- `Geometry.ToleranceBoolean` together with the cut methods (not needed: barrel-by-lens passes at the default 0).
- The combined probe with a glue solid (the glue passes in no [#384] row, so there is nothing to compose); `ToleranceBoolean` with the ring cut.
- A trim of Lens 2's rim to a radius above the bore (r > 5.0, to make the contact overlap rather than a gap): not run, the rim is r 5.0, a ring cut can only remove material.
- A glue solid thinner than the 1e-3 mm scale, or `Geometry.OCCBooleanGlue` on the Lens 2 glue fragment: not run (the glue overlaps already fail the one-volume criterion by construction).
- Tied contact and the other dirty-CAD classes: paper only, in the two sections below ([#386]).

## Tied contact across non-matching faces (paper only, unprobed)

Why it matters: Lens 2 touches the barrel at distance 0 with no shared face, and every setting above fails to
make one ("Lens 2 contact" rows). If lens and barrel mesh separately, the faces do not match and a bond needs
a tie. Sources are in `07-references.md`; nothing here was run, and every cost is a reading of the sources.
Plan scope: on paper only (the user, 2026-10-11).

| Form | What it is | Cost to rumi | Source | Status |
| -- | -- | -- | -- | -- |
| Node-to-surface tie, eliminated | each slave node's displacement is the shape-function interpolation of the master face it projects on; slave dofs removed by u = T u_r | K_r = TᵀKT stays symmetric positive definite, so faer's Cholesky (ADR-0016) is unchanged; needs a projection per slave node and sparse T. Not variationally consistent: fails the patch test across non-matching meshes, stress oscillates near the interface; the choice of master side matters. An MPC (it ties nodes of two meshes together), so it supersedes the ADR-0019 consequence "No multi-point constraints" | Wriggers 2006; Bathe (constraint equations) | unprobed |
| Mortar with Lagrange multipliers | weak equality of the two traces, ∫ λ·(u_s − u_m) over the slave face, with a multiplier space on the slave side | saddle-point system \[K Bᵀ; B 0\]: indefinite, so Cholesky does not apply (an LU, or a Krylov solver with a block preconditioner); the multiplier space has to satisfy the inf-sup condition; needs the geometric overlap of non-matching faces integrated segment by segment (clipping, exact predicates per `CLAUDE.md`). Supersedes the ADR-0019 consequence "No multi-point constraints" and its Lagrange alternative | Bernardi, Maday, Patera 1994; Puso 2004; Puso & Laursen 2004; Benzi, Golub, Liesen 2005; Babuska 1973; Brezzi 1974 | unprobed |
| Mortar with dual multipliers | the same, with a biorthogonal multiplier basis (Wohlmuth) whose slave-slave coupling matrix D is diagonal | the multiplier condenses out locally (u_s = D⁻¹ M u_m, with M = ∫ψ N_m over the slave face and D = ∫ψ N_s, from ∫ ψ·(u_s − u_m) = 0), which is again a sparse transformation T and keeps K SPD; the mortar integration is still needed; on curved faces the dual basis needs care at the boundary of the interface. An MPC like the Lagrange row, so it supersedes the ADR-0019 consequence "No multi-point constraints" | Wohlmuth 2000; Puso 2004 | unprobed |
| Penalty tie | the constraint added as a stiff spring on the gap, ε ∫ (u_s − u_m)² | no new unknowns and K stays SPD, but ε is a tolerance with no physical value (`CLAUDE.md` wants each justified) and ill-conditions K as it grows; the tie holds only approximately. ADR-0019 already rejected this for mounts. An MPC like the Lagrange row, so it supersedes the ADR-0019 consequence "No multi-point constraints" | Wriggers 2006; Bathe (constraint equations) | unprobed |

Gap tolerance: a tie of any form needs a rule for faces that miss each other by a small distance (the
`ToleranceBoolean` scale of 1e-3 mm in the defect table is the only measured scale here). A search distance for
the projection is a new tolerance; it would live in `rumi-core::tolerance` (`CLAUDE.md`). Thermal ties are the
same forms on the scalar temperature dof, with the same costs; a thermal conductance across a gap is the
penalty form with a physical value (Wriggers 2006), which the others lack.

Open questions for whoever builds it: whether the tie needs conformity on curved (spherical) lens faces, where
facets of the two meshes do not even touch; and whether the mount-and-bond uses of ADR-0019 can use
elimination (the first and third rows) so that the solver stays Cholesky. Every row is an MPC and supersedes
ADR-0019's "No multi-point constraints"; elimination changes the assembly, not that consequence.

## Other dirty-CAD classes (paper only, unprobed)

Each row names the class as it appears in a STEP from a CAD system, the method the sources describe, and where
the Gmsh path already has a switch. No class was probed as such, and the class methods below stay unprobed. But
the Gmsh switches named in the sliver, tiny-edge and degenerated rows (`OCCFixSmallFaces`, `OCCFixSmallEdges`,
`OCCFixDegenerated`, with `Geometry.Tolerance`) were set in `grid_lens2` on Lens 2, which has a 1.2e-4 mm edge
(curve 12), and changed nothing that fixes it (Defect table). The rows say what else to try, not what works.

`Geometry.OCCSewFaces` and `healShapes()`, offered in the gap and non-manifold rows, were also run on Lens 2 by
the 2026-10-09 probe (`11-quirks.md`, [#340] entry; cited at the top of this file): Lens 2 still failed with the
`PLC Error` after `healShapes()`, and `OCCSewFaces` gave 0 tets. They fixed nothing, and this file has no gap or
non-manifold defect on Lens 2 for them to fix, so those two rows stay unprobed.

| Class | What it breaks | Method | Source | Status |
| -- | -- | -- | -- | -- |
| Gap between faces or solids (an open seam, or two solids that miss by a small distance) | no shared face, so `fragment` cannot make the interface conformal; the mesh has a hole or two unrelated surfaces | sew faces within a tolerance (`Geometry.OCCSewFaces`, `healShapes` with `sewFaces`); stitch boundary edges within a tolerance; fill the gap with a patch; or leave it and tie across it (section above) | Gmsh manual (Geometry options; `occ.healShapes`); OCCT user guide (Shape Healing); Barequet & Sharir 1995; Barequet & Kumar 1997; Butlin & Stops 1996 | unprobed |
| Sliver face (a face thin or small enough to force a tiny element, or to cross the mesh size) | tiny or badly shaped elements; failed surface mesh | `Geometry.OCCFixSmallFaces`; merge the sliver into a neighbour face (a virtual topology operator, geometry unchanged); `occ.defeature` to remove it and heal the hole | Gmsh manual (Geometry options; `occ.defeature`); Sheffer et al. 2000; Foucault et al. 2008 | unprobed |
| Tiny edge (an edge shorter than the mesh size or the tolerance) | the surface mesher cannot resolve it; spurious tiny elements or a `PLC Error` | `Geometry.OCCFixSmallEdges`; collapse the edge (a virtual topology operator); raise `Geometry.Tolerance` so the endpoints merge | Gmsh manual (Geometry options); OCCT user guide (Shape Healing); Sheffer et al. 2000; Foucault et al. 2008 | unprobed |
| Non-manifold shell (a face or edge shared by more than two faces, or a solid whose shell touches itself) | no consistent inside and outside; the volume mesher rejects the boundary | split non-manifold edges and vertices into manifold ones; sew faces and rebuild solids (`Geometry.OCCMakeSolids`, `healShapes` with `makeSolids`); or keep the non-manifold topology deliberately, as a radial edge structure | Gmsh manual (Geometry options); Gueziec et al. 2001; Weiler 1988; Attene et al. 2013 | unprobed |
| Degenerated edge or face (a pole of a sphere, a zero-length edge) | seam and pole handling in the surface mesher | `Geometry.OCCFixDegenerated`; `healShapes` with `fixDegenerated` | Gmsh manual (Geometry options); OCCT user guide (Shape Healing) | unprobed |

Ordering the repair: the surveys agree that sewing and gap closing come before small-feature removal, and that
removal of small features comes before meshing (Bischoff & Kobbelt 2005; Attene et al. 2013). That ordering is
a reading, not a measured result for this fixture.

## Probe script and output

<details>
<summary>probe.py</summary>

```python
# probe.py: #382 tolerance sweeps. Usage: python3 -I probe.py "<copy of the STEP>"
import sys, time, itertools, gmsh

STEP = sys.argv[1]

def setup(opts):
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    for k, v in opts.items():
        gmsh.option.setNumber(k, v)
    back = {k: gmsh.option.getNumber(k) for k in opts}   # read back: the option stuck
    gmsh.merge(STEP)                                     # options were set before merge
    gmsh.model.occ.synchronize()
    vols = {}
    for d, t in gmsh.model.getEntities(3):
        vols[gmsh.model.getEntityName(d, t).split("/")[-1]] = t
    return vols, back

def drop(vols, keep):
    """remove Image Plane, unwanted solids and free curves"""
    occ = gmsh.model.occ
    for n, t in vols.items():
        if n not in keep:
            occ.remove([(3, t)], recursive=True)
    occ.synchronize()
    free = [(1, c) for _, c in gmsh.model.getEntities(1)
            if len(gmsh.model.getAdjacencies(1, c)[0]) == 0]
    occ.remove(free)
    occ.synchronize()

def surfaces(vtags):
    s = set()
    for v in vtags:
        s |= {t for _, t in gmsh.model.getBoundary([(3, v)], oriented=False)}
    return s

def mesh_ok():
    gmsh.option.setNumber("Mesh.MeshSizeMax", 1.0)
    try:
        gmsh.model.mesh.generate(3)
        return True, ""
    except Exception as e:
        return False, str(e).strip().splitlines()[-1][:80]

def fragment_check(vols, lenses):
    """fragment all kept solids; return per-lens verdicts"""
    occ = gmsh.model.occ
    objs = [(3, vols[n]) for n in lenses + ["Barrel"]]
    m0 = [occ.getMass(3, t) for _, t in objs]
    _, m = occ.fragment(objs[:1], objs[1:])
    occ.synchronize()
    out = {}
    nb = [t for _, t in m[len(lenses)]]
    ok_mesh, why = mesh_ok()
    for i, n in enumerate(lenses):
        nl = [t for _, t in m[i]]
        shared = len(surfaces(nl) & surfaces(nb))
        dm = sum(occ.getMass(3, t) for t in nl) / m0[i] - 1
        out[n] = dict(dmass=dm, vol=len(nl), barrel_vol=len(nb), shared=shared,
                      passed=len(nl) == 1 and len(nb) == 1 and shared >= 1 and ok_mesh)
    out["Barrel"] = dict(dmass=sum(occ.getMass(3, t) for t in nb) / m0[-1] - 1)
    return out, ok_mesh, why

def grid_lens2():
    print("== Lens 2 grid: Geometry.Tolerance x OCCFix* x OCCAutoFix ==")
    print("tol  fix  auto | readback | alone: gen(3)  | +Barrel fragment: vol shared gen(3) PASS")
    fixes = {"none": (0, 0, 0), "deg": (1, 0, 0), "edges": (0, 1, 0), "faces": (0, 0, 1), "all": (1, 1, 1)}
    for tol, (fn, f), auto in itertools.product([1e-8, 1e-6, 1e-4, 1e-3, 1e-2, 0.05, 0.2], fixes.items(), [1, 0]):
        opts = {"Geometry.Tolerance": tol, "Geometry.OCCFixDegenerated": f[0],
                "Geometry.OCCFixSmallEdges": f[1], "Geometry.OCCFixSmallFaces": f[2],
                "Geometry.OCCAutoFix": auto}
        vols, back = setup(opts)
        keep_ok = back == {k: float(v) for k, v in opts.items()}
        drop(vols, ["Lens 2"])
        a, why = mesh_ok()
        gmsh.finalize()
        vols, _ = setup(opts)
        drop(vols, ["Lens 2", "Barrel"])
        r, gen2, why2 = fragment_check(vols, ["Lens 2"])
        gmsh.finalize()
        l = r["Lens 2"]
        print(f"{tol:g} {fn} {auto} | {'ok' if keep_ok else 'MISMATCH'} | alone={'ok' if a else 'FAIL'} {why} | "
              f"vol={l['vol']} barrel={l['barrel_vol']} shared={l['shared']} gen={'ok' if gen2 else 'FAIL'} {why2} "
              f"PASS={l['passed']}", flush=True)

def grid_bool():
    print("== ToleranceBoolean grid on Barrel + Lens 1 + Lens 3 fragment ==")
    for tb in [0, 1e-8, 1e-6, 1e-4, 2e-4, 5e-4, 7e-4, 1e-3, 3e-3, 1e-2, 0.05, 0.1, 0.17, 0.2]:
        opts = {"Geometry.ToleranceBoolean": tb}
        vols, back = setup(opts)
        assert back == {k: float(v) for k, v in opts.items()}
        drop(vols, ["Lens 1", "Lens 3", "Barrel"])
        r, okm, why = fragment_check(vols, ["Lens 1", "Lens 3"])
        gmsh.finalize()
        s = "; ".join(f"{n}: vol={v['vol']} barrel={v['barrel_vol']} shared={v['shared']} dmass={v['dmass']:+.2e} PASS={v['passed']}" if 'vol' in v else f"{n}: dmass={v['dmass']:+.2e}" for n, v in r.items())
        print(f"tolB={tb:g} | gen(3)={'ok' if okm else 'FAIL ' + why} | {s}", flush=True)

if __name__ == "__main__":
    t0 = time.time()
    grid_bool()
    grid_lens2()
    print(f"elapsed {time.time()-t0:.0f}s")
```

</details>

<details>
<summary>output (tools/oracle-gmsh/.venv/bin/python3 -I probe.py, 2026-10-11)</summary>

```
== ToleranceBoolean grid on Barrel + Lens 1 + Lens 3 fragment ==
tolB=0 | gen(3)=FAIL Invalid boundary mesh (overlapping facets) on surface 1 surface 3 | Lens 1: vol=2 barrel=2 shared=64 dmass=-7.08e-04 PASS=False; Lens 3: vol=2 barrel=2 shared=25 dmass=-7.82e-04 PASS=False; Barrel: dmass=-1.26e-06
tolB=1e-08 | gen(3)=FAIL Invalid boundary mesh (overlapping facets) on surface 1 surface 3 | Lens 1: vol=2 barrel=2 shared=64 dmass=-7.08e-04 PASS=False; Lens 3: vol=2 barrel=2 shared=25 dmass=-7.82e-04 PASS=False; Barrel: dmass=-1.26e-06
tolB=1e-06 | gen(3)=FAIL Invalid boundary mesh (overlapping facets) on surface 1 surface 3 | Lens 1: vol=2 barrel=2 shared=64 dmass=-7.08e-04 PASS=False; Lens 3: vol=2 barrel=2 shared=25 dmass=-7.82e-04 PASS=False; Barrel: dmass=-1.26e-06
tolB=0.0001 | gen(3)=FAIL Invalid boundary mesh (overlapping facets) on surface 1 surface 3 | Lens 1: vol=2 barrel=2 shared=64 dmass=-7.08e-04 PASS=False; Lens 3: vol=2 barrel=2 shared=25 dmass=-7.82e-04 PASS=False; Barrel: dmass=-1.26e-06
tolB=0.0002 | gen(3)=FAIL Invalid boundary mesh (overlapping facets) on surface 1 surface 3 | Lens 1: vol=2 barrel=2 shared=64 dmass=-7.08e-04 PASS=False; Lens 3: vol=2 barrel=2 shared=25 dmass=-7.79e-04 PASS=False; Barrel: dmass=-1.54e-06
tolB=0.0005 | gen(3)=FAIL Invalid boundary mesh (overlapping facets) on surface 1 surface 3 | Lens 1: vol=2 barrel=2 shared=64 dmass=-6.71e-04 PASS=False; Lens 3: vol=2 barrel=2 shared=25 dmass=-7.77e-04 PASS=False; Barrel: dmass=-5.99e-06
tolB=0.0007 | gen(3)=FAIL Invalid boundary mesh (overlapping facets) on surface 1 surface 3 | Lens 1: vol=2 barrel=1 shared=23 dmass=-6.85e-04 PASS=False; Lens 3: vol=1 barrel=1 shared=2 dmass=-1.11e-03 PASS=False; Barrel: dmass=+1.98e-05
tolB=0.001 | gen(3)=ok | Lens 1: vol=1 barrel=1 shared=2 dmass=-1.01e-03 PASS=True; Lens 3: vol=1 barrel=1 shared=2 dmass=-1.11e-03 PASS=True; Barrel: dmass=+6.84e-05
tolB=0.003 | gen(3)=ok | Lens 1: vol=1 barrel=1 shared=2 dmass=-1.01e-03 PASS=True; Lens 3: vol=1 barrel=1 shared=2 dmass=-1.14e-03 PASS=True; Barrel: dmass=+6.84e-05
tolB=0.01 | gen(3)=ok | Lens 1: vol=1 barrel=1 shared=2 dmass=-1.01e-03 PASS=True; Lens 3: vol=1 barrel=1 shared=2 dmass=-1.14e-03 PASS=True; Barrel: dmass=+6.84e-05
tolB=0.05 | gen(3)=ok | Lens 1: vol=1 barrel=1 shared=2 dmass=-1.01e-03 PASS=True; Lens 3: vol=1 barrel=1 shared=2 dmass=-1.14e-03 PASS=True; Barrel: dmass=+6.84e-05
tolB=0.1 | gen(3)=ok | Lens 1: vol=1 barrel=1 shared=2 dmass=-1.01e-03 PASS=True; Lens 3: vol=1 barrel=1 shared=3 dmass=+7.46e-04 PASS=True; Barrel: dmass=+1.25e-04
tolB=0.17 | gen(3)=ok | Lens 1: vol=1 barrel=1 shared=2 dmass=-1.01e-03 PASS=True; Lens 3: vol=1 barrel=1 shared=3 dmass=+7.46e-04 PASS=True; Barrel: dmass=+1.25e-04
tolB=0.2 | gen(3)=ok | Lens 1: vol=1 barrel=1 shared=2 dmass=-1.01e-03 PASS=True; Lens 3: vol=1 barrel=1 shared=3 dmass=+7.46e-04 PASS=True; Barrel: dmass=+1.25e-04
== Lens 2 grid: Geometry.Tolerance x OCCFix* x OCCAutoFix ==
tol  fix  auto | readback | alone: gen(3)  | +Barrel fragment: vol shared gen(3) PASS
1e-08 none 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-08 none 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-08 deg 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-08 deg 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-08 edges 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=2 shared=17 gen=FAIL PLC Error:  Two facets intersect at point PASS=False
1e-08 edges 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=2 shared=17 gen=FAIL PLC Error:  Two facets intersect at point PASS=False
1e-08 faces 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-08 faces 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-08 all 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=16 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
1e-08 all 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=16 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
1e-06 none 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-06 none 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-06 deg 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-06 deg 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-06 edges 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=2 shared=17 gen=FAIL PLC Error:  Two facets intersect at point PASS=False
1e-06 edges 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=2 shared=17 gen=FAIL PLC Error:  Two facets intersect at point PASS=False
1e-06 faces 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-06 faces 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
1e-06 all 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=16 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
1e-06 all 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=16 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.0001 none 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.0001 none 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.0001 deg 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.0001 deg 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.0001 edges 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=2 shared=17 gen=FAIL PLC Error:  Two facets intersect at point PASS=False
0.0001 edges 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=2 shared=17 gen=FAIL PLC Error:  Two facets intersect at point PASS=False
0.0001 faces 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.0001 faces 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.0001 all 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=16 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.0001 all 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=16 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.001 none 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.001 none 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.001 deg 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.001 deg 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.001 edges 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.001 edges 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.001 faces 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.001 faces 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.001 all 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.001 all 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.01 none 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.01 none 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.01 deg 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.01 deg 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.01 edges 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.01 edges 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.01 faces 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.01 faces 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.01 all 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.01 all 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.05 none 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.05 none 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.05 deg 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.05 deg 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.05 edges 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.05 edges 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.05 faces 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.05 faces 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.05 all 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.05 all 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.2 none 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.2 none 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.2 deg 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.2 deg 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.2 edges 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.2 edges 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.2 faces 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.2 faces 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL Embedded edge node 561 is on the seam edge of surface 18 and no appropriate poin PASS=False
0.2 all 1 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
0.2 all 0 | ok | alone=FAIL PLC Error:  A segment and a facet intersect at point | vol=1 barrel=1 shared=0 gen=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
elapsed 34s
```

</details>

<details>
<summary>probe2.py (#383)</summary>

```python
# probe2.py: #383 interference cuts. Usage: python3 -I probe2.py "<copy of the STEP>"
import sys, time, gmsh

STEP = sys.argv[1]

def setup(opts):
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    for k, v in opts.items():
        gmsh.option.setNumber(k, v)
    back = {k: gmsh.option.getNumber(k) for k in opts}
    assert back == {k: float(v) for k, v in opts.items()}, "MISMATCH"
    gmsh.merge(STEP)
    gmsh.model.occ.synchronize()
    return {gmsh.model.getEntityName(d, t).split("/")[-1]: t for d, t in gmsh.model.getEntities(3)}

def drop(vols, keep):
    occ = gmsh.model.occ
    for n, t in vols.items():
        if n not in keep:
            occ.remove([(3, t)], recursive=True)
    occ.synchronize()
    free = [(1, c) for _, c in gmsh.model.getEntities(1)
            if len(gmsh.model.getAdjacencies(1, c)[0]) == 0]
    occ.remove(free)
    occ.synchronize()

def surfaces(vtags):
    s = set()
    for v in vtags:
        s |= {t for _, t in gmsh.model.getBoundary([(3, v)], oriented=False)}
    return s

def sig(t):
    occ = gmsh.model.occ
    a = occ.getMass(2, t)
    c = occ.getCenterOfMass(2, t)
    return (gmsh.model.getType(2, t), round(a, 3), tuple(round(x, 3) for x in c))

def type_areas(vtags):
    d = {}
    for t in surfaces(vtags):
        k = gmsh.model.getType(2, t)
        d[k] = d.get(k, 0.0) + gmsh.model.occ.getMass(2, t)
    return {k: round(v, 3) for k, v in sorted(d.items())}

def lens_sigs(vtags):
    return sorted(sig(t) for t in surfaces(vtags))

def mesh_ok():
    gmsh.option.setNumber("Mesh.MeshSizeMax", 1.0)
    try:
        gmsh.model.mesh.generate(3)
        return True, ""
    except Exception as e:
        return False, str(e).strip().splitlines()[-1][:80]

def bboxes():
    print("== bbox per solid (mm) ==")
    vols = setup({})
    for n, t in sorted(vols.items()):
        b = gmsh.model.getBoundingBox(3, t)
        print(f"{n}: x {b[0]:.3f}..{b[3]:.3f} y {b[1]:.3f}..{b[4]:.3f} z {b[2]:.3f}..{b[5]:.3f}  mass {gmsh.model.occ.getMass(3, t):.3f}")
    gmsh.finalize()

def probe(lens, direction, glue):
    occ = gmsh.model.occ
    vols = setup({"Geometry.OCCBooleanGlue": glue})
    drop(vols, [lens, "Barrel"])
    L, B = vols[lens], vols["Barrel"]
    before = lens_sigs([L])
    ta0 = type_areas([L])
    try:
        if direction == "lens-by-barrel":
            r, _ = occ.cut([(3, L)], [(3, B)], removeObject=True, removeTool=False)
        else:
            r, _ = occ.cut([(3, B)], [(3, L)], removeObject=True, removeTool=False)
        occ.synchronize()
    except Exception as e:
        gmsh.finalize()
        return f"CUT FAILED {str(e).strip().splitlines()[-1][:70]}"
    cut_ids = [t for _, t in r]
    ents = [t for _, t in gmsh.model.getEntities(3)]
    if direction == "lens-by-barrel":
        lensv, barv = cut_ids, [t for t in ents if t not in cut_ids]
    else:
        barv, lensv = cut_ids, [t for t in ents if t not in cut_ids]
    pre = f"after cut: lens vols={len(lensv)} barrel vols={len(barv)}"
    if not lensv or not barv:
        gmsh.finalize()
        return pre + " -> PASS=False (a solid vanished)"
    mlens0 = sum(occ.getMass(3, t) for t in lensv)
    try:
        _, m = occ.fragment([(3, t) for t in lensv], [(3, t) for t in barv])
        occ.synchronize()
    except Exception as e:
        gmsh.finalize()
        return pre + f" FRAGMENT FAILED {str(e).strip().splitlines()[-1][:60]}"
    nl = sorted({t for g in m[:len(lensv)] for _, t in g})
    nb = sorted({t for g in m[len(lensv):] for _, t in g})
    shared = len(surfaces(nl) & surfaces(nb))
    after = lens_sigs(nl)
    ta1 = type_areas(nl)
    # original surfaces missing after (exact area+com match)
    missing = [s for s in before if s not in after]
    okm, why = mesh_ok()
    ok = len(nl) == 1 and len(nb) == 1 and shared >= 1 and okm
    gmsh.finalize()
    return (f"{pre}; after fragment: lens={len(nl)} barrel={len(nb)} shared={shared} gen3={'ok' if okm else 'FAIL ' + why}; "
            f"lens surfaces before={len(before)} after={len(after)} unchanged={len(before)-len(missing)} "
            f"area by type before={ta0} after={ta1}; mass lens {mlens0:.2f} PASS={ok}")

if __name__ == "__main__":
    t0 = time.time()
    bboxes()
    print("== cut then fragment ==")
    for lens in ["Lens 1", "Lens 3"]:
        for d in ["lens-by-barrel", "barrel-by-lens"]:
            for glue in [0, 1]:
                print(f"{lens} | {d} | glue={glue} | {probe(lens, d, glue)}", flush=True)
    print(f"elapsed {time.time()-t0:.0f}s")
```

</details>

<details>
<summary>output (tools/oracle-gmsh/.venv/bin/python3 -I probe2.py, 2026-10-11, identical on a second run apart from elapsed)</summary>

```
== bbox per solid (mm) ==
Barrel: x -12.033..12.033 y -12.033..12.033 z -1.914..17.390  mass 5376.267
Image Plane: x -18.173..18.173 y -18.173..18.173 z 60.177..60.277  mass 103.750
Lens 1: x -12.429..12.430 y -12.429..12.427 z -0.091..4.279  mass 607.140
Lens 2: x -6.526..6.526 y -6.526..6.525 z 8.202..11.507  mass 125.982
Lens 3: x -9.813..9.814 y -9.813..9.812 z 14.789..18.037  mass 350.092
== cut then fragment ==
Lens 1 | lens-by-barrel | glue=0 | after cut: lens vols=2 barrel vols=1; after fragment: lens=2 barrel=1 shared=23 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 27 surface 29; lens surfaces before=3 after=27 unchanged=0 area by type before={'BSpline surface': 581.432, 'Unknown': 59.677} after={'BSpline surface': 581.432, 'Unknown': 62.475}; mass lens 606.71 PASS=False
Lens 1 | lens-by-barrel | glue=1 | after cut: lens vols=1 barrel vols=1; after fragment: lens=1 barrel=1 shared=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 28 surface 46; lens surfaces before=3 after=4 unchanged=0 area by type before={'BSpline surface': 581.432, 'Unknown': 59.677} after={'BSpline surface': 581.433, 'Unknown': 59.682}; mass lens 606.53 PASS=False
Lens 1 | barrel-by-lens | glue=0 | after cut: lens vols=1 barrel vols=1; after fragment: lens=1 barrel=1 shared=24 gen3=ok; lens surfaces before=3 after=26 unchanged=0 area by type before={'BSpline surface': 581.432, 'Unknown': 59.677} after={'BSpline surface': 581.432, 'Unknown': 59.683}; mass lens 607.14 PASS=True
Lens 1 | barrel-by-lens | glue=1 | after cut: lens vols=1 barrel vols=1; after fragment: lens=1 barrel=1 shared=2 gen3=ok; lens surfaces before=3 after=4 unchanged=0 area by type before={'BSpline surface': 581.432, 'Unknown': 59.677} after={'BSpline surface': 581.433, 'Unknown': 59.682}; mass lens 607.14 PASS=True
Lens 3 | lens-by-barrel | glue=0 | after cut: lens vols=1 barrel vols=1; after fragment: lens=1 barrel=1 shared=23 gen3=ok; lens surfaces before=3 after=25 unchanged=1 area by type before={'BSpline surface': 361.663, 'Unknown': 47.112} after={'BSpline surface': 361.664, 'Unknown': 47.116}; mass lens 349.82 PASS=True
Lens 3 | lens-by-barrel | glue=1 | after cut: lens vols=1 barrel vols=1; after fragment: lens=1 barrel=1 shared=0 gen3=ok; lens surfaces before=3 after=4 unchanged=1 area by type before={'BSpline surface': 361.663, 'Unknown': 47.112} after={'BSpline surface': 361.664, 'Unknown': 47.116}; mass lens 349.70 PASS=False
Lens 3 | barrel-by-lens | glue=0 | after cut: lens vols=1 barrel vols=1; after fragment: lens=1 barrel=1 shared=24 gen3=ok; lens surfaces before=3 after=26 unchanged=1 area by type before={'BSpline surface': 361.663, 'Unknown': 47.112} after={'BSpline surface': 361.664, 'Unknown': 47.116}; mass lens 350.09 PASS=True
Lens 3 | barrel-by-lens | glue=1 | after cut: lens vols=1 barrel vols=1; after fragment: lens=1 barrel=1 shared=2 gen3=ok; lens surfaces before=3 after=4 unchanged=1 area by type before={'BSpline surface': 361.663, 'Unknown': 47.112} after={'BSpline surface': 361.664, 'Unknown': 47.116}; mass lens 350.09 PASS=True
elapsed 7s
```

</details>

<details>
<summary>probe3.py (#384)</summary>

```python
# probe3.py: #384 Lens 2 rim (defeature, cut ring) and contact (glue solid). Usage: python3 -I probe3.py "<copy of the STEP>"
import sys, time, gmsh

STEP = sys.argv[1]
occ = lambda: gmsh.model.occ

def setup():
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.merge(STEP)
    occ().synchronize()
    return {gmsh.model.getEntityName(d, t).split("/")[-1]: t for d, t in gmsh.model.getEntities(3)}

def drop(vols, keep):
    for n, t in vols.items():
        if n not in keep:
            occ().remove([(3, t)], recursive=True)
    occ().synchronize()
    free = [(1, c) for _, c in gmsh.model.getEntities(1)
            if len(gmsh.model.getAdjacencies(1, c)[0]) == 0]
    occ().remove(free)
    occ().synchronize()

def surfaces(vtags):
    s = set()
    for v in vtags:
        s |= {t for _, t in gmsh.model.getBoundary([(3, v)], oriented=False)}
    return s

def mesh_ok():
    gmsh.option.setNumber("Mesh.MeshSizeMax", 1.0)
    try:
        gmsh.model.mesh.generate(3)
        return True, ""
    except Exception as e:
        return False, str(e).strip().splitlines()[-1][:90]

def optical(vtags):
    """summed area of BSpline faces, the two optical surfaces"""
    return round(sum(occ().getMass(2, t) for t in surfaces(vtags)
                     if gmsh.model.getType(2, t) == "BSpline surface"), 3)

def describe():
    return [(t, gmsh.model.getType(2, t), round(occ().getMass(2, t), 3)) for _, t in gmsh.model.getEntities(2)]

def lens2_surfaces():
    vols = setup(); drop(vols, ["Lens 2"])
    L = vols["Lens 2"]
    out = describe(); m = occ().getMass(3, L); o = optical([L])
    print("face bboxes (tag, type, xmin ymin zmin xmax ymax zmax):")
    for _, t in gmsh.model.getEntities(2):
        print(f"  face {t} {gmsh.model.getType(2, t)} {[round(x, 3) for x in gmsh.model.getBoundingBox(2, t)]}")
    print("curve lengths (tag, length mm, adjacent faces):")
    for _, c in gmsh.model.getEntities(1):
        print(f"  curve {c} length {occ().getMass(1, c):.3e} faces {sorted(gmsh.model.getAdjacencies(1, c)[0])}")
    ok, why = mesh_ok()
    gmsh.finalize()
    return out, m, o, ok, why

def defeature(surf_tags, label):
    vols = setup(); drop(vols, ["Lens 2"])
    L = vols["Lens 2"]
    m0 = occ().getMass(3, L); o0 = optical([L])
    try:
        occ().defeature([L], surf_tags, removeVolume=True)
        occ().synchronize()
    except Exception as e:
        gmsh.finalize()
        return f"{label}: DEFEATURE FAILED {str(e).strip().splitlines()[-1][:90]}"
    nv = [t for d, t in gmsh.model.getEntities(3)]
    m1 = sum(occ().getMass(3, t) for t in nv)
    o1 = optical(nv)
    ok, why = mesh_ok()
    ns = len(gmsh.model.getEntities(2))
    gmsh.finalize()
    return (f"{label}: volumes={len(nv)} faces={ns} mass {m0:.3f}->{m1:.3f} optical area {o0}->{o1} "
            f"gen3={'ok' if ok else 'FAIL ' + why} PASS(alone)={len(nv) == 1 and ok}")

def ring_cut(rin, rout, z0, z1, label):
    """cut a ring (annulus rin..rout, z0..z1) from Lens 2: removes the rim band"""
    vols = setup(); drop(vols, ["Lens 2"])
    L = vols["Lens 2"]
    m0 = occ().getMass(3, L); o0 = optical([L])
    outer = occ().addCylinder(0, 0, z0, 0, 0, z1 - z0, rout)
    inner = occ().addCylinder(0, 0, z0, 0, 0, z1 - z0, rin)
    ring, _ = occ().cut([(3, outer)], [(3, inner)])
    try:
        r, _ = occ().cut([(3, L)], ring)
        occ().synchronize()
    except Exception as e:
        gmsh.finalize()
        return f"{label}: CUT FAILED {str(e).strip().splitlines()[-1][:90]}"
    nv = [t for _, t in r]
    m1 = sum(occ().getMass(3, t) for t in nv)
    o1 = optical(nv)
    ok, why = mesh_ok()
    gmsh.finalize()
    return (f"{label}: volumes={len(nv)} mass {m0:.3f}->{m1:.3f} optical area {o0}->{o1} "
            f"gen3={'ok' if ok else 'FAIL ' + why} PASS(alone)={len(nv) == 1 and ok}")

def contact_locate():
    vols = setup(); drop(vols, ["Lens 2", "Barrel"])
    L, B = vols["Lens 2"], vols["Barrel"]
    d = occ().getDistance(3, L, 3, B)
    print("getDistance(Lens 2, Barrel) =", d)
    print("distance from Lens 2 to each barrel surface within 1e-6 (its entity at the contact):")
    hits = []
    for _, t in gmsh.model.getEntities(2):
        if gmsh.model.getAdjacencies(2, t)[0][0] == B:
            dd = occ().getDistance(3, L, 2, t)[0]
            if dd < 1e-6:
                hits.append(t)
                print(f"  barrel surface {t} type {gmsh.model.getType(2, t)} bbox {[round(x, 3) for x in gmsh.model.getBoundingBox(2, t)]} dist {dd:.2e}")
    lens_faces = sorted(t for _, t in gmsh.model.getEntities(2) if gmsh.model.getAdjacencies(2, t)[0][0] == L)
    print("distance from each Lens 2 face to each contact barrel surface:")
    for lf in lens_faces:
        for bf in hits:
            print(f"  Lens 2 surface {lf} type {gmsh.model.getType(2, lf)} bbox {[round(x, 3) for x in gmsh.model.getBoundingBox(2, lf)]} to barrel surface {bf}: {occ().getDistance(2, lf, 2, bf)[0]:.2e}")
    gmsh.finalize()

def glue(rin, rout, z0, z1, label, trim=None):
    """finite-thickness ring overlapping Lens 2 and the barrel at the contact, fragmented with both"""
    vols = setup(); drop(vols, ["Lens 2", "Barrel"])
    L, B = vols["Lens 2"], vols["Barrel"]
    if trim:   # supplementary: first cut the rim band off Lens 2 (ring r trim..7, z 8..11.7) so the rim is meshable
        o = occ().addCylinder(0, 0, 8.0, 0, 0, 3.7, 7.0)
        i = occ().addCylinder(0, 0, 8.0, 0, 0, 3.7, trim)
        rg, _ = occ().cut([(3, o)], [(3, i)])
        r, _ = occ().cut([(3, L)], rg)
        L = r[0][1]
        occ().synchronize()
    outer = occ().addCylinder(0, 0, z0, 0, 0, z1 - z0, rout)
    inner = occ().addCylinder(0, 0, z0, 0, 0, z1 - z0, rin)
    ring, _ = occ().cut([(3, outer)], [(3, inner)])
    g = ring[0][1]
    try:
        _, m = occ().fragment([(3, L)], [(3, B), (3, g)])
        occ().synchronize()
    except Exception as e:
        gmsh.finalize()
        return f"{label}: FRAGMENT FAILED {str(e).strip().splitlines()[-1][:90]}"
    nl = sorted({t for _, t in m[0]}); nb = sorted({t for _, t in m[1]}); ng = sorted({t for _, t in m[2]})
    shL = len(surfaces(nl) & surfaces(nb))
    shLG = len(surfaces(nl) & surfaces(ng)); shBG = len(surfaces(nb) & surfaces(ng))
    ok, why = mesh_ok()
    gmsh.finalize()
    return (f"{label}: lens={len(nl)} barrel={len(nb)} glue={len(ng)} shared(L,B)={shL} shared(L,G)={shLG} shared(B,G)={shBG} "
            f"gen3={'ok' if ok else 'FAIL ' + why} PASS={len(nl) == 1 and len(nb) == 1 and shL >= 1 and ok}")

if __name__ == "__main__":
    t0 = time.time()
    print("== Lens 2 alone: faces (tag, type, area), mass, optical area, gen(3) ==")
    s, m, o, ok, why = lens2_surfaces()
    print(s, f"mass {m:.3f} optical {o} gen3={'ok' if ok else 'FAIL ' + why}", flush=True)
    print("== occ.defeature on Lens 2 (Lens-2-only tags: 10 rim, 11/12 optical) ==")
    for sub in [[10], [12], [11], [10, 12], [10, 11], [11, 12], [10, 11, 12]]:
        print(defeature(sub, f"surfaces {sub}"), flush=True)
    print("== cut ring (rim band) ==")
    for rin, rout, z0, z1 in [(4.9, 7.0, 8.0, 11.7), (4.5, 7.0, 8.0, 11.7), (4.0, 7.0, 8.0, 11.7),
                              (4.9, 5.1, 9.0, 10.5), (4.9, 7.0, 9.0, 10.5),
                              (4.999, 7.0, 8.0, 11.7), (4.995, 7.0, 8.0, 11.7), (4.99, 7.0, 8.0, 11.7),
                              (4.98, 7.0, 8.0, 11.7), (4.95, 7.0, 8.0, 11.7)]:
        print(ring_cut(rin, rout, z0, z1, f"ring r {rin}..{rout} z {z0}..{z1}"), flush=True)
    print("== contact ==")
    contact_locate()
    for rin, rout, z0, z1 in [(4.9, 5.1, 9.8, 10.9), (4.8, 5.2, 9.0, 10.5), (4.5, 5.5, 9.0, 10.5)]:
        print(glue(rin, rout, z0, z1, f"glue ring r {rin}..{rout} z {z0}..{z1}"), flush=True)
    print("== supplementary: glue on a Lens 2 whose rim band was cut first (ring r <trim>..7) ==")
    for trim, rin, rout, z0, z1 in [(4.9, 4.8, 5.2, 9.0, 10.5), (4.9, 4.5, 5.5, 9.0, 10.5),
                                    (4.995, 4.9, 5.1, 9.0, 10.5), (4.995, 4.99, 5.01, 9.0, 10.5)]:
        print(glue(rin, rout, z0, z1, f"trim {trim} + glue ring r {rin}..{rout} z {z0}..{z1}", trim=trim), flush=True)
    print(f"elapsed {time.time()-t0:.0f}s")
```

</details>

<details>
<summary>output (tools/oracle-gmsh/.venv/bin/python3 -I probe3.py, 2026-10-11, identical on a second run apart from elapsed)</summary>

```
== Lens 2 alone: faces (tag, type, area), mass, optical area, gen(3) ==
face bboxes (tag, type, xmin ymin zmin xmax ymax zmax):
  face 10 Unknown [-4.999, -4.999, 8.696, 4.999, 4.999, 10.893]
  face 11 BSpline surface [-6.526, -6.526, 10.243, 6.526, 6.525, 11.507]
  face 12 BSpline surface [-6.519, -6.52, 8.202, 6.52, 6.519, 9.288]
curve lengths (tag, length mm, adjacent faces):
  curve 10 length 3.141e+01 faces [10, 11]
  curve 11 length 2.196e+00 faces [10]
  curve 12 length 1.202e-04 faces [10, 12]
  curve 13 length 3.141e+01 faces [10, 12]
[(10, 'Unknown', 68.974), (11, 'BSpline surface', 79.714), (12, 'BSpline surface', 79.494)] mass 125.982 optical 159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point
== occ.defeature on Lens 2 (Lens-2-only tags: 10 rim, 11/12 optical) ==
surfaces [10]: volumes=1 faces=3 mass 125.982->125.982 optical area 159.209->159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS(alone)=False
surfaces [12]: volumes=1 faces=3 mass 125.982->125.982 optical area 159.209->159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS(alone)=False
surfaces [11]: volumes=1 faces=3 mass 125.982->125.982 optical area 159.209->159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS(alone)=False
surfaces [10, 12]: volumes=1 faces=3 mass 125.982->125.982 optical area 159.209->159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS(alone)=False
surfaces [10, 11]: volumes=1 faces=3 mass 125.982->125.982 optical area 159.209->159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS(alone)=False
surfaces [11, 12]: volumes=1 faces=3 mass 125.982->125.982 optical area 159.209->159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS(alone)=False
surfaces [10, 11, 12]: volumes=1 faces=3 mass 125.982->125.982 optical area 159.209->159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS(alone)=False
== cut ring (rim band) ==
ring r 4.9..7.0 z 8.0..11.7: volumes=1 mass 125.982->119.267 optical area 159.209->152.882 gen3=ok PASS(alone)=True
ring r 4.5..7.0 z 8.0..11.7: volumes=1 mass 125.982->94.902 optical area 159.209->128.693 gen3=ok PASS(alone)=True
ring r 4.0..7.0 z 8.0..11.7: volumes=1 mass 125.982->69.868 optical area 159.209->101.456 gen3=ok PASS(alone)=True
ring r 4.9..5.1 z 9.0..10.5: volumes=1 mass 125.982->121.352 optical area 159.209->159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS(alone)=False
ring r 4.9..7.0 z 9.0..10.5: volumes=1 mass 125.982->121.352 optical area 159.209->159.209 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS(alone)=False
ring r 4.999..7.0 z 8.0..11.7: volumes=1 mass 125.982->125.982 optical area 159.209->159.209 gen3=FAIL The 1D mesh seems not to be forming a closed loop PASS(alone)=False
ring r 4.995..7.0 z 8.0..11.7: volumes=1 mass 125.982->125.742 optical area 159.209->159.075 gen3=ok PASS(alone)=True
ring r 4.99..7.0 z 8.0..11.7: volumes=1 mass 125.982->125.469 optical area 159.209->158.915 gen3=ok PASS(alone)=True
ring r 4.98..7.0 z 8.0..11.7: volumes=1 mass 125.982->124.652 optical area 159.209->157.977 gen3=ok PASS(alone)=True
ring r 4.95..7.0 z 8.0..11.7: volumes=1 mass 125.982->122.612 optical area 159.209->156.056 gen3=ok PASS(alone)=True
== contact ==
getDistance(Lens 2, Barrel) = (0.0, 4.99996389195273, 5.24617015284958e-06, 10.892280342646298, 4.99996389195273, 5.24617015284958e-06, 10.892280342646298)
distance from Lens 2 to each barrel surface within 1e-6 (its entity at the contact):
  barrel surface 18 type Plane bbox [-4.999, -4.999, 10.892, 4.999, 4.999, 10.892] dist 6.22e-08
  barrel surface 19 type Unknown bbox [-4.999, -4.999, 7.858, 4.999, 4.999, 10.892] dist 1.05e-15
distance from each Lens 2 face to each contact barrel surface:
  Lens 2 surface 10 type Unknown bbox [-4.999, -4.999, 8.696, 4.999, 4.999, 10.893] to barrel surface 18: 6.22e-08
  Lens 2 surface 10 type Unknown bbox [-4.999, -4.999, 8.696, 4.999, 4.999, 10.893] to barrel surface 19: 1.05e-15
  Lens 2 surface 11 type BSpline surface bbox [-6.526, -6.526, 10.243, 6.526, 6.525, 11.507] to barrel surface 18: 6.22e-08
  Lens 2 surface 11 type BSpline surface bbox [-6.526, -6.526, 10.243, 6.526, 6.525, 11.507] to barrel surface 19: 1.05e-15
  Lens 2 surface 12 type BSpline surface bbox [-6.519, -6.52, 8.202, 6.52, 6.519, 9.288] to barrel surface 18: 2.08e+00
  Lens 2 surface 12 type BSpline surface bbox [-6.519, -6.52, 8.202, 6.52, 6.519, 9.288] to barrel surface 19: 2.44e-15
glue ring r 4.9..5.1 z 9.8..10.9: lens=1 barrel=3 glue=4 shared(L,B)=1 shared(L,G)=2 shared(B,G)=8 gen3=FAIL Embedded edge node 576 is on the seam edge of surface 16 and no appropriate point could be PASS=False
glue ring r 4.8..5.2 z 9.0..10.5: lens=1 barrel=4 glue=2 shared(L,B)=2 shared(L,G)=1 shared(B,G)=9 gen3=FAIL Embedded edge node 579 is on the seam edge of surface 16 and no appropriate point could be PASS=False
glue ring r 4.5..5.5 z 9.0..10.5: lens=1 barrel=4 glue=2 shared(L,B)=2 shared(L,G)=1 shared(B,G)=9 gen3=FAIL Embedded edge node 579 is on the seam edge of surface 16 and no appropriate point could be PASS=False
== supplementary: glue on a Lens 2 whose rim band was cut first (ring r <trim>..7) ==
trim 4.9 + glue ring r 4.8..5.2 z 9.0..10.5: lens=2 barrel=2 glue=3 shared(L,B)=0 shared(L,G)=4 shared(B,G)=4 gen3=ok PASS=False
trim 4.9 + glue ring r 4.5..5.5 z 9.0..10.5: lens=2 barrel=2 glue=3 shared(L,B)=0 shared(L,G)=4 shared(B,G)=4 gen3=ok PASS=False
trim 4.995 + glue ring r 4.9..5.1 z 9.0..10.5: lens=2 barrel=4 glue=3 shared(L,B)=4 shared(L,G)=4 shared(B,G)=8 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
trim 4.995 + glue ring r 4.99..5.01 z 9.0..10.5: lens=2 barrel=4 glue=3 shared(L,B)=4 shared(L,G)=4 shared(B,G)=8 gen3=FAIL PLC Error:  A segment and a facet intersect at point PASS=False
elapsed 6s
```

</details>

<details>
<summary>probe4.py (#385)</summary>

```python
# probe4.py: #385 combined probe. Usage: python3 -I probe4.py "<copy of the STEP>"
import sys, time, gmsh

STEP = sys.argv[1]
occ = lambda: gmsh.model.occ

def setup(glue):
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.option.setNumber("Geometry.OCCBooleanGlue", glue)
    assert gmsh.option.getNumber("Geometry.OCCBooleanGlue") == float(glue), "MISMATCH"
    gmsh.merge(STEP)
    occ().synchronize()
    vols = {gmsh.model.getEntityName(d, t).split("/")[-1]: t for d, t in gmsh.model.getEntities(3)}
    for n in ["Image Plane"]:
        occ().remove([(3, vols.pop(n))], recursive=True)
    occ().synchronize()
    free = [(1, c) for _, c in gmsh.model.getEntities(1) if len(gmsh.model.getAdjacencies(1, c)[0]) == 0]
    occ().remove(free)
    occ().synchronize()
    return vols

def surfaces(vtags):
    s = set()
    for v in vtags:
        s |= {t for _, t in gmsh.model.getBoundary([(3, v)], oriented=False)}
    return s

def optical(vtags):
    return round(sum(occ().getMass(2, t) for t in surfaces(vtags) if gmsh.model.getType(2, t) == "BSpline surface"), 3)

def mesh_ok():
    gmsh.option.setNumber("Mesh.MeshSizeMax", 1.0)
    try:
        gmsh.model.mesh.generate(3)
        return True, ""
    except Exception as e:
        return False, str(e).strip().splitlines()[-1][:80]

def trim_ring(L, r):
    o = occ().addCylinder(0, 0, 8.0, 0, 0, 3.7, 7.0)
    i = occ().addCylinder(0, 0, 8.0, 0, 0, 3.7, r)
    rg, _ = occ().cut([(3, o)], [(3, i)])
    out, _ = occ().cut([(3, L)], rg)
    return out[0][1]

def run(label, in_frag, cut_by, trim2, glue):
    """cut_by: lenses the barrel is cut by; in_frag: lenses fragmented with the barrel; trim2: Lens 2 rim ring radius or None"""
    vols = setup(glue)
    for n in ["Lens 1", "Lens 2", "Lens 3"]:
        if n not in in_frag + cut_by:
            occ().remove([(3, vols[n])], recursive=True)
    occ().synchronize()
    B = vols["Barrel"]
    L = {n: vols[n] for n in ["Lens 1", "Lens 2", "Lens 3"] if n in in_frag + cut_by}
    opt0 = {n: optical([t]) for n, t in L.items()}
    try:
        if trim2 and "Lens 2" in L:
            L["Lens 2"] = trim_ring(L["Lens 2"], trim2)
        if cut_by:
            r, _ = occ().cut([(3, B)], [(3, L[n]) for n in cut_by], removeObject=True, removeTool=False)
            bars = [t for _, t in r]
        else:
            bars = [B]
        for n in cut_by:
            if n not in in_frag:   # a lens that only cut the barrel leaves the model before the fragment
                occ().remove([(3, L[n])], recursive=True)
        occ().synchronize()
        _, m = occ().fragment([(3, t) for t in bars], [(3, L[n]) for n in in_frag])
        occ().synchronize()
    except Exception as e:
        gmsh.finalize()
        return f"{label}: BOOLEAN FAILED {str(e).strip().splitlines()[-1][:80]}"
    nb = sorted({t for _, t in m[0]} if len(bars) == 1 else {t for g in m[:len(bars)] for _, t in g})
    off = len(bars)
    per = {}
    for k, n in enumerate(in_frag):
        nl = sorted({t for _, t in m[off + k]})
        per[n] = (len(nl), len(surfaces(nl) & surfaces(nb)), optical(nl))
    orph = len(orphans())  # surfaces no volume bounds
    ok, why = mesh_ok()
    gmsh.finalize()
    s = " ".join(f"{n}: vols={v} shared={sh} opt {opt0[n]}->{o} lens_pass={v == 1 and len(nb) == 1 and sh >= 1 and ok}"
                 for n, (v, sh, o) in per.items())
    return f"{label}: barrel_vols={len(nb)} orphans={orph} gen3={'ok' if ok else 'FAIL ' + why} | {s}"

def orphans():
    return sorted(t for _, t in gmsh.model.getEntities(2) if not gmsh.model.getAdjacencies(2, t)[0])

def describe(tags):
    return [(t, gmsh.model.getType(2, t), tuple(round(x, 3) for x in gmsh.model.getBoundingBox(2, t))) for t in tags]

def lens2_only_cut():
    """Lens 1 and Lens 3 removed first; the barrel is cut by the trimmed Lens 2 alone (removeTool=False); Lens 2 then removed."""
    vols = setup(0)
    for n in ["Lens 1", "Lens 3"]:
        occ().remove([(3, vols[n])], recursive=True)
    occ().synchronize()
    B, L2 = vols["Barrel"], trim_ring(vols["Lens 2"], 4.995)
    occ().synchronize()
    before = (round(occ().getMass(3, B), 3), len(surfaces([B])), sorted(surfaces([B])))
    r, _ = occ().cut([(3, B)], [(3, L2)], removeObject=True, removeTool=False)
    occ().remove([(3, L2)], recursive=True)
    occ().synchronize()
    return r, before

def orphan_flow():
    """The orphan facts of the #390 quirk, printed: mass, faces, orphan tags, getBoundary, the removal attempts."""
    r, before = lens2_only_cut()
    V = r[0][1]
    after = (round(occ().getMass(3, V), 3), len(surfaces([V])), sorted(surfaces([V])))
    print(f"lens2-only cut: result volumes {[t for _, t in r]}")
    print(f"  barrel before: mass={before[0]} faces={before[1]} {before[2]}")
    print(f"  barrel after:  mass={after[0]} faces={after[1]} {after[2]}")
    orph = orphans()
    bore = min(surfaces([V]), key=lambda t: gmsh.model.getBoundingBox(2, t)[3])  # the narrowest face of the cut volume: the bore
    print(f"  bore: surface {bore} is {describe([bore])}")
    print(f"  orphans (no adjacent volume): {describe(orph)}")
    print(f"  orphans in getBoundary of the volume: {sorted(set(orph) & surfaces([V]))}; combined=False: "
          f"{sorted(set(orph) & {t for _, t in gmsh.model.getBoundary([(3, V)], combined=False, oriented=False)})}")
    ok, why = mesh_ok()
    print(f"  generate(3): {'ok' if ok else 'FAIL ' + why}")
    gmsh.finalize()
    for name in ["occ.remove", "occ.remove recursive", "removeEntities", "removeEntities recursive", "occ.copy"]:
        r, _ = lens2_only_cut()
        V = r[0][1]
        orph = orphans()
        vs = [t for _, t in gmsh.model.getEntities(3)]
        try:
            if name.startswith("occ.remove"):
                occ().remove([(2, t) for t in orph], recursive=name.endswith("recursive"))
                occ().synchronize()
            elif name.startswith("removeEntities"):
                gmsh.model.removeEntities([(2, t) for t in orph], recursive=name.endswith("recursive"))
            else:  # occ.copy
                c = occ().copy([(3, V)])
                occ().synchronize()
                print(f"  {name}: copy volume {c[0][1]} bounds {len(surfaces([c[0][1]]))} faces; new orphans {sorted(set(orphans()) - set(orph))}")
            print(f"  {name}: orphans before {orph} after {orphans()}")
        except Exception as e:
            print(f"  {name}: FAILED {str(e).strip().splitlines()[-1][:80]}")
        gmsh.finalize()

if __name__ == "__main__":
    t0 = time.time()
    ALL = ["Lens 1", "Lens 2", "Lens 3"]
    print("== orphan flow: Lens 1 and Lens 3 removed, barrel cut by the trimmed Lens 2 alone, glue=0 ==")
    orphan_flow()
    for glue in [0, 1]:
        g = f"glue={glue}"
        print(f"== {g}: control, no method, fragment of Barrel and Lenses 1-3 ==")
        print(run(f"{g} none", ALL, [], None, glue), flush=True)
        print(f"== {g}: barrel-by-lens (L1, L3) + Lens 2 rim ring r 4.995, one fragment ==")
        print(run(f"{g} cut L1,L3 + ring", ALL, ["Lens 1", "Lens 3"], 4.995, glue), flush=True)
        print(f"== {g}: same, barrel also cut by trimmed Lens 2 ==")
        print(run(f"{g} cut L1,L2,L3 + ring", ALL, ALL, 4.995, glue), flush=True)
        print(f"== {g}: same cuts, Lens 2 not trimmed (control for the rim) ==")
        print(run(f"{g} cut L1,L3, no ring", ALL, ["Lens 1", "Lens 3"], None, glue), flush=True)
        print(f"== {g}: Lenses 1 and 3 only (the interference cuts composed) ==")
        print(run(f"{g} L1+L3 cut", ["Lens 1", "Lens 3"], ["Lens 1", "Lens 3"], None, glue), flush=True)
        print(f"== {g}: per lens, barrel cut by L1, L3 and trimmed L2, only that lens kept for the fragment ==")
        for n in ALL:
            print(run(f"{g} only {n}", [n], ALL, 4.995, glue), flush=True)
        print(f"== {g}: per lens, Lens 2 left out (barrel cut by L1 and L3 only, only that lens kept for the fragment) ==")
        for n in ["Lens 1", "Lens 3"]:
            print(run(f"{g} only {n}, no Lens 2", [n], ["Lens 1", "Lens 3"], None, glue), flush=True)
        print(f"== {g}: pairs of methods: ring alone with the barrel (no barrel cut); ring + cut of Lens 1 and Lens 3 with Lens 2 and the barrel only ==")
        print(run(f"{g} L2 ring, no cut", ["Lens 2"], [], 4.995, glue), flush=True)
        print(run(f"{g} L2 ring, barrel cut by L1,L3", ["Lens 2"], ["Lens 1", "Lens 3"], 4.995, glue), flush=True)
        print(run(f"{g} L2 no ring, no cut", ["Lens 2"], [], None, glue), flush=True)
        print(run(f"{g} L1+L3+ring-L2, no L2 cut", ALL, ["Lens 1", "Lens 3"], 4.995, glue), flush=True)
    print(f"elapsed {time.time()-t0:.0f}s")
```

</details>

<details>
<summary>output (tools/oracle-gmsh/.venv/bin/python3 -I probe4.py, 2026-10-11)</summary>

```
== orphan flow: Lens 1 and Lens 3 removed, barrel cut by the trimmed Lens 2 alone, glue=0 ==
lens2-only cut: result volumes [5]
  barrel before: mass=5376.267 faces=14 [13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26]
  barrel after:  mass=5376.267 faces=14 [30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43]
  bore: surface 43 is [(43, 'Unknown', (-4.999, -4.999, 7.858, 4.999, 4.999, 10.892))]
  orphans (no adjacent volume): [(29, 'BSpline surface', (-6.519, -6.52, 8.202, 6.52, 6.519, 9.288)), (44, 'Cylinder', (-4.995, -4.995, 8.697, 4.995, 4.995, 10.893))]
  orphans in getBoundary of the volume: []; combined=False: []
  generate(3): FAIL Invalid boundary mesh (overlapping facets) on surface 44 surface 43
  occ.remove: orphans before [29, 44] after [29, 44]
  occ.remove recursive: orphans before [29, 44] after [29, 44]
  removeEntities: orphans before [29, 44] after [29, 44]
  removeEntities recursive: orphans before [29, 44] after [29, 44]
  occ.copy: copy volume 6 bounds 14 faces; new orphans [59, 60]
  occ.copy: orphans before [29, 44] after [29, 44, 59, 60]
== glue=0: control, no method, fragment of Barrel and Lenses 1-3 ==
glue=0 none: barrel_vols=2 orphans=0 gen3=FAIL Embedded edge node 670 is on the seam edge of surface 63 and no appropriate poin | Lens 1: vols=2 shared=23 opt 581.432->581.432 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False Lens 3: vols=2 shared=25 opt 361.663->361.664 lens_pass=False
== glue=0: barrel-by-lens (L1, L3) + Lens 2 rim ring r 4.995, one fragment ==
glue=0 cut L1,L3 + ring: barrel_vols=1 orphans=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 94 surface 93 | Lens 1: vols=1 shared=24 opt 581.432->581.432 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.076 lens_pass=False Lens 3: vols=1 shared=24 opt 361.663->361.664 lens_pass=False
== glue=0: same, barrel also cut by trimmed Lens 2 ==
glue=0 cut L1,L2,L3 + ring: barrel_vols=1 orphans=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 94 surface 93 | Lens 1: vols=1 shared=24 opt 581.432->581.432 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.076 lens_pass=False Lens 3: vols=1 shared=24 opt 361.663->361.664 lens_pass=False
== glue=0: same cuts, Lens 2 not trimmed (control for the rim) ==
glue=0 cut L1,L3, no ring: barrel_vols=1 orphans=0 gen3=FAIL Embedded edge node 670 is on the seam edge of surface 64 and no appropriate poin | Lens 1: vols=1 shared=24 opt 581.432->581.432 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False Lens 3: vols=1 shared=24 opt 361.663->361.664 lens_pass=False
== glue=0: Lenses 1 and 3 only (the interference cuts composed) ==
glue=0 L1+L3 cut: barrel_vols=1 orphans=0 gen3=ok | Lens 1: vols=1 shared=24 opt 581.432->581.432 lens_pass=True Lens 3: vols=1 shared=24 opt 361.663->361.664 lens_pass=True
== glue=0: per lens, barrel cut by L1, L3 and trimmed L2, only that lens kept for the fragment ==
glue=0 only Lens 1: barrel_vols=1 orphans=2 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 65 surface 64 | Lens 1: vols=1 shared=24 opt 581.432->581.432 lens_pass=False
glue=0 only Lens 2: barrel_vols=1 orphans=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 93 surface 92 | Lens 2: vols=1 shared=0 opt 159.209->159.076 lens_pass=False
glue=0 only Lens 3: barrel_vols=1 orphans=2 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 93 surface 92 | Lens 3: vols=1 shared=24 opt 361.663->361.664 lens_pass=False
== glue=0: per lens, Lens 2 left out (barrel cut by L1 and L3 only, only that lens kept for the fragment) ==
glue=0 only Lens 1, no Lens 2: barrel_vols=1 orphans=0 gen3=ok | Lens 1: vols=1 shared=24 opt 581.432->581.432 lens_pass=True
glue=0 only Lens 3, no Lens 2: barrel_vols=1 orphans=0 gen3=ok | Lens 3: vols=1 shared=24 opt 361.663->361.664 lens_pass=True
== glue=0: pairs of methods: ring alone with the barrel (no barrel cut); ring + cut of Lens 1 and Lens 3 with Lens 2 and the barrel only ==
glue=0 L2 ring, no cut: barrel_vols=1 orphans=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 44 surface 43 | Lens 2: vols=1 shared=0 opt 159.209->159.076 lens_pass=False
glue=0 L2 ring, barrel cut by L1,L3: barrel_vols=1 orphans=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 93 surface 92 | Lens 2: vols=1 shared=0 opt 159.209->159.076 lens_pass=False
glue=0 L2 no ring, no cut: barrel_vols=1 orphans=0 gen3=FAIL Embedded edge node 574 is on the seam edge of surface 14 and no appropriate poin | Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False
glue=0 L1+L3+ring-L2, no L2 cut: barrel_vols=1 orphans=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 94 surface 93 | Lens 1: vols=1 shared=24 opt 581.432->581.432 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.076 lens_pass=False Lens 3: vols=1 shared=24 opt 361.663->361.664 lens_pass=False
== glue=1: control, no method, fragment of Barrel and Lenses 1-3 ==
glue=1 none: barrel_vols=1 orphans=0 gen3=FAIL Embedded edge node 582 is on the seam edge of surface 19 and no appropriate poin | Lens 1: vols=1 shared=0 opt 581.432->581.433 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False Lens 3: vols=1 shared=0 opt 361.663->361.664 lens_pass=False
== glue=1: barrel-by-lens (L1, L3) + Lens 2 rim ring r 4.995, one fragment ==
glue=1 cut L1,L3 + ring: barrel_vols=2 orphans=0 gen3=FAIL Embedded edge node 583 is on the seam edge of surface 20 and no appropriate poin | Lens 1: vols=1 shared=2 opt 581.432->581.433 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False Lens 3: vols=1 shared=2 opt 361.663->361.664 lens_pass=False
== glue=1: same, barrel also cut by trimmed Lens 2 ==
glue=1 cut L1,L2,L3 + ring: barrel_vols=2 orphans=0 gen3=FAIL Embedded edge node 583 is on the seam edge of surface 20 and no appropriate poin | Lens 1: vols=1 shared=2 opt 581.432->581.433 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False Lens 3: vols=1 shared=2 opt 361.663->361.664 lens_pass=False
== glue=1: same cuts, Lens 2 not trimmed (control for the rim) ==
glue=1 cut L1,L3, no ring: barrel_vols=2 orphans=0 gen3=FAIL Embedded edge node 582 is on the seam edge of surface 20 and no appropriate poin | Lens 1: vols=1 shared=2 opt 581.432->581.433 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False Lens 3: vols=1 shared=2 opt 361.663->361.664 lens_pass=False
== glue=1: Lenses 1 and 3 only (the interference cuts composed) ==
glue=1 L1+L3 cut: barrel_vols=1 orphans=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 21 surface 12 | Lens 1: vols=1 shared=0 opt 581.432->581.433 lens_pass=False Lens 3: vols=1 shared=2 opt 361.663->361.664 lens_pass=False
== glue=1: per lens, barrel cut by L1, L3 and trimmed L2, only that lens kept for the fragment ==
glue=1 only Lens 1: barrel_vols=1 orphans=3 gen3=FAIL Embedded edge node 585 is on the seam edge of surface 48 and no appropriate poin | Lens 1: vols=1 shared=0 opt 581.432->581.433 lens_pass=False
glue=1 only Lens 2: barrel_vols=2 orphans=0 gen3=FAIL Embedded edge node 583 is on the seam edge of surface 19 and no appropriate poin | Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False
glue=1 only Lens 3: barrel_vols=2 orphans=3 gen3=FAIL Embedded edge node 583 is on the seam edge of surface 20 and no appropriate poin | Lens 3: vols=1 shared=2 opt 361.663->361.664 lens_pass=False
== glue=1: per lens, Lens 2 left out (barrel cut by L1 and L3 only, only that lens kept for the fragment) ==
glue=1 only Lens 1, no Lens 2: barrel_vols=1 orphans=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 26 surface 17 | Lens 1: vols=1 shared=0 opt 581.432->581.433 lens_pass=False
glue=1 only Lens 3, no Lens 2: barrel_vols=1 orphans=0 gen3=FAIL Invalid boundary mesh (overlapping facets) on surface 21 surface 12 | Lens 3: vols=1 shared=2 opt 361.663->361.664 lens_pass=False
== glue=1: pairs of methods: ring alone with the barrel (no barrel cut); ring + cut of Lens 1 and Lens 3 with Lens 2 and the barrel only ==
glue=1 L2 ring, no cut: barrel_vols=1 orphans=0 gen3=FAIL Embedded edge node 575 is on the seam edge of surface 14 and no appropriate poin | Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False
glue=1 L2 ring, barrel cut by L1,L3: barrel_vols=2 orphans=0 gen3=FAIL Embedded edge node 583 is on the seam edge of surface 19 and no appropriate poin | Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False
glue=1 L2 no ring, no cut: barrel_vols=1 orphans=0 gen3=FAIL Embedded edge node 574 is on the seam edge of surface 14 and no appropriate poin | Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False
glue=1 L1+L3+ring-L2, no L2 cut: barrel_vols=2 orphans=0 gen3=FAIL Embedded edge node 583 is on the seam edge of surface 20 and no appropriate poin | Lens 1: vols=1 shared=2 opt 581.432->581.433 lens_pass=False Lens 2: vols=1 shared=0 opt 159.209->159.21 lens_pass=False Lens 3: vols=1 shared=2 opt 361.663->361.664 lens_pass=False
elapsed 36s
```

</details>

[#122]: https://github.com/ELEOptics/rumi/issues/122
[#132]: https://github.com/ELEOptics/rumi/issues/132
[#340]: https://github.com/ELEOptics/rumi/issues/340
[#37]: https://github.com/ELEOptics/rumi/issues/37
[#381]: https://github.com/ELEOptics/rumi/issues/381
[#382]: https://github.com/ELEOptics/rumi/issues/382
[#383]: https://github.com/ELEOptics/rumi/issues/383
[#384]: https://github.com/ELEOptics/rumi/issues/384
[#385]: https://github.com/ELEOptics/rumi/issues/385
[#386]: https://github.com/ELEOptics/rumi/issues/386
[#40]: https://github.com/ELEOptics/rumi/issues/40
[#659]: https://github.com/ELEOptics/rumi/issues/659
[#674]: https://github.com/ELEOptics/rumi/issues/674
[#692]: https://github.com/ELEOptics/rumi/issues/692
[#693]: https://github.com/ELEOptics/rumi/issues/693
[#694]: https://github.com/ELEOptics/rumi/issues/694
[#695]: https://github.com/ELEOptics/rumi/issues/695
[#696]: https://github.com/ELEOptics/rumi/issues/696
[#708]: https://github.com/ELEOptics/rumi/issues/708
