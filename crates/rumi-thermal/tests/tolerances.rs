//! Test tolerances for rumi-thermal (`agent_docs/testing/README.md`, Tolerances in tests).
//! Shared by several test targets (the unit tests in `src/lib.rs`, `tests/o1_bar_steady.rs`,
//! `tests/o2_rod_generation.rs`, `tests/two_slab.rs`, `tests/sphere_convection.rs`,
//! `tests/convective_flow.rs`); each uses a subset.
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

/// Relative L2 error, over the nodes, of the O3 sphere's rise T − T∞ against the closed form
/// q·R/(3h) + q·(R² − r²)/(6k) (plan #133, `tests/sphere_convection.rs`), at a 1 mm mesh of the R = 10 mm
/// sphere. Two sources, both O(h²):
/// - Tet4: the field is a constant plus a parabola in r; as for `ROD_PROFILE_REL`, the linear interpolant's
///   relative L2 error of a parabola over its length scale R is (h/R)² = 1e-2, and the parabola's part
///   (1.67 K of rise at the centre) is at most half the total rise (3.33 K to 5.00 K), so 5e-3.
/// - Faceting: the boundary triangles lie inside the sphere by up to their sagitta, h²/(6R) for an
///   equilateral triangle of edge h, so the convective area and the generating volume shrink by up to
///   2·h²/(6R²) and 3·h²/(6R²); the surface term q·V/(h·A) moves by about h²/(6R²) ≈ 1.7e-3.
///
/// Together 6.7e-3; a safety factor of about 3 for the unstructured tets (edges up to 1.5× the nominal size
/// square to 2.25×) gives 2e-2. A mm/m slip in h moves the surface term 3.33 K by 1e3 or more.
pub const SPHERE_PROFILE_REL: f64 = 2e-2;

/// Relative error of the O3 sphere's convective heat flow against −q·(4/3)πR³. The consistent Galerkin
/// assembly keeps the energy balance Σ reactions = −q·V_mesh to round-off, so only the faceted mesh's volume
/// deficit remains: up to 3 × the sagitta h²/(6R) over R, h²/(2R²) = 5e-3 at h = 1 mm and R = 10 mm, and
/// 1.1e-2 with edges up to 1.5× the nominal size; 2e-2 sits clear of that. A mm/m slip is off by 1e3 or more.
pub const SPHERE_OUTFLOW_REL: f64 = 2e-2;
