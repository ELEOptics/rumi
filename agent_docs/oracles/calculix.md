# CalculiX FEM oracle (tools/oracle-calculix)

The external cross-check for rumi's thermal and structural solvers (ADR-0016; plan [#472], row K). Runs the
pinned CalculiX (`calculix=2.23`, `tools/oracle-calculix/README.md`) as a separate process exchanging files.
Client: `rumi-ccx`. CalculiX is GPL: its manual and binary only, never its source (ADR-0002).

Protocol (v1), in a `rumi-jobs` run directory (tool `calculix`, version = the pin):

1. `ccx -v` must print `This is Version 2.23`, or the client errors naming the README. The binary is
   `tools/oracle-calculix/.conda/bin/ccx` (from the workspace root, through `CARGO_MANIFEST_DIR`) when it
   exists, else `ccx` on `PATH`; the lookup needs no `PATH` export.
2. The client writes `job.inp` (CalculiX input, SI units; see Constraints).
3. It runs `ccx -i job` with the run directory as the working directory. A non-zero exit, or an
   `*ERROR` line in its stdout, is an error carrying the status and the tail of stdout.
4. It reads `job.dat`, the `*NODE PRINT` tables (below), and nothing else: not `.frd`. A `*FREQUENCY`
   step (amendment with roadmap row `modal`, ADR-0066; approved 2026-12-08) reads instead `job.dat`'s eigenvalue
   table (below).

The run's input hashes cover `job.inp`, so the model is part of the run id.

## Constraints

- `.inp` has no units. The client writes SI: coordinates in m (rumi's mm / 1000), E and stresses in Pa,
  k in W/(m·K), h in W/(m²·K), T in K. Displacements read back in m are converted to mm.
- Ids: CalculiX numbers nodes and elements from 1, rumi from 0.
- Gravity: CalculiX's body force is `*DENSITY` times the `GRAV` vector; rumi holds the product rho·|g|, so the
  client writes `*DENSITY` 1 and the body force as the vector.
- Step cards name `SOLVER=SPOOLES`, so the build's default solver cannot change the comparison.
- Node and face orders (C3D10, the face numbers `*FILM` uses), `*EXPANSION`'s reference temperature and
  `*INITIAL CONDITIONS` come from the CalculiX 2.23 manual or a probe of the pinned binary (the `*FILM`
  face numbers: `inp::tests::film_face_numbers`), never from memory.
- Element cards (ADR-0058, plan #2980 M3). Ids run over the cell order: tets, hexes, wedges, then pyramids, from 1.
  One `*ELEMENT` card per kind per region, all under the region's `ELSET=REGION<n>`. `C3D8` lists rumi's
  VTK_HEXAHEDRON nodes as they are. `C3D6` lists VTK_WEDGE's as they are, with no swap: rumi's rule is nodes
  1-2-3 counter-clockwise seen from 4-5-6 and positive signed volume. Probe of the pinned `ccx` 2.23
  (2026-12-07), one unit cube and one unit wedge (z up) under gravity: `C3D8` as VTK ran and with nodes 2 and 4 swapped
  gave `nonpositive jacobian`; `C3D6` as VTK ran and with nodes 2/3 and 5/6 swapped gave `nonpositive jacobian`
  (`inp::tests::{hex_card_order, wedge_card_order}`). `*FILM` on quad faces stays refused until row AX.
  `C3D6`'s rule: the CalculiX 2.23 manual (ccx_2.23.pdf, section 6.2.9, "Six-node wedge element", p. 102;
  fetched as documentation only, ADR-0002; re-cited from 2.20, #3034) says "a general purpose wedge
  element (2 integration points)", and that it "is probably not very well suited for structural calculations
  unless a lot of them are used". It gives no layout; read as one in-plane point (the triangle
  centroid) times 2 Gauss points through the thickness. That is not rumi's `Wedge6` rule (degree-2 three-point
  triangle times 2-point Gauss: 6 points). No single-element probe of the layout was run; the runs of #3399 and
  #3452 settle it as far as they show: with rumi's wedges on those 2 points, the temperatures of the tied triplet
  (CR #3448) and the displacements of a wedge bar under a varying temperature
  (`hex_cross_check.rs::wedge6_matches_c3d6_under_a_varying_temperature`) agree with CalculiX within
  `XCHECK_T` and `XCHECK_U_REL`, and with 6 points they do not (the triplet 8.15e-2 K apart, 5.0e-5 K with the 2).
  Section 6.2.1 ("Eight-node brick element", p. 94) says `C3D8` is fully integrated, 2x2x2 points.
- A pyramid (ADR-0106, plan #3571) is `C3D8` with its apex listed four times (`n1, n2, n3, n4, a, a, a, a`, the base
  counter-clockwise seen from the apex), in a heat transfer step as in a static one, as the hexes are (the same
  element is `DC3D8` there). On a cube of six pyramids the pinned `ccx` gives a linear displacement and temperature
  exactly (plan #3571, Ground truth), and rumi's conduction agrees within `XCHECK_T`
  (`rumi-ccx/tests/pyramid_cross_check.rs`).
- A `C3D8` under a temperature that varies inside it behaves as if the whole hex had the mean of its eight
  nodal temperature changes (inferred from the runs of #3399, not read from a manual): rumi's `Hex8` takes the
  varying temperature, and the two agree within `XCHECK_U_REL` only once rumi takes the mean
  (`hex_cross_check.rs::hex8_matches_c3d8_under_a_varying_temperature`). Neither treatment was assessed as the
  more accurate.
- rumi compares with the matched rules on: `rumi_fem::Integration::Calculix` (`ConductionOptions`,
  `ElasticOptions`), for the CalculiX comparisons only (CR #3448), sets both of the above, and a comparison
  through a tool also holds the tool's result to the direct solve with the rules off.
- Constraint cards (amendment with plan #3227, row AU, ADR-0079; rules from the 2.23 manual and AR's probe,
  spike #3056, `agent_docs/knowledge/15-mpc-ties-and-pretension.md`). Written after everything else in the
  deck, equations first.
  - `*EQUATION` (7.56, p. 504). One card; per equation a line with the term count, then the terms as
    `node, dof, coefficient`, four terms to a line at most. The first term is the dependent one, written with
    coefficient 1; the others are the masters, written with `-c`, so the equation is homogeneous and its
    left-hand side is zero. The manual: a dof is the dependent term of one equation or one SPC, not two. Dofs
    1-3 are the structural displacements, 11 the temperature in `*HEAT TRANSFER`. Probed with the pinned
    `ccx`: both run (`ux` and `T` of node 11 tied to node 2).
  - `*SURFACE` (7.129, p. 611-613). `*SURFACE, NAME=<n>` with `TYPE=ELEMENT` the default, then one
    `<element>, S<face>` line per face. Face numbers (p. 612): hexahedron 1: 1-2-3-4, 2: 5-8-7-6, 3: 1-5-6-2,
    4: 2-6-7-3, 5: 3-7-8-4, 6: 4-8-5-1; tetrahedron 1: 1-2-3, 2: 1-4-2, 3: 2-4-3, 4: 3-4-1; wedge 1: 1-2-3,
    2: 4-5-6, 3: 1-2-5-4, 4: 2-3-6-5, 5: 3-1-4-6. The client writes `TIES<n>` (slave) and `TIEM<n>` (master).
  - `*TIE` (7.133, p. 620). `*TIE, NAME=TIE<n>, ADJUST=NO`, then `<slave surface>, <master surface>`. Slave
    nodes cannot be dependent in another SPC or MPC. By default CalculiX moves slave nodes onto the master
    surface (in heat transfer too); `ADJUST=NO` stops that, and the client always writes it, so the tie
    acts on the nodes where rumi's mesh puts them. The tie needs the slave node within the position
    tolerance (default 2.5% of the typical element size) of a master face. Probed: a hexahedron face `S1`
    (z-min) as master of a face it does not touch gives "no tied MPC" and nothing tied; a tie works in
    `*STATIC` and in `*HEAT TRANSFER`, between `C3D8` and `C3D10` and between `DC3D8`/`DC3D10`.
  - Entry points: `run_static_tied` and `run_thermal_tied` take `equations: &[rumi_fem::Constraint]` and
    `ties: &[rumi_fem::Tie]`; with both empty they are `run_static` and `run_thermal`, deck and run.
    `run_thermal_held` takes the held nodes themselves in place of planes (CR #3448), with `equations`.
    A `*EQUATION` and a `*TIE` agree with rumi's elimination to `XCHECK_U_REL` and `XCHECK_T` on the same
    rows; against the closed form, a non-matching tie has a discretisation miss that is not the writer's.
- Gap reference node (amendment with plan #3304, row AV, ADR-0079; the deck AR's spike ran, #3059, here with
  dof 1 and no hold on the node's other dofs, probed with the pinned `ccx` 2.23). A row's gap `g` (a pretension's
  opening) is dof 1 of a node no element holds: gap `k` is node `mesh.nodes.len() + k + 1`, at the origin, in
  `*NODE, NSET=NGAP`, a set apart from `NALL`, so the `*INITIAL CONDITIONS`, the `*TEMPERATURE` lines and the
  existing `NALL` print never see it. A row `u_slave - sum c u_master = c_g g` writes it as the term
  `node, 1, -c_g` after the masters, as a master is (and not at all when `c_g` is 0); the row's term count
  includes it. The step loads it with `*CLOAD` (`node, 1, F`, inside the step): the generalized force of `g`,
  which is `-F` for a tension `F`. The step also prints `*NODE PRINT, NSET=NGAP` of `U` after `NALL`'s, so
  `job.dat` holds a second block `displacements (vx,vy,vz) for set NGAP ...` whose row's first value is `g`, in m
  like every displacement (the other two are 0). Sign: `g` is the opening along the row's normal, so a
  negative load gives a negative `g`. A row naming an undeclared gap is refused. Probed: one tet with three
  nodes held, `u_x` of the fourth equal to `g` and `*CLOAD` -1000 N ran clean and printed the same `u_x`
  for node 4 and the gap node.
- Pretension section (amendment with plan #3304, row AV, ADR-0079; `*PRE-TENSION SECTION`, manual 7.107, p. 577; the
  deck #3106 ran exact on a `C3D8` bar). Written last, on the undivided mesh (CalculiX duplicates the cut's nodes
  itself): `*SURFACE, NAME=PRE<n>` with the cut's element faces, `<element>, S<face>`, all on one side of the cut, then
  `*PRE-TENSION SECTION, SURFACE=PRE<n>, NODE=<reference node>` and a line with the normal, which the client always
  writes (without it `ccx` segfaulted on a tet bar, #3059). The reference node is one of `NGAP`'s, after the gaps, so
  the step's `*CLOAD` on its dof 1 and the `NGAP` print serve it as they do a gap.
  - Sign: the load is `+F` for a tension `F`, and the reference node's dof 1 reads the opening, positive for tension
    (rumi's `g` and its `-F` have the opposite sign).
  - Tets are refused, and so are wedges and pyramids (never checked): on Gmsh tets the card is about 20 times off, cause not
    found, and on a structured `C3D8` bar it is exact (ADR-0079). The tet reference is `*EQUATION` with a gap.
  - Probed with the pinned `ccx` 2.23 (2026-12-22, a 10 x 10 x 20 mm bar of 5 mm `C3D8` cut at mid-length, ends held
    axially, 1000 N; every case below exited 0 with no warning). The normal must point out of the elements whose
    faces are listed: with it pointing into them the bar is in compression (-F/A) while the reference node still
    reads +FL/(EA). A face listed twice, or faces of both sides, give a wrong stress. The client refuses all three.
    The normal's length does not matter. A cut with a face missing also runs with a wrong stress; the client refuses
    a cut whose outline stops inside the mesh. A normal tilted from the faces' own runs too, with the stress high by
    1/cos of the tilt and the two sides moved across each other by the opening times its tangent; the client refuses a
    tilt above `PRETENSION_TILT`.
  - Entry point: `run_static_pretensioned` takes the sections and one tension per section and returns each opening.
  - The `NALL` print of a node on the cut is the side the normal points to; the listed elements' side is not printed.
- `job.dat` format. `*NODE PRINT, NSET=<set>` (keys `U` and `NT`) prints a header line
  (`displacements (vx,vy,vz) for set NALL and time  0.1000000E+01`, or `temperatures ...`), a blank line, then one
  row per node: the 1-based node id, then the values, each `E` format with seven significant digits
  (e.g. ` 4.600000E-04`; checked with the pinned `ccx` on a one-tet model, 2026-10-12). A value near 300 K is
  therefore rounded to 1e-4 K, and a displacement to a relative 5e-7. The cross-check tolerances are set
  from that: `rumi-core::tolerance::XCHECK_T` (1e-3 K) and `XCHECK_U_REL` (1e-5, relative L2), each a decade
  or more above the print resolution. A miss is a finding about the writer or a solver, never a reason to
  loosen a literal.
- Transient step (amendment with plan #3128, spec E5-06; probed by spike #3054 with the pinned `ccx`). A transient
  deck writes the real `*DENSITY` rho and `*SPECIFIC HEAT` cp per region (kg/m^3, J/(kg K)); the steady, static
  and frequency decks keep `*DENSITY` 1 as above, since a transient step has no gravity, so no existing deck
  changes. `*INITIAL CONDITIONS` is `t_ref` = the initial temperature t0, and the fixed `*BOUNDARY` blocks hold
  from the first increment. The step opens `*STEP, INC=<n>`, n = ceil(total / dt) + 1 (ccx stops at 100
  increments by default; the +1 covers the floating-point remainder increment), then
  `*HEAT TRANSFER, DIRECT, SOLVER=SPOOLES` with `dt, total` (fixed
  increments, `total` the last output time), the `*FILM` cards as the steady step writes them, and
  `*NODE PRINT, NSET=NALL, FREQUENCY=1` of `NT`. `job.dat` then holds one `temperatures for set NALL and time
  <t>` table per increment (the time to 8 significant digits), blocks ascending in one file; the floating-point
  remainder increment (`4.4e-15`, spike) prints none. The client (`dat::read_series`) reads every table and
  `run_thermal_transient` keeps those whose time is an output time within
  `rumi-core::tolerance::TRANSIENT_CCX_TIME_REL` (1e-7 relative); an output time with no table is an error.
- `job.dat` eigenvalue table (amendment with row `modal`, approved 2026-12-08; probed with the pinned `ccx` on a
  two-slab column, 2026-12-07). After `*FREQUENCY, SOLVER=SPOOLES` and the mode count, `job.dat` holds a
  title line `E I G E N V A L U E   O U T P U T`, three header lines, then one row per mode: the 1-based mode
  number, the eigenvalue (rad²/s²), the frequency's real part in rad/time and in cycles/time, and its
  imaginary part in rad/time, each `E` format with seven significant digits. The client reads the cycles/time column (Hz, the model being SI) and
  checks the mode numbers run 1, 2, … . The same file then prints participation factors and effective
  modal masses, which the client does not read, and the block `T O T A L   E F F E C T I V E   M A S S`:
  a header line, then one row of six values (translations x, y, z in kg, then rotations), which the client
  reads (`dat::read_total_effective_mass`): it is `r_fᵀ M_ff r_f` of CalculiX's own mass over the free
  components, the measure of its mass rule. Densities are `*DENSITY` per region in kg/m³ (the
  gravity rule above still writes 1 for a static step). CalculiX's mass is integrated with the
  stiffness's rule (one point for `C3D4`, four for `C3D10`; ADR-0066), so the cross-check builds rumi's
  mass with the same rule; its tolerance, `rumi-ccx/tests/tolerances.rs` `MODAL_XCHECK_REL` (1e-5), is twenty
  times the seven-digit print's half-unit (5e-7).
- Install: `brew install micromamba`, then
  `micromamba create -p tools/oracle-calculix/.conda -c conda-forge calculix=2.23`. A test that needs
  CalculiX fails, never skips, without it.

[#472]: https://github.com/ELEOptics/rumi/issues/472
