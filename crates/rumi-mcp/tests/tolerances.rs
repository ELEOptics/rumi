//! Test tolerances for rumi-mcp's `tests/parts.rs` (`agent_docs/testing/README.md`, Tolerances in tests).
//! oracle: closed-form round-off bound of a direct solve (the justification on the constant below)
#![allow(dead_code)]

/// Nodal temperature error of the linear patch test on a spacer from parameters, in K. A Tet4 Galerkin solve
/// reproduces a linear field exactly when every boundary node holds it, and a Tet10 mid-edge node takes the mean
/// of its edge's two corners, which is the field at the node when the node has its corners' mean coordinate
/// along the gradient (it does: a mid-edge node moves onto a cylinder about `z` radially). Only the direct
/// solve's round-off remains, about 1e-16 x cond(K) x 400 K with cond(K) under 1e6 for a 1 mm mesh of a 2.5 mm
/// part: under 1e-7 K. 1e-6 K sits clear of that (the value of `tests/tools.rs`'s `PRISM_TEMPERATURE_K`), and
/// far below the 40 K/mm gradient, which a mid-edge node read at the wrong place misses by far more.
pub const PARTS_TEMPERATURE_K: f64 = 1e-6;
