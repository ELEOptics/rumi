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
