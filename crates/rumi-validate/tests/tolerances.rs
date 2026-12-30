//! Test tolerances for rumi-validate (`agent_docs/testing/README.md`, Tolerances in tests).
//! oracle: closed-form arccos round-off bound (the justification on `ANGLE_RAD` below)
#![allow(dead_code)]

/// Dihedral angle error, in rad. A dihedral is the arccos of a dot product of unit face normals, computed
/// from node coordinates of order 1: round-off in the dot product is a few 1e-16, and arccos amplifies it by
/// 1/sin(angle), which is at most 1.3 for the angles tested (54.7°, 70.5°, 90°). 1e-12 rad sits four decades
/// clear of that and eleven below the 0.1 rad that separates the tested angles from their neighbours.
pub const ANGLE_RAD: f64 = 1e-12;

/// Aspect-ratio error, dimensionless. The normalised radius ratio 3·r_in/R_circ of a regular tet is 1 in
/// closed form; from node coordinates of order 1 the volume, face areas and circumcentre carry round-off of a
/// few 1e-16, so 1e-12 sits four decades clear of it. A wrong formula (a missing factor, edge ratio for radius
/// ratio) misses 1 by 1e-1 or more.
pub const ASPECT_REL: f64 = 1e-12;
