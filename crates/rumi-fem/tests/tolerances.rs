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
