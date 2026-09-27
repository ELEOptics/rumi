//! Test tolerances for rumi-fem (`agent_docs/testing/README.md`, Tolerances in tests).
//! Shared by several test targets (`tests/patch.rs`, the unit tests in `src/elastic.rs`); each uses a subset.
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

/// Element stress error, relative to the applied uniaxial stress E·ε. Roundoff only, as for
/// `DISPLACEMENT_REL`: σ is D·B·u with B of order 1/h, and u exact to roundoff.
pub const STRESS_REL: f64 = 1e-9;
