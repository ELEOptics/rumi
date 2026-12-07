//! Test tolerances for rumi-thermal (`agent_docs/testing/README.md`, Tolerances in tests).
//! Shared by several test targets (the unit tests in `src/lib.rs`, `tests/o1_bar_steady.rs`,
//! `tests/o2_rod_generation.rs`, `tests/two_slab.rs`, `tests/sphere_convection.rs`,
//! `tests/convective_flow.rs`, `tests/face_loads.rs`, `tests/source_field.rs`,
//! `tests/curved_faces.rs`, `tests/conductivity_tensor.rs`); each uses a subset.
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

/// Relative L2 error, over the nodes, of the slab's source-driven rise against
/// q0/(k a²)·[(1 − e^{−a z}) − (z/L)(1 − e^{−a L})] (R14, row `loads-by-face`, `tests/source_field.rs`:
/// the 100 mm bar at a 5 mm Tet4 mesh, a = 30 /m so a L = 3, the source given on a grid 2.5 mm apart in
/// z). Three sources, each O(h²), in the style of `ROD_PROFILE_REL`:
/// - Tet4: the rise's second derivative is (q0/k) e^{−a z}, whose RMS over the bar is
///   (q0/k)·√((1 − e^{−2aL})/(2aL)) = 0.408 q0/k; the linear interpolant's error on an element of length h
///   has RMS |u″| h²/(2√30), so 0.0372 (q0/k) h² over the bar, against the rise's RMS
///   0.2294 q0/(k a²) (the bracket's RMS at a L = 3, by quadrature): 0.162 (a h)² = 3.7e-3 at a h = 0.15.
/// - The solver takes the source at the nodes and interpolates it linearly in each tet: a convex
///   e^{−a z} is then overestimated by its second derivative times h²/12 on average, (a h)²/12 = 1.9e-3
///   of the source, and the rise is linear in the source.
/// - The grid: trilinear interpolation between planes 2.5 mm apart overestimates the same way,
///   (a·2.5 mm)²/12 = 4.7e-4.
///
/// Together 6.0e-3; the safety factor of 4 of `ROD_PROFILE_REL` for the unstructured tets gives 2.5e-2.
/// A grid one plane off in z (a frame error) moves the source by a·2.5 mm = 7.5e-2; a uniform source of
/// the same total is off by 0.3 or more; a mm/m slip in the grid's spacing by far more. Set before the
/// first run.
pub const SLAB_SOURCE_PROFILE_REL: f64 = 2.5e-2;

/// Relative L2 error, over the nodes, of the disc's rise T − T0 against q (a² − r²)/(4k) (row
/// `loads-by-face`, `tests/curved_faces.rs`: the mirror blank of `fixtures/mirror/`, a = 100 mm, its rim
/// held at T0 by face name, a uniform source, Tet4 at 5 mm). Two sources, both O(h²):
/// - Tet4: the rise is a paraboloid c (a² − r²). On a triangle of edge h the linear interpolant of c r²
///   misses by at most c h²/3 (at the centroid of an equilateral one, a circumradius h/√3 from its
///   corners), against the rise's RMS over the disc, c a²/√3: at most 0.58 (h/a)² = 1.4e-3 at h/a = 0.05.
/// - Faceting: the rim's nodes are on the cylinder and held at T0, and a chord of length h lies inside it
///   by its sagitta h²/(8a), where the closed form's rise is 2 c a · h²/(8a) = c h²/4, not zero: (h/a)²/4
///   of c a², 6e-4, on the rim layer only.
///
/// Together 2.0e-3; a safety factor of 4 for the unstructured tets, as `ROD_PROFILE_REL`, gives 8e-3,
/// rounded to 1e-2. A rim face left unfixed, a plane taken for the rim or a mm/m slip is off by 0.1 or
/// more. Set before the first run.
pub const DISC_PROFILE_REL: f64 = 1e-2;

/// Relative error of the sphere's uniform rise T − T∞ under a power P and a film h on its one face against
/// P/(h·4πR²) (row `loads-by-face`, `tests/curved_faces.rs`: R = 10 mm at a 1 mm mesh). The run spreads P
/// over the mesh's faceted area, so the film balances it exactly on that area and the rise differs from
/// the closed form by the faceting's area deficit alone: up to 2 × the sagitta h²/(6R) over R,
/// h²/(3R²) = 3.3e-3 (`SPHERE_PROFILE_REL`'s faceting term), 7.5e-3 with edges up to 1.5× the nominal size.
/// 1.5e-2 is twice that. A flux taken for a power (off by the area, 1e-3 m²) or a mm/m slip is off by
/// decades. Set before the first run.
pub const SPHERE_AREA_REL: f64 = 1.5e-2;
