//! Test tolerances for rumi-thermal (`agent_docs/testing/README.md`, Tolerances in tests).
//! Shared by several test targets (the unit tests in `src/lib.rs`, `tests/o1_bar_steady.rs`,
//! `tests/o2_rod_generation.rs`); each uses a subset.
#![allow(dead_code)]

/// Nodal temperature error, in K. A Tet4 Galerkin solve reproduces a linear field exactly (plan #4),
/// so only the direct solve's roundoff remains: about 1e-16 × cond(K) × 400 K, with cond(K) below 1e6 for
/// a 5 mm mesh of a 100 mm bar, is under 1e-7 K. 1e-6 K sits clear of that and far below the 1 K/mm gradient.
pub const TEMPERATURE_K: f64 = 1e-6;

/// Relative error of a reaction heat flow. Same argument as `TEMPERATURE_K`: roundoff only; a mm/m slip
/// in the heat-flow units is off by 1e3 or more.
pub const HEAT_FLOW_REL: f64 = 1e-6;

/// Relative L2 error, over the nodes, of the O2 rod's temperature rise against the parabola
/// q·z·(L − z)/(2k) (plan #25). Tet4 converges as O(h²) in L2 (Brenner and Scott, *The Mathematical Theory
/// of Finite Element Methods*, ch. 4–5); for a parabola the linear interpolant's relative L2 error is
/// exactly (h/L)² (on each element of length h the error is c·(z − a)(b − z), with RMS c·h²/√30, against
/// the parabola's RMS c·L²/√30). At the 5 mm mesh of the 100 mm bar that is 2.5e-3; a safety factor of 4
/// for the unstructured tets (edges longer than the nominal size, and the Galerkin constant) gives 1e-2.
pub const ROD_PROFILE_REL: f64 = 1e-2;
