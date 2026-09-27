//! Test tolerances for rumi-structural (`agent_docs/testing/README.md`, Tolerances in tests).

/// Nodal displacement error, in mm. A Tet4 solve reproduces the linear free-expansion field exactly
/// (plan #4, O2), so only the direct solve's roundoff remains: about 1e-16 × cond(K) × 0.25 mm (above the largest
/// u in O2), with cond(K) below 1e6 for a 5 mm mesh of a 100 mm bar, is under 1e-10 mm. 1e-8 mm sits
/// clear of that and more than four decades below the smallest nonzero u a node 1 mm off a roller plane gets.
pub const DISPLACEMENT_MM: f64 = 1e-8;
