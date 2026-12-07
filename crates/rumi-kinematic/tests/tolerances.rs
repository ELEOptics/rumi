//! Test tolerances for rumi-kinematic (`agent_docs/testing/README.md`, Tolerances in tests).
//! Used by `spacer_growth.rs`, `rolling.rs`, `mount_321.rs`, `seat_tension.rs` and `limits.rs`.
//!
//! oracle: closed-form the round-off of the closed forms the tests compare with (each constant's comment)
#![allow(dead_code)]

/// Relative error of a quantity against its closed form written a second way in the test. The crate's
/// systems have at most 12 unknowns scaled to order one, so the elimination loses about
/// n * cond * eps = 12 * 1e2 * 2.2e-16 = 3e-13, and a margin formula a few ulps. 1e-10 is more than two
/// decades above that; a missing term (one part's growth, a lever arm) or a mm-for-m slip is off by
/// 1e-1 or by a factor of 1e3 or more.
pub const CLOSED_FORM_REL: f64 = 1e-10;

/// A length the closed form says is zero, in mm (a point that does not move, a gap that stays shut, a
/// free motion left where it was). Round-off of the solve on the largest displacement these tests
/// produce (0.1 mm * 3e-13 = 3e-14 mm); 1e-10 mm is three decades above it and six below the smallest
/// displacement the tests assert (1e-4 mm).
pub const ZERO_MM: f64 = 1e-10;

/// An angle the closed form says is zero, in rad (a spin no load drives). The largest rotation these
/// tests produce is 5e-4 rad, its round-off 1e-16 rad; 1e-12 rad is four decades above it and eight
/// below that rotation.
pub const ZERO_RAD: f64 = 1e-12;
