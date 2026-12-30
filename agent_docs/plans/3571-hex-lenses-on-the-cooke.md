# Plan #3571: Hex lenses on the Cooke

Status: draft
Branch: `plan/3571-hex-lenses-on-the-cooke` PR: none yet Depends on: plan #3390 (row AX, merged 2026-12-30, PR #3410) Roadmap: `agent_docs/roadmap.md`, row AY
Course check: M1 — M1 ties a round rim for the first time and solves the thermal case on it; M2 only adds the structural solve on the same mesh and tie. Switch signals: a mean temperature on an `opt:` face outside R9's band of the all-tet value in the M1 spike's table, or a corner node on an `opt:` face differing from CalculiX by more than `XCHECK_T`, or M1 passing 20 items (twice its 10)

## Problem

R9's last step (roadmap row AY) is the Cooke triplet, the real Onshape export, with its lenses meshed as hexahedra inside
the tetrahedral barrel, and the fields on its optical faces held to the all-tet run's. The tools do this for the scripted
triplet only (row AX, plan #3390). On the Cooke they refuse the first lens. Three things are missing: the lens shape has
to come from the STEP's own surfaces instead of numbers typed by the caller, the barrel may not have to be called
`barrel`, and the tie between lens and barrel has to work on a round rim. The Cooke's lenses touch the barrel along
their cylindrical rims and have no flat seat, which is the only contact the tie takes today.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

Load case (A2 to A5): the healed Cooke (`heal.json`: Lens 1, Lens 3, Barrel), the barrel 6061-T6 and the lenses N-BK7, as
in plan #3390; the barrel's bottom plane at 293.15 K and each lens's back face (`opt:1`, `opt:5`) at 313.15 K; every other
face insulated. The structural run takes that field on one z roller on the bottom plane and two point mounts.
Sizes `H` = 1 mm and `H/2` = 0.5 mm.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `mesh` builds the Cooke with Lens 1 and Lens 3 in hexahedra and wedges, their shape read from the STEP, tied to the tet barrel along their rims, as a reproducible run | A1: given the Cooke STEP with its two sidecar files and `hex_solids` naming `Lens 1` and `Lens 3` with no dimensions; when `mesh` runs twice; then both lenses are Hex8 and Wedge6 and `Barrel` is Tet10, `rumi_validate`'s six checks pass on the barrel and on the lenses, `faces` lists `opt:0`, `opt:1`, `opt:4` and `opt:5`, there are two ties with every slave node placed, every hex node on an optical face lies on the STEP's own surface, and the second call returns the same run id with `hit` true | `property` rumi-validate's checkers and the tie's placement (ADR-0088); `reference` the STEP's B-spline surfaces through `rumi-brep`'s `closest_point`; `spec` E2-04 | `crates/rumi-cli/tests/hex_cooke.rs::the_tied_cooke_passes_the_checkers_and_reproduces` |
| O2 | `thermal_steady` on that mesh gives temperatures on the four optical faces within R9's band of the all-tet value, and CalculiX agrees on the same mesh | A2: given the load case at `H` and `H/2`, with `hex_solids` and without; when `thermal_steady` runs on each; then on each `opt:` face the tied run's mean temperature at `H/2` is within R9's band of the all-tet value extrapolated (Richardson, order 2). A3: at `H`, with the same `*EQUATION` rows and matched integration rules (CR #3448), every `opt:` corner node agrees within `XCHECK_T` | A2 `metamorphic` R9's band (ADR-0086); A3 `reference` CalculiX 2.23 | `hex_cooke.rs::{thermal_is_within_r9s_band_of_the_all_tet_run, thermal_matches_calculix_on_the_same_mesh}` |
| O3 | `structural_static` on that thermal run gives displacements within R9's band and matching CalculiX | A4: as A2 on each face's mean `u_z`. A5: as A3 for the displacements, within `XCHECK_U_REL` | A4 `metamorphic` R9's band (ADR-0086); A5 `reference` CalculiX 2.23 `C3D10`, `C3D8`, `C3D6` | `hex_cooke.rs::{structure_is_within_r9s_band_of_the_all_tet_run, structure_matches_calculix_on_the_same_mesh}` |

## Ground truth (2026-12-30, `a82f6d17`, MacMini2)

Measured on the healed Cooke meshed by `rumi mesh` (Gmsh, `quadratic`). "Facet" is a flat face of the rim a hex lens
would have at that size, with `rumi_mesh_inhouse::axi`'s sector count.

| What | Lens 1 | Lens 3 |
| -- | -- | -- |
| Parts it touches | `Barrel` only | `Barrel` only |
| Contact | its whole rim: a cylinder, radius 9.4985 mm, z 2.155 to 3.155 | its whole rim: a cylinder, radius 7.4989 mm, z 15.371 to 16.371 |
| Flat seat | none | none |
| Contact nodes off the cylinder of that radius, at most | 1.5 µm | 1.2 µm |
| Contact nodes off the lens's facets at 1 mm, at most (closed-form sagitta) | 14.4 µm (13.0) | 17.1 µm (16.1) |
| The same at 0.5 mm | 4.7 µm (3.3) | 5.1 µm (4.0) |
| Contact nodes within `COINCIDENT` (1e-6 mm) of a facet's plane, at 1 mm | 0 of 608 | 0 of 488 |
| Optical faces off their best on-axis sphere, at 1 mm, at most | 4.0 µm, 0.3 µm | 1.1 µm, 3.0 µm |

| Where | Today | So the plan |
| -- | -- | -- |
| `crates/rumi-fem/src/tie.rs` | a node off a master face's plane by more than `COINCIDENT` is refused, inside the face or beside it (ADR-0079, ADR-0088) | a round rim needs another rule: the user's decision (Decisions) |
| `crates/rumi-cli/src/hex_lenses.rs` | ties `barrel:<lens>` to `seat0` or `seat1`; the part name `barrel` is fixed, so the Cooke's `Barrel` is refused as "another part" (run: `Lens 1: its solid touches Barrel; a lens may touch no part but barrel`) | the one part a lens touches is its barrel, whatever its name; the rim is a third candidate master |
| `crates/rumi-mesh-inhouse/src/axi.rs` | `mesh_capped_disc` takes spheres and planes given by value | a section whose caps are read from the B-rep |
| the guard in `hex_lenses.rs` | holds the solid's nodes to the part's surfaces to `h²/(8ρ)`: 13 µm on Lens 1 at 1 mm, 3.3 µm at 0.5 mm | a best-fit sphere (4.0 µm off on `opt:0`) would fail at 0.5 mm, so spheres typed by the caller are not enough |
| Gmsh on the Cooke | 2 mm fails (`PLC Error`); 1 mm: 33,724 tets; 0.5 mm: 239,329 tets, 9 s | `H` = 1 mm and `H/2` = 0.5 mm |
| the worst tet angle | 1.23 degrees at 1 mm, 0.42 at 0.5 mm, both in `Barrel` | a risk to the band's reference, read by M1's spike |

## Non-goals

- Lens 2 and the image plane: `heal.json` drops them (row AY's scope; #696 holds Lens 2).
- An in-house tet barrel: the comparison run's mesher is Gmsh, as on the triplet. #2964 (the in-house mesher on the whole Cooke) stays open.
- A lens touching two parts, or a contact that is neither a flat seat nor a cylindrical rim: refused, as today.
- Lenses that are not solids of revolution, and freeform optical faces: refused by the section reader.
- Convection, transient and modal runs on a mesh with hexes: as plan #3390 left them.
- A mortar tie: rejected by the user on #3122.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #3548 (a hex lens's face named after another part is refused as a contact) | absorb | O1: the contact check is rewritten to find the lens's barrel |
| #3546 (messages on a hex-lens mesh advise what the tools refuse) | absorb | O1: the Cooke's worst tet angle is under the bar at both sizes, so its user meets that message |
| #3482 (the tie clamps a node beside the master, not to its nearest point) | absorb | O1: the same function, and the rim's ends use it |
| #3481 | related | its fix edits an assertion (ADR-0011) |
| #3545 (no test holds which mesh a warning is about) | related | needs a fixture that folds an element |
| #3503 (texts in `rumi-ccx` promise row AX) | related | no outcome needs it |

## Constraints and assumptions

- Invariants: exact predicates for in or out (ADR-0007); a tolerance only in `rumi-core::tolerance`; no edited assertion (ADR-0011); every run through `rumi-jobs` (ADR-0010).
- Assumption: the rim may be meshed as a cylinder of its mean radius (the STEP's rim is within 1.5 µm of one). M1's spike checks it through `rumi-brep`.
- Assumption: a structured map built from sampled caps folds no cell on Lens 1, whose front is steep (radius 22 mm at a 9.5 mm rim). The spike checks it.
- The two lenses are bonded to the barrel along the whole rim in both runs, because the STEP's solids share that face.
- `ties.json` and the `mesh` request gain forms an older request does not use; a request that worked keeps its run id.

## Decisions

- Relies on ADR-0079 (elimination, node-to-face ties), ADR-0086 (R9's band), ADR-0088 (hex-lens ties), ADR-0022 and ADR-0025 (the Cooke's healing), ADR-0023 (`opt:` numbering).
- **Open, the user's: how a hex lens is tied along a round rim.** ADR-0079 rules out curved or gapped interfaces and ADR-0088 ties no node off a facet's plane, so any tie here supersedes a clause. The draft is written for `rim`: a barrel node is compared with the lens's true rim cylinder, not with its flat facets. On the cylinder to within 2 µm, it is tied at its own angle and height; farther off, it is a real gap and refused. A new ADR, `proposed`, exercised by M1.
- Core changes, approved with the plan: that ADR; at most one constant in `rumi-core::tolerance`; specs E4-13 (a section from a B-rep) and E8-01 (`hex_solids` naming a solid of the STEP).

## Milestones

The items get their issues once the open decision is answered and the plan has had its critique.

### M1: The Cooke's lenses tied along their rims, thermal

Demo: `rumi mesh` on the Cooke with `hex_solids` prints two ties; a picture of the mixed mesh; the table of mean
temperatures against R9's band. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| new | O1 to O3 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-cli/tests/hex_cooke.rs` | A1 to A5 | |
| new | The ADR: a tie along a round rim, `proposed` | one ADR for the rule and its limit because the tie, the guard and the oracle rest on both; considered editing ADR-0088, ruled out because an accepted ADR is never edited | `agent_docs/adr/`, `dev_docs/adr/`, `zensical.toml` | the docs site build | |
| new | The tie on a rim cylinder | the tie carries the cylinder and places a node by angle and height, because the gap to the true surface tells a real gap from the facets' own; considered a normal reach as a share of the edge, ruled out because at 1 mm it would also accept a real gap of 14 µm | `crates/rumi-fem/src/tie.rs`, `crates/rumi-core/src/tolerance.rs` (core) | closed form: a field linear in height is held exactly on a rim; a node 5 µm off the cylinder is refused | the ADR |
| #3482 reuse | The nearest point of a face, not a clamp | project onto the nearest edge, because the clamp refuses nodes inside the reach; considered documenting the clamp, ruled out because the rim's ends use it | `crates/rumi-fem/src/tie.rs` | the issue's two triangles | the tie on a rim cylinder |
| new | A lens section read from the B-rep | sample each cap's meridian with `closest_point` and refuse a face that is not a surface of revolution, because a best-fit sphere is 4.0 µm off and the guard allows 3.3 at 0.5 mm; considered a fitted `capped_disc`, ruled out by those numbers | `crates/rumi-mesh-inhouse/src/axi.rs`, spec E4-13 (core) | every cap node on the STEP's surface; a tilted face refused | |
| #3548 reuse | A lens's barrel is the one part it touches | read the part from the faces the lens shares, counted against the input's own tag, because the Cooke's is `Barrel`; considered a `barrel` field, ruled out because the mesh already says it | `crates/rumi-cli/src/hex_lenses.rs` | `Barrel` ties; two parts touched is refused; the issue's name clash passes | |
| new | Spike: the tied Cooke against the all-tet run and CalculiX | no production code; A2's and A3's numbers before the tools are wired, because the band on a round rim is the plan's riskiest assumption; considered waiting for the acceptance tests, ruled out because the course check would read them last | an issue comment | its tables | the three above |
| new | `hex_solids` takes a solid by name | `{"kind": "step_solid", "name": "Lens 1"}`, its shape from the STEP and its cap tags from `faces.json`, because the file already holds both; considered typed dimensions, ruled out as above. Prints `"ties": [{"slave": "Barrel:Lens 1", "master": "Lens 1:rim"}, ...]` | `crates/rumi-cli/src/tools.rs`, `docs/agent-guide.md`, `docs/status.md`, `crates/rumi-cli/TOOLS.md`, spec E8-01 (core) | a named solid ties; an unknown name is `invalid_request` | the spike |
| #3546 reuse | Messages on a hex-lens mesh advise only what works | word them by the mesh's cells, because three texts name refused ways out; considered the guide alone, ruled out because the caller reads the message | `crates/rumi-structural/src/lib.rs`, `crates/rumi-cli/src/tools.rs` | each text on a mixed mesh | |
| new | Unskip O1's and O2's tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-cli/tests/hex_cooke.rs` | A1 to A3 | all above |

### M2: The structural run on the tied Cooke

Demo: `rumi structural_static` on M1's thermal run; the table of mean `u_z` against the band and CalculiX's largest
difference. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| new | Unskip O3's tests; the record | forced (`workflow.md`, TDD: the last item unskips them); the knowledge note gains the Cooke's margins | `crates/rumi-cli/tests/hex_cooke.rs`, `agent_docs/knowledge/15-mpc-ties-and-pretension.md` | A4, A5 | M1 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A node tied to a facet it sits 13 µm above follows a small rotation of the lens slightly wrong | a local error at the rim that falls about four times per halving of the size | M1's spike reads it in the band; the kill criterion AW, AX, AY / R9 asks the user when a face is outside after one CR |
| The rim is one or two elements high (1 mm) | a stiff or coarse contact in both runs | the band compares changes under a halving; the spike reads them |
| The barrel's sliver tets (0.42 degrees at 0.5 mm) disturb the all-tet reference | the band is wide or erratic | the spike prints both runs' own changes |
| Row AX took 50 items against 18 planned | the kill criterion at four times the plan | 11 planned; 44 trips it |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-30 headless: planned from row AY's scope, its row note and the code at `a82f6d17` (row: Choose, add or reorder rows).
- 2026-12-30 headless: the row note's first step was run before anything else. Each lens touches the barrel alone, but along its cylindrical rim, with no flat seat. Tying that supersedes clauses of ADR-0079 and ADR-0088, which is the user's (Decision rights), so the draft is published to ask. The critique and the work-item issues wait for the answer, which can change or end the plan.
- 2026-12-30 #3572 (user): pyramids
