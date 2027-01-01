# ADR-0066: Modes and the base-shake response: an in-house eigen-solver on faer, a consistent mass

Status: accepted (2026-12-08, by the user)
Date: 2026-12-07

Roadmap row `modal` (R16; backlog E6-12). Builds on ADR-0006 and ADR-0016 (in-house FEM on faer), ADR-0019
(supports by elimination), ADR-0024 (Tet10), ADR-0009 (typed boundaries), ADR-0010 (provenance), ADR-0018 and
ADR-0062 (the field export). Numbered 0066 because 0063 to 0065 and 0067 are taken or reserved.

## Context

R16 asks for a part's natural frequencies and mode shapes, and for the RMS motion of each tagged face
when the part's supports are shaken with a given acceleration spectrum. Its oracles are fixed: the
closed-form frequencies of a cantilever and of a free bar and Miles' equation for one mode under a flat
spectrum; CalculiX `*FREQUENCY` on the same mesh; and the property that the modes are orthogonal in the
mass matrix. Until this row `rumi-fem` had a stiffness matrix and a static solve only: no mass matrix and
no eigen-solver. The roadmap row leaves a new dependency to the user; the decision here is to need none.

## Decision

### Mass matrix

The mass is the **consistent** mass, `M_ab = ∫ ρ N_a N_b dV` per displacement component (the three
components do not couple), with one density per tet, as the stiffness takes its material
(`rumi_core::Density`, kg/m³, one per region at the run level). Coordinates are in m inside `rumi-fem`, as
for the stiffness, so M is in kg and frequencies come out in Hz with no hidden factor.

- **Tet4**: closed form, `ρ V / 20 · (1 + δ_ab)`.
- **Tet10**: the 14-point rule of degree 5 with positive weights (Walkington 2000; in barycentric
  coordinates the four permutations of `(a, a, a, 1 − 3a)` for `a = 0.31088591926330061` with weight
  `0.11268792571801585 V` and for `a = 0.092735250310891226` with weight `0.073493043116361950 V`, and the
  six permutations of `(b, b, ½ − b, ½ − b)` for `b = 0.045503704125649649` with weight
  `0.042546020777081466 V`). `N_a N_b` has degree 4, so on a straight-sided tet (constant Jacobian) the
  rule is exact. On a curved tet the Jacobian determinant is a cubic in the natural coordinates and the
  integrand has degree 7: the rule is exact for the part of the determinant that is constant or linear,
  and its error is in the determinant's quadratic and cubic parts, second order in the offset of a
  mid-edge node from its chord's midpoint over the edge length. The element's total mass, `Σ_ab M_ab = ρ ∫ det J`, has degree 3 and is exact on a curved tet too. The constants are checked by a test that
  integrates every monomial to degree 5 against `a! b! c! / (a + b + c + 3)!`.

The scalar kernel `∫ N_a N_b dV` (unit density) is its own crate-private function for each element, so
that the capacity matrix of row AS (transient conduction, `∫ ρ c_p N_a N_b dV`) is the same kernel times
`ρ c_p`.

Public surface: `rumi_fem::inertia_force(mesh, density, acceleration) -> Vec<[Force; 3]>`, the consistent
nodal forces `M a` of a nodal acceleration field. It is the typed form of "multiply by M": a unit
acceleration along an axis sums to the body's mass, and `a = α × r` gives the moment of inertia, which is
how the tests read the matrix.

**CalculiX integrates the mass with its stiffness's rule, not exactly** (measured with the pinned 2.23
binary, 2026-12-07; `rumi-ccx/tests/modal.rs`): its printed total effective mass on a held column is,
to seven digits, `r_fᵀ M_ff r_f` with a one-point (centroid) mass for `C3D4`, `ρ V / 16` in every entry,
and with the four-point degree-2 rule for `C3D10`, not the closed form or the 14-point rule. Both
under-integrate (`N_a N_b` has degree 2 and 4), so CalculiX's frequencies are not rumi's on the same
mesh: on the two-slab column at 5 mm rumi's run is lower by up to 6.1e-5 (Tet10) and 5.5e-2 (Tet4,
a torsion mode). rumi keeps the exact consistent mass for its run (it is the Galerkin mass, its
frequencies bound the continuum's from above with the stiffness, and its Tet10 corner masses are not
negative as row-sum lumping's are). `rumi_fem::solve_modes_with(.., MassQuadrature::StiffnessRule)`
builds CalculiX's mass instead, so the cross-check compares like with like (it agrees within 2.5e-7);
it is for that comparison only, and no request selects it. The cross-check asserts the fact it rests on:
CalculiX's printed total effective mass is rumi's `r_fᵀ M_ff r_f` with that rule within 1.6e-7 and is
9.1e-4 (Tet10) and 3.3e-3 (Tet4) from the exact mass's; and it bounds rumi's run against CalculiX on Tet10
by half the rules' mass difference rounded up, 5e-4 (`rumi-ccx/tests/tolerances.rs`).

### Supports

A modal run takes the supports a static run takes (rollers and mounts, ADR-0019). Only **which**
components are held matters: each held component is removed from K and from M (its row and column), which
leaves both symmetric, M positive definite and K positive semi-definite. A mount with a non-zero value is
refused (`mount`): a prescribed displacement is a static preload, and this run has no stress stiffening.
Shapes are zero at held components.

### Eigen-solver

*Amended by ADR-0105 (2026-12-30): when an eigenvalue has settled (step 4), a wider search after 20 iterations (step 3), and what the
error of a solve that did not converge says.*

*Amended by ADR-0107 (2026-12-31): the caller may give another residual than `MODAL_RESIDUAL` (step 4).*

*Amended by ADR-0108 (2026-12-31): free motions come from the geometry, and a light part is judged by its own scale (steps 2 to 4, Rigid-body modes).*

The lowest `n` modes of `K φ = λ M φ` on the free components are found by **shift-and-invert subspace
iteration with a Rayleigh–Ritz step**, on faer alone (its sparse Cholesky, ADR-0016, and its dense
self-adjoint eigen-solver, already used for principal stresses):

1. Assemble `K` and `M` (lower triangles) and factor `K + μ M = L Lᵀ` once.
2. Start from a block `X` of `q = min(n + 8, free components)` vectors.
3. Each iteration: `Y = (K + μ M)⁻¹ M X`; make `Y` M-orthonormal by Gram–Schmidt in the M inner product
   with one re-orthogonalisation, a column that keeps less than 1/√2 of its M-norm through the second
   pass (Parlett's "twice is enough") being replaced by the next vector of the seed stream (found in
   review: with only a per-column scaling, a block that reaches the top of the spectrum, a free body
   asked for most of its modes, made `B` singular to round-off, since shift-and-invert shrinks the top
   modes' components below the round-off of the bottom ones'); form the `q × q`
   matrices `A = Yᵀ K Y` and `B = Yᵀ M Y` with the actual `K` and `M` products (not `Yᵀ M X`, which would
   carry the solve's backward error into the Ritz values); factor `B = G Gᵀ` (dense Cholesky), solve
   `G⁻¹ A G⁻ᵀ w = λ w` with faer's dense self-adjoint eigen-solver, and take `X ← Y G⁻ᵀ W`. The new `X` is
   M-orthonormal by construction every iteration, which is what keeps the block from collapsing onto the
   lowest mode, and its columns are the Ritz vectors with Ritz values `λ` of the unshifted pencil, so no
   `θ − μ` cancellation enters a small eigenvalue.
4. Stop when, for each of the first `n` columns, the Ritz value moved by at most
   `rumi_core::tolerance::MODAL_EIGENVALUE` of `|λ|` since the last iteration (a rigid-body mode, whose
   value is round-off at or below `MODAL_RIGID` of `tr(K) / tr(M)`, is exempt) and the residual
   `‖K φ − λ M φ‖₂ / max(‖K φ‖₂, μ ‖M φ‖₂)` is at most `MODAL_RESIDUAL`. For an elastic mode the
   denominator is `‖K φ‖`; for a rigid-body mode `K φ` is zero and the shifted scale `μ ‖M φ‖` stands in.
   No convergence in `MODAL_MAX_ITERATIONS` is an error naming the
   residual, never a silent result.

**The shift.** `μ = √ε · tr(K) / tr(M)`, ε the `f64` machine epsilon. `tr(K) / tr(M)` is a mean of the
diagonal Rayleigh quotients `K_ii / M_ii`, each of which lies inside the spectrum, near its top (a single
node moving alone): it is the scale round-off is proportional to. `√ε` of it makes `K + μ M` positive
definite for a free body (whose K has six zero eigenvalues) with a condition number of about `1 / √ε`, so
the factorization keeps about half of double precision in the worst direction, and it is small enough
not to slow the iteration: mode `i` converges at the rate `(λ_i + μ) / (λ_{q+1} + μ)`, which is the
unshifted rate unless `λ_i < μ`, that is unless the mode is more than seven decades below the mesh's own
top frequency. Then the iteration is slower, not wrong.

**The count.** At most `rumi_core::tolerance::MODAL_MAX_MODES` (100) modes per solve, refused before
anything is assembled (added in review: nothing bounded the count but the free components, and the
block's memory grows with it, about 48 bytes per free component and vector).

**The guard.** Eight vectors beyond the wanted `n` (Bathe's `q = min(2n, n + 8)` without its `2n` branch,
which for a small `n` leaves a degenerate pair or a cluster without a guard).

**The starting block.** Every entry from one fixed-seed SplitMix64 stream, uniform in (−1, 1), so a run
repeats to the bit on one build. A random block has a component along every mode; a structured one
(polynomial fields, unit vectors) can be exactly orthogonal to a mode of a symmetric part and then never
finds it.

**Normalisation.** A shape is dimensionless and scaled to a modal mass of 1 kg, `φ_iᵀ M φ_j = δ_ij` kg
(M-orthonormal in SI), with the sign that makes its largest component positive. Then the participation
factor along an axis, `Γ_i = φ_iᵀ M r / (1 kg)` with `r` the unit translation along it (over all
components, held ones included, so that the mass coupled to a moving support is counted), is
dimensionless, and the effective mass `Γ_i² · 1 kg` is in kg.

*Amended by ADR-0105 (2026-12-30): the scale is the mode's own, never more modes read 0 Hz than the supports leave rigid-body motions,
and a frequency too low to tell from rounding is refused.*

**Rigid-body modes.** A mode is reported at exactly 0 Hz when its eigenvalue is at most `ε^¾ · tr(K) / tr(M)`: the geometric mean of the round-off level of a Ritz value (`ε` times that scale) and the shift
(`√ε` times it), four decades from each. The threshold is against the scale round-off is proportional
to, not against the first elastic mode: a threshold relative to the first elastic mode needs that mode
identified first, which is this same question, and it reads a real mode far below the next one (a part
on a soft mount) as rigid. A frequency is `√max(λ, 0) / 2π`, so a round-off negative never becomes NaN.

The solver is `rumi_fem::solve_modes(mesh, material, density, held, count) -> Modes`. Isotropic materials
only in this row; a general material (ADR-0065) enters the stiffness alone, through the element
stiffness the static solve already builds.

### Base shake

The supports move together along a direction `d` with an acceleration whose one-sided power spectral
density `S(f)` is given in (m/s²)²/Hz: a flat level over a band, or a table of frequency against PSD
(straight lines on log-log axes between points, as vibration specifications are drawn; nothing outside
the table). Damping is modal, one ratio ζ for every mode. The library's `BaseShake::damping` is always given; the
`modal` tool's request defaults it to 0.05 (Q = 10), the usual assumption when nothing is measured, so a
request without it names the run of one with 0.05.

The response is the **relative** motion `z = u − d u_b` by modal superposition (the mode-displacement
method): with M-orthonormal modes, `z = Σ_i φ_i q_i`, `q̈_i + 2 ζ ω_i q̇_i + ω_i² q_i = −Γ_i ü_b`, so
`H_i(f) = −Γ_i / ((2π)² (f_i² − f² + 2 i ζ f_i f))` with `Γ_i = Σ_c d_c Γ_ic`. The mean square of any
linear combination `a = Σ_i c_i q_i` is `cᵀ C c` with `C_ij = ∫ Re(H_i H_j*) S df`. That is
`∫ |Σ_i c_i H_i|² S df` exactly: the **cross terms between modes are kept** (the complete combination),
never the sum of squares of the modes.

`C` is integrated once on a frequency grid that is the union of the band's ends and the table's points,
a geometric grid of 16 points per octave, and for each mode a grid about its resonance,
`f_i (1 + ζ tan θ_k)` for 64 equal steps of θ across (−π/2, π/2) (the substitution that makes a
resonance peak flat), and its skirts `f_i (1 ± ζ 2^(k/4))` from `ζ` until their spacing passes the
geometric grid's, with a 3-point Gauss–Legendre rule on every interval. The skirts are needed: the θ grid
ends at `±20 ζ f_i` and steps over the peak's outer parts by factors of two in offset, and the geometric
grid's steps are fixed in `f`, so without them a light damping was missed (−4.1e-6 of Miles' RMS at
ζ = 3e-3, −3.3e-5 at 1e-3, −2.1e-3 at 1e-4; found in review). With them the error against the closed
form of one oscillator under white noise is about 4e-9 for ζ from 1e-4 to 0.2 (measured in
`rumi-fem/tests/base_shake.rs`).

Output per tagged face: each node's RMS relative displacement (three components) and the RMS of the
face's mean displacement (three components; the mean is over the face's area: a third of each triangle's
area at each corner on a Tet4 mesh, and at each mid-edge node on a Tet10 mesh, where that is the rule
exact for the quadratic field). The mean is not derivable from the nodes' RMS values, which carry no
phase.

A base shake is refused when a mode is rigid-body (nothing carries the body, and the relative motion of
a zero-frequency mode has no bound). Only the computed modes respond: the caller chooses `n` to cover
the band, and `modes.json` gives the effective mass each mode carries per direction to judge it by.

**Miles' equation**, the oracle. For one oscillator under white noise `W`, `σ_z² = W / (2π) · ∫₀^∞ dω / ((ω_n² − ω²)² + (2 ζ ω_n ω)²) = W / (8 ζ ω_n³)`, which with `ζ = 1 / (2Q)` is
`σ_z = √(π/2 · f_n Q W) / (2π f_n)²`: the brief's form, and exact for the relative displacement over an
infinite band. The RMS absolute acceleration is `√(π/2 · f_n Q W · (1 + 4 ζ²))`; Miles' form drops the
`4 ζ²`, the lightly damped limit.

### The run and its files

`rumi_structural::run_modal(mesh_run, &ModalInput, runs_root)` (and `run_modal_on_mesh` for a mesh the
caller opened), a `rumi-jobs` run of tool `rumi-modal` whose upstream is the mesh run. In
`rumi-structural`, as a module of its own, not a new crate: the supports are that crate's (`Mount`,
`constraints`), and a new workspace member changes `Cargo.toml` and `Cargo.lock` for no new boundary.
It writes:

- `modes.json`: `total_mass_kg`, `rigid_modes`, and per mode `frequency_Hz`, `participation` and
  `effective_mass_kg` (each `[x, y, z]`), and `effective_mass_fraction` (cumulative, per direction);
  with a base shake, the `base_shake` record below.
- `fields.json`: per boundary tag `nodes` (mid-edge nodes included), `xyz_mm`, `mode_shapes` and, with a
  base shake, `u_rms_mm` and `u_mean_rms_mm`.
- `export.json`: ADR-0018's file with the keys below.

### What it adds to the export

`version` stays 1 and nothing existing changes: a version 1 reader (`rumi_mesh::FieldExport`) and the
extended reader (`FullExport`, ADR-0062) both read a modal run's file. The new wire type is
`rumi_mesh::ModalExport`, its schema `crates/rumi-mesh/schema/export-modal.schema.json`, its writer
`rumi_mesh::write_export_modal`. A modal run's faces carry `nodes` and `xyz_mm` and no `T_K` or `u_mm`.

New top-level keys:

| Key | Type | Meaning |
| -- | -- | -- |
| `modes` | array of `{"frequency_Hz", "participation": [x, y, z], "effective_mass_kg": [x, y, z]}` | the modes, ascending in frequency; a rigid-body mode has `frequency_Hz` 0 |
| `base_shake` | `{"direction": [x, y, z], "damping_ratio", "band_Hz": [from, to], "input_rms_m_s2"}` | the shake the RMS values answer: the unit direction, ζ, the spectrum's band and the RMS of the base acceleration over it; absent without a base shake |

New keys of a face, index for index with its `nodes`:

| Key | Type | Meaning |
| -- | -- | -- |
| `mode_shapes` | array, per mode, of an array of `[x, y, z]` | each mode's shape at each node, dimensionless, scaled to a modal mass of 1 kg |
| `u_rms_mm` | array of `[x, y, z]` | each node's RMS displacement relative to the base, mm; with a base shake |
| `u_mean_rms_mm` | `[x, y, z]` | the RMS of the face's area-mean displacement relative to the base, mm; with a base shake |

`nodes` are the mesh's node ids, as every run's `nodal.json` numbers them (a modal run writes no
`nodal.json`).

## Alternatives

- **A Lanczos eigen-solver crate** (an ARPACK binding, or a Rust port): ARPACK is BSD but Fortran, a
  build dependency of the kind ADR-0016 avoids; the Rust eigen crates on faer or nalgebra are young and
  single-maintainer. Lanczos needs fewer solves per mode than subspace iteration, which matters for
  hundreds of modes, not for the ten to thirty a mount study asks for. Revisit with that need.
- **A dense eigen-solve of the whole system**: exact and one call, but `O(N³)` time and `N²` memory; a
  10⁴-component model is already 800 MB. Used here only for the `q × q` projected problem.
- **Lumped mass**: diagonal, so `K + μ M` costs nothing more and explicit dynamics become possible, but
  it is not what the reference (CalculiX) uses, its frequencies converge from below or from neither
  side, and for Tet10 the row-sum lumping gives zero or negative corner masses. Consistent mass gives
  frequencies that converge from above, which is a test.
- **Mode-acceleration recovery** (adding the static response of the truncated modes): more accurate for a
  band below the first omitted mode, and it needs a static solve per direction. Not taken: the outputs
  are displacements dominated by the resonant modes in the band, the caller sees the effective mass
  covered, and the residual term can be added later without changing the files.
- **Dropping the cross terms** (the square root of the sum of squares): wrong by tens of percent for two
  close modes (the test has two modes 5% apart at ζ = 0.02, where the cross term is 40% of the variance
  of one of them).
- **A threshold for rigid-body modes relative to the first elastic mode**: see Rigid-body modes.
- **A new crate `rumi-modal`**: see The run and its files.

## Consequences

- No new dependency. `rumi-core` gains two units, `Frequency` (Hz) and `AccelerationPsd` ((m/s²)²/Hz): a
  Core change, and `CONVENTIONS.md`'s unit table wants the two rows.
- The cost is one sparse Cholesky of the static solve's size plus, per iteration, `q` solves and `2q`
  sparse products; the factorization dominates on the meshes of the tests.
- `rumi-ccx` gains `*FREQUENCY` (written from the CalculiX manual's keyword description), a real
  `*DENSITY` per region and a reader of `job.dat`'s eigenvalue table (an additive amendment to the
  CalculiX oracle protocol, amended with this row); the cross-check compares frequencies on one mesh
  with CalculiX's mass rule (Mass matrix) and prints the exact mass's difference.
- The export contract gains the keys above (the other session's contract: listed for it).
- A general material in a modal run needs only the stiffness assembly to take the general element
  stiffness (`rumi_fem`'s `general` module builds it); the mass, the solver and the response do not
  change.
- Hexahedra and wedges (row AP) need their own mass kernels; transient conduction (row AS) reuses the
  scalar kernel; an MPC tie (row AU) changes the elimination step, not the solver.
- Revisit when a run needs hundreds of modes (Lanczos), residual flexibility (mode acceleration), damping
  per mode or per material, or a response quantity other than relative displacement (acceleration,
  stress).
