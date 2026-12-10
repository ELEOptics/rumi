//! Test tolerances for rumi-mesh-inhouse (`agent_docs/testing/README.md`, Tolerances in tests).
//! Shared by `tests/parts.rs`, `tests/tet10.rs` and, by `#[path]`, the unit tests of `src/tet10.rs`.
//! oracle: closed-form round-off bounds (the justification on each constant below)
#![allow(dead_code)]

/// Relative error of a Tet10's Jacobian determinant against the closed form of an affine tet (6 V),
/// dimensionless. The determinant is a sum of 27 products of coordinates of order 1 and shape-function
/// gradients of order 1 to 3, each rounded to about 1e-16, so the sum is within a few 1e-15; 1e-12 sits three
/// decades clear of that, and a wrong shape-function gradient changes the determinant by 1e-1 or more.
pub const DET_J_REL: f64 = 1e-12;

/// Distance of a mid-edge node from the analytic surface or circle it was put on, in mm. The node is a point
/// the surface or the curve was evaluated at (`Surface::invert` or Newton on the edge curve gives the
/// parameters), so it is off the surface by the evaluation's round-off only: about 1e-14 mm on coordinates of
/// 100 mm, 1.8e-15 mm measured on a lens of 2 mm. 1e-9 mm is `rumi-core`'s `INVERT_POINT`, five decades above
/// that, and six below the smallest sag a straight mid-edge node has on these parts (an edge of 1 mm on a
/// radius of 100 mm is 1.25e-3 mm off the surface).
pub const ON_SURFACE_MM: f64 = 1e-9;

/// Volume of a mesh of straight tets against the sum of the same tets' Tet10 integral when no mid-edge node
/// has left its midpoint, relative. Both are sums of the same determinants up to rounding, about 1e-16 per
/// tet and 1e-13 over 1e4 tets; 1e-10 sits clear of that.
pub const VOLUME_SUM_REL: f64 = 1e-10;

/// The factor on `rumi_core::tolerance::MESH_CHORD` in the bound on a boundary tag's triangle area against the
/// closed-form area of its face, dimensionless: `|mesh - exact| <= AREA_CHORD_FACTOR * chord * (P + A / R)`, `P`
/// the length of the face's circular edges, `A` its area and `R` its radius of curvature (no `A / R` term on a
/// plane). To first order the bound is 1 times that: a chord of sag `s` cuts a sliver of area `2 / 3 * s * l`
/// off a planar face (under `s * l` for a chord of length `l`), and a facet whose corners are on a cylinder of
/// radius `R` and whose sag is `s` is tilted from the surface by at most `sqrt(2 s / R)`, which shortens its
/// area by at most `s / R` of itself. 2 covers the second-order terms; a face tagged with a neighbour's
/// triangles is off by a whole face, thousands of times this.
pub const AREA_CHORD_FACTOR: f64 = 2.0;

/// Difference between a mid-edge node's distances from its edge's two corners, in mm. Zero for a midpoint and
/// for the nearest point of a circle, a cylinder or a sphere to the midpoint of one of its chords. The face's
/// nearest point comes from `Surface::invert`, whose step is converged within `INVERT_POINT` (1e-9 mm) along
/// the surface, and a node moved by that much along its edge is nearer one corner and further from the other
/// by it: 2e-9 mm (1.7e-9 mm measured on the lens at 0.5 mm). 1e-8 mm is five times that, and seven decades
/// under the 0.1 mm or more of a mid-edge node put on a neighbouring node.
pub const MID_EQUIDISTANT_MM: f64 = 1e-8;

/// Difference between the distances of a mid-edge node on a B-rep edge's curve (a boundary edge between two faces)
/// from its edge's two corners, in mm. `nearest_on_curve` (`src/tet10.rs`) keeps the Newton iterate nearest the
/// chord's midpoint by distance, and near the arc's midpoint that distance is flat: a node `d` along the arc from it
/// is `s + d^2 / (2 s)` away, `s` the chord's sag (at most `MESH_CHORD`, 0.01 mm), so a distance known to its
/// round-off `e` (about 1e-14 mm on coordinates up to 100 mm) places the node only within `sqrt(2 s e)`, 1.4e-8 mm,
/// and moves it twice that nearer one corner: 2.8e-8 mm. Measured 1.7e-8 mm on the rim circle (radius 12.43 mm) of
/// a capped disc on a barrel's seat at 1 mm, 1.0e-8 mm on the circles of a retainer on a spacer. 1e-7 mm sits above that bound and six decades under the 0.1 mm or
/// more of a mid-edge node put on a neighbouring node. `MID_EQUIDISTANT_MM` holds the nodes on faces and at
/// midpoints.
pub const MID_ON_CURVE_EQUIDISTANT_MM: f64 = 1e-7;
