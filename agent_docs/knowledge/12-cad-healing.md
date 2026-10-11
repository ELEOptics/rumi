# CAD healing: what the Gmsh path does with the Onshape lens assembly

Last verified: 2026-10-11 (Gmsh 4.15.2, `tools/oracle-gmsh/.venv`; fixture `fixtures/step/Cooke Triplet Barrel Demo.step`, E1-07, a541054).

Plan #381 (spike #382). Clean room (ADR-0002): option names and defaults below were read back from the pinned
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

- `Geometry.ToleranceBoolean` with `Geometry.OCCBooleanGlue` 1: belongs to #383 (interference).
- `occ.defeature`, cut ring, glue solid, combined probe: #383 to #385.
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
