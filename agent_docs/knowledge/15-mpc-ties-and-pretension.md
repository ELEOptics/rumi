# Multi-point constraints: ties and pretension (spike [#3052])

Last verified: 2026-12-09. Machine MacMini2, `BASE` `1860c35` (main after plan [#2980]), CalculiX `ccx` 2.23 (`ccx -v`
prints `This is Version 2.23`). Source: the issue comments of plan [#3052]'s items, cited per table as `#<item>`; each
number below is copied from that comment's table. Re-run any table with `agent_docs/plans/3052-mpc-spike/run.sh <name>`
(`cards`, `tie`, `mpc`, `pretension`, `hextet`), which exports `BASE` into `$TMPDIR` and applies `mpc.patch` to the
scratch copy. No file under `crates/` changed. ADR-0079 (ADR-0075 until [#3228], ADR-0060 until [#3123]) draws the Verdict from these records.

## The question

Row AR asks whether linear multi-point constraints (MPCs) by master-slave elimination reproduce CalculiX on a tie and
on a pretension section, which cards the pinned `ccx` takes, and how far CalculiX's own hex-to-tet tie sits from an
all-Tet10 answer. The constraint row is `u_s = Σ c_i u_i + c_g g + b`: a slave dof is a combination of retained dofs,
an optional extra retained dof `g` and a constant. The spike's patch eliminates slave dofs in the assembly scatter
(`K_r = TᵀKT`, `f_r = Tᵀ(f − K u₀)`), so K stays symmetric positive definite and `sp_cholesky` is unchanged.

## O1: which cards `ccx` 2.23 takes ([#3056])

Every card ran. Manual sections are from the 2.23 manual, read as documentation only (ADR-0002).

| Deck | Manual section | Binary | Detail |
| -- | -- | -- | -- |
| `*EQUATION`, structural | 7.56 p. 504, dofs 1 to 3 | ran | ux node 11 − node 2 = 0 |
| `*EQUATION`, temperature | 7.56, dof 11 | ran | T node 11 − node 2 = 0 |
| `*TIE`, `C3D10` to `C3D10` | 7.133 p. 620, `*SURFACE` 7.129 | ran | uz node 104 = 7.801300E-03 |
| `*TIE`, `C3D8` to `C3D10` | 7.133 | ran | the brick's z-max face is `S2`; uz node 104 = 7.647913E-03 |
| `*TIE`, `C3D8` face `S1` (z-min, contrast) | 7.129 | ran, "no tied MPC" | nothing tied (uz = −1.3e12) |
| `*TIE` in `*HEAT TRANSFER`, `DC3D8` to `DC3D10` | 7.133 | ran | T node 101 = 9.631992 |
| `*TIE` in `*HEAT TRANSFER`, `DC3D10` to `DC3D10` | 7.133 | ran | T node 101 = 6.634452 |
| `*TIE`, default `ADJUST`, gap 0.01 | 7.133 | ran | slave moved, z 0.01 to 0 |
| `*TIE`, `ADJUST=NO`, gap 0.01 | 7.133 | ran | slave stays at z 0.01 |
| `*TIE` in heat transfer, default `ADJUST`, gap 0.01 | 7.133 | ran | slave moved, z 0.01 to 0 |
| `*PRE-TENSION SECTION` | 7.107 p. 577 | ran | uz at the section = −4.761905E-04 = −FL/(EA) (F 100, L 1, E 210000, A 1); no duplicated nodes in the deck |

- `rumi-ccx` knows tet face numbers only; a brick's face label is `S1` (z-min) to `S2` (z-max) for the z faces.
- `*TIE` moves the slave nodes onto the master surface by default, in heat transfer too; `ADJUST=NO` stops that.
- The first decks failed on the decks, not on `ccx`: a "nonpositive jacobian" from a reversed tet, `*CLOAD` placed before
  `*STEP`, a singular z mode in the pretension deck.

## O2: the elimination and the tied two-block bar

### The hand checks ([#3057])

| Check | Max relative error vs hand solution | Solve residual |
| -- | -- | -- |
| two nodes tied by one row (two springs in series) | 7.613e-16 | 5.674e-16 |
| two springs across a gap row, F on `g` | 7.613e-16 | 5.674e-16 |
| no rows: elastic vs merged `solve_elastic_with` | 0 |  |
| no rows: conduction vs merged `solve_conduction_with` | 0 K |  |

A fixed slave, a dof in two rows and a slave used as another row's master are each refused ([#3057]'s hand checks; at
HEAD a fixed slave names its one row, `second: None` in `crates/rumi-fem/src/mpc.rs`, and only the latter two name both
rows); the refusal reuses `Error::Singular`, so its text ends with the singular-matrix hint (AU needs its own variant). The patch
adds 416 lines and deletes none. `solve_conduction_mpc` is Tet4 only (ADR-0024: conduction solves Tet10 as Tet4).

### The tie ([#3058])

The bar 10 x 10 x 100 mm is two blocks of 10 x 10 x 50 mm, block A at size `s`, block B at `0.6 s`, non-matching at
z = 50. Tet10 for (a) and (c), Tet4 for (b). Each slave node (the finer side) gets the row `u_s = Σ N_i(ξ) u_i` of the
master face containing its projection. Every mesh had 0 unprojected slave nodes.

| Load | s (mm) | Mesh | Slaves | Proto vs `*EQUATION` | Proto vs `*TIE` | Proto vs closed form | Residual | `*EQUATION` / `*TIE` vs closed form |
| -- | -- | -- | -- | -- | -- | -- | -- | -- |
| (a) uniform strain, rel L2 u | 5 | Tet10 | 105 | 4.00e-8 | 4.00e-8 | 1.415e-4 | 3.5e-15 | 1.415e-4 / 1.415e-4 |
| (a) | 2.5 | Tet10 | 265 | 4.05e-8 | 1.13e-7 | 8.935e-5 | 5.1e-15 | 8.935e-5 / 8.938e-5 |
| (b) linear T | 5 | Tet4 | 31 | max dT 5.0e-5 K | 5.0e-5 K | rel L2 3.72e-5 | 5.2e-15 | 3.72e-5 / 3.72e-5 |
| (b) | 2.5 | Tet4 | 74 | 4.99e-5 K | 4.99e-5 K | rel L2 1.968e-5 | 9.8e-15 | 1.968e-5 / 1.968e-5 |
| (c) bending, rel L2 u | 5 | Tet10 | 105 | 5.74e-8 | 5.74e-8 | none | 2.2e-10 | none |
| (c) | 2.5 | Tet10 | 265 | 5.71e-8 | 9.41e-8 | none | 7.9e-10 | none |

(b)'s miss is also 9.3e-2 K and 7.9e-2 K at its maximum ([#3085]; the course check's record, [#3091]). Mean `u_x` of the free
end face under (c), in mm:

| s (mm) | Prototype | `*EQUATION` | `*TIE` |
| -- | -- | -- | -- |
| 5 | 7.486029444e-3 | 7.486029467e-3 | 7.486029467e-3 |
| 2.5 | 7.498855987e-3 | 7.498855992e-3 | 7.498856106e-3 |

The mean changes by 1.710e-3 relative under the halving, the same for all three runs.

**What the table says.** The elimination solve is right: the prototype matches `*EQUATION` on the same rows to 4e-8 to
1.1e-7 (structural; 5e-5 K thermal, print precision of the `.dat`), and its residual is 1e-15 or below on (a) and (b).
The tie is not: (a) and (b) have exact solutions that are linear, and all three runs miss them by the same amounts.
The misses fall by 1.415e-4 / 8.935e-5 = 1.58 (structural) and 3.72e-5 / 1.968e-5 = 1.89 (thermal) per halving of `s`
(the plan said about 1.6 and 1.85): first order or less, not round-off.

**Cause (a reading, not a run).** Not the elimination (residual 1e-15, and `*EQUATION` agrees to 4e-8). Not the meshes
(0 unprojected nodes, and the same miss from CalculiX's own projection in `*TIE`) and unlikely the closed form or
the boundary conditions (both a linear field with 3-2-1 points and a prescribed end face, which that field satisfies;
not re-derived by a run). It lies in the rows' formulation, which prototype and CalculiX share. A linear field satisfies
every row exactly, so it lies in the constrained space; but a pointwise (collocation) tie does not make it the
Galerkin solution. The slave nodes' consistent force from a uniform traction is lumped through `Nᵀ` onto the master
nodes, and that is not the master face's own consistent force, so the interface does not transmit a uniform stress
exactly (the node-to-surface patch-test failure on non-matching meshes of the contact literature; the "not
variationally consistent" row of `12-cad-healing.md`). Rows that join matching nodes (`N_i = 1`) have no such
mismatch: [#3059]'s pretension section hits its closed forms to 1e-14. The one probe that would confirm the reading
(a matching-mesh tie reproducing (a) to round-off, or the interface force mismatch printed) was not run; it needs a
probe change.

**What a tie can be held to.** Against `*EQUATION` on the same rows: `XCHECK_U_REL` (1e-5) and `XCHECK_T` (1e-3 K);
the measured 4e-8 and 5e-5 K are inside both. Against a closed form: not 1e-9. On this bar the miss is 1e-4
structural and 4e-5 thermal at 5 mm, and falls by about 1.6 to 1.9 per halving. Against CalculiX's `*TIE` or its own
change under one halving: the rows' own change under a halving (1.7e-3 on (c)'s mean) is larger than the prototype's
distance to either CalculiX run.

## O3: the pretensioned bar ([#3059])

The bar 10 x 10 x 100 mm, one Gmsh mesh at 5 mm cut at z = 50 with the cut plane's nodes duplicated; rows
`u_s = u_m + g n` per pair, `g` one extra retained dof. z = 0 and z = 100 held axially, 3-2-1 lateral points, F = 1000 N.

| Run | Tet10 | Tet4 |
| -- | -- | -- |
| prototype mean axial stress vs F/A | miss 5.4e-15 (residual 2.6e-14) | miss 4.0e-14 |
| prototype `g` vs −FL/(EA) = −5e-6 m | miss 7.1e-15 | miss 4.1e-14 |
| CalculiX `*EQUATION` (same rows, `g` a reference node) vs prototype, rel L2 u | 9.1e-8, `g` equal | 3.3e-8, `g` equal |
| CalculiX `*PRE-TENSION SECTION` vs prototype, rel L2 u | 19.8 / 19.6 | 18.3 / 18.0 |
| `*PRE-TENSION SECTION` reference node u vs \|g\| = 5e-3 mm | 3.56e-4 mm | 6.81e-4 mm |

- The generalized load on `g` is −F (energy U − F_g·g, so tension needs F_g = −F and `g` < 0).
- `*PRE-TENSION SECTION` runs but is about 20 times off on Gmsh tets (cause not found; one unverified guess is the
  manual's warning about a surface touching edges or vertices of elements that have no face in it). Without a
  normal on the card it printed a NaN normal and segfaulted (exit 11) on Tet4. Its minimal deck ([#3056]) gives
  −FL/(EA), so the card works on a structured bar (the `C3D8` bullet below) and not on this mesh: `*EQUATION` is the comparison here.
- The hex bar ([#3106] comment): `*PRE-TENSION SECTION` on a structured `C3D8` bar (2 x 2 x 20, 5 mm cells) is exact. Mean
  axial stress 1.000000000e7 Pa vs F/A, miss 0; opening +5.000000000e-6 m, magnitude miss 0 (the card reports tension
  as a positive opening). So the miss is specific to the tet bar (the card on tet elements, or the tet section surface); cause not found. R10's
  `*PRE-TENSION SECTION` reference cannot be used on tet meshes until the cause is known.

## O4: CalculiX's hex-to-tet tie against the all-Tet10 answer ([#3060])

Bar 10 x 10 x 100 mm: z < 50 a structured hex brick of cells of size `s`, z > 50 a Gmsh Tet10 block at `s`, tet side
slave, `*TIE`; `s` = 5 and 2.5 mm. All-Tet10 bars at 5, 2.5 and 1.25 mm. Structural: load (c) of the tie bar, mean `u_x`
of the free end. Thermal: 400 K at z = 0, `*FILM` 10 W/(m²·K) to 300 K on the tet block's four sides, mean T of
z = 100. The cantilever closed form q L⁴/(8EI) is 7.5e-3 mm.

| Field (mean over the z = 100 face) | all-Tet10 s = 5 / 2.5 / 1.25 mm | observed order | Richardson | hex-tet s = 5 / 2.5 | band (2 × change) | \|s=2.5 − Richardson\| |
| -- | -- | -- | -- | -- | -- | -- |
| structural u_x, mm, `C3D8` (judged) | 7.48534e-3 / 7.49866e-3 / 7.50668e-3 | 0.731 | 7.51885e-3 | 6.62010e-3 / 7.24930e-3 | 1.258e-3 | 2.695e-4, inside |
| structural u_x, mm, `C3D8I` (beside) | same |  |  | 7.45283e-3 / 7.48478e-3 | 6.389e-5 | 3.407e-5, inside |
| thermal T, K, `DC3D8`/`DC3D10` | 376.4346836 / 376.4346703 / 376.4346760 | NaN (steps 1.33e-5 K, −5.7e-6 K, below the 1e-4 K print step) | NaN | 376.4343880 / 376.4345045 | 2.329e-4 | NaN, printed outside |

**The band is non-asymptotic.** The item's own stop fired: the all-Tet10 observed order is outside [1, 4] in both fields
(0.731 structural; NaN thermal: the all-Tet10 steps, 1.33e-5 K and −5.7e-6 K, are below `ccx`'s 1e-4 K print step (`agent_docs/oracles/calculix.md`), so that order is print noise and none is read). R9's halving band, defined
through the Richardson value, is therefore meaningless, and the `inside` of the structural rows is not evidence. The
user recorded the run as it stands ([#3099], applied in [#3060]'s second comment). The plain comparisons, from the same
table:

| Comparison | Value |
| -- | -- |
| `C3D8I` hex-tet (s = 2.5) vs the finest all-Tet10 value (s = 1.25) | 7.48478e-3 vs 7.50668e-3: 0.29% low (within 0.3%) |
| `C3D8` hex-tet (s = 2.5) vs the finest all-Tet10 value | 7.24930e-3 vs 7.50668e-3: 3.43% low (locking) |
| thermal hex-tet (s = 2.5) vs the finest all-Tet10 value | 376.4345045 vs 376.4346760 K: 1.715e-4 K, within 3e-4 K: one to two print steps (1e-4 K, `agent_docs/oracles/calculix.md`), inside `XCHECK_T` (1e-3 K) |

The `C3D8` miss reads as locking (a full-integration brick in bending), which `C3D8I` removes; the tie's own error is
at most the 0.3% that `C3D8I` leaves. The order miss has a likely cause, not a tested one: the cantilever's clamped
end is a stress singularity (the clamped face with a Poisson contraction), so a mean displacement converges slowly in `s`
at order below 1 (0.731) however the interior is meshed. A cause that needs a probe change returns a CR; none was
raised.

## Plan [#3227] M2: the production numbers ([#3244])

The same bar through the production entries (`run_steady_on_mesh_tied`, `run_static_tied`, `run_thermal_tied`),
each test unignored and green. Test wall time is the whole file, debug profile, meshing included.

| Test | Measure | Value | Bound | Wall |
| -- | -- | -- | -- | -- |
| `rumi-thermal` `tied_bar_carries_a_linear_temperature` (Tet4) | relative L2 miss of T; reactions sum | 3.720e-5; 1.4e-13 W of 5 W | `TIE_COLLOCATION_REL` 2e-4; `MPC_ROUND_OFF_REL` | 0.23 s (3 tests) |
| `rumi-thermal` `tied_tet10_bar` | relative L2 miss of T | 2.690e-5 | 2e-4 |  |
| `rumi-thermal` `a_fixed_slave_names_both` | refusal | `slave node 110 of tie B:gmsh:5→A:gmsh:6 is also held by fixed face B:gmsh:5` |  |  |
| `rumi-structural` `tied_bar_carries_a_uniform_strain` | relative L2 miss of u | 1.415e-4 | 2e-4 | 0.39 s (5 tests) |
| `rumi-structural` `tied_thermal_feeds_tied_static` | relative L2 miss of free thermal expansion | 7.655e-5 | 2e-4 |  |
| `rumi-ccx` `equation_rows_match_thermal` (`*EQUATION` from `tie_rows`) | max abs dT, rumi vs CalculiX (505 Tet4 nodes) | 4.998e-5 K | `XCHECK_T` 1e-3 K | 3.54 s (3 tests) |
| `rumi-ccx` `equation_rows_match_structural` (`*EQUATION` from `tie_rows`) | relative L2 du: O1 uniform strain; load (c) | 4.004e-8; 5.737e-8 | `XCHECK_U_REL` 1e-5 |  |
| `rumi-ccx` `tie_card_within_the_halving` | free-end mean u_x gap, CalculiX `*TIE` vs rumi at s = 2.5 | 9.040e-9 mm | the halving 1.283e-5 mm |  |

The tie's `*SURFACE` cards use `S<face>` labels on tets (`F1`..`F4` is `*FILM`'s numbering); CalculiX accepted them and
the `*TIE` result matches rumi's to 9.0e-9 mm with block B at 0.6 s (1.8e-11 mm before), as row AR's `*TIE` did (1.1e-10 mm).

## Idealizations the spike chose, and what it left unrun

| Formulation | Status |
| -- | -- |
| Node-to-face tie by elimination (the finer side slave, shape functions of the solve's own face) | run (O2); first order or less on the patch test; K stays SPD |
| Elimination for the pretension section (a pair row with `g`) | run (O3); exact on the closed forms; matching nodes |
| CalculiX `*TIE` | run (O1, O2, O4); moves slave nodes by default (`ADJUST=NO` stops it) |
| Mortar, Lagrange or dual | paper only (`12-cad-healing.md`); not run |
| Penalty tie | paper only; not run (its stiffness is a tolerance with no physical value) |
| Lagrange multipliers in the solver | not run (indefinite K; faer's Cholesky does not apply, ADR-0016, ADR-0019) |
| rumi's own hex-to-tet tie (Hex8 as master or slave) | run in AX with the hex face as master (Quad4) and Tet10 or its corners as slave (below); a hex as slave not run |
| Curved or gapped interfaces, a projection search distance | AX ran one case: flat annuli with circular edges, and the reach in the master face's plane (`TIE_REACH`, below). A curved interface surface was not run; a gap normal to the face is refused ([#3474], ADR-0079) |
| Wedge6 at the interface, pyramids | not run tied (the triplet's wedges are on the lens axes, clear of the seats); the Cooke joins its lenses through pyramids with no tie (below) |
| `*PRE-TENSION SECTION` on a Gmsh bar | run; 20 times off, cause not found; exact on a `C3D8` bar, so the miss is specific to the tet bar (the card on tet elements, or the tet section surface) ([#3106] comment) |

## Plan [#3390] (row AX): hex lenses tied in the tet barrel ([#3409])

Last verified: 2026-12-26, MacMini2, CalculiX `ccx` 2.23. `fixtures/step/triplet.step`, the lenses Hex8 and Wedge6, the
barrel the all-Tet10 Gmsh run's, sizes `H` = 2 mm and `H/2`; the load case and the tests are
`crates/rumi-cli/tests/hex_lenses.rs` (the barrel side of each seat is the slave). The band numbers are printed by
`cargo test -p rumi-cli --test hex_lenses -- --nocapture`. The CalculiX gaps are printed only in part (the structural
matched ones); the others came from temporary prints in the same tests. The spike's numbers are on [#3399]; its tables
weight a tet face's mid-edge nodes as `crates/rumi-mesh-inhouse/tests/axi_band.rs` does, so its all-tet means differ
from these, which weight corners.

**Reach used.** `TIE_REACH` = 0.1 of the nearest master edge, in the face's plane (ADR-0088). The smallest circle tied on
has radius 5.5 mm, so at `H` = 2 mm the sagitta is `l/(8ρ)` = 0.046 of the edge.

**R9's band** (ADR-0086), tied at `H/2` against the all-tet value extrapolated. Mean temperature, K (`opt:1`, `opt:3` and
`opt:5` are held, and equal to round-off), and mean `u_z`, µm:

| Face | T off | T band | `u_z` off | `u_z` band |
| -- | -- | -- | -- | -- |
| `opt:0` | 0.697 | 5.119 | 0.0249 | 0.0694 |
| `opt:1` | held |  | 0.0142 | 0.0426 |
| `opt:2` | 1.469 | 6.964 | 0.0077 | 0.0803 |
| `opt:3` | held |  | 0.0076 | 0.0443 |
| `opt:4` | 0.868 | 5.387 | 0.0197 | 0.0856 |
| `opt:5` | held |  | 0.0136 | 0.0590 |

**Against CalculiX** on the same mesh and `*EQUATION` rows at `H`, `opt:` faces. "Own" is rumi's default rules,
"matched" is `Integration::Calculix` (CR [#3448]). Temperature: corner nodes, largest difference. Displacement:
relative L2 over each face's nodes.

| Face | T own (K) | T matched (K) | u own | u matched |
| -- | -- | -- | -- | -- |
| `opt:0` | 1.69e-4 | 4.98e-5 | 1.68e-2 | 4.2e-6 |
| `opt:1` | held |  | 1.21e-2 | 3.2e-6 |
| `opt:2` | 8.15e-2 | 4.95e-5 | 3.12e-2 | 5.1e-6 |
| `opt:3` | held |  | 2.96e-2 | 3.9e-6 |
| `opt:4` | 3.88e-3 | 4.96e-5 | 2.26e-2 | 3.9e-6 |
| `opt:5` | held |  | 1.87e-2 | 3.1e-6 |

The bounds are `XCHECK_T` 1e-3 K and `XCHECK_U_REL` 1e-5: own misses both, matched is inside both. The largest matched
displacement difference is 8.8e-9 mm; the largest own one 5.2e-5 mm.

**Why they differ** (`agent_docs/oracles/calculix.md`). `C3D6` has 2 integration points, rumi's `Wedge6` 6; `C3D8`
acts as if a hex had the mean of its eight temperature changes, rumi's `Hex8` takes the varying one. The wedge ring (198
of the 1046 `opt:` nodes) carries 100% of the squared temperature difference and 15% of the squared displacement
difference (own rules). So the temperature gap is the wedge rule's, and most of the displacement gap is the hexes':
the spike's controls, not rerun here, give 1.87e-2 with the wedge rule matched alone and 3.6e-6 with both.

## Plan [#3571] (row AY): the Cooke's lenses joined through pyramids ([#3592])

Last verified: 2026-12-31, MacMini2 (16 GB), CalculiX `ccx` 2.23, Gmsh 4.15.2. The healed Cooke, Lens 1 and Lens 3
Hex8 and Wedge6, the barrel Gmsh's Tet10 with one Pyramid5 per rim quad, sizes `H` = 1 mm and `H/2`. The lenses share
the barrel's rim nodes, so there is no tie; the only rows are the shared edges' (ADR-0106). The load case and the
tests (A1 to A5) are `crates/rumi-cli/tests/hex_cooke.rs`. The numbers in the tables are what
`cargo test -p rumi-cli --test hex_cooke <test> -- --exact --nocapture` prints, or follow from it.

**R9's band** (ADR-0086): joined at `H/2` against the all-tet value extrapolated (Richardson, order 2). "Off" is their
distance, which the band bounds. Mean temperature, K (A2; `opt:1` and `opt:5` are held, off 313.15 K by 5.7e-13 K):

| Face | joined `H` / `H/2` | all-tet `H` / `H/2` | extrapolated | off | band | off / band |
| -- | -- | -- | -- | -- | -- | -- |
| `opt:0` | 312.0304 / 312.0197 | 311.8758 / 311.9251 | 311.9416 | 0.0781 | 0.0988 | 0.79 |
| `opt:4` | 312.9209 / 312.8499 | 312.9525 / 312.8748 | 312.8489 | 0.0011 | 0.1555 | 0.007 |

Mean `u_z`, µm (A4):

| Face | joined `H` / `H/2` | all-tet `H` / `H/2` | extrapolated | off | band | off / band |
| -- | -- | -- | -- | -- | -- | -- |
| `opt:0` | 1.7994 / 1.7379 | 2.0101 / 1.8416 | 1.7855 | 0.0476 | 0.3370 | 0.14 |
| `opt:1` | 2.0645 / 2.0040 | 2.2765 / 2.1077 | 2.0514 | 0.0474 | 0.3377 | 0.14 |
| `opt:4` | 5.2803 / 5.0854 | 5.4683 / 5.1820 | 5.0865 | 0.0011 | 0.5727 | 0.002 |
| `opt:5` | 5.4782 / 5.2837 | 5.6696 / 5.3804 | 5.2840 | 0.0003 | 0.5785 | 0.0006 |

The narrowest margin is `opt:0`'s temperature. The displacement bands are wide because the all-tet run itself moves by
0.17 to 0.29 µm under the halving.

**Against CalculiX** on the same mesh at `H` with matched rules (CR [#3448]) and, for displacements, the same
`*EQUATION` rows (A3, A5):

| Face | largest T difference (K), corners | u, relative L2 | largest u difference (mm) |
| -- | -- | -- | -- |
| `opt:0` | 4.99e-5 | 6.8e-6 | 2.4e-8 |
| `opt:1` | 0 (held) | 5.8e-6 | 2.3e-8 |
| `opt:4` | 4.97e-5 | 3.3e-6 | 2.2e-8 |
| `opt:5` | 0 (held) | 3.2e-6 | 2.2e-8 |

The bounds are `XCHECK_T` 1e-3 K and `XCHECK_U_REL` 1e-5.

**Wall time**, each test run alone (test profile, other work on the Mac):

| Test | Wall |
| -- | -- |
| A1 `the_joined_cooke_passes_the_checkers_and_reproduces` | 12 s |
| A2 `thermal_is_within_r9s_band_of_the_all_tet_run` | 46 s |
| A3 `thermal_matches_calculix_on_the_same_mesh` | 9 s |
| A4 `structure_is_within_r9s_band_of_the_all_tet_run`, direct solve (before [#3688]) | 3955 s (66 min) |
| A4, iterative above `ITERATIVE_ABOVE` ([#3688]) | 615 s (10.2 min) |
| A5 `structure_matches_calculix_on_the_same_mesh` | 82 s |

With the direct solve (before [#3688]), A4 was almost all its two structural runs at `H/2`, about 27 min joined (339,669
nodes) and 37 min all-tet (354,229 nodes) by the run folders' file times; the test's peak resident set was 10.7 GB.
Not profiled.

Since [#3688] both runs are above `ITERATIVE_ABOVE` free unknowns, so they run by conjugate gradients
(`10-solver-options.md`). Measured on 2027-01-02 at 688a6c51 on a 16 GB Mac, A4 alone, the test program run directly
under `/usr/bin/time -l`: 615 s of clock time, 591 s of CPU time, peak resident set 8.0 GB, load average 2 to 7. Of
that, 2.9 min is the joined run at `H/2` and 5.2 min the all-tet one. The whole test file took 1401 s in the full gate,
with other work on the Mac.

**Gmsh's rules for quad rims** (plan [#3571]'s Ground truth, CR [#3613], `crates/rumi-mesh-gmsh/src/rims.py`; the
protocol is `agent_docs/oracles/gmsh.md`, Quad rims):

- Do not let Gmsh build the pyramids. Its own leave overlapping tets on the Cooke: 112 faces with both cells on one
  side at 1 mm, 348 at 0.5 mm, and every tet still has a positive volume, so a per-cell check sees nothing. The other
  settings tried still overlapped at 1 mm; the cause is not known. The driver builds one pyramid per quad and Gmsh
  meshes the tets against its four side triangles. The apex is half the quad's size out from the lens.
- Mesh the surfaces at order 1 (`generate(2)`), and set `Mesh.Renumber` to 0, so the node tags kept for the pyramids
  survive `generate(3)`.
- Remove the lens's volume and also its other faces: with only the volume removed, its faces stay in the mesh as
  triangles no cell owns. With the lens volumes left in the model, Gmsh fails (`Pyramid top vertex already classified on volume`).
- A rim face must have four edges, to be transfinite and recombined. HXT refuses quads.
- The row count decides the pyramids' shape. With Gmsh's own pyramids, 6 or 7 rows on a 1 mm rim at 0.5 mm folded
  them and 4 or 5 did not. The lens mesher passes two rows per `h` of rim height (2 at `H`, 4 at `H/2`).

## The joint's shank stress ([#3310])

`PRETENSION_SHANK_REL` (0.00493) bounds the miss of the joint's mean shank stress at the cut against `F / A`
(`F` 1000 N, `A` the cut's mesh area from `pretension.json`). The mean is each cut triangle's mean of its corners'
`sigma_Pa` in `bolt_head` (`export: regions`), area-weighted, normal to the cut. Measured on
`fixtures/step/bolt/bolted_joint.step` (shank radius 4 mm, cut at z = 5):

| Mesh size | Mean shank stress (Pa) | F / A (Pa) | Miss | Largest mount force component (N) |
| -- | -- | -- | -- | -- |
| s = 3.0 mm (fixture) | 1.98551e7 | 1.99041e7 | 0.002462 | within 1e-9 (asserted) |
| s / 2 = 1.5 mm | 1.98883e7 | 1.98951e7 | 0.000346 | within 1e-9 (asserted) |

The miss shrinks with the mesh (the mesh's cut area, not the nominal pi r^2, is `A`), and every mount force is
within `MPC_ROUND_OFF_REL * F` (1e-9 N). Command, with the Gmsh and CalculiX tools on `PATH`: set
`JOINT_SIZE_MM` in `crates/rumi-cli/tests/pretension.rs`, then
`cargo test -p rumi-cli --test pretension joint_shank_carries_f_over_a -- --nocapture` and read the
`shank stress` line (s / 2 takes about 130 s). The table's first measurement ([#3310]: misses 0.0811 and 0.0229, bound 0.163) summed the corner triangles of the cut, the inscribed 9-gon and 17-gon of the shank's circle (areas below pi r^2), so `A` was too small by a geometric amount and F / A too high; [#3347] integrates the Tet10 cut's curved edges (`cut_area`, a 3-point degree-2 rule on |J|) and the miss fell to the stress's own discretization error. The test asserts every mount force (`export.json`'s `reactions`, `kind` `mount`).

[#2980]: https://github.com/ELEOptics/rumi/issues/2980
[#3052]: https://github.com/ELEOptics/rumi/issues/3052
[#3056]: https://github.com/ELEOptics/rumi/issues/3056
[#3057]: https://github.com/ELEOptics/rumi/issues/3057
[#3058]: https://github.com/ELEOptics/rumi/issues/3058
[#3059]: https://github.com/ELEOptics/rumi/issues/3059
[#3060]: https://github.com/ELEOptics/rumi/issues/3060
[#3085]: https://github.com/ELEOptics/rumi/issues/3085
[#3091]: https://github.com/ELEOptics/rumi/issues/3091
[#3099]: https://github.com/ELEOptics/rumi/issues/3099
[#3106]: https://github.com/ELEOptics/rumi/issues/3106
[#3123]: https://github.com/ELEOptics/rumi/issues/3123
[#3227]: https://github.com/ELEOptics/rumi/issues/3227
[#3228]: https://github.com/ELEOptics/rumi/issues/3228
[#3244]: https://github.com/ELEOptics/rumi/issues/3244
[#3310]: https://github.com/ELEOptics/rumi/issues/3310
[#3347]: https://github.com/ELEOptics/rumi/issues/3347
[#3390]: https://github.com/ELEOptics/rumi/issues/3390
[#3399]: https://github.com/ELEOptics/rumi/issues/3399
[#3409]: https://github.com/ELEOptics/rumi/issues/3409
[#3448]: https://github.com/ELEOptics/rumi/issues/3448
[#3474]: https://github.com/ELEOptics/rumi/issues/3474
[#3571]: https://github.com/ELEOptics/rumi/issues/3571
[#3592]: https://github.com/ELEOptics/rumi/issues/3592
[#3613]: https://github.com/ELEOptics/rumi/issues/3613
[#3688]: https://github.com/ELEOptics/rumi/issues/3688
