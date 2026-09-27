//! Test tolerances for rumi-thermal (`agent_docs/testing/README.md`, Tolerances in tests).

/// Nodal temperature error, in K. A Tet4 Galerkin solve reproduces a linear field exactly (plan #4),
/// so only the direct solve's roundoff remains: about 1e-16 × cond(K) × 400 K, with cond(K) below 1e6 for
/// a 5 mm mesh of a 100 mm bar, is under 1e-7 K. 1e-6 K sits clear of that and far below the 1 K/mm gradient.
pub const TEMPERATURE_K: f64 = 1e-6;

/// Relative error of a reaction heat flow. Same argument as `TEMPERATURE_K`: roundoff only; a mm/m slip
/// in the heat-flow units is off by 1e3 or more.
pub const HEAT_FLOW_REL: f64 = 1e-6;
