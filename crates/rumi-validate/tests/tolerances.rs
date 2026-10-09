//! Test tolerances for rumi-validate (`agent_docs/testing/README.md`, Tolerances in tests).
//! oracle: closed-form arccos round-off bound (the justification on `ANGLE_RAD` below)
#![allow(dead_code)]

/// Dihedral angle error, in rad. A dihedral is the arccos of a dot product of unit face normals, computed
/// from node coordinates of order 1: round-off in the dot product is a few 1e-16, and arccos amplifies it by
/// 1/sin(angle), which is at most 1.3 for the angles tested (54.7°, 70.5°, 90°). 1e-12 rad sits four decades
/// clear of that and eleven below the 0.1 rad that separates the tested angles from their neighbours.
pub const ANGLE_RAD: f64 = 1e-12;
