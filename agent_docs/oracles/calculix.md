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
- `job.dat` format. `*NODE PRINT, NSET=<set>` (keys `U` and `NT`) prints a header line
  (`displacements (vx,vy,vz) for set NALL and time  0.1000000E+01`, or `temperatures ...`), a blank line, then one
  row per node: the 1-based node id, then the values, each `E` format with seven significant digits
  (e.g. ` 4.600000E-04`; checked with the pinned `ccx` on a one-tet model, 2026-10-12). A value near 300 K is
  therefore rounded to 1e-4 K, and a displacement to a relative 5e-7. The cross-check tolerances are set
  from that: `rumi-core::tolerance::XCHECK_T` (1e-3 K) and `XCHECK_U_REL` (1e-5, relative L2), each a decade
  or more above the print resolution. A miss is a finding about the writer or a solver, never a reason to
  loosen a literal.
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
