# rumi-ccx

Client of the pinned CalculiX 2.23 oracle (ADR-0016; protocol `agent_docs/oracles/calculix.md`, setup
`tools/oracle-calculix/README.md`). CalculiX is GPL and runs only as a subprocess exchanging files
(ADR-0004); a solver crate never depends on this one.

## Key types

- `ThermalCase { fixed, convection, k }` and `StaticCase { t_ref, materials, body_force, rollers, mounts }`:
  owned copies of the inputs of `rumi_thermal::run_steady_meshed` and `rumi_structural::StaticInput`.
- `run_thermal(&VolumeMesh, &ThermalCase, runs_root) -> Result<ThermalResult, Error>` and
  `run_static(&VolumeMesh, &StaticCase, &[Temperature], runs_root) -> Result<StaticResult, Error>`: each
  result holds the `rumi-jobs` run (tool `calculix`, version `CCX_VERSION`, holding `job.inp` and `job.dat`)
  and the nodal values by rumi node id. `ccx` is `tools/oracle-calculix/.conda/bin/ccx` when it exists, else
  `ccx` on `PATH`; a version other than `CCX_VERSION` is `Error::CcxUnavailable`. A non-zero exit or an
  `*ERROR` line in stdout is `Error::CcxFailed` with the tail of stdout. `run_thermal` rejects a Tet10 mesh
  (`tet_mids` non-empty) as `Error::Model` before any run is created: rumi's conduction is Tet4 on the
  corners (ADR-0024), so a cross-check would compare elements, not round-off.
- `run_static_general(&VolumeMesh, &StaticCase, &BTreeMap<String, GeneralMaterial>, &[Temperature], runs_root)`
  and `run_thermal_general(&VolumeMesh, &ThermalCase, &BTreeMap<String, ConductivityTensor>, runs_root)`
  (roadmap row `materials-2`, ADR-0065): the same runs with a general elastic material or a conductivity
  tensor per region, as `rumi_structural::run_static` (with `options.general`) and
  `rumi_thermal::run_steady_on_mesh_general` take them. A region is in the case's isotropic map or in the
  general one, not both. With an empty map they are `run_static` and `run_thermal`, deck and run.
- `run_static_tied(&VolumeMesh, &StaticCase, &[Temperature], equations, ties, runs_root)` and
  `run_thermal_tied(&VolumeMesh, &ThermalCase, equations, ties, runs_root)` (plan #3227): `run_static` and
  `run_thermal` plus `*EQUATION` cards (`&[rumi_fem::Constraint]`) and `*SURFACE`/`*TIE` cards
  (`&[rumi_fem::Tie]`). With both slices empty the deck and run id are the plain ones (test
  `tied_entries_without_rows_write_the_plain_deck`). Refusals are those of `Model::equations` and
  `Model::ties`.
- `run_thermal_held(&VolumeMesh, held: &BTreeMap<usize, Temperature>, k, equations, runs_root)` (CR #3448):
  `run_thermal_tied` with the listed nodes held at their temperatures in place of `ThermalCase`'s planes, for a
  curved face such as a lens's back; no tie, no convection. With the nodes `rumi_thermal::fixed_nodes` gives for
  some planes it writes `run_thermal`'s deck. Test: `tests::held_plane_nodes_give_the_planes_temperatures`.
- `run_static_gapped(&VolumeMesh, &StaticCase, &[Temperature], equations, gap_force: &[Force], runs_root) ->
  Result<GappedResult, Error>` (plan #3304): `run_static_tied` without ties and with the gaps the rows' `gap`
  names, `gap_force[k]` loading gap `k` (`-F` for a tension `F`). `GappedResult { run, u, gap }` holds `u` of
  the mesh's nodes and each `g` in mm, read from the `NGAP` block by `dat::read_gap` (`dat::read` skips that
  block). A gap that no row names with a `c_g` other than 0 is `Error::Model`: CalculiX would print 0 for it (#3388). With no gap
  force the deck and run id are `run_static_tied`'s. Tests: `dat::tests::reads_the_gap_block`,
  `tests::gapped_entry_returns_each_g` and `tests::a_gap_no_row_uses_is_refused`.
- `run_static_pretensioned(&VolumeMesh, &StaticCase, &[Temperature], sections: &[inp::PretensionSection],
  tension: &[Force], runs_root) -> Result<GappedResult, Error>` (plan #3304): `run_static` with CalculiX's own
  `*PRE-TENSION SECTION` on the undivided hex mesh, `tension[k]` (`+F`) across `sections[k]`. `GappedResult::gap` holds each
  section's opening in mm, positive for tension (the opposite sign to a gap's `g`); `u` at a node on the cut is that of the side
  the normal points to. With no section the deck and run id are `run_static`'s. Test:
  `tests::pretensioned_entry_returns_the_opening` (a hex bar against `F L / (E A)`).
- `ModalCase { materials, density, rollers, mounts, modes }` and `run_modal(&VolumeMesh, &ModalCase, runs_root)
  -> Result<ModalResult, Error>` (roadmap row `modal`, ADR-0066): a `*FREQUENCY, SOLVER=SPOOLES` step with a
  `*DENSITY` per region (kg/m³); `ModalResult` holds the run and the lowest `modes` frequencies (Hz) read from
  `job.dat`'s eigenvalue table (`dat::read_frequencies`). A mount that moves a node, no mode, or a region with
  no density is `Error::Model` before CalculiX runs. With an empty `density` a static or thermal model writes
  `*DENSITY` 1 as before, so existing decks are unchanged. CalculiX integrates the mass with its stiffness's
  rule (one point for `C3D4`, four for `C3D10`), not exactly as rumi's run does: compare with
  `rumi_fem::solve_modes_with(.., MassQuadrature::StiffnessRule)`.
- `TransientCase { fixed, convection, k, density, specific_heat, t0, dt, times }` and
  `run_thermal_transient(&VolumeMesh, &TransientCase, runs_root) -> Result<TransientResult, Error>` (plan #3128,
  spec E5-06): a `*HEAT TRANSFER, DIRECT` step at `dt` to the last output time with the real density and
  specific heat per region and `t_ref` = `t0`; `TransientResult { run, series }` holds one nodal field per
  output time, the tables of `job.dat` matched to the times within `TRANSIENT_CCX_TIME_REL` (others, such as
  the remainder increment, ignored). A Tet10 mesh is `Error::Model`, as for `run_thermal`; test:
  `cargo test -p rumi-ccx --test transient`.
- `inp::write_model(&VolumeMesh, &Model) -> Result<String, Error>`: the model blocks of `job.inp` both
  analyses share. `inp::Model` carries what one analysis uses: a thermal run fills `k` and `fixed`, a static
  run `materials` and `constraints` (and `t_ref`); `general` and `tensors` hold the general materials and
  conductivity tensors. It writes `C3D4` or `C3D10`, `C3D8` for `hexes`, `C3D6`
  for `wedges` (VTK order unchanged) and `C3D8` with the apex listed four times for `pyramids` (ADR-0106), ids over
  ADR-0058's cell order (pyramids last), one card per cell array under the region's `ELSET`.
- `Model::equations` (`rumi_fem::Constraint` rows, ADR-0079) are written last as `*EQUATION`: the slave with
  coefficient 1, then each master with `-c`, four `node, dof, coefficient` triples to a line; dofs 1-3, or 11
  when the model has no elastic material. A row with `b` != 0, or a gap `Model::gaps` does not declare, is
  `Error::Model` (not implemented); test: `inp::tests::equation_cards`.
- `Model::gaps` (a count, plan #3304) declares the gap reference nodes the rows' `gap` index names: gap `k` is node
  `mesh.nodes.len() + k + 1` in `*NODE, NSET=NGAP` (not `NALL`), at the origin, its dof 1 the `g` term written
  `-c_g` (none when `c_g` is 0). `Step::StaticGapped` adds the gap forces as `*CLOAD` on dof 1 and
  `*NODE PRINT, NSET=NGAP` of `U`; test: `inp::tests::declared_gap_writes_a_reference_node`. `run_static_gapped` reads
  the block.
- `Model::ties` (`rumi_fem::Tie`, ADR-0079) are written after the equations as two element-face `*SURFACE`s
  (`TIES<n>` slave, `TIEM<n>` master; tet face numbers as `*FILM` uses, `Sn`) and `*TIE, NAME=TIE<n>, ADJUST=NO`
  with the slave first, so CalculiX keeps the slave nodes where rumi has them. A quad face on either tag
  (row AX), an unknown tag or a face of no tet is `Error::Model`; test: `inp::tests::tie_cards`.
- `Model::sections` (`inp::PretensionSection { faces, normal }`, plan #3304) are written last, each as a `*SURFACE`
  (`PRE<n>`) of `C3D8` faces `(cell, face number 1-6)` and `*PRE-TENSION SECTION` with its normal, on the undivided
  mesh. Section `k`'s reference node is in `NGAP` after the gaps' (`mesh.nodes.len() + gaps + k + 1`); the step loads it with
  `+F` for a tension `F`, and its dof 1 is the opening, positive for tension. A tet, wedge or pyramid face (ADR-0079: the card is
  about 20 times off on tets), a repeated face, no face, a normal that does not point out of the faces' cells or is tilted from
  a face's own by more than `PRETENSION_TILT` (1e-5 rad, CR #3413), a cut that stops inside the mesh because a face of it is
  missing (#3388) or a model with no elastic material is `Error::Model`; tests:
  `inp::tests::pretension_section_card_on_hex_faces`, `inp::tests::a_section_the_card_gets_wrong_is_refused`,
  `inp::tests::a_section_that_stops_inside_the_mesh_is_refused`, `inp::tests::a_tilted_section_normal_is_refused`,
  `inp::tests::a_normal_computed_on_a_small_turned_cut_far_from_the_origin_is_accepted`.
- The anisotropic cards, each from the CalculiX 2.23 manual's keyword description (never its source):
  `*ELASTIC, TYPE=ORTHO` (`D1111, D1122, D2222, D1133, D2233, D3333, D1212, D1313,` then `D2323`) when the
  stiffness is orthotropic in its material frame, else all 21 constants as `TYPE=ANISO`;
  `*EXPANSION, TYPE=ORTHO, ZERO=<t_ref>`; `*CONDUCTIVITY, TYPE=ORTHO`; and one `*ORIENTATION` per region
  whose frame is not the part's (the frame's x axis as the point on the local X' axis, its y axis as the
  point in the X'-Y' plane), named on `*SOLID SECTION`. rumi's 6 × 6 stiffness (engineering shear, order
  xx, yy, zz, xy, yz, zx) holds CalculiX's `D_IJKL` with no factor: `inp::general_cards` derives it from
  the manual's `S_IJ = D_IJKL E_KL`. Not written, as `Error::Model`: an expansion table (CalculiX's
  `*EXPANSION` holds total coefficients about `ZERO`, not the table's instantaneous ones), an expansion
  or a conductivity with off-diagonal terms in its frame, and a region whose general material and
  conductivity tensor are in different frames (a section has one orientation).
- `inp::write_step(&VolumeMesh, &Step) -> Result<String, Error>`: the thermal, transient, static or frequency step block
  (`inp::Step::Thermal`, `Step::Transient`, `Step::Static`, `Step::StaticGapped` or `Step::Frequency`). It follows `write_model`'s blocks
  and repeats no `*BOUNDARY`.
- `Error`: `CcxUnavailable`, `CcxFailed { status, tail }`, `Dat`, `Model` (a mesh or case that cannot be
  written as a model: a node outside the mesh, a region with no material, a non-finite value, no or
  unsorted output times for a transient run, `0 < dt <= total` not held, more than 1e7 transient steps, or a
  Tet10 mesh for `run_thermal` or `run_thermal_transient`), `Io`.

## Test

`cargo test -p rumi-ccx --test cross_check -- --nocapture`: O4 (the bar) and O5 (the triplet) run
rumi and CalculiX on one mesh and compare T and u within `XCHECK_T` and `XCHECK_U_REL`. They need Gmsh on `PATH`
and the CalculiX `.conda` env (`CLAUDE.md`, Commands), and fail, never skip, without them. The same file's
`bar_transient_matches_calculix` (O2, plan #3128) compares the bar's transient T within `TRANSIENT_XCHECK_T`: the
gap is rumi's lumped capacity matrix against CalculiX's consistent one, not round-off.
`cargo test -p rumi-ccx --test anisotropic -- --nocapture` (row `materials-2`): one tetrahedron held on a
coordinate plane and heated, CalculiX against a hand calculation for the nine constants in seven frames
and for the same stiffness as 21 constants (the check of the constant order, the shear convention and
`*ORIENTATION`); then rumi against CalculiX on `two_slab.step` with an orthotropic part in a turned frame,
Tet4 and Tet10, and a conductivity tensor in a turned frame, Tet4. Same tolerances, same needs.
`cargo test -p rumi-ccx --test mirror -- --nocapture` does the same for the flat mirror of `fixtures/mirror/` on its
three pads under gravity and a gradient (roadmap row `mirror-under-load`, R12; Tet10 at 5 mm, u only).
`cargo test -p rumi-ccx --test modal -- --nocapture` (row `modal`): the `two_slab.step` column held at its base,
Tet10 and Tet4 at 5 mm, the six lowest frequencies of CalculiX against rumi with CalculiX's mass rule within
`MODAL_XCHECK_REL` (`tests/tolerances.rs`), and rumi's run (the exact mass) printed beside them; and the modal
cases the deck refuses. Same needs.

`cargo test -p rumi-ccx --test pretension -- --nocapture` (row AV, plan #3304) prints both openings: the scripted bolted
joint, Tet10 at 3 mm, by `*EQUATION` rows and a gap node (O4, needs Gmsh too), and a `C3D8` bar cut across by
`*PRE-TENSION SECTION` (O5), each within `XCHECK_U_REL` of rumi. Same needs.

`cargo test -p rumi-ccx --test pyramid_cross_check -- --nocapture` (#3582, #3589): rumi's and CalculiX's temperatures on
a cube of six pyramids, within `XCHECK_T`, and their displacements under a body force and a varying temperature,
within `XCHECK_U_REL`. It needs the CalculiX `.conda` env but not Gmsh.

`cargo test -p rumi-ccx --test hex_cross_check -- --nocapture`: O3 runs rumi and CalculiX on a Hex8 (`C3D8`) and a
Wedge6 (`C3D6`) mesh and compares u within `XCHECK_U_REL`. It needs the CalculiX `.conda` env but not Gmsh, and
fails, never skips, without it.
