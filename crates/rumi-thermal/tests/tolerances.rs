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

/// Nodal temperature error of the O1 series wall (plan #60, `tests/two_slab.rs`), in K. Tet4 reproduces the
/// piecewise-linear solution exactly, since the interface z = 30 mm is a mesh face (one conformal mesh), so
/// only the direct solve's roundoff remains. The 200:1 conductivity contrast multiplies cond(K) by up to 200:
/// 2.2e-16 × (1e6 × 200) × 320 K ≈ 1.4e-5 K at most; 1e-4 K sits clear of that and far below the metal's
/// 0.15 K rise, which a single-conductivity or swapped-conductivity solve misses by more than 0.1 K.
pub const SERIES_WALL_TEMPERATURE_K: f64 = 1e-4;

/// Relative error of an O1 series-wall end reaction. Roundoff only, as `SERIES_WALL_TEMPERATURE_K`: a
/// `SERIES_WALL_TEMPERATURE_K` slip on the metal nodes next to z = 0, through stiffness entries of about
/// k·A_node/h = 200 W/(m·K) × 2.5e-5 m² / 5e-3 m = 1 W/K, is about 1e-4 W against the 0.099 W heat flow,
/// so 1e-3. A mm/m slip is off by 1e3; the metal's resistance alone (no glass) gives 67 W.
pub const SERIES_WALL_HEAT_FLOW_REL: f64 = 1e-3;
