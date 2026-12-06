# Plan #2980: Hex8 and Wedge6 elements

Status: approved 2026-12-06
Branch: `plan/2980-hex8-wedge6-elements` PR: the draft PR from this branch Depends on: none Roadmap: `agent_docs/roadmap.md`, row AP
Course check: M2 — M2 is the first milestone that bends a Hex8, and M4 (incompatible modes) rests on its locking ratio. Switch signal: M2's full-integration Hex8 cantilever tip over Euler–Bernoulli is within 2e-2 of 1 (M4's kernel is not needed), or it is more than 0.05 off the predicted 0.89 (a kernel bug, not locking)

## Problem

R9 (hex lenses in a tet barrel) needs hexahedral and wedge elements, and rumi has only Tet4 and Tet10. Rows AW
(the axisymmetric lens mesher), AU (ties) and AX (the triplet's hex lenses) all build on cells that do not exist:
`VolumeMesh` holds tets and boundary triangles only, `rumi-fem` integrates tets only, and `rumi-ccx` writes only
`C3D4`/`C3D10`. This row adds Hex8 and Wedge6 to the three crates on scripted meshes (no mesher), proves them
against closed forms, MMS orders and CalculiX, and measures, then fixes, how much a fully integrated Hex8 locks in bending.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Steady conduction on Hex8 and Wedge6 cells | Given a scripted brick of Hex8 and a scripted wedge column of Wedge6 (each brick cell split into two wedges), each also with one interior node moved (Irons' patch), when `solve_conduction` runs with a linear T on every boundary node, then every node's T equals the linear field within `TEMPERATURE_K`; and on three halvings of each with a manufactured T and its source, the observed L2 order ≥ `L2_ORDER_MIN` (1.8) and H1 order ≥ `H1_ORDER_MIN` (0.9) | `closed-form` linear T reproduced by a trilinear / linear-by-linear element; `property` MMS order (Brenner and Scott, ch. 4–5; R2's bounds) | `crates/rumi-fem/tests/hex_thermal.rs::{patch_brick, patch_wedge_column, mms_brick, mms_wedge_column}` |
| O2 | Linear thermo-elasticity on Hex8 and Wedge6 cells, full integration; locking measured | Given the same meshes, when `solve_elastic` runs with a linear u on every boundary node (and, a second case, a uniform ΔT on a body held statically determinate), then u equals the linear field within `DISPLACEMENT_REL` (the ΔT case: u = α ΔT x about the held point); the MMS L2 / H1 orders meet R2's bounds as O1; and on a 10 × 10 × 200 mm cantilever of 5 mm cubes (2 through the thickness, 40 along) under a uniform lateral body force, clamped at z = 0, the Hex8 and Wedge6 tip u_x over Euler–Bernoulli wL⁴/(8EI) is printed and recorded in ADR-0059 | `closed-form` linear u and free thermal expansion; `property` MMS order (Brenner and Scott); `measurement` the locking ratios (recorded, asserted only in (0, 1\]) | `crates/rumi-fem/tests/hex_elastic.rs::{patch_brick, patch_wedge_column, free_expansion, mms_brick, mms_wedge_column, cantilever_locking_ratio}` |
| O3 | rumi's Hex8 and Wedge6 match CalculiX on the same mesh | Given O2's Hex8 cantilever, when rumi (`rumi_structural::constraints`, `rumi_mesh::per_region`, then `rumi_fem::solve_elastic` with full integration) and the pinned `ccx` 2.23 (`C3D8`) solve it, then ‖u_rumi − u_ccx‖ / ‖u_ccx‖ ≤ `XCHECK_U_REL`; and given the Wedge6 bar under a uniform ΔT held statically determinate (an integrand every wedge rule integrates exactly, so `C3D6`'s own rule does not matter), the same against `C3D6` | `reference` CalculiX 2.23 `C3D8`/`C3D6` (ADR-0016, `agent_docs/oracles/calculix.md`) | `crates/rumi-ccx/tests/hex_cross_check.rs::{cantilever_hex8_matches_c3d8, wedge6_expansion_matches_c3d6}` |
| O4 | A Hex8 bar bends: the cantilever's tip within 2% of Euler–Bernoulli at 2 elements through the thickness | Given O2's Hex8 cantilever (ν = 0, L/h = 20, so the shear term is 0.2% of the bending one), when `solve_elastic_with` runs with `Hex8::Incompatible`, then the mean u_x of the tip nodes is within `CANTILEVER_TIP_REL` (2e-2) of wL⁴/(8EI); O2's patch tests pass with it (a distorted brick included); and a statically determinate bar with ΔT linear through the thickness bends stress-free to curvature α·dT/dy | `closed-form` Euler–Bernoulli cantilever under a uniform load (Timoshenko and Gere, *Mechanics of Materials*); `closed-form` the constant-strain patch and the thermal-curvature bar (Taylor, Beresford and Wilson 1976, IJNME 10) | `crates/rumi-fem/tests/hex_bending.rs::{cantilever_tip_within_two_percent, incompatible_modes_pass_the_patch, linear_gradient_bends_stress_free}` |

## Non-goals

- A mesher: scripted bricks and wedge columns only; `rumi-mesh-axi` is row AW.
- Hex checkers in `rumi-validate` (the `Index` check over the new arrays, hex Jacobian): row AW, after AI, which holds `rumi-validate`.
- `read_msh` of Gmsh hex and prism elements (types 5, 6) and `read_vtk` of VTK types 12 and 13: no producer or reader needs them here; both keep refusing them, typed.
- Convection (Robin) on quad faces, `rumi-thermal`'s fixed-temperature selection on quad faces, and the `rumi-thermal` / `rumi-structural` tools on a hex mesh end to end (run dir, `export.json`): row AX, the first run with hex lenses. Until then `rumi_thermal::fixed_nodes` refuses a mesh with quad faces.
- Hex and wedge stress (`element_stress`, `nodal_stress`): a typed `NotImplemented` on a mesh with hexes or wedges; centroid stress comes with AX's tool output.
- Wedge6 locking: O2 records its ratio; no fix here, AW weighs it (wedges sit only on the lens axis).
- `Hex8::Incompatible` as `solve_elastic`'s default: ADR-0059 says when the default flips (AX, the first tool run on hexes); here it is opt-in, so no existing test changes.
- Hex20, Wedge15, pyramids, reduced integration (`C3D8R`): no outcome needs them.
- CalculiX `C3D8I` as a reference for the incompatible-mode Hex8: O4's closed forms are the oracle; next plan if AX wants it.
- Thermal cross-check against CalculiX on hexes: O1's closed forms and MMS hold conduction; no outcome asks.
- #94 (`regions` as indices): re-weighed in ADR-0058, left open.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #94 | related | `VolumeMesh::regions` as indices; ADR-0058 re-weighs it (no consumer outside rumi reads `VolumeMesh`, checked 2026-12-06), stays open |
| #542 | related | `inp.rs`'s manual attribution; M3's deck item names its own source (a probe of the pinned `ccx`) for the new cards, the old attribution is left to #542 |
| #565 | related | two copies of the finite check in `inp.rs`; not this row's behaviour |
| #567 | related | `rumi-ccx` `Error::Model` docs; not this row's behaviour |

## Constraints and assumptions

- No tet test changes (row AP's exit; ADR-0011): every new field is empty on a tet mesh, so every Tet4 and Tet10 path runs unchanged; `tet10.rs` is not edited.
- phos-core and phos have no Rust dependency on `rumi-mesh` (checked 2026-12-06: `git grep` of `origin/main` in both finds no `rumi` crate in any `Cargo.toml` and no `VolumeMesh`); they read `export.json`. A new `VolumeMesh` field breaks no other repo.
- Only two `VolumeMesh` struct literals in the workspace list every field (`crates/rumi-ccx/src/inp.rs:362`, `crates/rumi-ccx/src/lib.rs:316`); every other literal ends `..Default::default()` (scan of 2026-12-06). The item that adds the fields gives those two `..Default::default()`.
- Nothing produces a hex mesh until AW: `rumi-mesh-gmsh` and `rumi-mesh-inhouse` make tets only, so the tools never meet a hex in this row. On a hex mesh the untouched consumers fail loudly, not silently: `nodal_stress`'s length check (`crates/rumi-fem/src/stress.rs:32`), `write_model`'s `regions` check (`crates/rumi-ccx/src/inp.rs:81`, until M3), `rumi-validate`'s Index check (`crates/rumi-validate/src/mesh.rs:77-86`). `write_vtk` would drop hexes silently, so its item follows the cells item directly.
- Predicted locking (critic's arithmetic, Cook, Malkus, Plesha and Witt, *Concepts and Applications of FEA*, 4th ed., parasitic shear of the bilinear element): at ν = 0, element aspect 1 and 2 layers, the stiffness factor is 1 + ½(a/b)²/n² = 1.125, a tip ratio of about 0.89. M4 is sized as certain; M2's measurement confirms it (the course check).
- `C3D8` in the pinned `ccx` 2.23 is fully integrated (2×2×2), so O3's Hex8 leg is round-off. `C3D6`'s rule may be fewer points than rumi's 6; O3's wedge leg is chosen so that it does not matter. The M3 deck item records the rule it finds (manual or probe) in `agent_docs/oracles/calculix.md`.
- ADR numbers: 0057 is taken by plan #2664's branch (AI); this plan writes 0058 and 0059, rechecked across `origin/plan/*` when each is written.
- `rumi-structural` was AO's; AO merged (PR #2925, 2026-12-06), so M1 may touch its face selection. AI's crates (`rumi-step`, `rumi-brep`, `rumi-mesh-surf`, `rumi-validate`) are not touched.
- `rumi-ccx` gains a dev-dependency on `rumi-fem` (in-workspace, already in its graph through `rumi-structural`); the `Cargo.lock` change runs the full gate.

## Decisions

- Relies on: ADR-0006 (in-house FEM on faer), ADR-0009 (typed quantities at boundaries), ADR-0011 (tests immutable), ADR-0016 (CalculiX as the external oracle, a subprocess), ADR-0024 (higher-order cells as arrays beside the corner arrays: the pattern this row follows).
- Writes ADR-0058, `proposed` in M1, verdict at the M1 demo: Hex8 and Wedge6 cells in `VolumeMesh`. Proposed: `hexes: Vec<[usize; 8]>` (VTK_HEXAHEDRON order) and `wedges: Vec<[usize; 6]>` (VTK_WEDGE order) beside `tets`; `boundary_quads: BTreeMap<String, Vec<[usize; 4]>>` beside `boundary` (a wedge's triangle faces stay in `boundary`); one cell order, tets then hexes then wedges, for `regions` and every per-cell solver input; `face_nodes` and a new `face_tags` cover both boundary maps; a hex or wedge node that is a Tet10 mid-edge node is a typed error; a table of every `VolumeMesh` consumer (`rumi-fem`, `rumi-ccx` `write_model` and `write_step`'s `*FILM`, `vtk.rs`, `export.rs`, `rumi-validate` `mesh.rs`, `rumi-mcp` `tools.rs`, `rumi-thermal`, `rumi-structural`) and what each does with hexes (handles, or a typed refusal). Considered: an `Elements` enum (ADR-0024's rejected option, which every consumer would match on); separate `hex_regions`/`wedge_regions` (three parallel per-cell inputs at every solver entry); and each boundary quad stored as two Tri3 in `boundary` (no new map, selections unchanged), which loses the bilinear face integrals AX's Robin faces need, the quad key CalculiX's face numbers need, and quad faces in VTK.
- Writes ADR-0059, `proposed` at M2's end with the measured Hex8 and Wedge6 locking ratios, verdict at the M4 demo: the Hex8 elastic formulation. Proposed: `solve_elastic_with(mesh, material, loads, fixed, &ElasticOptions { hex8: Hex8::Full | Hex8::Incompatible })`, `solve_elastic` delegating with `Full`; incompatible modes as Taylor, Beresford and Wilson 1976; when the default flips (AX).
- Core changes (approved with this plan): `CONVENTIONS.md`, Meshes, gains `Quad4 = VTK_QUAD (9)` and the wedge's orientation rule (M1, with ADR-0058); `agent_docs/oracles/calculix.md` gains the `C3D8`/`C3D6` node orders and integration rules (M3); `rumi-core::tolerance::XCHECK_U_REL`'s comment widens from Tet10 to every element (M3, comment only). `VolumeMesh` gains public fields; `rumi-fem` gains `solve_elastic_with`, `ElasticOptions`, `Hex8` and `Error::NotImplemented` (additive; no other repo reads either crate).

## Milestones

### M1: Conduction on scripted Hex8 and Wedge6 meshes GitHub: `P2980 M1: Hex8 and Wedge6 conduction`

Demo: `cargo test -p rumi-fem --test hex_thermal -- --nocapture` prints the patch errors and the observed L2 / H1 orders for the brick and the wedge column; ParaView shows `target/hex/brick.vtk` and `target/hex/wedge_column.vtk` (written by the test) with T on hexahedra and wedges. Proves: O1; gives ADR-0058 its verdict.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2981 | ADR-0058 Hex8 and Wedge6 cells in `VolumeMesh`, `proposed`; `CONVENTIONS.md` Quad4 and the wedge orientation | an ADR because the layout constrains AW, AU and AX and had real alternatives (Decisions, the quads-as-triangles one included); considered deciding it inside the cells item, which leaves AW's planner no record of why | `agent_docs/adr/0058-hex-wedge-cells.md`, `CONVENTIONS.md` (plus its `dev_docs/adr/` symlink and `zensical.toml` nav line) | docs site build (`scripts/check.sh`) |  |
| #2982 | `VolumeMesh` gains `hexes`, `wedges`, `boundary_quads`; `regions` documented over cells in ADR-0058's order (`per_region`'s doc too); `face_nodes` includes quads; `face_tags()` lists both maps' tags; the two full literals in `rumi-ccx` get `..Default::default()`; README | arrays beside `tets` because ADR-0024 made every tet consumer run unchanged that way and ADR-0058 keeps it; considered an `Elements` enum (ADR-0058). Lands before the tests item so the skipped tests compile | `crates/rumi-mesh/src/lib.rs`, `crates/rumi-mesh/README.md` (and the two one-line literal fixes in `crates/rumi-ccx/src/inp.rs`, `crates/rumi-ccx/src/lib.rs`) | `rumi-mesh` lib `face_nodes_includes_quads`, `face_tags_unions_both_maps` | ADR item |
| #2983 | `write_vtk` and `write_vtk_cells` write hexes (12) and wedges (13) after the tets | right after the cells item because `write_vtk` is the one consumer that would drop hexes silently; in the existing writer so ParaView shows one file; considered a round trip through `read_vtk`, which no outcome reads (it keeps refusing 12 and 13) | `crates/rumi-mesh/src/vtk.rs`, `crates/rumi-mesh/tests/vtk_cells.rs` | `vtk_cells.rs::hex_and_wedge_cells_written` (oracle: spec VTK file formats, legacy ASCII, cell types 12 and 13; asserted against a literal as the Tri3 test is) | cells item |
| #2984 | Rollers and face mounts select quad faces: `rumi-structural`'s `tag_nodes` and `Mount::Face` key on `face_tags()` | through `face_tags`/`face_nodes` because both read `mesh.boundary`'s keys and would select nothing on a quad-only face, which O3's clamp needs; considered building the clamp node list in the test, which leaves the library silently wrong on hexes | `crates/rumi-structural/src/lib.rs`, `crates/rumi-structural/src/mount.rs` | `rumi-structural` lib `rollers_select_quad_faces`, `mount::tests::face_mount_on_a_quad_tag` | cells item |
| #2985 | `rumi_thermal::fixed_nodes` refuses a mesh with quad faces (typed, naming AX) | a refusal because its `tag_nodes` reads triangles only and would select a partial node set with no error, and no outcome here needs it; considered keying it on `face_tags` too, which changes `fields.json` and reaction paths no test here reaches | `crates/rumi-thermal/src/lib.rs` | `rumi-thermal` lib `fixed_nodes_refuses_quad_faces` | cells item |
| #2986 | O1 acceptance tests skipped, with the scripted brick and wedge-column builders (an optional moved interior node) and test-side L2 / H1 error integration on hexes and wedges | forced (`workflow.md`, TDD: the first test item writes them skipped); a new `tests/common/hex.rs` so the tet helper's oracle header stays true, its tensor rule built from the 4-point Gauss–Legendre table already in `tests/common/mod.rs`, not the crate's rule | `crates/rumi-fem/tests/hex_thermal.rs`, `crates/rumi-fem/tests/common/hex.rs` | `hex_thermal.rs` (all four, `#[ignore = "#2986"]`) | cells item |
| #2987 | Hex8 kernel: trilinear shape functions in VTK_HEXAHEDRON order, 2×2×2 Gauss, a `jacobian_gradients<const N>` generic over node count | its own module beside `tet10.rs` because each element's tables and rule are independent; the generic Jacobian is shared with Wedge6 (not `tet10.rs`, which this row leaves alone); considered a generic Lagrange element (as fenris does), which needs a reference-cell abstraction no outcome needs | `crates/rumi-fem/src/hex8.rs`, `crates/rumi-fem/src/lib.rs` (`mod` line) | `hex8::tests::{partition_of_unity_and_nodal_delta, gauss_integrates_monomials_exactly, brick_jacobian_is_its_volume}` (oracle: closed-form) | cells item |
| #2988 | Wedge6 kernel: linear-triangle × linear-line shape functions in VTK_WEDGE order, the degree-2 three-point triangle rule × 2-point Gauss, using Hex8's generic Jacobian | the smallest rule that integrates a right prism's stiffness exactly (quadratic in each factor) and passes the patch on a distorted wedge; considered the one-point triangle rule, which under-integrates it | `crates/rumi-fem/src/wedge6.rs`, `crates/rumi-fem/src/lib.rs` (`mod` line) | `wedge6::tests::{partition_of_unity_and_nodal_delta, rule_integrates_monomials_exactly, prism_jacobian_is_its_volume}` (oracle: closed-form) | Hex8 kernel |
| #2989 | Conduction assembles hex and wedge cells: `k` one value per cell in ADR-0058's order (the length check, the element store and the reaction loop all over cells), the consistent source load by quadrature, one private scatter over `(nodes, ke, fe)` for every kind; a hex or wedge node in `tet_mids` is a typed error; convective faces stay triangles; `Error::SourceLength`'s doc and Display say per cell; README and module header | one cell loop in `assemble.rs` because the assembly, elimination and reactions are shared; considered a separate `solve_conduction_hex`, which doubles the entry (ADR-0024's reason) | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/src/lib.rs`, `crates/rumi-fem/README.md` | `assemble::tests::{one_hex_linear_t, one_wedge_linear_t, cell_count_mismatch_is_source_length, hex_reactions_sum_to_minus_source, mixed_tet_hex_wedge_series_bar, hex_node_in_tet_mids_is_an_error}` (series bar: closed-form, a different k per kind) | Wedge6 kernel |
| #2990 | Unskip O1 acceptance tests; the tests write the demo's VTK files; ADR-0058's M1 verdict drafted for the demo | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-fem/tests/hex_thermal.rs` | `hex_thermal.rs` | all above |

### M2: Thermo-elasticity on Hex8 and Wedge6, locking measured GitHub: `P2980 M2: Hex8 and Wedge6 elasticity`

Demo: `cargo test -p rumi-fem --test hex_elastic -- --nocapture` prints the patch errors (the distorted brick included), the elastic MMS orders, and the Hex8 and Wedge6 cantilever tip over Euler–Bernoulli; ADR-0059 (proposed) gives the figures. Proves: O2. Course check here.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2991 | O2 acceptance tests skipped, with the cantilever builder in `tests/common/hex.rs` | forced (`workflow.md`, TDD) | `crates/rumi-fem/tests/hex_elastic.rs`, `crates/rumi-fem/tests/common/hex.rs` | `hex_elastic.rs` (all six, ignored) | M1 |
| #2992 | `solve_elastic_with` and `ElasticOptions { hex8: Hex8::Full }` (one variant for now); `solve_elastic` delegates; hex and wedge cells assembled: ∫BᵀDB by each kernel's rule, the thermal-strain load from the nodal T interpolated in the cell, the consistent body force; `material` one per cell; M1's scatter; README | an options struct now because M4 adds `Incompatible` without changing a signature or O3's call, and `rumi-structural`'s `solve_elastic` calls stay as they are; considered a `Hex8` argument on `solve_elastic`, which breaks every caller | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/README.md` | `elastic::tests::{one_hex_uniform_strain, one_wedge_uniform_strain, hex_material_count_mismatch_is_source_length, mixed_tet_hex_wedge_bar_in_tension}` (closed-form, a different E per kind) | M1 |
| #2993 | `element_stress` and `nodal_stress` return `Error::NotImplemented` on a mesh with hexes or wedges, naming AX | a typed refusal because CLAUDE.md's no-fake-numbers rule forbids a stress list that silently skips cells, and no outcome here needs hex stress; considered centroid stress now, AX's output and untested by any oracle here | `crates/rumi-fem/src/stress.rs`, `crates/rumi-fem/src/lib.rs` (the variant) | `stress::tests::hex_mesh_stress_is_not_implemented` | elastic item |
| #2994 | Unskip O2 acceptance tests; ADR-0059 `proposed` with the measured Hex8 and Wedge6 ratios and the formulation it picks | forced (`workflow.md`, TDD; the ADR records the measurement the course check reads) | `crates/rumi-fem/tests/hex_elastic.rs`, `agent_docs/adr/0059-hex8-bending.md` (plus its symlink and nav line) | `hex_elastic.rs` | all above |

### M3: CalculiX agrees GitHub: `P2980 M3: CalculiX C3D8 and C3D6`

Demo: `cargo test -p rumi-ccx --test hex_cross_check -- --nocapture` prints, per element, rumi's and CalculiX's tip u_x and their L2 difference. Proves: O3.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2995 | O3 acceptance tests skipped, with the cantilever builder; `rumi-fem` as a dev-dependency | forced (`workflow.md`, TDD); the builder is in the test because `rumi-fem`'s `tests/common` is not reachable from `rumi-ccx`; rumi's side calls `solve_elastic_with` directly because the tools are a non-goal on hexes | `crates/rumi-ccx/tests/hex_cross_check.rs`, `crates/rumi-ccx/Cargo.toml` | `hex_cross_check.rs` (both, ignored) | M2 |
| #2996 | `write_model` writes `C3D8` and `C3D6` cards per region under the region's `ELSET`, element ids by ADR-0058's cell order, VTK-to-CalculiX node orders from the manual's element figures confirmed by a one-element probe of the pinned `ccx` (positive volume, as `film_face_numbers` did for `C3D10`); the orders and `C3D6`'s rule go in the oracle protocol; README | the figures first and the probe to confirm, because a probe alone cannot tell a mirrored order from a right one without a volume sign; considered the probe alone, which `film_face_numbers` could do only because faces have names | `crates/rumi-ccx/src/inp.rs`, `agent_docs/oracles/calculix.md` (and `crates/rumi-ccx/README.md`) | `inp::tests::{hex_card_order, wedge_card_order, mixed_cells_share_the_region_elset}` (oracle: reference probes of the pinned `ccx` 2.23) | O3 tests item |
| #2997 | Unskip O3; `XCHECK_U_REL`'s comment covers every element; the Wedge6 / `C3D6` node-order quirk in `11-quirks.md` | forced (`workflow.md`, TDD, and CLAUDE.md's learning capture) | `crates/rumi-ccx/tests/hex_cross_check.rs`, `crates/rumi-core/src/tolerance.rs` (comment) (and `agent_docs/knowledge/11-quirks.md`) | `hex_cross_check.rs` | all above |

### M4: A Hex8 bar bends GitHub: `P2980 M4: Hex8 bends`

Demo: `cargo test -p rumi-fem --test hex_bending -- --nocapture` prints the tip deflection against Euler–Bernoulli with `Hex8::Incompatible`, the distorted patch and the thermal-curvature bar. Proves: O4; gives ADR-0059 its verdict.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2998 | O4 acceptance tests skipped; `CANTILEVER_TIP_REL` (2e-2: the 0.2% shear term plus discretisation) in the crate's test tolerances | forced (`workflow.md`, TDD; tolerances live in the tests' `tolerances.rs` with a justification) | `crates/rumi-fem/tests/hex_bending.rs`, `crates/rumi-fem/tests/tolerances.rs` | `hex_bending.rs` (all three, ignored) | M3 |
| #2999 | Hex8 incompatible modes: the nine Wilson modes (1−ξ², 1−η², 1−ζ² per component), their B with the centroid Jacobian J₀ and weighted by det J₀ so that ∫B_α dV = 0 on any brick (Taylor, Beresford and Wilson 1976), condensed per element; the condensed load includes the modes' thermal term f_c − K_cα K_αα⁻¹ f_α | the 1976 element because it is the published fix for this shear locking; considered reduced integration with hourglass control (`C3D8R`), which needs a stabilisation parameter, and B-bar, which fixes volumetric, not shear, locking | `crates/rumi-fem/src/hex8.rs` | `hex8::tests::{incompatible_stiffness_is_symmetric_with_six_zero_modes, pure_bending_exact_on_one_element, incompatible_b_integrates_to_zero_on_a_distorted_brick}` (oracle: closed-form) | O4 tests item |
| #3000 | `Hex8::Incompatible` in `ElasticOptions`, selected by `solve_elastic_with`; `Full` stays the default; README | an added variant because ADR-0059's options struct leaves `solve_elastic`, `rumi-structural` and O3's `Full` call unchanged (ADR-0011); considered flipping the default now, which changes what every existing hex test exercises | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/README.md` | `elastic::tests::hex_formulation_selector` | kernel item |
| #3001 | Unskip O4 acceptance tests; ADR-0059 verdict drafted for the demo | forced (`workflow.md`, TDD) | `crates/rumi-fem/tests/hex_bending.rs` | `hex_bending.rs` | all above |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| VTK_WEDGE's and `C3D6`'s node orders differ (the first triangle's winding) | an inverted wedge in the deck, a negative Jacobian in `ccx` | the deck item's figures plus probe, recorded in the oracle protocol and `11-quirks.md` |
| Full-integration Hex8 already within 2e-2, or far from the predicted 0.89 | M4 wasted, or a kernel bug read as locking | the M2 course check and its switch signal |
| A per-cell input indexed by the kind's own index instead of the cell order (hex i reading `k[i]`) | wrong numbers on mixed meshes, R9's shape | the mixed tet-hex-wedge unit tests in the conduction and elastic items |
| The incompatible modes' thermal load left out | a plausible wrong bend under a through-thickness gradient, the STOP load case | the kernel item names the term; O4's `linear_gradient_bends_stress_free` |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-06 headless: planned row AP from its roadmap row and Row notes (no interview; ADR-0003) (row: Choose, add or reorder rows).
- 2026-12-06 headless: plan critic (Fable) findings applied: M1 order (cells before the skipped tests, VTK right after the cells), O3's wedge leg on uniform ΔT, `rumi-fem` dev-dependency, mounts and `rumi-thermal`'s refusal in M1, `ElasticOptions` from M2 with `Full` the default, det J₀ weighting and the modes' thermal load, conduction's three tet-only paths, mixed-mesh tests, the course check moved to M2 with the predicted 0.89, tolerances, Core and docs, the quads-as-triangles alternative in ADR-0058, `read_vtk` cut (row: Choose, add or reorder rows).
- 2026-12-06 headless: critic's shared Jacobian taken for Hex8 and Wedge6 only, rejected for `tet10.rs` (the row leaves the tet path untouched); approval decided under the director's row, no contested Approach cell left (row: Choose, add or reorder rows).
