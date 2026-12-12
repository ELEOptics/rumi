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
- Element cards (ADR-0058, plan #2980 M3). Ids run over the cell order: tets, then hexes, then wedges, from 1.
  One `*ELEMENT` card per kind per region, all under the region's `ELSET=REGION<n>`. `C3D8` lists rumi's
  VTK_HEXAHEDRON nodes as they are. `C3D6` lists VTK_WEDGE's as they are, with no swap: rumi's rule is nodes
  1-2-3 counter-clockwise seen from 4-5-6 and positive signed volume. Probe of the pinned `ccx` 2.23
  (2026-12-07), one unit cube and one unit wedge (z up) under gravity: `C3D8` as VTK ran and with nodes 2 and 4 swapped
  gave `nonpositive jacobian`; `C3D6` as VTK ran and with nodes 2/3 and 5/6 swapped gave `nonpositive jacobian`
  (`inp::tests::{hex_card_order, wedge_card_order}`). `*FILM` on quad faces stays refused until row AX.
  `C3D6`'s rule: the CalculiX manual (ccx_2.20.pdf, section 6.2.9, "Six-node wedge element") says "a general
  purpose wedge element (2 integration points)". It gives no layout; read as one in-plane point (the triangle
  centroid) times 2 Gauss points through the thickness. That is not rumi's `Wedge6` rule (degree-2 three-point
  triangle times 2-point Gauss: 6 points), and a probe of a quadrature layout was not run, so the layout is
  unsettled. They agree only where the integrand is constant (a uniform strain state, such as a uniform
  dT on a statically determinate bar, O3's wedge leg); any comparison with a varying strain is a finding about
  the rules, not the writer. The manual's section on `C3D8` was not re-read here.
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
