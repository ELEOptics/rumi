//! Test tolerances for rumi-cli's `tests/parts.rs`, `tests/bonded_parts.rs`, `tests/r17_mirror.rs` and
//! `tests/heat_load.rs` (`agent_docs/testing/README.md`, Tolerances in tests).
//! oracle: closed-form round-off bounds: of a direct solve, of a point evaluated on a surface, and of a sum of
//! printed shortest-round-trip decimals (the justification on each constant below)
#![allow(dead_code)]

/// Nodal temperature error of the linear patch test on a spacer from parameters, in K. A Tet4 Galerkin solve
/// reproduces a linear field exactly when every boundary node holds it, and a Tet10 mid-edge node takes the mean
/// of its edge's two corners, which is the field at the node when the node has its corners' mean coordinate
/// along the gradient (it does: a mid-edge node moves onto a cylinder about `z` radially). Only the direct
/// solve's round-off remains, about 1e-16 x cond(K) x 400 K with cond(K) under 1e6 for a 1 mm mesh of a 2.5 mm
/// part: under 1e-7 K. 1e-6 K sits clear of that (the value of `tests/tools.rs`'s `PRISM_TEMPERATURE_K`), and
/// far below the 40 K/mm gradient, which a mid-edge node read at the wrong place misses by far more.
pub const PARTS_TEMPERATURE_K: f64 = 1e-6;

/// Distance of a Tet10 mid-edge node read back from a `mesh` run from the analytic surface it was put on, in mm.
/// The node is a point the surface or edge curve was evaluated at, off it by round-off only (about 1e-14 mm on
/// coordinates of 20 mm), and `mesh.vtk` writes each coordinate as the shortest decimal that reads back to the same
/// `f64`, so the round trip adds nothing. 1e-9 mm is `rumi-mesh-inhouse`'s `ON_SURFACE_MM` (`rumi-core`'s
/// `INVERT_POINT`), five decades above that and six below the sag a straight mid-edge node has on the triplet (an
/// edge of 1 mm on a radius of 60 mm is 2e-3 mm off its sphere).
pub const ON_SURFACE_MM: f64 = 1e-9;

/// Relative error of a reaction heat flow out of a `thermal_steady` run against the heat put in (`tests/heat_load.rs`).
/// The steady balance holds to the direct solve's round-off: the reactions are `K T − f` at the held nodes, and the
/// free rows of `K T − f` are zero to about 1e-16 × cond(K), with cond(K) under 1e6 for a 0.1 mm mesh of a 2 mm part.
/// 1e-6 is `rumi-thermal`'s `HEAT_FLOW_REL`, the same argument; a mm/m slip in the heat-flow units is off by 1e3 or more.
pub const HEAT_FLOW_REL: f64 = 1e-6;

/// Relative error of a sum of a heat-load document's printed values against the total it prints
/// (`tests/heat_load.rs`). Each value is printed as the shortest decimal that reads back to its `f64`, so a sum of a
/// dozen of them carries a few ulp (about 1e-15) of round-off, and the total was summed in another order. 1e-12 sits
/// clear of that and far below any real discrepancy: a value dropped or a cell volume wrong moves the sum by 1e-2 or
/// more of the total.
pub const DOCUMENT_SUM_REL: f64 = 1e-12;

/// Relative error of the exact integral of a heat-load document's trilinear `q` over a mesh of the grid's box against
/// the document's grid total (`tests/heat_load.rs`). Each tet is cut at the grid planes into pieces inside one cell,
/// each integrated by a rule exact for the cell's cubic, so the sum is the grid total up to round-off: about 1e-16 per
/// piece over some 1e5 pieces, about 1e-11 at worst, and the mesh's boundary nodes on the box's planes to round-off.
/// 1e-9 sits clear of that and far below a real fault: one 0.1 mm tet missing from the 2 mm³ slab moves it by 5e-5.
pub const EXACT_INTEGRAL_REL: f64 = 1e-9;

/// R9's band (roadmap R9) for `tests/hex_lenses.rs`: the factor on the larger of the tied run's own change under one
/// halving of its size and the all-tet run's own change under its last halving, dimensionless (ADR-0086, the user
/// 2026-12-19; `crates/rumi-mesh-inhouse/tests/tolerances.rs` has the same constant and the argument). The tied run is
/// off the extrapolated all-tet value by at most the sum of the two runs' errors, each about its own change under a
/// halving or less (order 1 or better), and that sum is at most twice the larger change.
pub const BAND_FACTOR: f64 = 2.0;

/// The order of the Richardson extrapolation of the all-tet value in `tests/hex_lenses.rs`, dimensionless: 2, the
/// order of a Tet10 field's nodal error in a smooth solution (`crates/rumi-mesh-inhouse/tests/axi_band.rs` extrapolates
/// the same way, `t2 + (t2 - t1) / 3`, which is `2^2 - 1`).
pub const RICHARDSON_ORDER: i32 = 2;
