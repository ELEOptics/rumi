# Plan #3571: Hex lenses on the Cooke

Status: approved 2026-12-30
Branch: `plan/3571-hex-lenses-on-the-cooke` PR: the draft PR from this branch Depends on: plan #3390 (row AX, merged 2026-12-30, PR #3410) Roadmap: `agent_docs/roadmap.md`, row AY
Course check: M1 — M1 joins real lenses to the barrel through pyramids for the first time and solves the thermal case on them; M2 only adds the structural solve on the same mesh. Switch signals: a mean temperature on an `opt:` face outside R9's band of the all-tet value in M1's spike or A2, or a corner node on an `opt:` face differing from CalculiX by more than `XCHECK_T`, or Gmsh giving other than one pyramid per rim quad or a pyramid `validate_cells` refuses at `H` or `H/2`, or M1 passing 34 items (twice its 17)

## Problem

R9's last step (roadmap row AY) is the Cooke triplet, the real Onshape export, with its lenses meshed as hexahedra inside
the tetrahedral barrel, and the fields on its optical faces held to the all-tet run's. The tools do this for the scripted
triplet only (row AX, plan #3390), by tying each lens to a flat shoulder of the barrel. The Cooke's lenses have no flat
seat: they touch the barrel along their round rims. The user chose pyramids for that contact (#3572): a layer of pyramid
elements, so that lens and barrel share nodes and need no tie. rumi has no pyramid element, and its lens mesher takes
dimensions typed by the caller, not the STEP's own surfaces.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

Load case (A2 to A5): the healed Cooke (`heal.json`: Lens 1, Lens 3, Barrel), the barrel 6061-T6 and the lenses N-BK7, as
in plan #3390; the barrel's bottom plane at 293.15 K and each lens's back face (`opt:1`, `opt:5`) at 313.15 K; every other
face insulated. The structural run takes that field on one z roller on the bottom plane and two point mounts.
Sizes `H` = 1 mm and `H/2` = 0.5 mm.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `mesh` builds the Cooke with Lens 1 and Lens 3 in hexahedra and wedges, their shape read from the STEP, sharing nodes with the barrel through a layer of pyramids, as a reproducible run | A1: given the Cooke STEP with its two sidecar files and `hex_solids` naming `Lens 1` and `Lens 3` with no dimensions; when `mesh` runs twice; then both lenses are Hex8 and Wedge6, `Barrel` is Tet10 and Pyramid5 with one pyramid per rim quad, `ties` is empty, `rumi_validate`'s six checks and `validate_cells` pass on the whole mesh as one, `faces` lists `opt:0`, `opt:1`, `opt:4` and `opt:5`, every hex and wedge node on an optical face lies on the STEP's own surface within `COINCIDENT`, a rim node (closest point on an edge of the cap) within `IMPORT_COOKE` (CR #3604), each lens's volume is OCCT's within spec E4-13's chord bound, and the second call returns the same run id with `hit` true | `property` rumi-validate's checkers, and `rumi_brep::closest_point` for the nodes; `fixture` `Cooke Triplet Barrel Demo.mass.json` (OCCT's volumes); `spec` E2-04 | `crates/rumi-cli/tests/hex_cooke.rs::the_joined_cooke_passes_the_checkers_and_reproduces` |
| O2 | `thermal_steady` on that mesh gives temperatures on the four optical faces within R9's band of the all-tet value, and CalculiX agrees on the same mesh | A2: given the load case at `H` and `H/2`, with `hex_solids` and without; when `thermal_steady` runs on each; then on `opt:0` and `opt:4` the joined run's mean temperature at `H/2` is within R9's band of the all-tet value extrapolated (Richardson, order 2), and on `opt:1` and `opt:5`, which the load case holds, it is 313.15 K within `XCHECK_T` (CR #3614). A3: at `H`, with matched integration rules (CR #3448) and no equation, every `opt:` corner node agrees within `XCHECK_T` | A2 `metamorphic` R9's band (ADR-0086); A3 `reference` CalculiX 2.23 | `hex_cooke.rs::{thermal_is_within_r9s_band_of_the_all_tet_run, thermal_matches_calculix_on_the_same_mesh}` |
| O3 | `structural_static` on that thermal run gives displacements within R9's band and matching CalculiX | A4: as A2 on each face's mean `u_z`. A5: as A3 for the displacements, with the same `*EQUATION` rows for the mid-edge nodes on shared edges, within `XCHECK_U_REL` | A4 `metamorphic` R9's band (ADR-0086); A5 `reference` CalculiX 2.23 `C3D10`, `C3D8`, `C3D6` | `hex_cooke.rs::{structure_is_within_r9s_band_of_the_all_tet_run, structure_matches_calculix_on_the_same_mesh}` |

## Ground truth (2026-12-30, `df3d16d4`, MacMini2)

Measured for this plan with the pinned Gmsh 4.15.2 and `ccx` 2.23, in scratch scripts. Nothing has been solved on the
Cooke yet.

**Gmsh makes the pyramids itself.** With each lens-barrel contact face transfinite and recombined into quads, and the lens
volumes taken out of the model before `generate(3)`:

| Tet10, `IMPORT_BOOLEAN` | 1 mm, 2 rows | 1 mm, 4 rows | 0.5 mm, 4 rows | 0.5 mm, 5 rows | 0.5 mm, 6 rows | 0.5 mm, 7 rows |
| -- | -- | -- | -- | -- | -- | -- |
| Pyramids, one per rim quad | 216 | 432 | 864 | 1,080 | 1,296 | 1,512 |
| Worst pyramid (`minSICN`, 1 is best, under 0 is folded) | 0.47 | 0.18 | 0.23 | 0.39 | -0.04 | -0.04 |
| Barrel tets | 28,519 | 30,201 | 205,298 | 206,676 | 208,383 | 210,124 |

- **The rim's rows decide it.** `mesh_capped_disc` gives a section one row count, from its thickest place: on lenses 3.25 and 2.94 mm thick with a 1 mm rim that is 4 and 3 rows at 1 mm, 7 and 6 at 0.5 mm, and at 0.5 mm the pyramids fold. Two rows per `h` of rim height, 2 at `H` and 4 at `H/2`, do not. The lens is then coarser than `h` at its centre: 1.6 and 0.8 mm on Lens 1.
- At 3 rows, 1 mm and a boolean tolerance of 1e-2 mm: the six tets under 1 degree (the worst 0.03) have no pyramid node, two Tet10 fold before and after straightening the shared edges, and that straightening moves mid-edge nodes by at most 16.4 µm. The barrel all in tets has a worst angle of 1.46 degrees. All in tets at 0.5 mm, two Tet10 fold too: rumi's repair (ADR-0100) takes such elements today.
- The rim's nodes are off an even grid by at most 0.9 µm in angle and 0.2 µm in height, and off the rim's mean radius by 1.5 µm.
- A lens's own faces stay in Gmsh's mesh when only its volume is removed: 2,382 triangles that no cell owns, the `opt:` faces among them.
- With the lens volumes left in the model Gmsh fails: `Pyramid top vertex already classified on volume 2 (!= 5)`. HXT
  refuses quads. Gmsh's `optimize` after the fact (`Relocate3D`) leaves the worst tet as it was.
- Each contact is two half-cylinder faces (B-splines) with four edges each: two half circles and two 1 mm seams.

**A pyramid is a hexahedron with its top four nodes in one place.** On a cube of six pyramids, `ccx` takes `C3D8` (and
`DC3D8`) with the apex listed four times: a linear displacement and a linear temperature come back exactly, and under a load
its displacements equal, to every printed digit, a hand solve that sums the last four rows of the 8-node 2x2x2 element.

| Where | Today | So the plan |
| -- | -- | -- |
| `crates/rumi-mesh/src/lib.rs` | `VolumeMesh` holds tets, hexes and wedges; about a dozen places sum the three to count cells, and about ten test "no hexes and no wedges" for "tets only" | a pyramid array, and one method for each question, so that no place can forget it |
| `crates/rumi-mesh/src/msh.rs` | `read_msh` takes tets and triangles | quads and pyramids too |
| `crates/rumi-fem/src/{assemble,elastic,stress}.rs` | kernels for Hex8 and Wedge6 over shared `quadrature_cell` and `element_quadrature` | Pyramid5 through the same two functions |
| `crates/rumi-cli/src/hex_lenses.rs` | `tied_mesh` takes dimensions, drops the lens from an all-tet mesh and ties it; its guard holds the part to the solid within `h²/(8ρ)` | stays as it is for `capped_disc`; the new way sits beside it |
| `crates/rumi-mesh-inhouse/src/axi.rs` | `mesh_capped_disc` takes spheres and planes by value | one new optional input, the row count; used on a best-fit sphere, whose cap nodes then move onto the STEP's surface |
| Optical faces off their best on-axis sphere, at most | 4.0 µm (Lens 1), 3.0 µm (Lens 3); Lens 1's centroid is 4 µm off its axis | the lenses are not exact solids of revolution, so nodes are moved in 3D, not in a section |
| Gmsh on the Cooke | 2 mm fails (`PLC Error`); 0.5 mm: 239,329 tets, 9 s | `H` = 1 mm and `H/2` = 0.5 mm |

## Non-goals

- Pyramids on the triplet or for `capped_disc` parts: they stay tied to a flat seat (row AX, ADR-0088).
- Lens 2 and the image plane: `heal.json` drops them (row AY's scope; #696 holds Lens 2).
- An in-house tet barrel, or pyramids in the in-house mesher: the comparison run's mesher is Gmsh. The Gmsh driver does build the pyramid layer itself (CR #3613). #2964 (the in-house mesher on the whole Cooke) stays open.
- A lens that touches two parts, or whose contact is not four-sided faces around a rim (a flat annulus, a chipped rim): refused by name.
- Quadratic pyramids and hexahedra: the lenses are linear, as in row AX.
- Convection, flux, pressure, gravity by region, transient and modal runs on a mesh with pyramids: refused by name, as plan #3390 left them for hexes.
- Better tets in the barrel: the worst ones are Gmsh's, away from the lenses. The spike reads what they do to the band.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #3546 (messages on a hex-lens mesh advise what the tools refuse) | absorb | O1: the Cooke's worst tet angle is under the warning's bar at both sizes, so its user meets that message |
| #3548 (a hex lens's face named after another part is refused as a contact) | related | the roadmap gave it to this row, but only the tied way has that check, and this plan no longer touches it |
| #3482 (the tie clamps a node beside the master, not to its nearest point) | related | the same: the Cooke has no tie now |
| #3481, #3545, #3503 | related | an edited assertion (ADR-0011), a fixture that folds an element, and old texts in `rumi-ccx`: no outcome needs them |

## Constraints and assumptions

- Invariants: exact predicates for every orientation (ADR-0007); no new tolerance; no edited assertion (ADR-0011); every run through `rumi-jobs` (ADR-0010); Gmsh and CalculiX only as processes (ADR-0002).
- Cells keep their ids: pyramids come after tets, hexes and wedges (ADR-0058's order, extended). A request that worked keeps its run id, its script and its files byte for byte.
- A Tet10 beside a linear cell: on an edge the two share, the tet's mid-edge node sits at the edge's middle and moves as the mean of its two ends. Without that the mesh has a gap no checker sees, so the elastic solve refuses a mesh whose shared edges have no such row.
- Conduction needs no row: it solves a Tet10 mesh on its corners (ADR-0024).
- The lens solids are read with the request's `boolean_tolerance_mm` (`IMPORT_BOOLEAN` when absent), the tolerance Gmsh reads the same file with. Assumption: `rumi_step::read` takes the Cooke at 1e-3 mm, where the repo's tests use `IMPORT_COOKE` (2e-3); it widens, never refuses, on a gap (ADR-0045). The lens item's first test shows it; if not, that is a CR.
- A new public field on `VolumeMesh` breaks a consumer that lists every field. Seven literals here do. The first pyramid item searches phos-core for one and files the follow-up there if it finds any (Core).
- A2 and A4 mesh and solve about 205,000 Tet10. The spike records the CPU time; if a test passes ten minutes in the gate, that is a CR on how it runs, never a skipped test.
- Assumption: a few tets under 1 degree in the barrel do not disturb the band or the solve. The spike reads it.

## Decisions

- **Pyramids at a round rim** (the user, #3572: `pyramids`). It reverses, for this contact only, the rejection of pyramids recorded in ADR-0079's Verdict (#3122). ADR-0079 and ADR-0088 otherwise stand and are not edited.
- Writes one ADR, `proposed`, exercised by M1: Pyramid5 beside the other cells and last in their order; its element is the 8-node one with the top four rows summed; the rule for shared edges; the lens's rim nodes are the barrel's.
- Relies on ADR-0058 (cell layout), ADR-0079 (rows by elimination), ADR-0086 (R9's band), ADR-0100 (the fold repair), ADR-0022 and ADR-0025 (the Cooke's healing), ADR-0023 (`opt:` numbering).
- Core changes, approved with the plan: that ADR; `CONVENTIONS.md` (Pyramid5 = VTK_PYRAMID 14 and its orientation); specs E4-13 (a lens read from a STEP solid, a given row count) and E8-01 (`hex_solids` naming a solid); the oracle protocols `gmsh.md` (quad rims) and `calculix.md` (a pyramid's card). `export.json`'s field detail gains the cell kind `pyramid5`, an addition an older reader ignores (the director's, Decision rights).
- No new dependency: every crate used is already in the workspace.

## Milestones

### M1: The Cooke's lenses share nodes with the barrel, thermal ✅ done 2026-12-31 GitHub: `P3571 M1: The Cooke's lenses share nodes with the barrel, thermal`

Demo: the `mesh` tool on the Cooke with `hex_solids` reports the pyramid count and no ties; a picture of the mixed mesh cut
through a rim, the pyramids coloured; the table of mean temperatures against R9's band; the largest difference from
CalculiX. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3573 | O1 to O3 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-cli/tests/hex_cooke.rs`, `crates/rumi-cli/Cargo.toml` (`[dev-dependencies]`), `Cargo.lock` | A1 to A5 | |
| #3574 | The ADR: pyramids at a round rim, `proposed` | one ADR for the cell, its element and the shared edge because each is wrong without the others; considered amending ADR-0058 and ADR-0088, ruled out because an accepted ADR is never edited | `agent_docs/adr/`, `dev_docs/adr/` (link), `zensical.toml`, `CONVENTIONS.md` (core) | the docs site build | |
| #3575 | Spike: the joined Cooke in CalculiX, before any production code | in scratch: Gmsh's barrel with 2 and 4 rim rows, the lens hexes of `mesh_capped_disc`'s map at those rows, a scripted weld, and `ccx` with collapsed `DC3D8`, against the all-tet run in `ccx` at both sizes, because the band, the flat rim quads and the coarse lens centre are the plan's riskiest assumptions and need no rumi code to read; considered a spike on the finished mesh, ruled out because eleven items would come before it. It gives A2's table, the share of the pyramids and slivers, and the CPU time. A face outside the band stops the plan here (a CR) | an issue comment (the script in `agent_docs/plans/3571-hex-lenses-on-the-cooke/spike/`) | its tables | |
| #3576 | One place counts cells and asks "tets only" | `cell_count()` and `is_all_tets()` on `VolumeMesh` replace every sum and every "no hexes and no wedges" test, with no change in behaviour, because a place that forgot a new cell kind would skip cells in silence; considered doing it with the new field, ruled out because a mechanical change over six crates is reviewed on its own. Refusal texts stay word for word: tests hold them | `crates/rumi-mesh/src/lib.rs`, the counting lines of `rumi-mesh`, `rumi-fem`, `rumi-ccx`, `rumi-structural`, `rumi-thermal`, `rumi-validate` and `rumi-cli` | unit tests of both methods; every existing test unchanged | the spike |
| #3577 | `VolumeMesh` holds pyramids | `pyramids: Vec<[usize; 5]>`, last in the cell order, refused by name in each solver until its own item; considered storing a pyramid as a hex with repeated nodes, ruled out because the checkers read a repeated node as a broken cell and an element's lower triangle would lose half of the repeated node's terms | `crates/rumi-mesh/src/lib.rs`, `crates/rumi-mesh/src/merge.rs`, the literals that list every field, `crates/rumi-mesh/README.md`, `crates/rumi-fem/README.md` | a mesh with one pyramid: `cell_count` counts it, merging keeps the order, and each solver entry refuses it with a text that says pyramids | the ADR, One place counts cells |
| #3578 | Pyramids in VTK and in the export | VTK type 14 after the wedges, read back too, and `pyramid5` in the regions detail, because the run is stored as `mesh.vtk`; considered a JSON mesh, ruled out as in plan #3390 | `crates/rumi-mesh/src/vtk.rs`, `crates/rumi-mesh/src/export.rs`, `crates/rumi-mesh/schema/export-fields.schema.json` if it lists kinds, `crates/rumi-mesh/README.md` (CR #3629) | a mesh of all four kinds round-trips; the export validates against its schema | `VolumeMesh` holds pyramids |
| #3579 | The mesh checks read pyramids | faces, edges and four base-corner Jacobians in the tables the other cells use, because the six checks then hold the whole joined mesh as one, which a tie never allowed; considered checking the parts apart as ADR-0088 does, ruled out because shared nodes are the claim to check | `crates/rumi-validate/src/mesh.rs`, `crates/rumi-validate/src/cells.rs`, `crates/rumi-validate/README.md` (CR #3622) | a hex, a pyramid and two tets pass; an inverted pyramid and a missing one are each named | `VolumeMesh` holds pyramids |
| #3580 | `read_msh` reads quads and pyramids, shared edges straight | Gmsh's 9-node quads and 14-node pyramids are cut to their corners, the nodes that leaves unused are dropped, and each tet's mid-edge node on a pyramid's edge is moved to the middle, because the cells beside it are linear; considered meshing at order 1 and adding the mid-edge nodes here, ruled out because the other curved faces would lose Gmsh's nodes on the CAD surface | `crates/rumi-mesh/src/msh.rs`, `crates/rumi-mesh/README.md` | a hand-written file at both orders: corners, outward quads, straight shared edges, no unused node; a tet-only file reads as before | `VolumeMesh` holds pyramids |
| #3581 | Conduction on Pyramid5 | the 8-node 2x2x2 element with its top four shape functions summed, because that is exactly the linear pyramid and what CalculiX solves; considered a rule of its own on the pyramid, ruled out because the comparison would then need another matched rule (CR #3448) | `crates/rumi-fem/src/pyramid5.rs` (new), `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/README.md`, `crates/rumi-fem/src/lib.rs` and `crates/rumi-mesh/README.md` (CR #3635) | closed form: a linear temperature is exact to round-off on hexes, pyramids and tets joined; the volume is a third of base times height; `property` MMS order on a refined mesh of the three (L2 at least 1.8, H1 at least 0.9, R9's bar) | `VolumeMesh` holds pyramids |
| #3582 | CalculiX takes a pyramid | `C3D8` with the apex listed four times, because the pinned `ccx` solves it exactly (Ground truth); considered two tets per pyramid, ruled out because their faces do not match the hex's quad. Both cards here, `DC3D8` and `C3D8` | `crates/rumi-ccx/src/inp.rs`, `agent_docs/oracles/calculix.md` (core) | the cube of six pyramids: rumi's conduction and `ccx` agree within `XCHECK_T` | Conduction on Pyramid5 |
| #3583 | The Gmsh run leaves a lens out and puts quads on its rim | a `quad_rims` setting, one `{solid, sectors, rows}` per lens: the driver finds the faces the solid shares with its one neighbour, makes them transfinite quads named `<neighbour>:<solid>`, and after the `faces.json` names are matched removes the solid's volume and its other faces, and their names from `names.json`. The driver then builds one pyramid per quad, its apex half the quad's size out from the lens's axis, and Gmsh meshes the tets against the pyramids' triangles, because Gmsh's own pyramids leave overlapping tets (CR #3613, spike #3575); considered Gmsh's own pyramids under other settings, ruled out because every setting tried still overlapped at 1 mm. The pyramids go into the neighbour's volume as Gmsh elements after `generate(3)`, so `read_msh` (#3580) reads them as planned (assumption, untried: if Gmsh refuses, a CR). The lines go in only when the setting is given, as `elements_per_turn`'s do, so other runs keep their script and id. A solid with two neighbours, or a face without four edges, is refused by name | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/README.md` (CR #3631), `agent_docs/oracles/gmsh.md` (core) | the Cooke at 1 mm: no face has two cells on the same side or more than two cells (CR #3613), one pyramid per rim quad, `sectors` times `rows` quads per lens, no tag without a cell, no unused node, the fold repair passes; at 0.5 mm the same; a run without the setting has the same id as before; two neighbours refused | `read_msh` reads quads and pyramids, The mesh checks read pyramids |
| #3584 | A lens read from a STEP solid | fit a `CappedDisc` to the solid (axis and radius from the rim, a sphere per cap), mesh it with `mesh_capped_disc`, then move each cap node to the cap's own surface with `closest_point`, because the caps are up to 4.0 µm off a sphere and not exactly round; considered a section sampled from the B-rep, ruled out because Lens 1 is not an exact solid of revolution. A cap takes the `opt:` name whose `faces.json` point lies on it. The mesher takes a row count, `ceil(2 e / h)` for a rim of height `e` (crate-internal, not a field of `Sizes`), and the rim's rows are then spaced evenly between its two moved edges, because the section's own count folds the pyramids (Ground truth). The frame's x axis goes through the rim's seam, where Gmsh starts its circle. A solid whose faces are not two caps and a rim is refused | `crates/rumi-mesh-inhouse/src/axi_step.rs` (new), `crates/rumi-mesh-inhouse/src/axi.rs`, `crates/rumi-mesh-inhouse/README.md`, spec E4-13 (core) | both lenses at 1 and 0.5 mm: cap nodes on the surface within `COINCIDENT`, `validate_cells` passes, volume against `mass.json`, the caps named `opt:0`, `opt:1`, `opt:4`, `opt:5`; the barrel is refused; no row count gives the mesh of before | the spike |
| #3585 | Two meshes joined at a quad face | `weld(a, tag_a, b, tag_b, reach)`: each node of `b`'s face takes the nearest node of `a`'s, refused unless that is one to one, carries quads onto quads and moves no node by more than `reach`, because a lens turned by a third of a cell would else be pulled into place; considered a constant for `reach`, ruled out because the caller already has the sagitta `h²/(8ρ)` that the tied way holds its lenses to (3.3 µm at 0.5 mm). `a`'s positions are kept, since they lie on the STEP | `crates/rumi-mesh/src/merge.rs`, `crates/rumi-mesh/README.md` | two bricks join into one closed mesh; a grid with one more row, one shifted by a row and one turned by a third of a cell are refused | `VolumeMesh` holds pyramids |
| #3586 | The joined mesh and its run | `joined_mesh`: read the lenses, mesh the barrel with their rim grids, weld, check the whole; stored as a `hex-lenses` run with an empty `ties.json`, because every tool already opens that kind of run. Its inputs are the solids' names, the rim grids, the size and the tolerance, its upstream the Gmsh run; considered a new run kind, ruled out because each tool would need another case for the same files | `crates/rumi-cli/src/hex_lenses.rs`, `crates/rumi-cli/Cargo.toml` (CR #3634) | the Cooke at 1 mm: all checks on one mesh, the run round-trips and hits; the triplet's tied run keeps its id | The Gmsh run leaves a lens out, A lens read from a STEP solid, Two meshes joined at a quad face, Pyramids in VTK and in the export |
| #3587 | `hex_solids` takes a solid by name | `{"kind": "step_solid", "name": "Lens 1"}`, because the STEP holds the shape and `faces.json` the `opt:` names; considered a new request field, ruled out because it would say the same thing as `hex_solids`. One list holds one kind. `rumi mesh req.json --runs runs/` prints the run id, as today, and the `mesh` tool's result over MCP is `{"run_id": "<64 hex>", "hit": false, "nodes": ..., "tets": ..., "hexes": ..., "wedges": ..., "pyramids": ..., "regions": ["Barrel", "Lens 1", "Lens 3"], "faces": [..., "opt:0", "opt:1", "opt:4", "opt:5"], "ties": []}`; a wrong name prints `error: invalid_request: hex_solids: no solid Lens 9` | `crates/rumi-cli/src/tools.rs`, `docs/agent-guide.md`, `docs/status.md`, `crates/rumi-cli/TOOLS.md`, spec E8-01 (core) | a named solid joins and `thermal_steady` runs on it; an unknown name, a mixed list and `mesher: inhouse` are `invalid_request` | The joined mesh and its run, Conduction on Pyramid5 |
| #3546 reuse | Messages on a hex-lens mesh advise only what works | word them by the mesh's cells, because the fold warnings and the fold refusal still name the in-house mesher and linear elements, which such a mesh refuses; considered the guide alone, ruled out because the caller reads the message. The text becomes `Mesh again with a smaller size_mm, or check that the results you need are not near them.` | `crates/rumi-structural/src/lib.rs`, `crates/rumi-mesh-gmsh/src/{lib,repair}.rs`; `tools.rs` already has its text and gains a test | each text on a mixed mesh and on a tet mesh | `hex_solids` takes a solid by name |
| #3588 | Unskip O1's and O2's tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-cli/tests/hex_cooke.rs` | A1 to A3 | all above |
| #3642 | `inspect` refuses a Gmsh run with pyramids by name | `not_implemented` right after the mesh is read, because `inspect` measures tets only and every tool takes pyramids or refuses them by name; considered measuring the tets and writing blanks for the pyramids, ruled out because no outcome needs it. The guide's `warnings` paragraph says which mesh a text is of | `crates/rumi-cli/src/tools.rs`, `docs/agent-guide.md`, and `crates/rumi-cli/TOOLS.md`, `docs/status.md` or spec E8-01 (core) where they say which runs `inspect` takes (CRs #3638, #3639) | the Gmsh run upstream of a joined mesh is refused by name and leaves no folder | |
| #3643 | The quad-rim functions of the Gmsh driver get a file of their own | the text after `# quad_rims` moves to `rims.py`, because one file cut at a marker needs a hand-written search at compile time; considered keeping the marker, ruled out because it buys nothing. Two unit tests get a scratch folder each (CR #3641) | `crates/rumi-mesh-gmsh/src/{mesh.py,rims.py,lib.rs}`, `crates/rumi-mesh-gmsh/README.md`, `agent_docs/oracles/gmsh.md` (core) | every run's script is the same text as before; the two tests pass when they run together | |
| #3645 | `inspect`'s request schema says which runs it refuses | one clause on `mesh_run_id`'s doc comment, the schema's text, because the spec and the guides say it already; considered leaving it to the error text, ruled out because the caller reads the schema first | `crates/rumi-cli/src/tools.rs` | the schema of `inspect` names the refused runs | |

### M2: The structural run on the joined Cooke GitHub: `P3571 M2: The structural run on the joined Cooke`

Demo: `rumi structural_static` on M1's thermal run; the table of mean `u_z` against the band and CalculiX's largest
difference. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3589 | Elasticity and stress on Pyramid5 | the same summed 8-node element through `element_quadrature`, stress at the pyramid's centroid (a quarter of the height up, not the 8-node element's middle), because M1's kernel already has the shape functions; considered leaving stress out, ruled out because the static run writes one stress per cell | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/src/stress.rs`, `crates/rumi-fem/src/lib.rs` (doc comments) and `crates/rumi-fem/README.md` (CR #3651) | closed form: a uniform strain and its stress are exact on hexes, pyramids and Tet4 joined; CalculiX's cube of six pyramids under load, within `XCHECK_U_REL` | M1 |
| #3590 | A shared edge stays straight in the elastic solve | `shared_edge_rows(mesh)`: each mid-edge node on an edge of a linear cell is the mean of its two ends, as rows of ADR-0079, because the solver and the CalculiX deck already take such rows; considered special 7- to 9-node tets, ruled out because CalculiX has none. The solve refuses a mesh whose shared edge has no row | `crates/rumi-fem/src/shared_edges.rs` (new), `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/README.md`, `crates/rumi-mesh/README.md` (CR #3657), `crates/rumi-ccx/README.md` (CR #3658) | closed form: a uniform strain is exact to round-off on hexes, pyramids and Tet10 joined; without the rows the solve is refused | Elasticity and stress on Pyramid5 |
| #3591 | `structural_static` on a joined mesh | the run adds the rows itself, because they follow from the mesh and not from the request; considered writing them in `ties.json`, ruled out because the caller could then drop them. `rumi structural_static req.json --runs runs/` prints the run id (`{"run_id": "<64 hex>"}` over MCP) and writes `export.json`, as today; a support on a shared mid-edge node is refused by name | `crates/rumi-structural/src/lib.rs`, `docs/agent-guide.md`, `docs/status.md`, spec E8-01 (core) | a small joined bar under a thermal run: free expansion is exact; the refusal | A shared edge stays straight |
| #3592 | Unskip O3's tests; the record | forced (`workflow.md`, TDD: the last item unskips them); the knowledge note gains the Cooke's margins and Gmsh's rules for quad rims | `crates/rumi-cli/tests/hex_cooke.rs`, `agent_docs/knowledge/15-mpc-ties-and-pretension.md`, `crates/rumi-structural/README.md` (CR #3661) | A4, A5 | all above |
| #3666 | The knowledge index names the Cooke's pyramids | one clause on the row that is there, because the note is one file; considered a note of its own, ruled out because note 15 already holds the tied lenses it compares with (CR #3665) | `agent_docs/knowledge/README.md` | the gate's link checks | #3592 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A face is outside R9's band | the kill criterion AW, AX, AY / R9 | the first spike reads it before any code; after one CR the user is asked |
| The barrel's worst tets (0.03 degrees at 1 mm) disturb the field or the fold repair | a wide or erratic band, or a refused mesh | the first spike prints both runs' own changes; the folded elements go through ADR-0100's repair in the Gmsh item |
| Gmsh's pyramid step fails at another size or on another part | a refused mesh, never a wrong one: the whole mesh is checked | the refusal names the size; two sizes are held by A2 |
| Two and four rows leave the lens coarse at its centre | the hex run's own change grows, and the band with it | the first spike prints it; more rows than five fold the pyramids at 0.5 mm |
| Row AX took 50 items against 18 planned | the kill criterion at four times the plan | 21 planned; 84 trips it |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-30 headless: planned from row AY's scope, its row note and the code at `a82f6d17` (row: Choose, add or reorder rows).
- 2026-12-30 headless: the row note's first step was run before anything else. Each lens touches the barrel alone, but along its cylindrical rim, with no flat seat. Tying that supersedes clauses of ADR-0079 and ADR-0088, which is the user's (Decision rights), so the draft is published to ask. The critique and the work-item issues wait for the answer, which can change or end the plan.
- 2026-12-30 #3572 (user): pyramids
- 2026-12-30 headless: re-planned for pyramids. The tie on a rim cylinder, its ADR and its tolerance are gone; a pyramid element, quad rims in the Gmsh run and a weld take their place. A1, A3 and A5 follow the answer: shared nodes instead of ties, checks on the whole mesh, and no tie rows (row: Choose, add or reorder rows; the choice is the user's, #3572).
- 2026-12-30 headless: Gmsh's own pyramids and CalculiX's collapsed `C3D8` were tried on the real Cooke and on a cube before planning on them (Ground truth).
- 2026-12-30 headless: #3548 and #3482 leave the plan, since only the tied way has those faults (row: Choose, add or reorder rows).
- 2026-12-30 headless: 21 items in one plan, over the 15 guideline: the element alone cannot be demoed, and splitting it off would leave a horizontal plan (row: Choose, add or reorder rows).
- 2026-12-30 critique on fable: 12 findings, all applied. The three blocking ones: the lens mesher's own row count folds the pyramids at 0.5 mm (measured again, the row count is now an input); the spike moves before all code; a lens's leftover faces leave the Gmsh mesh. One number of its evidence was wrong (the lenses are 3.25 and 2.94 mm thick, not 4.37 and 3.25), the conclusion was not.
- 2026-12-30 headless: Approach alternatives taken: the counting refactor apart from the new field, a bound on the weld. Rejected: straightening shared edges in `repair.rs`, since it runs only on a folded mesh (row: Choose, add or reorder rows). No contested cell is left.
- 2026-12-30 headless: approved, outcomes, non-goals, buckets and the acceptance tests with their oracles (row: Choose, add or reorder rows).
- 2026-12-30 headless: CR #3598 accepted: `rumi-brep` and `rumi-step`, both workspace crates, become dev-dependencies of `rumi-cli` in #3573, since A1's oracle is `rumi_brep::closest_point` (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-30 #3605 (user): accept
- 2026-12-30 CR #3604 (user, #3605): accept. A1 holds the rim nodes, which the lens shares with the barrel, to `IMPORT_COOKE` (2e-3 mm), since the STEP's edges are up to 1.24 µm off its faces; every other optical node stays at `COINCIDENT`. No new item: #3573 carries the change.
- 2026-12-30 #3615 (user): accept
- 2026-12-30 #3616 (user): accept
- 2026-12-30 CR #3613 (user, #3615): accept. The Gmsh driver builds the pyramid layer and Gmsh fills in the tets, since Gmsh's own pyramids leave overlapping tets at both sizes. No new item: #3583 carries it.
- 2026-12-30 CR #3614 (user, #3616): accept. A2 checks the two held faces against 313.15 K within `XCHECK_T`; the other two keep R9's band. No new item: #3573 carries it.
- 2026-12-30 headless: #3584 keeps the row count inside the crate, since a public `Sizes` field breaks literals outside the item, and spaces the rim's rows evenly after moving the caps: otherwise Lens 1 is 4.02 µm off Gmsh's rim at 0.5 mm, over the weld's 3.29 µm (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-30 headless: CR #3622 accepted: `rumi-validate`'s README gains pyramids, in #3579 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-30 headless: #3577 adds `crates/rumi-cli/tests/pyramids.rs`, which holds each tool's refusal of a pyramid. An item that makes a tool take pyramids drops that tool's line there and adds the test that it works: the file is new on this branch, so no assertion on `main` changes (ADR-0011) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-30 headless: #3577's search of phos-core for a literal that lists every `VolumeMesh` field is not done: this Mac has no checkout of it and a headless run may not search it on GitHub. It goes in the PR's notes for the user.
- 2026-12-31 headless: CR #3629 accepted: `rumi-mesh`'s README says what the checks do with pyramids, in #3578 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: CR #3631 accepted: `rumi-mesh-gmsh`'s README gains quad rims, in #3583 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: #3583's test does not pin a run's id as a constant: its worker showed once that the id did not change, and a constant would make each later edit of `mesh.py` a changed assertion (ADR-0011) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: #3581's worker stopped before any change: the auto-mode classifier gave no verdict on two read-only commands. The item stays open and the next run dispatches it again (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: #3581's worker stopped a second time before any change, again on "gave no verdict". It reports the cause as the `rtk` hook rewriting a `cat`/`grep` command after auto mode had reviewed it, not an outage (its reading of the error, not checked here). The item stays open. The next dispatch tells the worker to read files with the Read tool; a third such stop is escalated, not retried (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: #3578 and #3581 run one after the other, since both edit `crates/rumi-cli/tests/pyramids.rs` (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: CR #3634 accepted: `rumi-step`, a workspace crate, becomes a normal dependency of `rumi-cli` in #3586, since only `rumi_step::read` opens the lens solids (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: CR #3635 accepted: `rumi-fem`'s `lib.rs` and `rumi-mesh`'s README say that conduction takes pyramids, and the kernel is declared in `lib.rs`, in #3581 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: #3581 and #3586 run side by side in worktrees, since they share no file once #3578 is in (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: #3588 (unskip A1 to A3) runs beside #3546 (message texts), not after it, since no acceptance test reads those texts (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: the push of #3546 and #3588 was red once: a new unit test of #3546 shares a scratch folder with an older one, and both ran at once. Nothing was pushed. Fixed forward in #3643, not reverted, since only a test helper is wrong (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: `Review M1` round 1: 3 blocking, 1 backlog. CRs #3638 (`inspect` crashes on a Gmsh run with pyramids) and #3639 (the guide's `warnings` paragraph) accepted, both in #3642; CR #3640 (two outdated facts in the proposed ADR-0106) accepted and applied here, the decision unchanged; CR #3641 (the shared scratch folder) accepted, in #3643 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: backlog #3643 (the quad-rim functions in a file of their own) into M1 (row: Milestone acceptance within the plan).
- 2026-12-31 headless: `Review M1` round 2: 0 blocking, 1 backlog. Backlog #3645 (`inspect`'s request schema) into M1 (row: Milestone acceptance within the plan).
- 2026-12-31 headless: `Review M1` round 3: 0 blocking, 1 backlog, not pulled in: #3649 (`modal`'s request schema, three files) stays a plain issue. M1 ticked; its demo, ADR-0106's verdict and the planned course check go to the user as one escalation (row: Milestone acceptance within the plan).
- 2026-12-31 course check M1 planned (user, #3650): continue. M1 is accepted as built, and ADR-0106 with it.
- 2026-12-31 headless: CR #3651 accepted: `rumi-fem`'s crate docs and README say that the elastic solve takes pyramids, in #3589 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: #3589's first worker stopped before any change: the headless hook refused a scratch file in `/tmp`. Sent on with `$TMPDIR`, as the hook says (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: #3589's worker stopped again, with tests written and no production code: the auto-mode classifier gave no verdict on an edit and a test run sent in one response. The changes are discarded and the item stays open. For the next dispatch: send edits and shell commands in separate responses; `cube_of_six_pyramids` has no boundary quads, so the CalculiX test must set `boundary_quads` before a face support finds anything; a uniform strain does not see the centroid, but unequal nodal temperatures with no displacement do (3/4 of the base's mean plus 1/4 of the apex), and `Integration::Calculix` takes the mean of the eight listed nodes, the apex four times (the worker's reading, not yet run) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: CRs #3657 and #3658 accepted: `rumi-mesh`'s README says the elastic solve takes pyramids and `rumi-ccx`'s that the pyramid check compares displacements too, both in #3590 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: CR #3661 accepted: `rumi-structural`'s README gains pyramids and the shared-edge rows, in #3592 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: CR #3665 accepted: the knowledge index names the Cooke's pyramids, in #3666 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: A4 and A5 pass unchanged, but A4 takes 66 minutes, over the ten the plan allows. CR #3664 asks the user for an iterative solve above a size limit, since it adds a solver to the plan. It was measured first, in scratch: about 2.5 minutes per run at 0.5 mm, the same displacements to 6.7e-11 (row: Split, CR triage, commit order, wave dispatch).
- 2027-01-01 #3667 (user): accept
