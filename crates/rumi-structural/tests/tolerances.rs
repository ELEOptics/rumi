//! Test tolerances for rumi-structural (`agent_docs/testing/README.md`, Tolerances in tests).
//! Shared by several test targets (`tests/o2_free_expansion.rs`, `tests/o4_gravity_column.rs`,
//! `tests/bimaterial_column.rs`, `tests/bimaterial_stress.rs`, `tests/kinematic_mount.rs`,
//! `tests/face_mounts.rs`, `tests/nodal_stress.rs`, `tests/triplet_run.rs`, `tests/cantilever.rs`,
//! `tests/constrained_bar.rs`, `tests/mirror_under_load.rs`, `tests/export_fields.rs`,
//! `tests/window_pressure.rs`, `tests/column_loads.rs`, `tests/disc_compression.rs`,
//! `tests/general_material.rs`) and, by `#[path]`, by
//! `crates/rumi-cli/tests/mirror_fixture.rs`, `crates/rumi-cli/tests/export_fixture.rs`,
//! `crates/rumi-cli/tests/disc_fixture.rs` (with their `replay/mod.rs`) and `crates/rumi-cli/tests/getting_started.rs`; each uses a subset.
#![allow(dead_code)]

/// Nodal displacement error, in mm. A Tet4 solve reproduces the linear free-expansion field exactly
/// (plan #4, O2), so only the direct solve's roundoff remains: about 1e-16 × cond(K) × 0.25 mm (above the largest
/// u in O2), with cond(K) below 1e6 for a 5 mm mesh of a 100 mm bar, is under 1e-10 mm. 1e-8 mm sits
/// clear of that and more than four decades below the smallest nonzero u a node 1 mm off a roller plane gets.
/// Plan #60's O2 bimaterial column holds the same: its Tet4 solution is exact too (piecewise linear, the
/// interface a mesh face), its 50 mm column at 5 mm has a smaller cond(K) (E contrast 8:7), and its largest u
/// is 0.017 mm, so round-off sits further below 1e-8 mm; the smallest nonzero u_z, a node 1 mm above the
/// base, is 4.6e-4 mm.
/// Plan #453's O1 holds the same on `triplet.step` at 2 mm (u_max about 1e-2 mm over the 14.5 mm barrel
/// radius and 21.4 mm length, 4.6e-4 mm per mm): Tet4 is exact for the linear field whatever E of each
/// region. `triplet_uniform_heating_expands_freely` prints a largest error of 5.6e-14 mm over all nodes (5.2e-14 mm on
/// `opt:` faces) (`cargo test -p rumi-structural --test triplet_run -- --nocapture`).
pub const DISPLACEMENT_MM: f64 = 1e-8;

/// Nodal temperature error, in K, of a uniform-temperature run (plan #453, O1): the constant Dirichlet
/// data is exact in Tet4, so only the direct solve's roundoff remains. The same argument and value as
/// `rumi-thermal`'s `TEMPERATURE_K` (`crates/rumi-thermal/tests/tolerances.rs`, not reachable from this
/// crate's tests); `triplet_uniform_heating_expands_freely` prints a largest error of 1.0e-12 K over all nodes
/// (9.1e-13 K on `opt:` faces) (`cargo test -p rumi-structural --test triplet_run -- --nocapture`).
pub const TEMPERATURE_K: f64 = 1e-6;

/// Relative L2 error, over the nodes, of the O4 column's displacement against (0, 0, −ρ|g|·(L·z − z²/2)/E)
/// (plan #25), justified as the O2 rod's `ROD_PROFILE_REL` in rumi-thermal. Tet4 converges as O(h²) in L2
/// (Brenner and Scott, *The Mathematical Theory of Finite Element Methods*, ch. 4–5). On each element of
/// length h the linear interpolant of the parabola misses by c·(z − a)(b − z), c = ρ|g|/(2E), with RMS
/// c·h²/√30; the sag's RMS over the column is (ρ|g|/E)·L²·√(2/15). Their ratio is (h/L)²/4: 6.25e-4 at the
/// 5 mm mesh of the 100 mm bar. A safety factor of 4 for the unstructured tets (edges longer than the
/// nominal size, the Galerkin constant, and the lateral components the 3D mesh adds) gives 2.5e-3.
pub const COLUMN_SAG_REL: f64 = 2.5e-3;

/// Element stress error, relative to E·α·ΔT of the element's region (plan #133, O4), derived as
/// rumi-fem's `STRESS_REL`: σ = D·(B·u − αΔT·[1, 1, 1, 0, 0, 0]) with u exact to round-off, so only
/// round-off remains. Not from `DISPLACEMENT_MM`, which bounds u far above its round-off. A priori, as for
/// `DISPLACEMENT_MM`: δu is about 1e-16 × cond(K) × u_max, under 2e-12 mm for plan #60's O2 column
/// (cond(K) below 1e6, u_max 0.017 mm); B's entries are about 1/h, so with four nodes and a tet height
/// above 0.5 mm on the 5 mm mesh the strain error is under 2e-11, about 1.1e-7 of the smaller αΔT
/// (glass, 1.4e-4). Von Mises and the principal stresses (a symmetric 3×3 eigenproblem) add only
/// round-off relative to |σ|. 1e-6 sits clear of that and six decades below a missing thermal strain
/// or a region given the other part's material (both off by more than 10%).
pub const STRESS_REL: f64 = 1e-6;

/// Relative difference of the two `reactions.json` heat flows of a steady, source-free run (plan #453, O2):
/// heat in equals heat out, so they sum to zero within round-off, relative to the larger. The same argument
/// and value as `rumi-thermal`'s `HEAT_FLOW_REL` (`crates/rumi-thermal/tests/tolerances.rs`, not reachable
/// from this crate's tests): the direct solve's roundoff only. A balance is scale-free, so it does not catch a
/// units slip (both reactions scale together); it catches a lost or doubled boundary contribution, which
/// unbalances the sum by O(1).
/// `triplet_run_exports_fields_on_optical_faces` prints reactions of -33.3351 W and 33.3351 W summing to 4.5e-13 W
/// (1.4e-14 relative) (`cargo test -p rumi-structural --test triplet_run -- --ignored --nocapture`).
pub const HEAT_FLOW_REL: f64 = 1e-6;

/// Relative error of the Tet10 cantilever's mean tip u_x against Timoshenko's wL⁴/(8EI) + wL²/(2κGA) (plan #472,
/// O1: 10 × 10 × 100 mm bar, ν = 0, clamped at z = 0, uniform lateral load, Tet10 at 2.5 mm, four elements
/// through the depth). Two things separate the 3D solid from the beam. The clamp restrains the shear
/// warping the beam theory lets the root section take, an end effect of the order of the shear term itself:
/// (E/G)(h/L)²/(3κ) = 0.8% of the tip deflection at L/h = 10, ν = 0 (κ = 5/6, G = E/2). Tet10's
/// discretisation error at four elements through the depth is expected well under 1%. 2e-2 is 2.5 times
/// the shear term. Set before any Tet10 result existed; if the first Tet10 run misses it, plan #472's A10
/// stops with a CR (refine, or change the tolerance by ADR), not a loosened value. Tet4 at the same size
/// locks by tens of percent, which the test prints.
pub const CANTILEVER_TIP_REL: f64 = 2e-2;

/// Largest error of the mirror's u_z over `opt:0` against the plate closed form, relative to the centre sag
/// (R12, row `mirror-under-load`: a = 100 mm, h = 10 mm, ν = 0.17, Tet10 at 5 mm). Three things separate
/// the solid from the plate formula, each O((h/a)²). The shear term is 4 (h/a)² / (1 − ν) against
/// (5 + ν)/(1 + ν), 1.1% of the sag, and its factor depends on the shear distribution assumed (3/2 at the
/// middle surface, art. 20; 6/5 by energy), a fifth of the term: 0.2%. The optical face is h/2 from the
/// middle surface and the plate thins by Poisson's ratio under the bending stress: about 0.1%. Tet10 at two
/// elements through the thickness is expected under 0.5%. 1e-2 holds their sum, and is half the row's kill
/// criterion (2% off the closed form after two halvings). Set before the first run. The 10 mm mesh of the
/// halving record, one element through the thickness, is held to the same value.
pub const MIRROR_SAG_REL: f64 = 1e-2;

/// Largest error of the free mirror's u_z over `opt:0` against the spherical bow α g (a² − r²)/2, relative
/// to the bow at the centre (R12). The exact field is quadratic, which Tet10 reproduces on straight-sided
/// elements to round-off; the rim's elements have curved edges (mid-edge nodes on the cylinder), where the
/// quadratic map leaves an error of the order of the edge's sag over the element size, (s/a)/8 = 6e-3 at
/// s = 5 mm, on the one rim layer only. 1e-3 of the bow over the whole face allows that layer's effect and
/// is two decades below a wrong curvature sign or a factor of two. Set before the first run.
pub const MIRROR_BOW_REL: f64 = 1e-3;

/// Largest stress component of the free mirror under the gradient, relative to E·α·ΔT, the stress a fully
/// held plate would carry (R12). Zero in the closed form; what remains is the curved rim elements' error
/// (see `MIRROR_BOW_REL`), expected near (s/a)/8 = 6e-3 there and round-off elsewhere. 2e-2 is three times
/// that and fifty times below the stress of a clamped edge. Set before the first run.
pub const MIRROR_BOW_STRESS_REL: f64 = 2e-2;

/// A fresh run of the mirror's committed requests against the committed export (`fixtures/mirror/export/`),
/// per coordinate and displacement component, relative to the largest magnitude of that field on the face
/// (R12, `crates/rumi-cli/tests/mirror_fixture.rs`). The same code on the same mesh differs by the direct
/// solve's round-off (about 1e-16 × cond(K), under 1e-9 relative here) and by the JSON round trip of an
/// `f64` (`11-quirks.md`, 2026-12-01: one unit in the last place). 1e-6 is far above both and far below any
/// change of load, mount, material or mesh size, each of which moves u by 1e-3 or more.
pub const MIRROR_REPLAY_REL: f64 = 1e-6;

/// A fresh run of a committed request against the committed export at the points that both meshes have, relative to
/// the largest value (ADR-0103, `crates/rumi-cli/tests/replay/mod.rs`): Linux gets another mesh of the same part from
/// Gmsh. The displacement of the mirror and the bar: each of the two solutions is within `MIRROR_SAG_REL`, 1e-2, of
/// the closed form at this mesh size, so they are within 2e-2 of each other. Set before the first run on a second
/// mesh, which gave 3.1e-3 at most (the pads). The change of distance between two points for the disc, whose
/// displacement missed this by a rigid rocking on its 6 mm flat (3.8e-2, ADR-0103): on macOS at 0.9 to 1.03 times the
/// recording's mesh size it differs by 6.7e-3 to 1.4e-2, and a modulus or a pressure off by 3 % gives 3.3e-2.
pub const REMESH_U_REL: f64 = 2e-2;

/// Distance under which two nodes of two meshes of one part are the same point, per coordinate, in mm. A vertex of the
/// part, or a point of an edge that is divided alike, is computed from the same STEP numbers (coordinates up to
/// 100 mm) and differs by round-off, under 1e-11 mm. 1e-6 mm is far above that and six decades below the 1 mm or
/// more between two nodes of one face.
pub const SAME_POINT_MM: f64 = 1e-6;

/// The sum of the three pads' reactions along z against the mirror's weight ρ g π a² h, relative to the
/// weight (R13, row `export-fields`: `fixtures/mirror/export/pads.stress.json`, 10 mm Tet10). The consistent
/// load makes the reactions balance the body force over the mesh's volume to round-off, so what remains is
/// the mesh's volume against the cylinder's: a rim of straight 10 mm chords on a = 100 mm would lose
/// 1 − sin(0.1)/0.1 = 1.7e-3 of the area, and the Tet10 rim, its mid-edge nodes on the cylinder, loses far
/// less. 2e-3 holds the straight-sided case; a pad that carried a third too much, a sign or a mm/m slip is
/// off by 0.3 or more. Set before the first run.
pub const MIRROR_WEIGHT_REL: f64 = 2e-3;

/// Largest error, over the nodes of `opt:0` within 20 mm of the axis, of the window's exported in-plane
/// mean stress (σ_xx + σ_yy)/2 against the plate's on that face, relative to the centre stress
/// 3 (3 + ν) p a² / (8 h²) (R14, row `loads-by-face`, `tests/window_pressure.rs`: the mirror blank,
/// a = 100 mm, h = 10 mm, ν = 0.17, Tet10 at 5 mm, a pressure on its back). The export's stress at a node is
/// the volume-weighted mean of its tets' stresses at that node (`rumi_fem::stress_at_nodes`); what
/// separates it from the plate's face stress:
/// - Plate theory against the solid: the exact solution of the uniformly loaded circular plate adds terms
///   of the order of p to the bending stress (Timoshenko and Goodier, *Theory of Elasticity*, the bending
///   of a circular plate by a uniform load), against 119 p here: under 1e-2.
/// - Tet10 at two elements through the thickness: a tet's strain is linear, and the plate's is linear in
///   z, which a tet holds, and quadratic in r, with a curvature of 2 (1 + ν) / (3 + ν) / a², so a tet's
///   linear strain misses at its own node by about (s/a)²/2 of that, 1e-3 at s = 5 mm; the solve's own
///   error in the deflection is under 4e-3 of the sag at this mesh (`MIRROR_SAG_REL`'s halving record),
///   and a stress, a derivative, is taken at three times that: 1.2e-2. A node is where one tet's strain is
///   least accurate; the mean over the six or more tets that meet at a face node takes that back.
/// - The rim's support (held in z over its whole height, the plate's on its middle line) differs within
///   about a thickness of the rim, 80 mm from these nodes.
///
/// Together 2.3e-2; 3e-2 holds them. A pressure of the wrong sign is off by 2, a mean of centroid stresses
/// taken for the face by 0.2 or more (the centroids' depth: the export read 0.56 of the face stress before
/// `stress_at_nodes`), a clamped rim by 0.6. Set before the first run of the comparison against the face.
pub const WINDOW_STRESS_REL: f64 = 3e-2;

/// Error of a roller's reaction against the load it carries, and of each other roller's against zero,
/// relative to that load (row `loads-by-face`, `tests/column_loads.rs`: `two_slab.step` at 5 mm Tet4, a
/// box, so the mesh's volume and end area are the parts'): the weight g Σ ρ_i V_i of the column with a
/// density per region, or p A of its pressed end. The consistent load makes the reactions balance the
/// load to round-off: a reaction is K u − f at a held component, the entries K u about E s u (0.2 N
/// against the 0.12 N weight; 100 N against the 100 N end load), to 1e-16 each over a few hundred
/// components, and the free components' residual of the direct solve (1e-16 × cond(K), cond(K) under 1e6)
/// leaks into the sum: under 1e-10. 1e-8 sits clear of that and of the export's JSON round trip
/// (`11-quirks.md`, 2026-12-01); the two densities swapped move the weight by 4e-2, one region left out by
/// 0.3 or more, a lumped or lost face load by a third or more. Set before the first run.
pub const REACTION_REL: f64 = 1e-8;

/// Relative L2 error, over the nodes, of the two-part column's u_z under its own weight against the
/// piecewise parabola (row `loads-by-face`, `tests/column_loads.rs`: `metal` 30 mm under `glass`
/// 20 mm, ν = 0, Tet4 at 5 mm), derived as `COLUMN_SAG_REL`: on each element the linear interpolant of a
/// parabola with u″ = ρ g / E misses by an RMS of (ρ g / (2E)) h² / √30, against the sag's RMS, which for
/// one material is (ρ g / E) L² √(2/15); their ratio (h/L)²/4 is 2.5e-3 at h = 5 mm and L = 50 mm, and
/// the two parts' ρ / E (2700/70 and 2200/80 kg/m³ per GPa) are within a factor of 1.4 of each other. A
/// safety factor of 4 for the unstructured tets gives 1e-2. The two densities swapped move u_z by 0.1 or
/// more; one density for both parts by 0.05 or more. Set before the first run.
pub const BIMATERIAL_SAG_REL: f64 = 1e-2;

/// Largest error, over the nodes of `disc:front` and `disc:back` within 10 mm of the axis, of the exported
/// σ_xx − σ_yy against the field of a disc compressed by two point loads P on its diameter, relative to the
/// centre's 8 P / (π D t) (R13, row `loads-by-face`, `tests/disc_compression.rs` and
/// `crates/rumi-cli/tests/disc_fixture.rs`: `fixtures/disc/`, D = 100 mm, t = 10 mm, flats w = 6 mm wide,
/// ν = 0.17, Tet10 at 5 mm; P = p w t from the pressure on the top flat). Three things separate the run from
/// the formula:
/// - The flats: the load enters over a width, not at a point. For a radial pressure over the arc of half
///   angle α the centre's σ_x − σ_y is the point load's times sin 2α / (2α) (Hondros 1959, "The evaluation
///   of Poisson's ratio and the modulus of materials of a low tensile resistance by the Brazilian test",
///   Aust. J. Appl. Sci. 10), 1 − 2α²/3: 2.4e-3 under at α = asin(w / D) = 0.060. A pressure normal to a
///   flat in place of a radial one on its arc, and the lower flat held flat (a punch, not a uniform
///   pressure), each differ at the same order (Saint-Venant: the centre is 8 widths away), so three
///   times that: 7.2e-3.
/// - The mesh: a Tet10's strain is linear in the element, and near the centre the field is
///   1 − 3 (x/R)² + (y/R)² of its centre value, so the best linear fit over an element of size s misses by
///   up to 6 s² / (8 R²) = 7.5e-3 at s = 5 mm, and a tet's linear stress read at its own node, the far end
///   of that fit (`rumi_fem::stress_at_nodes`), before the mean over the node's tets takes part of it back,
///   adds as much as a mean of centroid values s/3 away would, (6 − 2)/2 · (s/3)² / R² = 2.2e-3: 1e-2.
/// - The thickness: the exact plane-stress solution differs from the two-dimensional one by
///   ν / (2 (1 + ν)) z² times second derivatives of σ_x + σ_y (Timoshenko and Goodier, *Theory of
///   Elasticity*, plane stress in three dimensions), which near the centre are 2 / R² of 8 P / (π D t):
///   0.073 × 25 mm² × 2 / 2500 mm² = 1.5e-3 on each of σ_x and σ_y at the faces, with opposite signs:
///   2.9e-3.
///
/// Together 2.0e-2; 3e-2 is one and a half times that. σ_x or σ_y alone for the difference is off by 0.25
/// or more, a load taken per flat area and not per thickness by decades, a sign by 2. Set before the first
/// run.
pub const DISC_STRESS_REL: f64 = 3e-2;

/// Error of the held flat's reaction against the load P = p w t, and of each other reaction component
/// against zero, relative to P (R13, row `loads-by-face`, the disc of `DISC_STRESS_REL`). The flats are
/// planar rectangles, so the mesh's loaded area is w t exactly and the consistent Tri6 load sums to
/// p w t to round-off; the reactions then balance it as `REACTION_REL` argues (a reaction is K u − f; the
/// direct solve's residual at the free components is 1e-16 of K u's entries, about E s u = 1500 N here
/// against P = 600 N, over 3e4 components: under 1e-9). 1e-6 allows for the Tet10 mesh's wider spread of
/// entries and the export's JSON round trip, and is far below a lost mid-edge share (a third of P) or a
/// flat's area mistaken (off by its error). Set before the first run.
pub const DISC_LOAD_REL: f64 = 1e-6;

/// Error of a modal run's total mass against ρ V, relative (`tests/modal_run.rs`, roadmap row `modal`).
/// The bar's faces are planes, so Gmsh's Tet10 mid-edge nodes are chord midpoints, every tet is straight
/// and the consistent mass sums `ρ V` exactly (`rumi-fem/tests/mass.rs`): only the round-off of a sum of
/// a few thousand volumes remains, under 1e-12. 1e-9 sits clear of that; a lost density or a mm/m slip is
/// off by orders of magnitude. Set before the first run.
pub const MODAL_MASS_REL: f64 = 1e-9;

/// Error of the clamped `bar.step` (10 × 10 × 100 mm, slenderness 10) first bending pair against
/// Euler–Bernoulli, relative (`tests/modal_run.rs`). Shear and rotary inertia lower the frequency by about
/// `½ (β r)² (1 + E / (κ G))` = 6.0e-3 at this slenderness (ν = 0.3, κ = 5/6; the same size argument as
/// `rumi-fem/tests/tolerances.rs`' `CANTILEVER_F1_REL`); the clamp's restraint of the Poisson contraction
/// and the 5 mm Tet10 mesh, two cells across, raise it by a few 1e-3 (`rumi-fem/tests/modes.rs`
/// measured +1.6e-3 net at slenderness 20 on a structured mesh). 2e-2 is three times the correction; a
/// wrong density or modulus moves the frequency by half its error, a mm/m slip by a factor of 30.
/// Set before the first run.
pub const MODAL_RUN_BENDING_REL: f64 = 2e-2;

/// How far, relative, a node of a cantilever's free end may be from the face's area mean in its RMS
/// displacement along a base shake across the bar (`tests/modal_run.rs`). In bending the section moves
/// as a whole along the bending direction; what varies across it is the Poisson strain `ν κ x` of the
/// curvature κ, which vanishes at a free end (no moment there) and is bounded anywhere by `ν β² h² / 2`
/// of the tip motion, 5e-3 for β₁ h = 0.19 (and with κ near zero at the tip, far less). 1e-2 is twice the
/// bound at the root; a mean that weights nodes wrongly (a corner-only mean on a Tet10 face) still
/// passes on a uniform field, which is why the bound is a property of the motion, and a mean taken
/// without the modes' phase (a mean of nodal RMS values) passes too: this checks the face's mean is
/// written for the face, not the rule. Set before the first run.
pub const TIP_FACE_UNIFORM_REL: f64 = 1e-2;

/// How far, relative, a number read back from a run's JSON may be from the `f64` the run wrote
/// (`tests/modal_run.rs`). Rust writes the shortest form that round-trips, but serde_json's default float
/// parse is not correctly rounded (`agent_docs/knowledge/11-quirks.md`, 2026-12-01): it is off by an ulp
/// or two on long decimals, 2.2e-16 each. 1e-14 sits clear of that; a value the run computed some other
/// way (another solve, another mesh, a lost factor) differs by far more.
pub const JSON_READ_REL: f64 = 1e-14;
