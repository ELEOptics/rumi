# CAD healing: what the Gmsh path does with the Onshape lens assembly

Last verified: 2026-10-11 (Gmsh 4.15.2, `tools/oracle-gmsh/.venv`; fixture `fixtures/step/Cooke Triplet Barrel Demo.step`, E1-07, a541054).

Plan #381 (spikes #382, #383). Clean room (ADR-0002): option names and defaults below were read back from the pinned
binary with `gmsh.option.getNumber`; the Gmsh reference manual (Options: "Geometry options"; "Geometry module,
OpenCASCADE kernel") is the only documentation used, never Gmsh or OCCT source. Earlier probe, cited not
repeated: `11-quirks.md`, 2026-10-09 (#340) entry; #132 comment of 2026-10-09 (five volumes, Lens 2 `PLC Error`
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
z -1.91..17.39; Image Plane r 18.17, z 60.18..60.28. The run takes about 35 s and printed identical pass and
fail columns on two runs.

## Defect table

| Defect | Method | Probe | Result |
| -- | -- | -- | -- |
| Lens 1 and Lens 3 overlap the barrel wall; `fragment` leaves 2 volumes for each lens and for the barrel, 64 and 25 shared surfaces, `generate(3)` fails `Invalid boundary mesh (overlapping facets)` | `Geometry.ToleranceBoolean` = 0 to 5e-4 | `grid_bool` | fail, both lenses |
| same | `Geometry.ToleranceBoolean` = 7e-4 | `grid_bool` | fail (Lens 3 one volume, Lens 1 still two; barrel one) |
| same | `Geometry.ToleranceBoolean` = 1e-3, 3e-3, 0.01, 0.05, 0.1, 0.17, 0.2 | `grid_bool` | **pass, Lens 1 and Lens 3**: one volume each, barrel one volume, 2 shared surfaces each (Lens 3 has 3 from 0.1), `generate(3)` ok. Caveats below |
| Lens 2 rim: `PLC Error` at curve 11 against surface 12, Lens 2 alone | `Geometry.Tolerance` 1e-8 to 0.2 x `OCCFixDegenerated` / `OCCFixSmallEdges` / `OCCFixSmallFaces` (none, each, all three) x `OCCAutoFix` 0 and 1, set before `merge` (70 settings) | `grid_lens2` | fail in all 70: `generate(3)` on Lens 2 alone gives the same `PLC Error` |
| Lens 2 contact: distance 0, no shared face | same 70 settings, Lens 2 + Barrel `fragment` | `grid_lens2` | fail in all 70: shared surfaces 0 in 56; the others fail `generate(3)` (below) |
| Lens 1 and Lens 3 overlap the barrel wall | `occ.cut` of the barrel by the lens (lens kept untouched), then `fragment`, `OCCBooleanGlue` 0 | `probe2.py` | **pass, Lens 1 and Lens 3**: one volume each, barrel one volume, 24 shared surfaces each, `generate(3)` ok, lens optical area unchanged |
| same | same, `OCCBooleanGlue` 1 | `probe2.py` | **pass, Lens 1 and Lens 3**: 2 shared surfaces each, `generate(3)` ok, lens optical area unchanged |
| same | `occ.cut` of the lens by the barrel, `fragment`, `OCCBooleanGlue` 0 | `probe2.py` | Lens 1 fail (lens is 2 volumes after the cut: bore core plus the ring outside the barrel; `Invalid boundary mesh`); Lens 3 pass (23 shared) |
| same | same, `OCCBooleanGlue` 1 | `probe2.py` | Lens 1 fail (`Invalid boundary mesh`, shared 0); Lens 3 fail (`generate(3)` ok but shared 0) |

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
  ring and a glue solid (#384).

Reading the interference cuts (`probe2.py`, #383):

- Solid bboxes, merged as-is (mm): Barrel r 12.033, z -1.914..17.390; Lens 1 r 12.43, z -0.091..4.279;
  Lens 2 r 6.526, z 8.202..11.507; Lens 3 r 9.81, z 14.789..18.037; Image Plane r 18.17, z 60.18..60.28.
- Cutting the barrel by the lens (`occ.cut([barrel],[lens], removeTool=False)`) does not sever the barrel:
  it stays one volume for both lenses, and the lens is not touched, so its two optical BSpline surfaces keep
  their area (summed BSpline face area, Lens 1 581.432 before and 581.432 to 581.433 after; Lens 3 361.663 before, 361.664 after). The
  rim face (type `Unknown`) grows by 0.005 mm2 or less where `fragment` imprints the barrel.
- Cutting the lens by the barrel removes the part of the lens inside the barrel wall. For Lens 1, which reaches
  past the barrel's outside (r 12.43 against 12.033), that leaves 2 volumes (core plus an outer ring) and fails;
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
  geometry, so it is the first candidate for the heal on the Gmsh path. Not yet composed with Lens 2 (#385).

Caveats on the `ToleranceBoolean` pass (not yet a verdict for the ADR):

- `ToleranceBoolean` fuzzes the boolean: the passing runs bond Lens 1 and Lens 3 to the barrel by moving or
  merging geometry within the tolerance. The probe does not check that each lens's optical surfaces survive
  (surface lists before and after): that is #383's check. `dmass` in the output (relative change of the summed
  volume mass, from `occ.getMass`) is about -1e-3 for the lenses at every setting including 0, so it is
  probably integration noise and not interpreted here; the barrel's grows from +7e-5 to +1.3e-4 above 1e-3.
- The pass starts at 1e-3 mm, below the measured Lens 3 gap (0.0022 mm) and Lens 1 gap (0.160 mm): these are
  overlaps (the lenses reach past the barrel's outside, 11-quirks #340), so the tolerance merges slivers, not
  gaps. Anything from 1e-3 to 0.2 mm gave the same counts apart from Lens 3's third shared surface from 0.1.
  Pick the smallest value that passes, and recheck it per file: 7e-4 already half-passes.
- Lens 2 was not in this fragment (it fails `generate(3)` with every setting).

## Not run

- `Geometry.ToleranceBoolean` together with the cut methods (not needed: barrel-by-lens passes at the default 0).
- Lens 1 and Lens 3 fragmented together with one barrel after both cuts (the probes cut one lens at a time): #385.
- `occ.defeature`, cut ring, glue solid: #384. Combined probe: #385.
- Tied contact and the other dirty-CAD classes: paper only, #386.

## Probe script and output

<details>
<summary>probe.py</summary>

```python
# probe.py: #382 tolerance sweeps. Usage: python3 -I probe.py "<copy of the STEP>"
import sys, time, itertools, gmsh

STEP = sys.argv[1]
NAMES = {"Lens 1": None, "Lens 3": None, "Lens 2": None, "Barrel": None}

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

def fragment_check(vols, lenses, tol_bool=None):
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
    bb0 = occ.getMass(3, B)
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
    changed_optical = [s for s in missing if s[0] in ("Sphere", "Cone", "Torus", "BSpline surface", "Surface of Revolution") or s[0] not in ("Plane", "Cylinder")]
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
