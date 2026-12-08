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
