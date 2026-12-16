# ADR-0079: Linear multi-point constraints by elimination

Status: accepted 2026-12-10 (decided by the user at plan #3052's M2 demo, [#3122]). Numbered ADR-0060 until [#3123] and ADR-0075 until [#3228]; renumbered because two accepted files carried 0075 ([#3125]).
Date: 2026-12-09

Plan: [#3052], milestone M2, outcome O5. Extends ADR-0019 (mounts by elimination of global components) and revisits its
consequence "No multi-point constraints". Builds on ADR-0016 (faer Cholesky, CalculiX oracle), ADR-0024 (conduction on
Tet4 corners), ADR-0058 and ADR-0059 (hex cells). Superseding ADR-0019's consequence is the user's decision: they
accepted it as written on [#3122]. The numbers are in
`agent_docs/knowledge/15-mpc-ties-and-pretension.md`; each cites an issue comment.

## Context

R9 (hex lenses tied to a tet barrel) and R10 (bolt pretension) need multi-point constraints (MPCs): a tie between two
meshes that do not share nodes, and a pair of coincident nodes that may open by a gap `g` carrying a force F. rumi has
none; ADR-0019 eliminates single global components only, and rejected Lagrange multipliers (K becomes indefinite and
faer's sparse Cholesky no longer applies) and penalties (a stiffness that is a tolerance with no physical value).
The user's "one MPC row serves both" (2026-12-05) proposes linear MPCs by master-slave elimination. Rows AU (the solver
code) and AV (the bolted joint) wait on this decision.

## Decision

A constraint row is `u_s = Σ c_i u_i + c_g g + b`: a slave dof `u_s` (one displacement component, or a temperature) is a
linear combination of retained dofs `u_i`, an optional extra retained dof `g` with its own generalized force, and a
constant `b`. The solver eliminates slave dofs in the assembly scatter (`u = T u_r + u₀`), forming `K_r = TᵀKT` and
`f_r = Tᵀ(f − K u₀)` from each element's lower triangle, so K_r stays symmetric positive definite and `sp_cholesky` is
unchanged. Slave values are recovered from `T` after the solve. A slave that is also fixed, a slave of two rows, or a
slave that is another row's master is refused naming both rows.

- Tie: node-to-face. Each slave node (the finer side) is projected onto the master side's boundary faces; the face
  containing it gives `u_s = Σ N_i(ξ) u_i` with the shape functions of the face the solve uses (structural Tet10: the
  6-node quadratic triangle; thermal: the 3-node triangle, since conduction solves Tet10 as Tet4). Slave nodes are not
  moved; the point-in-triangle test goes through `rumi-predicates` (`orient3d` with an apex above a planar interface;
  AU needs an in-plane predicate or the same trick).
- Pretension section: the bar's nodes on the cut plane are duplicated; rows `u_s = u_m + g n` per pair (all three
  components, `n` the cut's unit normal), `g` one extra retained dof per section. The generalized load on `g` is −F
  (energy U − F_g·g), so tension F needs F_g = −F and gives `g` < 0.

## Alternatives

- Lagrange multipliers: exact on any row and give reactions, but K is indefinite and faer's Cholesky no longer applies
  (ADR-0016, ADR-0019). The course reviewer's reading, which the numbers do not contradict: Lagrange multipliers on the
  same node-to-face rows would give the same displacement, since elimination and multipliers solve the same
  constraints, so they would not remove the tie's miss below.
- Mortar ties (Lagrange or dual multipliers, paper only in `12-cad-healing.md`): the weak (integral) equality of the
  two traces, which passes the patch test the node-to-face tie fails (below). A dual basis condenses to
  `u_s = D⁻¹ M u_m`, again an elimination with K_r SPD, so mortar is a different row builder under this same Decision, not
  a different solver. Not run.
- Penalty tie: no new unknowns and K stays SPD, but the stiffness is a tolerance with no physical value (`CLAUDE.md`)
  and it ill-conditions K. Not run.
- A prescribed `g` (a displacement) for the pretension section: needs the bolt's stiffness to set it and is not how a
  bolt is specified (a force).

## Consequences

- AU builds one reduced scatter shared by the structural and thermal solves, and adds the solver entry points taking
  rows and extra retained dofs, a typed refusal for a doubly constrained node (the spike reused `Error::Singular`),
  and `*EQUATION` and `*TIE` in `rumi-ccx` with the oracle protocol (`agent_docs/oracles/calculix.md`, Core).
- A tie is not held to a closed form to 1e-9. On the spike's tied bar a uniform strain and a linear temperature (exact
  linear fields) miss their closed forms by 1.4e-4 / 8.9e-5 (structural, 5 and 2.5 mm) and 3.7e-5 / 2.0e-5 (thermal),
  falling by about 1.6 and 1.9 per halving, while the elimination matches `*EQUATION` on the same rows to 4e-8. AU's
  tie tests hold the solve to `XCHECK_U_REL` and `XCHECK_T` against `*EQUATION` and to its own change under a halving
  against `*TIE`; a closed form on a matching-node row (the pretension section) holds to round-off (1e-14).
- AV's bolt is the pretension section's rows with `g` and F_g = −F; the sign is part of its contract. R10's
  `*PRE-TENSION SECTION` reference cannot be used on tet meshes until the cause of the miss is known: the card is exact
  on a structured `C3D8` bar ([#3106] comment), so the miss is specific to the tet bar (the card on tet elements, or the tet section surface); cause not found.
- Not variationally consistent on non-matching meshes: the tie is collocation at slave nodes, so the interface does not
  transmit even a uniform stress exactly. If R9's band needs better, the answer is a mortar row builder, which keeps
  this Decision's solver.
- Ruled out here: Lagrange multipliers in the solver, penalty ties, moving slave nodes, a projection search distance (a
  new tolerance), curved or gapped interfaces (AX's lens faces).
- Revisit when a tie must hold a closed form tighter than the tie's own convergence, when a constraint is not linear
  (contact), or when mortar rows are needed.

## Verdict

From plan [#3052]'s runs on MacMini2, `BASE` `1860c35`, `ccx` 2.23. Tables are in
`agent_docs/knowledge/15-mpc-ties-and-pretension.md`.

| Question | Answer | Where |
| -- | -- | -- |
| Does the pinned `ccx` take the cards? | Yes: `*EQUATION` (structural and dof 11), `*TIE` between `C3D10` faces, `C3D8` to `C3D10` (brick z-max face `S2`) and in heat transfer, `*PRE-TENSION SECTION`; `*TIE` moves slave nodes by default (`ADJUST=NO` stops it) | [#3056] comment |
| Does the elimination reproduce the hand-solved springs? | Yes, 7.6e-16 relative (tie row and gap row); no-row cases equal the merged solves exactly; the patch deletes no line | [#3057] comment |
| Does it reproduce CalculiX on a tie, same rows? | Yes: vs `*EQUATION` 4.0e-8 to 5.7e-8 (4.05e-8 on (a) at 2.5 mm), vs `*TIE` up to 1.13e-7 (structural); 5e-5 K thermal, both inside `XCHECK_U_REL` 1e-5 and `XCHECK_T` 1e-3 K | [#3058] comment |
| Does the tie reproduce a closed form? | No, and not by a solver error: (a) misses by 1.4e-4 / 8.9e-5, (b) by 3.7e-5 / 2.0e-5 (max 9.3e-2 K / 7.9e-2 K), residuals 1e-15 to 1e-14, and `*EQUATION` and `*TIE` miss by the same amounts; ratios per halving about 1.6 (structural) and 1.9 (thermal) | [#3058] comment, [#3091] |
| Cause of that miss | The rows' collocation, not the elimination, meshes (0 unprojected slaves) or the solve; the argument is in the note and is a reading, not a run: it needs a probe change to confirm (a matching-mesh tie, or the interface force mismatch printed) and no CR was raised | knowledge note, O2 |
| Does the pretension section reproduce the closed form? | Yes: stress vs F/A 5.4e-15 (Tet10), `g` vs −FL/(EA) 7.1e-15; `*EQUATION` agrees to 9.1e-8 and `g` equal | [#3059] comment |
| Does `*PRE-TENSION SECTION` agree? | On Gmsh tets no: about 20 times off (relative L2 19.8); cause not found; exact on a structured `C3D8` bar, so the miss is specific to the tet bar (the card on tet elements, or the tet section surface); `*EQUATION` is the comparison. On a structured `C3D8` bar yes: mean axial stress 1.000000000e7 Pa vs F/A, miss 0; opening +5.000000000e-6 m, magnitude miss 0 (the card reports tension as a positive opening) | [#3059] comment, [#3106] comment |
| Is CalculiX's hex-to-tet tie inside R9's band? | Not decidable: the band is non-asymptotic (all-Tet10 observed order 0.731 structural, NaN thermal, its steps below the 1e-4 K print resolution; both outside [1, 4]), so "inside" means nothing | [#3060] comment, [#3099] |
| Plain comparison, hex-tet vs the finest all-Tet10 value | `C3D8I` 0.29% low (within 0.3%); `C3D8` 3.43% low (locking); thermal gap 1.7e-4 K, one to two print steps, inside `XCHECK_T` | [#3060] comment, `agent_docs/oracles/calculix.md` |

Go for elimination: it reproduces CalculiX where both solve the same rows, keeps K SPD, and costs no solver change. The
tie's own error is the finding: node-to-face collocation is first order or less against a linear closed form, which no
elimination, Lagrange or penalty on the same rows removes, and which AU's tests must not hold to 1e-9.

Go (the user, 2026-12-10, on [#3122], at the M2 demo of plan [#3052]). The Decision stands as built: elimination, the
node-to-face collocation tie, and pretension by an extra retained gap dof `g`. The kill row continues: the prototype's
miss is against `*PRE-TENSION SECTION` on tets only, so R10's tet reference stays `*EQUATION` until that card's miss is
explained. Rejected at the same demo: a mortar tie, Lagrange multipliers, and pyramids at the interface.

[#3052]: https://github.com/ELEOptics/rumi/issues/3052
[#3056]: https://github.com/ELEOptics/rumi/issues/3056
[#3057]: https://github.com/ELEOptics/rumi/issues/3057
[#3058]: https://github.com/ELEOptics/rumi/issues/3058
[#3059]: https://github.com/ELEOptics/rumi/issues/3059
[#3060]: https://github.com/ELEOptics/rumi/issues/3060
[#3091]: https://github.com/ELEOptics/rumi/issues/3091
[#3099]: https://github.com/ELEOptics/rumi/issues/3099
[#3106]: https://github.com/ELEOptics/rumi/issues/3106
[#3122]: https://github.com/ELEOptics/rumi/issues/3122
[#3123]: https://github.com/ELEOptics/rumi/issues/3123
[#3125]: https://github.com/ELEOptics/rumi/issues/3125
[#3228]: https://github.com/ELEOptics/rumi/issues/3228
