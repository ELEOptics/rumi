//! The kinematic level (ADR-0061; roadmap R15, E6-11): rigid parts on seats, bores and retainers,
//! given by value.
//!
//! - [`assembly`]: each part's motion under temperature and gravity within its clearances, the
//!   reactions with any seat in tension, the clearances that closed and those that interfere
//!   ([`solve`]).
//! - [`margins`]: the closed forms a mount's survival is judged by, as pure functions: a shrink fit's
//!   pressure and stress, a seat's contact stress, the preload's change with temperature, a bond's
//!   stress, and the margin of a stress against an allowable.
//!
//! The crate depends on `rumi-core` only, links no solver, and names no part by what it is for: a
//! part is a part and a surface is a seat surface (ADR-0014). It is a library: it writes no run
//! directory and has no tool yet.

pub mod assembly;
mod linalg;
pub mod margins;

pub use assembly::{
    Assembly, Circle, FreeMotion, Interference, Joint, JointKind, LoadCase, Motion, Part, Preload,
    Reaction, SeatSurface, Solution, bore, ring_seat, ring_seat_toward, solve,
};
