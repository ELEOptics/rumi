//! Test tolerances for rumi-fem (`agent_docs/testing/README.md`, Tolerances in tests).
//! Shared by several test targets (`tests/patch.rs`, `tests/mms_thermal.rs`, `tests/mms_elastic.rs`,
//! and the crate's unit tests through one `mod tolerances` in `src/lib.rs`); each uses a subset.
#![allow(dead_code)]

/// Nodal temperature error, in K. Tet4 reproduces a linear field exactly, so only the direct solve's
/// roundoff remains: about 1e-16 × cond(K) × 100 K on a 27-node mesh with cond(K) below 1e2, i.e.
/// under 1e-12 K. 1e-9 K sits clear of that and far below the 10 K steps the test uses.
pub const TEMPERATURE_K: f64 = 1e-9;

/// Relative error of a reaction heat flow. Roundoff only, as for `TEMPERATURE_K`; a mm/m slip is off by 1e3.
pub const HEAT_FLOW_REL: f64 = 1e-9;

/// Nodal displacement error, relative to the largest displacement in the test. Tet4 reproduces a linear
/// displacement field exactly, so only roundoff remains: about 1e-16 × cond(K) on an 81-dof system with
/// cond(K) below 1e3 (ν = 0.33 is far from incompressible), i.e. under 1e-12. A mm/m slip is off by 1e3.
pub const DISPLACEMENT_REL: f64 = 1e-9;

/// Element stress error, relative to the test's reference stress (the applied uniaxial E·ε, the largest
/// |σ| of a prescribed strain, E·α·ΔT̄, or the applied s, τ or p of the closed forms). Roundoff only, as
/// for `DISPLACEMENT_REL`: σ is D·B·u with B of order 1/h, and u exact to roundoff.
pub const STRESS_REL: f64 = 1e-9;

/// Error of a force or of a sum of forces (a pressure's consistent nodal forces, a support's reaction),
/// relative to the test's reference force (p·A of the loaded face, or the weight Σ b·V). A consistent
/// pressure load is a sum of products of exact coordinates: round-off only, under 1e-13 over the few
/// hundred triangles of the unit tests. A reaction is K u − f with u exact to round-off on fields the
/// elements hold exactly (`DISPLACEMENT_REL`, `STRESS_REL`: 1e-16 × cond(K), under 1e-12). 1e-9 sits clear
/// of both; a lumped load, a lost face or a sign is off by a third or more, a mm/m slip by 1e3 or more.
/// Set before the first run (roadmap row `loads-by-face`).
pub const FORCE_REL: f64 = 1e-9;

/// Error of a strain against a closed form, relative to that strain (a table's integral of α dT read back
/// through `ExpansionCurve::strain`, row `materials-2`). The integral is a sum of trapezoids of the table's
/// own points, a handful of multiply-adds: round-off only, under 1e-15. 1e-9 is the level of
/// `DISPLACEMENT_REL` and `STRESS_REL`, which the solved strains beside it are held to; a secant coefficient
/// taken for the tangent one, or a missed piece of the table, is off by a tenth or more.
pub const STRAIN_REL: f64 = 1e-9;

/// Error of a component of a rotated second-order tensor against the rotation formulas written out, for
/// components of order one (`material.rs`'s unit test of Bond's matrix, row `materials-2`). Each
/// component is a sum of at most nine products of two direction cosines and a component: under 20
/// round-offs of 1.1e-16, so under 3e-15. 3e-12 sits a thousand times clear of that; a factor of two on a
/// shear term, the classic error of a 6 × 6 "rotation", is off by 0.1 or more.
pub const TENSOR_ROTATION_ABS: f64 = 3e-12;

/// Relative error of the helper's quadrature (`tests/common`) on a polynomial it integrates exactly. The
/// Duffy-collapsed 4×4×4 Gauss–Legendre rule is exact to degree 7 in each collapsed variable; the squared
/// error of a quadratic field against its linear interpolant has degree 4, which the collapse raises to at
/// most 6. Only roundoff remains: 64 terms of about 1e-16 each, so under 1e-14. 1e-12 sits clear of that.
pub const QUADRATURE_REL: f64 = 1e-12;

/// Lowest acceptable observed order of the L2 error of Tet4 conduction (O1) and elasticity (O3). Linear
/// elements with a source interpolated linearly per tet converge as O(h²) in L2 (Brenner and Scott, *The Mathematical Theory of
/// Finite Element Methods*, 3rd ed.: ch. 4 interpolation estimates, ch. 5 elliptic error estimates, the
/// L2 rate by the Aubin–Nitsche duality argument).
/// 1.8 leaves 10% for unstructured meshes whose h, taken from the tet count, is only proportional to the
/// true mesh size.
pub const L2_ORDER_MIN: f64 = 1.8;

/// Lowest acceptable observed order of the H1-seminorm error (O1): O(h) for linear elements (Brenner and
/// Scott, ch. 4–5, Céa's lemma with the interpolation estimate). 0.9 leaves the same 10% as `L2_ORDER_MIN`.
pub const H1_ORDER_MIN: f64 = 0.9;

/// Largest difference, in K, between the wall split with a joint of h = 1e8 W/(m²·K) and the bonded wall
/// (`tests/joint_wall.rs`, row `interface-layers`). The joint adds the resistance 1/h = 1e-8 m²·K/W to the
/// wall's 0.023, so the split solution sits within the joint's jump q/h = 4.3e-5 K (q = 100 K / 0.023) of the
/// bonded one. Round-off: h A over a pair (about 1e3 W/K) against a tet's k L (about 1e-2 W/K) raises
/// cond(K) by about 1e5, so about 1e-16 × 1e7 × 100 K = 1e-7 K. 1e-4 K is twice the jump; a joint that
/// conducted nothing, or a pair coupled to the wrong node, is off by tens of kelvin.
pub const JOINT_BONDED_K: f64 = 1e-4;

/// Relative difference allowed between the apparent compression modulus of a Tet10 solid disc held between
/// rigid plates and Gent and Lindley's `E_a' = 1 / (1 / (E (1 + 2 S²)) + 1 / K)` (`tests/bond.rs`, row
/// `interface-layers`), at S = 2 and ν = 0.499. Set before the first run, from three parts: the formula's own
/// approximation, whose `1 +` (the unconstrained part, 1/9 of E_a at S = 2) is the term it does not derive (the
/// `2 S²` is the thin-layer pressure solution), so of order 10 %; the form of the compressibility correction
/// (`1 / K` here; a `4 / (3K)` form would move E_a' by 1.7 % at this ν, from 8.5389e6 to 8.3955e6 Pa); and
/// the discretisation, mild Tet10
/// locking at K / E = 167, which the test reports at two sizes. 0.10 holds the first and leaves the others to
/// the refinement; a stiffness missing the shape factor (E alone) is off by 88 %, one without the
/// compressibility correction by 5 %, which this does not resolve.
pub const BOND_SOLID_REL: f64 = 0.10;
/// Error of a mass, a moment of inertia or a centre of mass read from the consistent mass matrix
/// (`inertia_force`), relative to the closed form (a centre of mass: to the box's side), and of the
/// matrix's symmetry `aᵀ M b − bᵀ M a` relative to `aᵀ M a`; also the floor a Cholesky pivot of the mass
/// matrix must clear, relative to its largest diagonal entry. Dimensionless. A rigid translation or
/// rotation is a linear field, which the elements hold exactly, and the Tet4 closed form and the Tet10
/// degree-5 rule integrate `N_a N_b` exactly, so only round-off remains: sums of a few thousand products
/// of order one, under 1e-13. 1e-10 sits three decades clear of that; a lumped or under-integrated
/// mass, or a lost factor in the Tet10 rule, moves a moment of inertia by 1e-3 or more, and a mm/m slip
/// moves a mass by 1e9. Set before the first run (roadmap row `modal`).
pub const MASS_REL: f64 = 1e-10;

/// Error of a free bar's axial frequency against `(n / 2L) √(E/ρ)`, relative (`tests/modes.rs`). The
/// closed form is exact for ν = 0; what remains is the mesh: a quadratic element of side h carries a
/// wave of wavenumber k with a relative frequency error of order `(k h)⁴ / 1440` in one dimension
/// (consistent mass, from above), which for the 5 mm cells of the 40 mm bar is 1.6e-5 for the first
/// axial mode (k h = 0.39) and 2.6e-4 for the second (k h = 0.79). 1e-3 leaves a factor of four for the
/// tetrahedra's own constant and is far below a wrong mass or stiffness: a lumped mass moves the second
/// mode by 1e-2, a mm/m slip by 3e4. Set before the first run (roadmap row `modal`).
pub const AXIAL_FREQUENCY_REL: f64 = 1e-3;

/// Error of the cantilever's first bending pair against Euler–Bernoulli, relative (`tests/modes.rs`):
/// a 10 × 10 × 200 mm bar, slenderness 20. The beam theory leaves out shear and rotary inertia, which
/// lower the frequency by about `½ (β r)² (1 + E / (κ G))` (Timoshenko's correction for a pinned beam,
/// used as the size of the cantilever's): with `β = 1.8751 / L`, `r² = h² / 12`, `κ = 5/6` and ν = 0.3
/// that is 1.5e-3. The clamp's restraint of the Poisson contraction and the Tet10 mesh (two cells
/// across, forty along) each add a few 1e-4 the other way. 5e-3 is three times the correction; a wrong
/// density or modulus moves the frequency by its square root, 5e-2 for 10%. Set before the first run.
pub const CANTILEVER_F1_REL: f64 = 5e-3;

/// Error of the first mode of a plate held over its lower face against the quarter-wave shear of an unbounded layer, relative
/// (`tests/modes.rs`): 20 × 20 × 1 mm. The plate's free rim lets its lowest mode shear with less stiffness than the layer. The rim's zone is
/// about a thickness wide on each side, a tenth of the plate, and a mode over the whole plate then loses at most about half of that, 5e-2.
/// One quadratic element through the thickness has a quarter wave about 1e-3 too high. A wave speed taken for pressure in place of shear is
/// 0.87 off, a half wave 1.0, and a wrong mode of the solve's (the next family, three quarters of a wave) 2.0.
pub const LAYER_SHEAR_REL: f64 = 5e-2;

/// As `CANTILEVER_F1_REL` for the second bending pair, `β = 4.6941 / L`: the same correction is 9.5e-3.
/// 2e-2 is twice that.
pub const CANTILEVER_F2_REL: f64 = 2e-2;

/// Error of the effective mass a cantilever's bending pair carries, as a fraction of the bar's mass,
/// against Euler–Bernoulli's `4 σ_n² / (β_n L)²` (0.6131, 0.1883) (`tests/modes.rs`). The shares move
/// with the shape, which shear changes by the order of the frequency corrections above (1.5e-3 and
/// 9.5e-3 of the share, so under 2e-3 of the mass), and the mass at the clamped nodes does not take
/// part (a quarter cell of forty, where the shape is zero to second order). 1e-2 of the mass is five
/// times that; a participation taken without the mass matrix (a plain sum of the shape) is off by
/// tens of percent.
pub const CANTILEVER_MASS_REL: f64 = 1e-2;

/// How far `φ_iᵀ M φ_j` may be from `δ_ij` (a modal mass of 1 kg), absolute and dimensionless
/// (`tests/modes.rs`). The Rayleigh–Ritz step makes the block M-orthonormal to the round-off of a
/// dense Cholesky and eigen-solve of a few tens of vectors, about 1e-13, and the test's own product
/// through `inertia_force` adds as much. 1e-9 is four decades above that; modes that are not
/// orthogonalised overlap by 1e-2 or more.
pub const MODE_M_ORTHO_REL: f64 = 1e-9;

/// How far `φ_iᵀ K φ_j` may be from `λ_i δ_ij`, relative to the larger of `λ_i`, `λ_j` and the first
/// elastic eigenvalue (`tests/modes.rs`). An off-diagonal entry is `φ_iᵀ (K φ_j − λ_j M φ_j)`, bounded
/// by the solve's residual tolerance (`rumi_core::tolerance::MODAL_RESIDUAL`, 1e-6) times a small factor
/// from the norms; the Ritz vectors diagonalise the projected stiffness to round-off, so the measured
/// values are far smaller. 1e-5 is a decade above the bound; shapes of the wrong eigenvalue are off by
/// order one.
pub const MODE_K_ORTHO_REL: f64 = 1e-5;

/// The least likeness (the cosine of the angle between nodal vectors, dimensionless) a computed mode
/// must have to the closed-form axial shape `(0, 0, cos(n π z / L))` to be taken as the free bar's n-th
/// axial mode (`tests/modes.rs`). An axial mode alone matches to 0.999 or better (its mesh error is in
/// the fourth order); on the test's Kuhn mesh, which is not symmetric across the bar, the first axial
/// mode sits 0.3% above the second bending pair and takes about 1.5% of its motion from it, a likeness
/// near 0.99. 0.9 admits that and no bending or torsion mode, whose likeness is under 0.6.
pub const AXIAL_SHAPE_MIN: f64 = 0.9;

/// Error of an RMS response to a base shake against its closed form, relative (`tests/base_shake.rs`:
/// Miles' equation, the two-oscillator Lyapunov covariance, a log-log spectrum's integral), with the
/// band's tails subtracted from the closed form to 1e-6 of each tail. What remains is the frequency
/// integral's quadrature (ADR-0066, Base shake): a 3-point Gauss–Legendre rule, exact to degree 5, on
/// intervals no wider than 2^(1/16) in ratio (where the integrand is a power law of `f`, a relative error
/// near 1e-12) and, about a resonance, no wider than π/64 in the angle θ of `f = f_n (1 + ζ tan θ)`, in
/// which the resonance peak is flat, and on the peak's skirts no wider than 2^(1/4) in the offset from
/// `f_n`, where the peak falls as a power law of the offset. (Corrected in review: the θ grid alone steps
/// over the skirts by factors of two, and before the skirt grid the error grew below ζ ≈ 1e-2, to 3.3e-5
/// at ζ = 1e-3.) Measured: about 4e-9 for ζ from 1e-4 to 0.2. 1e-6 is two decades above that; a lost factor of 2 or 2π, the sum of squares in place
/// of the complete combination, or a grid that misses the peak is off by 1e-2 or more. Set before the
/// first run (roadmap row `modal`).
pub const SHAKE_QUADRATURE_REL: f64 = 1e-6;

/// Error of a cantilever tip's RMS displacement under a base shake, the response truncated to the first
/// mode, against `4 σ₁ / (β₁ L)` times Miles' value at the computed frequency, relative
/// (`tests/base_shake.rs`). The tip value times the participation of the solid's first bending mode
/// differs from Euler–Bernoulli's by the shape's shear and rotary-inertia correction, of the order of
/// the frequency's, `½ (β r)² (1 + E / (κ G))` = 1.5e-3 for a 10 mm depth over 200 mm
/// (`CANTILEVER_F1_REL`), and the clamp's restraint of the Poisson contraction adds a few 1e-4 (the
/// effective-mass test measures the pair's share 1.7e-3 below the closed form on the 10 × 10 bar). The
/// quadrature is `SHAKE_QUADRATURE_REL`. 1e-2 is five times the sum; a participation taken without the
/// mass matrix, or a tip value of the wrong normalisation, is off by tens of percent. Set before the
/// first run (roadmap row `modal`). Named `CANTILEVER_TIP_REL` on the lane until main's Hex8 cantilever
/// (plan #2980) took that name.
pub const SHAKE_TIP_REL: f64 = 1e-2;

/// Relative error allowed against a hand value written out to a few significant digits (`tests/bond.rs`'s
/// Gent and Lindley helper, row `interface-layers`). The coarsest such value there is written to 7 significant
/// digits (8.538899e6), so its rounding is at most half a unit in the 7th digit: 5e-7 of a leading digit of 1,
/// 6e-8 of its 8.5. The helper itself is a few divisions, round-off only (1e-15). 1e-6 holds the rounding of any
/// value written to 7 digits or more; the wrong compressibility form (4 / (3K) for 1 / K) is off by 1.7e-2, a
/// shape factor taken as a / t by a factor of 3.6.
pub const HAND_VALUE_REL: f64 = 1e-6;

/// Difference between a layer pair's matrices (a joint's conductance, a bond's stiffness and expansion load)
/// computed with the pair listed one way and the other way round, relative to the largest entry
/// (`src/interface.rs`'s unit test, row `interface-layers`). The same 6-point sum taken in another order and
/// the normal from other tangents: each entry is a sum of six products of a few round-offs each, so under
/// 1e-15 of the largest. 1e-12 sits clear of that; a normal taken from the triangle's winding instead of a's
/// tet flips the expansion load, off by twice the largest load.
pub const LAYER_MATRIX_REL: f64 = 1e-12;
/// Roundoff of an element stiffness K = ∫BᵀDB dV, relative to max|K|: the asymmetry K[i][j] − K[j][i]
/// and the residual K·q of a rigid-body mode q (unit norm). Both are sums of a few dozen products of
/// order max|K|, each good to about 1e-16, amplified by the geometry's condition (distorted hexahedron
/// and wedge, cond(J) below 1e1), so under 1e-13. 1e-9 sits clear of that and far below the O(1) relative entries a wrong B or a missing
/// mode produces.
pub const STIFFNESS_REL: f64 = 1e-9;

/// Cholesky pivot threshold of K + s Σ q qᵀ, relative to s, the largest diagonal of K. A rank test,
/// not a roundoff bound: with the six rigid modes lifted by s, every pivot of an element with a null
/// space of exactly six is the stiffness of a deformation mode, at least about 1e-3 s for the aspect
/// ratios the tests use, while a seventh zero-energy mode leaves a pivot of roundoff size, about 1e-16 s.
/// 1e-8 lies between the two by five orders on the roundoff side and five on the stiffness side.
pub const PIVOT_REL: f64 = 1e-8;

/// Relative error of the incompatible-mode Hex8 cantilever's mean tip u_x against Euler–Bernoulli
/// wL⁴/(8EI) (plan #2980, O4). ν = 0 and L/h = 20, so the shear deflection the beam theory leaves out is
/// of order 0.2% of the bending one (Timoshenko and Gere, *Mechanics of
/// Materials*); the discretisation of 2 elements through the thickness adds well under 1% on top, since
/// the modes represent pure bending exactly. Full integration locks to a ratio of about 0.89, i.e. 11%
/// off, so 2e-2 separates a working fix from locking by a factor of five.
pub const CANTILEVER_TIP_REL: f64 = 2e-2;

/// Difference of a frequency of a light part in one mesh with a heavy one from the same part's alone, relative (`tests/light_parts.rs`). Rounding
/// moves the lowest eigenvalues of these bars, 1e-11 of their scale at the least, by up to 1e-5 of themselves, their frequencies by half of
/// that. 2e-5 is four times it, and far below a wrong mode, which is off by percents.
pub const LIGHT_PART_HZ_REL: f64 = 2e-5;

/// The share of other parts in a finished mode shape, as a fraction of its size (`tests/light_parts.rs`). A mode whose residual is `r` holds a
/// neighbor `g` away, relative to its eigenvalue, by about `r / g`: with 1e-5 through the inverse and bars 1% apart in length, 4% in
/// eigenvalue, 2.5e-4. 1e-3 is four times that; the unfinished shapes that this is to catch are off by 5e-2 or more.
pub const FINISHED_SHAPE: f64 = 1e-3;

/// The same share for modes that the solve goes on to work on after their own scales let them pass: 1e-4 (dimensionless, absolute), 30 times what is
/// left of them then and a twelfth of what is left without that.
pub const BETTER_SHAPE: f64 = 1e-4;

/// The same share for bars 0.001% apart in length, 4e-5 in eigenvalue, which a residual of 1e-6 tells apart to 2.5e-2 only: 4e-3 (dimensionless,
/// absolute), 3 times what the solve leaves and a third of what it leaves with ten times the residual.
pub const CLOSE_SHAPE: f64 = 4e-3;
