# ADR-0022: CAD healing v1: a scripted triplet fixture now, healing as a later row

Status: accepted
Date: 2026-10-11

Plan: #381 (spike), milestone M2, outcome O6. Accepted at the M1 verdict of plan #422 (row I, "Triplet fixture", was named "CAD healing prototype"). Builds
on ADR-0002 (clean room), ADR-0016 (in-house solvers on faer) and ADR-0019 (no MPCs, K stays SPD).

## Context

The Onshape lens assembly (`fixtures/step/Cooke Triplet Barrel Demo.step`, E1-07) does not mesh and bond on the
Gmsh path. Plan #381 probed which healing methods fix which defect, with options set before `gmsh.merge` on the
pinned Gmsh 4.15.2 (`agent_docs/knowledge/12-cad-healing.md`, "Defect table"; every claim below cites a probe
there):

- Lens 1 and Lens 3 overlap the barrel wall. `Geometry.ToleranceBoolean` passes both at every swept value from
  1e-3 to 0.2 mm and fails from 0 to 7e-4 (`grid_bool`), but it fuzzes the boolean. Cutting the barrel by each
  lens, then `fragment` with `OCCBooleanGlue` 0, passes both with the lens untouched (`probe2.py`), and composes
  for both lenses at once (`probe4.py`, "Lens 1 and Lens 3 only"). This defect is healable.
- Lens 2's rim fails `PLC Error` at curve 11 against surface 12 alone. No `Geometry.Tolerance` x `OCCFix*` x
  `OCCAutoFix` setting changes it, in all 70 settings (`grid_lens2`). `occ.defeature` on every subset of the rim
  faces is a no-op (`probe3.py`). Only a cut ring reaching the rim passes, and it trims the optical faces
  (r 4.995 removes 0.08% of the optical area; `probe3.py`).
- Lens 2's contact (distance 0, no shared face): no setting makes a contact face that meshes (`grid_lens2`,
  `probe3.py`). 58 of the 70 settings share 0 surfaces; the other 12 share 16 or 17 through altered geometry
  and fail `generate(3)`. A glue solid fails the one-volume criterion by construction, and bonds only through a third body
  on a trimmed lens (`probe3.py`).
- The methods do not compose: the rim ring that fixes the rim removes the contact (the lens no longer reaches
  the r 5.0 bore, shared surfaces 0, `Invalid boundary mesh`), so the combined probe fails for all three lenses
  (`probe4.py`, "Combined" rows). `OCCBooleanGlue` 1 does not compose either (`probe4.py`, the
  glue 1 rows): the ring cut is a no-op there, and cutting the barrel by both lenses loses Lens 1's shared
  surface (2 to 0). The orphan flow and the `only Lens 1/3`
  rows (`probe4.py`) leave orphan faces after a cut that no tried API removes (`11-quirks.md`, 2026-10-11 entry);
  the combined rows print `orphans=0`, so orphans do not explain this failure.

So of the three defects, only the interference heals cleanly. The user expects real exports to look like this
one, but a heal that trims a lens's optical face and loses its contact is not one to build the first
lens-assembly run on. The probes covered one file; the other dirty-CAD classes and tied contact are on paper only
and unprobed (`12-cad-healing.md`, "Tied contact across non-matching faces" and "Other dirty-CAD classes").

## Decision

v1 builds the lens assembly from a scripted triplet fixture (`fixtures/step/triplet.py`, written by row I,
"Triplet fixture", plan #422): a barrel and three lenses, so `fragment` bonds them and the "Lens assembly run"
goes ahead. The geometry is not the exact coincident seat faces first imagined, which `fragment` did not unify
for the Cooke export (`12-cad-healing.md`, Lens 2 rows). Each lens has the rim radius and z range of its Cooke
bbox and two convex spherical optical faces. Its seat-side face has an aperture below the rim, ringed by a
planar annular flat out to the rim. The barrel has a stepped bore: per lens a bore of the rim radius plus a
0.5 mm radial clearance (well above `PROBE`, unlike the Cooke's coincident rim) and a shoulder whose plane is
the lens flat's. `fragment` then bonds each lens to the barrel on the overlap annulus only, the coplanar case
`two_slab` already uses, and the rim never touches the bore. The Onshape export stays a fixture that is known not
to mesh, with the defect table as its documented reason.

Healing on the Gmsh path is a later row ("CAD healing"), not v1. It starts from the one method the probes
support, barrel cut by each lens then `fragment` with glue 0 (Lens 1 and Lens 3), and takes Lens 2 only after a
decision on the optical trim and the contact. It needs a better face identity than area signatures
(`12-cad-healing.md`, "Reading the interference cuts").

## Verdict

M1 of plan #422 tested the premise: a scripted triplet bonds through `fragment` and meshes as one valid mesh.
`mesh_step` at 1 mm gave the regions `barrel`, `lens1`, `lens2`, `lens3` with every `rumi-validate` check run and
no violation (`crates/rumi-mesh-gmsh/tests/triplet.rs`, `triplet_meshes_bonded_and_valid`). Go.

| Lens | Triangles shared with the barrel |
| -- | -- |
| lens1 | 189 |
| lens2 | 87 |
| lens3 | 140 |

Each optical face's meshed area A against its spherical cap 2πRs and the bound B of the test
(`triplet_optical_faces_have_their_cap_areas`), mm and mm²; 2πRs − B ≤ A ≤ 2πRs held for all six:

| Face | A | 2πRs | B |
| -- | -- | -- | -- |
| opt:1 | 382.860 | 383.382 | 1.477 |
| opt:2 | 497.165 | 497.712 | 1.388 |
| opt:3 | 95.686 | 96.212 | 1.725 |
| opt:4 | 135.611 | 136.157 | 1.614 |
| opt:5 | 228.122 | 228.644 | 1.618 |
| opt:6 | 304.770 | 305.302 | 1.831 |

Both tests together ran in 2.27 s. The test prints no tet count, so none is recorded here. The kill criterion
(I/R3: bonding fails) did not fire. The fixture's radii and clearance are the script's own, not a real Cooke
prescription, so the Verdict says the premise holds for a scripted assembly, not that a real export heals.

## Alternatives

- Heal on the Gmsh path now (the methods of the combined probe): the Lens 2 rim passes only with a trim of the
  optical faces, and the trim removes the contact, so the combined probe fails for every lens; the
  `ToleranceBoolean` pass for Lens 1 and Lens 3 changes geometry within a tolerance. The per-lens rows
  (`only Lens 1/3`) also leave orphan faces, a probe artefact the combined rows lack (`orphans=0`); the
  prototype's cut must still handle them (`11-quirks.md`). Chosen against because v1 would rest on a method the probes show failing.
- Tied contact across non-matching faces (mortar or node-to-surface, so lens and barrel need not share a face):
  unprobed, paper only (`12-cad-healing.md`, "Tied contact across non-matching faces"). Eliminated ties (node to
  surface, or mortar with dual multipliers) keep K symmetric positive definite and faer's Cholesky, but need a
  projection or segment-by-segment overlap integration with exact predicates and a new search tolerance, and the
  simple form fails the patch test. Lagrange mortar is a saddle-point system, indefinite, so Cholesky no longer
  applies. Penalty needs a tolerance with no physical value. Any of them supersedes ADR-0019's "No
  multi-point constraints" consequence, which is the user's decision, so it is not taken here.
- Wait for a cleaner export: the re-export (commit a541054) did not fix it, and the user expects real exports to
  look like this one.

## Consequences

- The "Lens assembly run" gets a fixture that meshes and bonds, without waiting for healing.
- A real export is not supported until the healing row lands: the defect table says what fails and why.
- The healing row has a recorded starting point (the interference cut) and a recorded blocker (Lens 2).
- Revisit when a real export has only interference defects (the cut method then applies as it stands), when the
  user decides on a trim of Lens 2's optical face, or when tied contact is wanted (it supersedes ADR-0019's
  consequence).
