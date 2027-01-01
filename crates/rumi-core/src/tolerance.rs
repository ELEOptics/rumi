//! Every tolerance rumi uses, typed by kind, each with a unit and a justification (`CONVENTIONS.md`).

use crate::Error;
use crate::units::{Length, Param, Ratio, Temperature};

/// A distance tolerance, in mm.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct DistTol(Length);

impl DistTol {
    /// A tolerance from a runtime value: a user setting, a measured gap, or a derived quantity.
    /// A fixed epsilon is not made here; it is a named constant in this module, with a unit, a kind
    /// and a justification.
    pub const fn new(length: Length) -> Self {
        Self(length)
    }

    /// The tolerance as a length.
    pub const fn length(self) -> Length {
        self.0
    }
}

/// An angle tolerance, in rad.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct AngTol(f64);

impl AngTol {
    /// A tolerance from a value in radians: a user setting or a derived quantity. A fixed epsilon is not
    /// made here; it is a named constant in this module, with a unit, a kind and a justification.
    ///
    /// # Errors
    /// `Error::Failed` (`what: "angle tolerance"`) when `radians` is not finite or not above zero.
    pub fn new(radians: f64) -> Result<Self, Error> {
        if radians.is_finite() && radians > 0.0 {
            Ok(Self(radians))
        } else {
            Err(Error::Failed {
                what: "angle tolerance",
                detail: format!("{radians} rad is not finite and above zero"),
            })
        }
    }

    /// The tolerance in radians.
    pub const fn radians(self) -> f64 {
        self.0
    }
}

/// A temperature-difference tolerance, in K.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct TempTol(Temperature);

impl TempTol {
    /// The tolerance as a temperature difference.
    pub const fn kelvin(self) -> Temperature {
        self.0
    }
}

/// A parameter-space tolerance: dimensionless, in the parameter space of a specific curve or surface.
/// Never compare it to a distance.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct ParamTol(Param);

impl ParamTol {
    /// A tolerance from a runtime value: a user setting, a measured gap, or a derived quantity
    /// (e.g. an edge tolerance divided by a surface derivative). A fixed epsilon is not made here;
    /// it is a named constant in this module, with a unit, a kind and a justification.
    pub const fn new(param: Param) -> Self {
        Self(param)
    }

    /// The tolerance as a parameter-space quantity.
    pub const fn param(self) -> Param {
        self.0
    }
}

/// A relative (dimensionless) tolerance on a norm ratio.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct RelTol(Ratio);

impl RelTol {
    /// The tolerance as a ratio.
    pub const fn ratio(self) -> Ratio {
        self.0
    }
}

/// Two points closer than this are the same point, e.g. a mesh node lying on a face plane.
/// 1e-6 mm. Gmsh writes node coordinates with 16 significant digits, so a coordinate on a
/// part of 1 m or less is off by at most about 1e-12 mm; element sizes are 0.1 mm or more.
/// 1e-6 mm sits six decades clear of both.
pub const COINCIDENT: DistTol = DistTol(Length::new(1e-6));

/// A hand-entered probe point, e.g. a face-map point typed from a CAD readout, is on its face when
/// within this distance of it. 1e-3 mm. Typed decimals are good to about 1e-4 mm (the fourth place),
/// and 1e-3 mm is below half the 0.0022 mm gap between Lens 3 and its barrel on the Onshape STEP, so the
/// radius cannot reach two faces at once. `COINCIDENT` is too tight for a typed point.
pub const PROBE: DistTol = DistTol(Length::new(1e-3));

/// Gmsh's boolean tolerance (`Geometry.ToleranceBoolean`) for the STEP import: two CAD entities closer than
/// this are one in `fragment`. 1e-3 mm. It is the user's default (#685) and the smallest decade tried at
/// which the exported Cooke meshes: 7e-4 passes for half the lenses and 1e-4 fails for Lens 2 as exported
/// (`12-cad-healing.md`, "Lens 2 at the micrometre scale"). Defect sizes are context, not a claim that
/// 1e-3 mm covers them: rim minus bore up to 1.58 um for Lens 1 and 1.24 um for Lens 3, Lens 2's edge gap
/// 1.253 um. It equals `PROBE` and is three decades above `COINCIDENT`.
pub const IMPORT_BOOLEAN: DistTol = DistTol(Length::new(1e-3));

/// The import ceiling for the exported Cooke when meshing its surface (plan #1077, O3). 2e-3 mm (distance).
/// #1152 measured the Cooke's solid 3, face 0, edge 0 up to 1.253 um off its face's surface (every other
/// edge measured is under 1 um), past `IMPORT_BOOLEAN`; 2 um clears that with margin and stays above
/// `IMPORT_BOOLEAN`. Only the Cooke reads it; every other fixture keeps `IMPORT_BOOLEAN` (user, #1155).
/// It is above `PROBE`, which is a typed-point radius and unrelated to an export's gap.
pub const IMPORT_COOKE: DistTol = DistTol(Length::new(2e-3));

/// The heal tolerance: the largest distance healing moves a vertex (spec E3-10). 2e-2 mm (distance).
/// Above the 10 um vertex gap of `fixtures/step/gap.py` (so that fixture heals with margin) and above
/// `IMPORT_COOKE`; half of `FACET_SAG`, so a healed vertex never moves a facet's chord by more than the sag
/// the mesher already allows. A ceiling on a move, not a target: a vertex within the import tolerance of its
/// edges is not moved.
pub const IMPORT_HEAL: DistTol = DistTol(Length::new(2e-2));

/// The STEP reader's band rim-split tolerance (spec E3-06): rim b of a closed band needs a split at the seam
/// iso-line only when its vertex lies farther than this from rim a's iso-line. 1e-5 mm (distance). On NIST CTC 2
/// ap203, rim b's vertex lies 3.3e-6 mm off the iso-line on band #1475, where OCCT does not split rim b, and
/// 8.6e-5 mm off on band #1474, where OCCT splits it (CR #1947); 1e-5 mm lies between them. It is above
/// `COINCIDENT` and below `IMPORT_BOOLEAN`.
pub const BAND_SPLIT: DistTol = DistTol(Length::new(1e-5));

/// The oracle comparison for a solid's bounding box from `step_import`: two boxes agree when every
/// coordinate is within this distance. 1e-6 mm. Gmsh pads each box by 1e-7 mm per side (probe, Gmsh 4.15.2:
/// the unit box reads -1e-7 to 1 + 1e-7), and writes 16 significant digits; 1e-6 mm is ten times the
/// padding and equals `COINCIDENT`. The pad is relative on a large box (see `ORACLE_BBOX_REL`), so on one
/// this constant is the floor, not the tolerance.
pub const ORACLE_BBOX: DistTol = DistTol(Length::new(1e-6));

/// The oracle comparison for a large solid's bounding box: with `ORACLE_BBOX`, each coordinate is within the
/// larger of the two, this ratio taken of the box's largest side. 1e-8 (dimensionless, a length ratio). Gmsh's
/// pad is relative: 4.62e-6 mm per side on CTC 3 rc's 485 mm box (CR #1636), about 1e-8 of the extent, against
/// 1e-7 mm on the unit box behind `ORACLE_BBOX`. 1e-8 is the measured ratio rounded up to a decade, so a
/// 485 mm box gets 4.85e-6 mm, and a box under 100 mm keeps `ORACLE_BBOX`'s 1e-6 mm.
pub const ORACLE_BBOX_REL: RelTol = RelTol(Ratio::new(1e-8));

/// The oracle comparison for a solid's bounding box against `step_import`'s tessellation box
/// (`tessellation_bbox`, Gmsh's `Geometry.OCCBoundsUseStl`), for a solid with a B-spline or a toroidal face (OCCT's
/// loose `bbox` for a torus, #1633): two boxes
/// agree when every coordinate is within this distance. 1e-2 mm. The tessellation box is an inscribed
/// polyhedron's, so it sits inside the true box: 3.05e-4 mm on the sphere, the largest gap measured between
/// the two records on an analytic solid (`Mesh.StlAngularDeflection` 0.02 rad, #1702, #1705), and 2.85e-3 mm on
/// the Cooke's Lens 1 rim. This is 3.5 times the larger and ten times `ORACLE_BBOX`. If a B-spline lens exceeds it,
/// that is a finding, not a reason to widen it.
pub const ORACLE_BBOX_TESS: DistTol = DistTol(Length::new(1e-2));

/// A meshed curved face may sit this far inside its true surface: the sag of a flat facet of edge L on a
/// sphere of radius R is L^2/(8R). 0.04 mm. The triplet's smallest optical radius is 25 mm; Gmsh at a
/// 1 mm size target meshes edges up to about 1.7 mm (it overshoots the target; `11-quirks.md`), so
/// with h = 1 mm, (2h)^2/(8 * 25 mm) = 0.02 mm, and 2x headroom for that overshoot gives 0.04 mm. It is
/// above `PROBE` (1e-3 mm: facets are far coarser than a typed point) and below the triplet's smallest
/// optical sag (0.6 mm, so a mesh missing the face fails).
pub const FACET_SAG: DistTol = DistTol(Length::new(0.04));

/// The surface mesher's default chord (spec E4-05): the largest distance from the true surface to a triangle
/// at its centroid, and the largest sag of an edge's chord. 0.01 mm (distance). The sag of a flat facet of edge
/// L on a sphere of radius R is L^2 / (8 R), so at 0.01 mm a 25 mm radius (the triplet's smallest optical
/// radius) takes segments of sqrt(8 R s) = 1.4 mm, about 1000 triangles a face; the Cooke's 6460 mm^2 total area
/// gives tens of thousands of triangles, far under the 5 MB fixture limit (E0-05). It is a quarter of
/// `FACET_SAG` (0.04 mm), the Gmsh path's bound, because this mesher controls the sag and Gmsh only its edge size.
pub const MESH_CHORD: DistTol = DistTol(Length::new(0.01));

/// B1's chord per unit of size (#3325, the user's "Both: B1 default, B2 override" and "k = 0.001", 2026-12-16): a sized
/// mesh's chord is max(`MESH_CHORD`, this x the size), so its sag grows with the part. 0.001 (ratio). Up to
/// `MESH_CHORD` / 0.001 = 10 mm the chord is `MESH_CHORD` exactly, so nothing meshed at 10 mm or under moves; above it a
/// part lambda times larger at lambda times the size meshes the same, scaled; where the chord binds, an edge of length
/// L on a radius R has L^2 / (8 R) = 0.001 h, about 0.008 rad per edge on a radius of the size, far finer than
/// `MESH_ANGLE` (0.3 rad). A smaller ratio does less for the large parts it is for; a larger one moves the 5 to 10 mm
/// tests.
pub const MESH_CHORD_PER_SIZE: Ratio = Ratio::new(0.001);

/// The farthest a quadratic (Tet10) mid-edge node on an edge between two bonded parts moves off the edge's straight
/// midpoint onto a curved B-rep edge: 0.02 mm (distance), twice `MESH_CHORD`. Across parts no shared B-rep edge says
/// the mesh edge is a piece of the curve, so the move is the test: a piece of a curved edge has a sag within
/// `MESH_CHORD` by the surface mesher's bound, and a straight edge whose two ends lie on a curve (a chord across a
/// circle) is much farther. The surface mesher measures a piece's sag at its own parameters (a rational circle's
/// middle parameter is not its arc's middle), so the sag at the midpoint can be a little over `MESH_CHORD`: the factor
/// 2 is that margin (ADR-0070; review round 3 of the Tet10 lift, the user's choice of 2026-12-09). On a sized mesh the
/// bound is the same factor of the chord it was meshed at (`MESH_CHORD_PER_SIZE`, B1 of #3325, the user's "Approve all
/// four", 2026-12-16); this constant is the default chord's.
pub const MID_NODE_SAG: DistTol = DistTol(Length::new(0.02));

/// How clear of folded the repair of a Gmsh mesh leaves every quadratic (Tet10) element: its det J is nowhere less than
/// this share of its value with straight edges (ADR-0100). 0.1 (ratio, parametric). Measured on the 38 folded meshes of
/// ADR-0099, where every value from 0.001 to 0.5 clears all of them. At 0.01 and under, an element stays so nearly folded
/// that its stress has a peak that isn't there (`boss.step` at 2.7 mm: 47 MPa at 0.001, 19 at 0.01, but 7.4 to 7.6 from
/// 0.03 up); 0.1 is three times clear of that. A larger value moves more nodes off the part's surface (6,929 in all at
/// 0.1, 13,046 at 0.5) and makes neither the displacement nor the first frequency better. A mesh run keeps the value it was
/// repaired to, so another one here changes no mesh that was made before.
pub const TET10_REPAIRED: Ratio = Ratio::new(0.1);

/// A mesh made by Gmsh that lies farther than this off its part is warned of (ADR-0101): 1/8 of the surface's radius of
/// curvature there (a ratio of two distances). The chord of an element that turns through an angle t on a circle of radius r
/// lies r (1 - cos(t / 2)) off it, so a circle of six elements (0.134) is told and one of seven (0.099) is not. At 1/8 an
/// element is about as long as the radius, and a round section has lost 16 % of its area. Measured on 331 linear and quadratic
/// meshes of 60 parts, and on the 38 meshes that ADR-0100 repairs, the farthest point of each lies at 0.134 radii or more, or
/// at 0.122 or less. A distance within `MESH_CHORD` is never told.
pub const MESH_OFF_RADIUS: RelTol = RelTol(Ratio::new(0.125));

/// The smallest boundary piece the surface mesher's step 6 splits (spec E4-05, step 6, "Smallest piece"): a piece
/// whose chord (the distance between its end nodes) is under this is refused, never asked for again. 1e-3 mm
/// (distance). Ten times under `MESH_CHORD`, so a piece it spares is far under any sag the mesh is held to, and
/// three decades over `COINCIDENT`, so each half of a piece it splits (at least 5e-4 mm) cannot put two nodes
/// within `COINCIDENT` of each other (`Check::SURFACE`). It is a guard, not a tuned value: #2377 refused no piece
/// on hex, barrel, lens 1 or Cooke Lens 1.
pub const MESH_MIN_PIECE: DistTol = DistTol(Length::new(1e-3));

/// The most a boundary piece may be turned by its own edge's tolerance before step 6 stops splitting it (spec E4-05,
/// step 6, "Smallest piece", CR #3377: the user's "Approve at 1° (57×)", 2026-12-19). 1 degree (angle): a piece of an
/// edge of tolerance `tol` is not split below `tol / tan(1°)`, about 57 times `tol`, since under that the file's own
/// noise can turn it by more than this, and splitting it chases the noise. Measured over the whole fetched corpus and
/// the committed tier (farm jobs rumi-9b6ac27, rumi-082664d and rumi-142fdfa): at 10 and 30 times `tol` (5.7 and 1.9
/// degrees) ftc_07 rd and ftc_10 rb fall to "points coincide" and unrecoverable faces in the volume mesher, as with no
/// floor at all; at 57 times nothing does, and stc_10 ap242-e2 leaves the round cap. On an edge of tolerance 1e-7 mm
/// (a typical STEP default) the floor is under `MESH_MIN_PIECE`, which still holds.
pub const MESH_PIECE_TURN: AngTol = AngTol(std::f64::consts::PI / 180.0);

/// Passes in a row that each leave no fewer triangles under the sized angle floor (`Sizing::min_angle`) than the last
/// such pass, which end a face's angle loop (spec E4-05 step 6, "no lower", CR #3332: the user's "P", 2026-12-16).
/// 3 (count): the same patience as `IMPROVE_PATIENCE`, a constant of its own because it judges another loop. Measured on
/// the ring 17.5 x 40 x 100: its planar ends reach the 20 degree floor at 20 and 10 mm (and at 46.5 mm with #3296's seam
/// rule), where at 20 mm one such pass ended them with 238 of 268 and 237 of 265 triangles under it. In the first
/// triangulation one end counts 234, 234, 234 and the other 234, 234, 237 before it falls, and each later split round
/// likewise, so 3 is the least patience that gets them through (2 leaves 238 and 240 under).
pub const MESH_FLOOR_PATIENCE: usize = 3;

/// The planarize snap of boundary recovery (spec E4-07, step 1): the largest spread of one coordinate over the
/// nodes of a face for which that face is taken as an axis-aligned plane and its nodes are set to one exact value.
/// 1e-9 mm (distance): a few decades above the `f64` round-off of a coordinate on a part of 1 m or less (about
/// 1e-13 mm, so an ulp-flat face is caught), and far below `COINCIDENT` (1e-6 mm) and `MESH_CHORD` (0.01 mm), so
/// no real feature is flattened. Also how far one of `recover`'s reported points may be from the edge it splits or the
/// flat patch it is inside, in `rumi-mesh-inhouse`'s boundary check (spec E4-09, CR #3249): the same rounding, and
/// `recover`'s own points measured at most 1.6e-14 mm off.
pub const PLANAR_SNAP: DistTol = DistTol(Length::new(1e-9));

/// The surface mesher's default angle (spec E4-05): the largest angle between the face normals at two corners
/// of one triangle. 0.3 rad (angle). For chord s and radius R the sag rule gives a corner angle
/// theta = sqrt(8 s / R), which equals 0.3 rad only at R = 0.9 mm, so the angle binds on the finest features
/// (fillets under 1 mm) and is inactive on a lens. It is the backstop for a patch whose sag test passes by
/// cancellation (a saddle).
pub const MESH_ANGLE: AngTol = AngTol(0.3);

/// How far apart the outward normals of two boundary triangles of one tag may be for the edge between them to be inside a smooth face
/// rather than an edge of the part, and for the restoring step to put their quad on its other diagonal (specs E4-08, E4-09). 0.3 rad
/// (angle), the value of `MESH_ANGLE`: at the default a smooth surface turns by less than that across one triangle. It is not
/// `MESH_ANGLE` itself, because a caller may ask for a finer or a coarser surface, and what is an edge of the part must not change
/// with that.
pub const FEATURE_ANGLE: AngTol = AngTol(0.3);

/// A surface mesh's area and volume against OCCT's `<stem>.mass.json` for a solid without a B-spline face (spec
/// E4-05, O3): `|mesh - occt| <= MESH_OCCT_REL * max(1, |occt|)`. 5e-3 (dimensionless). An inscribed polyhedron
/// lies inside the solid by at most `MESH_CHORD` everywhere on a curved face, so its volume deficit is at most
/// chord * A_curved and the relative deficit at most chord * A / V. A sphere of radius R has A / V = 3 / R, so the
/// bound is 3 * 0.01 mm / 10 mm = 3e-3 on `sphere`. Its R = 10 mm is the smallest curved radius among the
/// fixtures without a B-spline face: `cutters`, `overlap3`, `two_slab` and `bar` are boxes (no curved face), and
/// `triplet` and the Cooke are compared at `MASS_OCCT_BSPLINE_REL`. The area deficit of the same mesh is at most
/// chord / (2 R) relative on a sphere, below the volume's. 5e-3 is 1.7 times the volume bound. If a fixture
/// exceeds it, that is a finding, not a reason to widen it. Used by tests only.
pub const MESH_OCCT_REL: RelTol = RelTol(Ratio::new(5e-3));

/// A meshed curved face's area against its closed form, for `radius`, the smallest of the face's and its
/// boundary's curvature radii (CR #2952, #2957): `|mesh - closed form| <= mesh_area_rel(radius) * closed form`.
/// Dimensionless, a relative bound that grows as the face shrinks.
/// Derived from the surface mesher's rules, never from a measured deficit. A facet is inscribed, so the
/// surface normal differs from the facet's by at most the angle `theta` between the normals at two corners, and
/// the facet's area is at least `cos(theta)` of the surface patch's: the relative deficit is at most
/// `1 - cos(theta)`. The sag rule (`MESH_CHORD`, s) gives `theta = sqrt(8 s / R)` (the corner angle of a facet
/// of sag s on radius R), and `MESH_ANGLE` caps it, so the bound is `1 - cos(min(sqrt(8 s / R), MESH_ANGLE))`, about
/// `4 s / R`: 4e-3 at R = 10 mm, under `MESH_OCCT_REL` (whose derivation assumes R >= 10 mm, so there this is
/// no looser), and 0.045 from R = 0.9 mm down, where the angle binds. A non-positive or NaN radius gets the
/// capped value. The boundary counts because a face's boundary edge is meshed as a polygon: a rim of radius `r` is
/// a polygon within `MESH_CHORD` (s) of its circle, whose area falls short of the disc's by a relative
/// 4 s / (3 r), under the same `1 - cos(theta)` at `r`, so a small cap's deficit is the rim's term at `r = R cos lat0`,
/// not the facet's at `R`; the face's bound takes the smaller radius. Used by tests only.
pub fn mesh_area_rel(radius: Length) -> RelTol {
    let r = radius.value();
    let sag_angle = if r > 0.0 {
        (8.0 * MESH_CHORD.length().value() / r).sqrt()
    } else {
        f64::INFINITY
    };
    let theta = sag_angle.min(MESH_ANGLE.radians());
    RelTol(Ratio::new(1.0 - theta.cos()))
}

/// Two solvers on one mesh agree on nodal temperature when they differ by no more than this, in K:
/// rumi's Tet4 conduction against CalculiX 2.23's `*NODE PRINT` in `job.dat` (`agent_docs/oracles/calculix.md`).
/// 1e-3 K. `.dat` prints each value as `E` format with seven significant digits (`4.600000E-04`; the
/// pinned `ccx` run on a one-tet model), so a value near 300 K is rounded to 1e-4 K (half a unit, 5e-5 K).
/// 1e-3 K is a decade above that and far below a wrong element, load or support, which shifts T by
/// 0.1 K or more on the 20 K range of the bar.
pub const XCHECK_T: TempTol = TempTol(Temperature::new(1e-3));

/// Two solvers on one mesh agree on displacement when ‖u_a − u_b‖₂ / ‖u_b‖₂ is at most this
/// (dimensionless), rumi's Tet10, Hex8 (`C3D8`) and Wedge6 (`C3D6`) against CalculiX 2.23's `*NODE PRINT`
/// on the same mesh. 1e-5. Each printed component has
/// seven significant digits, a relative rounding of at most 5e-7, so the L2 ratio is rounded by at most
/// 5e-7; 1e-5 is twenty times that and well below a wrong load, support or element order, which moves
/// u by 1e-3 or more.
pub const XCHECK_U_REL: RelTol = RelTol(Ratio::new(1e-5));

/// A tied bar (two blocks meshed apart, a node-to-face tie between their faces, ADR-0079) carries a
/// closed-form field when the relative L2 difference of nodal values from it is at most this (dimensionless,
/// relative). 2e-4: row AR's measured uniform-strain miss of the Tet10 bar at a 5 mm master mesh
/// was 1.415e-4 (#3058), and 2e-4 is about 1.4 times that. It bounds this collocation tie on this bar at that
/// mesh size, not a solver: a tie that only collocates the slave nodes on the master's faces is
/// not exact for a field the two meshes resolve differently, so it is looser than [`XCHECK_U_REL`], which
/// compares two solvers on one mesh.
pub const TIE_COLLOCATION_REL: RelTol = RelTol(Ratio::new(2e-4));

/// How far a tie's slave node may lie beside every master face, in the face's plane, and still be tied (ADR-0088),
/// as a multiple of the length of that face's edge nearest it (dimensionless, parametric; the distance allowed is
/// `COINCIDENT` at least). A face whose plane the node is off by more than `COINCIDENT` is no candidate, inside
/// the face or beside it, so a gap normal to the interface is never tied (ADR-0079). 0.1: a master face whose
/// edges are chords of a circle of radius `ρ` and length `l` cuts off the circle's points by the sagitta
/// `l²/(8ρ)`, which is `l/(8ρ)` of the edge. Measured from `fixtures/step/triplet.py`: the smallest circle
/// the lens seats tie on is lens 2's seat aperture, `ρ` = 5.5 mm (its rim is 6.526 mm); at the plan's
/// coarsest `H` = 2 mm, `l` = 2 mm gives `l/(8ρ)` = 0.0455, and 0.1 holds that for `l` up to 4.4 mm, 2.2 `H`
/// (the mesher's edges ran 1.27 `H` at most, quirk of 2026-10-11 on #424). Relative to the master's edge, not
/// absolute, because the sagitta scales with it. A slave node past it belongs to another face, not to this
/// one's circle. The node takes the nearest point of the nearest candidate face, clamped to it.
pub const TIE_REACH: ParamTol = ParamTol(Param::new(0.1));

/// A solve with multi-point constraints equals the hand or shared-node solution of the same system when
/// the relative difference is at most this (dimensionless, relative). 1e-12: row AR's hand checks and
/// residuals sat at 7.6e-16 to 1e-14 (#3057, #3058), the round-off of a sparse Cholesky solve of a reduced
/// system, so 1e-12 is two decades above the largest and well below any wrong row, which moves a
/// result by its own coefficient error (1e-6 or more).
pub const MPC_ROUND_OFF_REL: RelTol = RelTol(Ratio::new(1e-12));

/// The mean stress normal to a bolt's pretension cut (each cut triangle's mean of its corners' nodal stress,
/// area-weighted) equals `F / A`, A the cut's mesh area, when the relative miss is at most this
/// (dimensionless, relative). 0.00493: the scripted joint (`fixtures/step/bolt/bolted_joint.step`, shank radius
/// 4 mm) at 3 mm missed by 0.002462 (#3347; `A` integrates the Tet10 cut, so the earlier 0.0811 was an area
/// error, not a stress one), and 0.00493 is twice that; at 1.5 mm it missed by 0.000346, so the miss
/// is a discretization one that shrinks with the mesh. It bounds a nodal stress at the cut of a tet mesh at the
/// fixture size, not a solver or the pretension section (exact on the bar, [`MPC_ROUND_OFF_REL`]).
pub const PRETENSION_SHANK_REL: RelTol = RelTol(Ratio::new(0.00493));

/// A CalculiX pretension section's normal is that of its faces when it is tilted from each face's outward normal
/// by at most this (radians, an angle). 1e-5 rad (the user's, ADR-0089). CalculiX 2.23 runs a tilted normal with no
/// warning and moves the two sides of the cut across each other by the tilt times the opening. At 1e-5 rad that
/// slide is 1e-5 of the opening, the figure [`XCHECK_U_REL`] holds two solvers' displacements to; in that constant's own
/// measure, the relative L2 over all nodes, a `C3D8` bar of 5 mm elements was 2.0e-5 off. The stress is high by
/// `1/cos - 1`, 5e-11 here. A normal computed in `f64` is far inside it: about 1e-11 rad off on 0.1 mm faces 10 m from
/// the origin.
pub const PRETENSION_TILT: AngTol = AngTol(1e-5);

/// An evaluation parameter within this fraction of the knot scale, `max(|first|, |last|, last - first)`
/// of the span range, outside `[first, last]` is round-off, taken as the end knot; farther is an error.
/// 1e-12 (fraction of the knot scale). It is thousands of ULP at unit scale and far below any step a
/// solver takes on purpose; phos-core's `KNOT_TOLERANCE`, unchanged.
pub const KNOT_ROUND_OFF: ParamTol = ParamTol(Param::new(1e-12));

/// A basis value at or below this is zero in the `saved` update of the basis algorithms (A2.2, A2.3).
/// `f64::EPSILON`, about 2.2e-16. It replaces `relative_eq!(x, 0.0)`, which compares to `f64::EPSILON`,
/// so behaviour is unchanged. Basis values are in [0, 1], so absolute equals relative.
pub const BASIS_ZERO: ParamTol = ParamTol(Param::new(f64::EPSILON));

/// Point-inversion Newton on a surface (Piegl and Tiller §6.1, test 1 "point coincidence"): the iterate
/// is on the point, and the step is converged, when the distance is at most this. 1e-9 mm. It is three
/// decades under `COINCIDENT` (1e-6 mm), the edge tolerance a pcurve is fitted to, so inversion error
/// never shows in that fit, and four decades above the round-off of a coordinate on a 1 m part (about
/// 1e-13 mm), so the test is reachable in f64.
pub const INVERT_POINT: DistTol = DistTol(Length::new(1e-9));

/// Point-inversion Newton on a surface (Piegl and Tiller §6.1, test 2 "zero cosine"): the residual is
/// perpendicular to both tangents, so the iterate is the closest point, when `|S_u . r| / (|S_u| |r|)`
/// and the same for `S_v` are at most this. 1e-9 (dimensionless, a cosine). Newton converges
/// quadratically, so a cosine of 1e-9 is reached one step after 1e-5 and sits six decades above the
/// round-off of a unit cosine (about 1e-16 x the condition number of the tangent frame).
pub const INVERT_COSINE: RelTol = RelTol(Ratio::new(1e-9));

/// Oracle comparison for truck, closed-form and book-example values:
/// `abs(a - b) <= NURBS_ORACLE * max(1, abs(b))`. 1e-9 (dimensionless). Both sides are f64 evaluations of
/// the same function by different algorithms: rational second derivatives carry error about
/// `cond * 1e-16`, with weights in [0.5, 2] and coordinates in [-10, 10] giving `cond` up to about 1e3,
/// so about 1e-13; 1e-9 is four decades above that. A wrong term in a derivative changes a value by
/// order 1e-2 or more, five decades above. If a proptest finds a case between 1e-13 and 1e-9, widen
/// nothing: file a CR.
pub const NURBS_ORACLE: RelTol = RelTol(Ratio::new(1e-9));

/// Step of the central difference that stands in for truck-geometry 0.5's `uuder` and `vvder`, which are
/// wrong at degree 3 in the differentiated direction, rational or not (`11-quirks.md`, #766). 1e-6 (a
/// parameter distance, in the surface's own knot units). Spans of the oracle's surfaces are at least 0.05
/// (knots `L * s / 20`, `L >= 1`), so a step never reaches a knot from a span centre. Truncation of the
/// central difference is `h^2/6 * f'''` and round-off is `eps * f' / h`. On a span of 0.05 with weights in
/// [0.5, 2] and coordinates to 10, `f'''` reaches about 2.5e7 (CR #763; 1e4 was a wrong estimate) and `f'`
/// about 1e3. At 1e-6 the first is about 4e-6 and the second about 2e-7 (`eps` 2.2e-16 times 1e3 over
/// 1e-6), both under `NURBS_FD_ORACLE` (1e-5); at 1e-5 the first was 4e-4 on the worst surfaces. At the ends of
/// the knot range the difference is one-sided, the
/// second-order three-point form `(-3 f(a) + 4 f(a + h) - f(a + 2h)) / 2h` (truncation `h^2/3 * f'''`), so
/// it never leaves the range.
pub const NURBS_FD_STEP: ParamTol = ParamTol(Param::new(1e-6));

/// The oracle comparison for a second partial taken as a difference of truck's first partials:
/// `abs(a - b) <= NURBS_FD_ORACLE * max(1, abs(b))`. 1e-5 (dimensionless). The difference carries the
/// truncation and round-off error of `NURBS_FD_STEP` (about 4e-6 truncation plus 2e-7 round-off at worst, on the
/// same `max(1, |b|)` scale), so 1e-5 clears it. A wrong term in a second partial changes it by order
/// 1e-2 or more, three decades above. Looser than `NURBS_ORACLE` because a difference is not exact.
pub const NURBS_FD_ORACLE: RelTol = RelTol(Ratio::new(1e-5));

/// The oracle comparison for geomdl values rounded to 3 decimals. 1e-3 (dimensionless). Rounding errs by
/// up to 5e-4 per component; this is twice that. Same `max(1, abs(b))` scaling as `NURBS_ORACLE`.
pub const ROUNDED_3DP: RelTol = RelTol(Ratio::new(1e-3));

/// The oracle comparison for values rounded to 4 decimals. 1e-4 (dimensionless). Rounding errs by up to
/// 5e-5 per component; this is twice that. Same scaling as `NURBS_ORACLE`.
pub const ROUNDED_4DP: RelTol = RelTol(Ratio::new(1e-4));

/// The facet-to-subsegment ratio of Delaunay refinement (spec E4-08 step 5; Shewchuk 1998): a subfacet whose
/// circumcentre is refused into a subsegment, and lies within this times the subfacet's circumradius of it, does not
/// split that subsegment. 1/sqrt(2) (dimensionless, a length ratio). Splitting a subsegment for a circumcentre that
/// close gives a point whose insertion radius is under 1/sqrt(2) of the subfacet's size, the factor per step the
/// spec's termination argument (step 6) allows, so a larger ratio would shield subsegments the proof needs split
/// and a smaller one lets the facet-circumcentre cascade along an edge run (#2072: 224 of 251 splits within
/// 1e-4 mm of one edge).
pub const FACET_SEGMENT_RATIO: RelTol = RelTol(Ratio::new(std::f64::consts::FRAC_1_SQRT_2));

/// The tolerance of a B-rep entity (vertex, edge) built from programmatic geometry with none given
/// (ADR-0027). 1e-6 mm, the decade of `COINCIDENT`. A NURBS evaluation carries about 1e-12 mm of float
/// noise, so this sits six decades above it, and it is three decades below `IMPORT_BOOLEAN`, which
/// imported entities take instead.
pub const BREP_DEFAULT: DistTol = DistTol(Length::new(1e-6));

/// The smallest tolerance a B-rep entity may carry (ADR-0027); construction rejects less. 1e-9 mm. Below
/// it a check compares float noise (about 1e-12 mm per NURBS evaluation, with a few evaluations summed
/// per check), not geometry. Three decades under `BREP_DEFAULT`.
pub const BREP_FLOOR: DistTol = DistTol(Length::new(1e-9));

/// Mass properties against OCCT's (GProp through Gmsh's `occ` kernel) for an analytic solid:
/// `|rumi - occt| <= MASS_OCCT_REL * max(1, |occt|)` for area, volume and each centroid coordinate (mm).
/// 1e-10 (dimensionless). Measured on `bar`, `two_slab`, `cutters`, `overlap3` and `sphere` (every solid
/// planar or a whole sphere): the worst residual is 1e-15 (a Gauss-Legendre sum against OCCT's, both within a
/// few ULP of the exact value; the Gmsh record carries 16 digits). 1e-10 is five decades above that, for
/// another platform's rounding, and it fails a short rule: rumi's own sphere with 4 extra Gauss points instead
/// of 8 is off by 2.3e-10, with 2 by 1.5e-7, with none by 9e-5.
pub const MASS_OCCT_REL: RelTol = RelTol(Ratio::new(1e-10));

/// The same comparison for a solid with a B-spline face or a fitted pcurve, which includes `triplet`, `boss`
/// and `rational`. 1e-2 (dimensionless), twice the worst residual measured (5.0e-3, a Cooke lens centroid
/// coordinate; 7.8e-4 in volume). `boss` and `rational` are far under it, in the same form
/// `|rumi - occt| / max(1, |occt|)` against `fixtures/step/<stem>.mass.json`: `boss` worst 3.5e-5 (centroid z;
/// 4.8e-6 in area, 2.6e-6 in volume), `rational` worst 2.7e-7 (area; 1.3e-8 in volume, 5.4e-8 in centroid z).
/// Two causes (CR #1018, ADR-0029): `rumi-step`'s cubic fit of a planar face's circle
/// pcurves on `triplet` (about 5e-4 mm off the circle), and OCCT's default GProp on the Cooke lenses, the
/// less accurate side (lens 1: a Gmsh surface mesh extrapolated as h^2 gives 606.712 mm^3, rumi 606.715,
/// OCCT 607.140).
pub const MASS_OCCT_BSPLINE_REL: RelTol = RelTol(Ratio::new(1e-2));

/// Mass properties against Onshape's, for the analytic fixtures (`bar`, `two_slab`, `cutters`, `overlap3`,
/// `sphere`): area and volume within `MASS_ONSHAPE_REL * max(1, |onshape|)`, a centroid coordinate within
/// `MASS_ONSHAPE_REL * max(|c|, 1 mm)`. 1e-10 (dimensionless). Onshape's API gives full precision (#978); the
/// worst residual measured on those fixtures is 1.2e-15 (CR #1041), and 1e-10 carries `MASS_OCCT_REL`'s margin.
/// A solid with a B-spline face or a fitted pcurve (`triplet`, the Cooke) is compared at
/// `MASS_OCCT_BSPLINE_REL` (ADR-0030).
pub const MASS_ONSHAPE_REL: RelTol = RelTol(Ratio::new(1e-10));

/// How near a half turn the `u` change across a pole row counts as a tie, one that continuity cannot
/// settle (CR #2447). 1e-6 rad (angle). On a meridian 1 mm from the axis it is `COINCIDENT` (1e-6 mm),
/// and a STEP file's angle is good to about 1e-7, a decade under it.
pub const POLE_TIE: AngTol = AngTol(1e-6);

// Volume mesher (spec E4-09). Values are the frozen spike's, as measured in #2458; the justifications are the
// spec's table. Angles are `AngTol`, ratios `RelTol`, a count a plain `usize` (unit: count, no kind).

/// An operation of the improvement pass is applied only if it raises the worst dihedral of what it touches by more
/// than this (spike `EPS`). 1e-6 rad (angle), 6e-5 degrees: far above the `f64` noise of a dihedral (about 1e-15
/// rad) and far below a gain worth a round; keeps equal-quality moves from cycling.
pub const IMPROVE_MIN_GAIN: AngTol = AngTol(1e-6);

/// A round counts as progress if the worst tet of the mesh gained more than this (spike `GAIN`). 1e-4
/// rad (angle), 0.006 degrees; with `IMPROVE_PATIENCE` it ends a pass that crawls.
pub const IMPROVE_ROUND_GAIN: AngTol = AngTol(1e-4);

/// Only a vertex whose star has a dihedral below this is smoothed. 30 degrees in rad (angle): the measured design
/// (#2458); the 15 degree bar plus a margin so smoothing one vertex does not leave a neighbour just under it.
pub const IMPROVE_SMOOTH_BELOW: AngTol = AngTol(30.0 * std::f64::consts::PI / 180.0);

/// Edge removal and 2-3 flips are tried on tets below this. 30 degrees in rad (angle); as `IMPROVE_SMOOTH_BELOW`.
pub const IMPROVE_TOPO_BELOW: AngTol = AngTol(30.0 * std::f64::consts::PI / 180.0);

/// Interior insertion is tried on tets below this, when nothing else helped. 25 degrees in rad (angle); as
/// `IMPROVE_SMOOTH_BELOW`; insertion adds nodes, so it is the last resort and starts lower.
pub const IMPROVE_INSERT_BELOW: AngTol = AngTol(25.0 * std::f64::consts::PI / 180.0);

/// The longest edge ring an edge removal handles. 7 (count): the dynamic programme is cubic in the ring; 3 to 7 is
/// what #2458's records used.
pub const IMPROVE_MAX_RING_REMOVE: usize = 7;

/// The longest ring an edge split (insertion) retriangulates. 24 (count): bounds an insertion's work.
pub const IMPROVE_MAX_RING_SPLIT: usize = 24;

/// Only for a tet below this does the improvement pass try a merge that needs smoothing after it, and the nodes around the
/// tet (spec E4-09, step 4; CR #3486, ADR-0095, the user's "Approve proposed (Recommended)", 2026-12-26). 15 degrees in
/// rad (angle): R6's bar, `R6_MIN_DIHEDRAL`. Measured at 25 degrees instead (every tet the step looks at), nist ftc_10 rb
/// falls from 16.29 to 13.91 degrees; at 15 it keeps 15.49.
pub const IMPROVE_MERGE_TRY_BELOW: AngTol = AngTol(15.0 * std::f64::consts::PI / 180.0);

/// The merges tried, best first, for one corner of a tet under `IMPROVE_MERGE_TRY_BELOW`. 3 (count): bounds a trial's
/// work; set before the runs of CR #3486, no other value tried.
pub const IMPROVE_MERGE_TRIES: usize = 3;

/// The merges tried, best first, for one node around such a tet, when none of its corners helped. 8 (count): as
/// `IMPROVE_MERGE_TRIES`; more, because these tets are few.
pub const IMPROVE_MERGE_AROUND_TRIES: usize = 8;

/// The nodes around a tet are tried only in a round's step that starts with fewer tets than this under
/// `IMPROVE_MERGE_TRY_BELOW`. 2,000 (count): bounds the step's work while many tets are bad; as `IMPROVE_MERGE_TRIES`.
pub const IMPROVE_MERGE_AROUND_MAX: usize = 2_000;

/// Rounds of the improvement pass. 40 (count): a termination guard; the spike's longest run is in doc 14.
pub const IMPROVE_MAX_ROUNDS: usize = 40;

/// Rounds in a row without `IMPROVE_ROUND_GAIN` that end the pass. 3 (count), as measured.
pub const IMPROVE_PATIENCE: usize = 3;

/// A round that leaves more tets under `IMPROVE_INSERT_BELOW` than there were before it, and raises the worst tet by
/// less than this over the best worst before it, ends the improvement pass (spec E4-09, CR #3299: the user's
/// "Approve as written (Recommended)", 2026-12-15). 1 degree in rad (angle): stated before any run, not tuned; about
/// 175 times `IMPROVE_ROUND_GAIN`, so it judges rounds that grow the mesh's bad set, not rounds that merely crawl.
/// Measured: it ends nist stc_08 and ftc_09 after one or two rounds, where stc_08 hit the 4 h cap and ftc_09 ran 11
/// rounds and about 19 minutes of `improve` before its refusal, and fires on no part that passes.
pub const IMPROVE_STALL_GAIN: AngTol = AngTol(std::f64::consts::PI / 180.0);

/// Two cosines closer than this can have computed `acos` values in the wrong order, so the improvement pass (spec E4-09)
/// reads both (CR #3421, decided by the director under the user's delegation of 2026-12-23). 4 `f64::EPSILON` (ratio, a
/// difference of cosines). It assumes that the host's `acos` is right to one last place: `acos` changes at least as fast as
/// its argument, and a result in [2, pi] that is one last place off is off by 2 `EPSILON`, so two such errors reverse an
/// order only within 4 `EPSILON`. Measured on Apple's libm: every reversal in 60 million samples was between neighboring
/// numbers (at most `EPSILON` / 2). Not a tuning value: a larger slack only costs time.
pub const ACOS_ORDER_SLACK: RelTol = RelTol(Ratio::new(4.0 * f64::EPSILON));

/// Split rounds before the restoring step's refusal (spec E4-08 step 1, CR #3223): each round splits the
/// subsegments that pin the faces the restoring step leaves and recovers again. 6 (count), the user's choice on #3223: a
/// termination guard; the measured parts need 1 to 6 rounds; NIST ftc_10 ap242-e2 needs all 6 (CR #3419).
pub const RESTORE_SPLIT_ROUNDS: usize = 6;

/// Rounds that split walls still further from the true surface than their chord (spec E4-09, "Split to recover", #3364).
/// 6 (count), as `RESTORE_SPLIT_ROUNDS`. A quad still past its chord after them is kept, and the run warns of it. Measured:
/// at most 2 rounds.
pub const WALL_SPLIT_ROUNDS: usize = 6;

/// Rounds that give one solid's splits of a shared edge to the solids it bonds to (spec E4-09, "Shared splits"). 6 (count),
/// as `RESTORE_SPLIT_ROUNDS`: a termination guard, after which the refusal stands. Measured: 1 round.
pub const SHARED_SPLIT_ROUNDS: usize = 6;

/// Rounds that put one solid's wall swap on a bonded face into both solids (spec E4-09). 6 (count), as
/// `RESTORE_SPLIT_ROUNDS`: a termination guard, after which the boundary check refuses a quad they still disagree on.
/// Measured: 1 round.
pub const SHARED_SWAP_ROUNDS: usize = 6;

/// Facet rounds before a patch's refusal (spec E4-07 step 6.2 (5), CR #3294): when no fill and no expansion recovers a
/// patch, each round splits the patch's outline subsegments that a node of the surface strictly encroaches and recovers
/// again (Si and Gärtner 2010, section 6: Steiner points on segments make the subsegments Delaunay). 8 (count), the
/// user's "Approve, cap 8" (2026-12-18): a termination guard; NIST stc_08 ap242-e3's brep:264 recovers after 1.
pub const FACET_SPLIT_ROUNDS: usize = 8;

/// The slope of the in-house mesher's interior size field (ADR-0083, CR #3370, row graded-size; the user's "0.35",
/// 2026-12-17): the size at a point is min(h, s_i + this x its distance to boundary node p_i) over every p_i, s_i the
/// mean length of p_i's boundary edges, so the interior grows from the surface's size to h by at most 0.35 mm per mm.
/// 0.35 (ratio). Chosen by the user from a measured ladder against their oracle (nist stc_08's refined mesh under 15%
/// of its tets under 25 degrees, the triplet above R6's bar, the committed tier no worse): 0.5 gives 15.58%, 0.4
/// 14.98%, 0.35 14.71% at 875,296 nodes, 0.3 14.32%; the triplet and the tier held at every slope. A gentler slope
/// adds nodes for a fraction that flattens near 14%; a steeper one misses the bar.
pub const GRADE_SLOPE: Ratio = Ratio::new(0.35);

/// The thin-wall cap's size per unit of wall thickness (spec E4-05, the thin-wall cap, row graded-surface; the user's
/// "Thin-wall cap, prototype", 2026-12-19, and "Raise the tier's CPU budget", keeping k = 3, 2026-12-20): a surface
/// triangle with an opposed face at a distance t gives a feature point of size 3 t, where 3 t is under h (so t is under
/// h / 3) and not under `MESH_THIN_LEAST` times h, and the surface is graded from it at `GRADE_SLOPE`. 3 (ratio). A tet on a surface triangle of
/// inradius r with its fourth node across a wall of thickness t has a dihedral of at most atan(t / r), so a wall meshed
/// at 15.6 times its thickness (NIST ctc_03 rc's 1.9 mm plate at 29.7 mm) cannot pass R6's bar. Measured on ctc_03 rc
/// alone (farm rumi-6dc5487, one quiet host): k = 2, 3, 4, 5 and 6 give a worst dihedral of 0.00, 12.49, 10.29, 10.29
/// and 8.33 degrees in 123, 109, 91, 74 and 59 CPU s, against 4.0 degrees in 34 s without the cap.
pub const MESH_THIN_K: Ratio = Ratio::new(3.0);

/// The least size the thin-wall cap asks for, as a ratio of the mesh size h (spec E4-05, the thin-wall cap): a wall whose
/// 3 t is under this times h, so thinner than h / 30, gives no feature point and is meshed as without the cap. 0.1
/// (ratio). The value is the user's ("Stop at 1/30", CR #3414, 2026-12-23). A flat face of side L takes about 2 (L / s)^2 triangles
/// at size s, so the cost grows as the square of h / t. Measured on 360 x 360 mm sheets at 30 mm: 0.3 mm thick (3 t = 0.03 h) the
/// cap goes over the face budget, and held to 0.15 h it takes 24 times the CPU time for a worst dihedral of 2.2
/// degrees against 0.5; 1 mm thick (0.1 h) it takes 1.8 to 9.8 degrees. On the fetched NIST parts the least 3 t is 0.12 to 0.97 h,
/// but for two points of ctc_02 rc at 0.09 h.
pub const MESH_THIN_LEAST: Ratio = Ratio::new(0.1);

/// How far from anti-parallel two triangles' normals may be for one to be the other's opposed face (spec E4-05, the
/// thin-wall cap). 30 degrees (angle): the walls of a plate, a rib or a shell are parallel or nearly so; a face meeting
/// another at a corner (normals 90 degrees apart or less) is not a wall across from it.
pub const MESH_THIN_OPPOSED: AngTol = AngTol(std::f64::consts::PI / 6.0);

/// The cell, as a ratio of the mesh size h, in which the thin-wall cap keeps one feature point, the one of least size
/// (spec E4-05, the thin-wall cap). 0.25 (ratio): it thins the points where the first mesh is much finer than h (a
/// curved wall, a refined rim), and hardly at all on a flat wall, whose centroids are farther apart than a cell. A kept
/// point stands for its cell's others within the slope's growth over the cell's diagonal, 0.35 x 0.25 x 3^0.5 = 0.15 h.
/// As the prototype was measured with; no other value was measured.
pub const MESH_THIN_CELL: Ratio = Ratio::new(0.25);

/// The too-big test of the graded surface (spec E4-05, the thin-wall cap): a triangle whose longest side is over this
/// times the field at its centroid takes its centroid. 2^0.5 (ratio), as the prototype was measured with (no other
/// value was measured): a triangle at the field's size keeps sides somewhat over it, so a factor of 1 would split
/// triangles already at the size asked for.
pub const MESH_GRADE_TOO_BIG: Ratio = Ratio::new(std::f64::consts::SQRT_2);

/// Halvings of a boundary piece toward the surface field (spec E4-05, the thin-wall cap, step 2). 20 (count): a
/// termination guard, an error when reached; 2^-20 of a piece at h is under `MESH_MIN_PIECE` at every corpus size.
pub const MESH_GRADE_HALVINGS: u32 = 20;

/// Step lengths of the 26-direction local smoothing search, each a fraction of the shortest edge of the vertex's
/// link (dimensionless). As measured; a geometric ladder, strictly decreasing.
pub const SMOOTH_STEPS: [f64; 6] = [0.4, 0.2, 0.1, 0.05, 0.02, 0.01];

/// The Laplacian smoothing candidates, each a fraction of the way to the link's centroid (dimensionless). As
/// measured.
pub const SMOOTH_PULLS: [f64; 3] = [1.0, 0.5, 0.25];

/// Search rounds per vertex per smoothing call. 6 (count), as measured.
pub const SMOOTH_ITERATIONS: usize = 6;

/// Where on the opposite edge a bisector point may fall: from `.0` to `.1`, a parameter of the edge, 0.05 to 0.95
/// (dimensionless, parametric). A point nearer an end than 5% makes a sliver of its own.
pub const SPLIT_WINDOW: (ParamTol, ParamTol) =
    (ParamTol(Param::new(0.05)), ParamTol(Param::new(0.95)));

/// The two edge-perpendicular directions are antiparallel, so there is no bisector, when the norm of their sum is
/// under this. 1e-6 (dimensionless, a sum of two unit vectors): a dihedral within 2e-6 rad of flat, where there is
/// nothing to bisect.
pub const BISECTOR_DIR_FLOOR: RelTol = RelTol(Ratio::new(1e-6));

/// The bisecting plane is parallel to the opposite edge when the absolute denominator is under this. 1e-12 mm^2
/// (distance-squared: a length times a cross product of a length and a unit vector), a plain `f64` because
/// `rumi-core::units` has no area. The spike's literal, absolute, valid for parts in mm (`CONVENTIONS.md`); a
/// scale-free form would change the measured design, so a record that shows it matters is a CR.
pub const BISECTOR_DEN_FLOOR: f64 = 1e-12;

/// R6's bar: every tet's minimum dihedral is above it. 15 degrees in rad (angle): the user's R6 as written, kept
/// on #2471 (2026-11-26). The mesher does not read it (not the driver, the pass or the pipeline): the acceptance test
/// `crates/rumi-mesh-inhouse/tests/r6.rs` enforces R6 against its own `R6_MIN_DIHEDRAL_DEG`. A mesh under the bar is
/// returned (CR #2553, the user, 2026-11-30), and the `mesh` tool warns of it (CR #3508).
pub const R6_MIN_DIHEDRAL: AngTol = AngTol(15.0 * std::f64::consts::PI / 180.0);

/// The overlay's CDT angle limit, and the floor of an overlaid triangle. 20 degrees in rad (angle): the surface
/// mesher's own floor (E4-05, the user's 2026-11-23 decision); the 15 degree dihedral bar needs no worse a face.
pub const OVERLAY_MIN_ANGLE: AngTol = AngTol(20.0 * std::f64::consts::PI / 180.0);

/// The CDT's maximum triangle area as a multiple of an equilateral triangle's area on `h`: `1.5 * (sqrt(3)/4) *
/// h^2` (dimensionless). The same rule as E4-05 step 5, so overlaid and plain faces have the same size.
pub const OVERLAY_AREA_FACTOR: RelTol = RelTol(Ratio::new(1.5));

/// The most points one overlay may add. 10 000 (count): a guard far above need (a lens annulus at h = 1 mm has some
/// hundreds); a choice, not a measurement; running out is `Failed`.
pub const OVERLAY_POINT_BUDGET: usize = 10_000;

/// The absolute bound of the overlay tests' closed-form area checks (a total of 100 mm^2, face areas of 128 and 60,
/// a shared area of 48). 1e-9 mm^2 (area), a plain `f64` because `rumi-core::units` has no area here. A derivation,
/// not a measurement: one ulp of a sum near 100 mm^2 is 1.4e-14, and some hundreds of additions plus the cross-product
/// rounding of each triangle's area can accumulate to about 1e-11 at the worst, so the bound has about two decades of
/// margin over that. The literal the tests carried (ADR-0051), neither loosened nor tightened.
pub const OVERLAY_TEST_AREA_ABS: f64 = 1e-9;

/// The bound of `volume_mesher_constants_have_their_unit_and_range`'s comparison of an angle constant with its
/// degree form. 1e-12 rad (angle): a few ulps of a 0.3 to 0.5 rad value times the degree conversion (about 1e-16),
/// four decades above rounding. The literal the test carried (ADR-0051), neither loosened nor tightened.
pub const CONSTANT_ANGLE_CLOSE: AngTol = AngTol(1e-12);

/// The kinematic level's one numerical floor (`rumi-kinematic`, ADR-0061). 1e-9 (dimensionless, relative).
/// Its contact equations are scaled so that every entry is of order one (translations in mm, rotations
/// times a characteristic length in mm), and every decision is this ratio times the natural scale of the
/// quantity: a contact row whose part outside the rows already taken is below it times the largest row is
/// dependent (the rank); a gap or a residual below it times the characteristic length is zero (a closed
/// clearance, a consistent over-constraint); a force below it times the applied loads is zero (a balanced
/// free motion, a reaction that is neither compressive nor tensile). Round-off of the dense elimination
/// is about n * cond * eps: 1.3e-11 for 60 unknowns (ten parts) at a condition number of 1e3, so 1e-9 is
/// about two decades above it. It is three decades below 1e-6, the smallest ratio a drawn mount holds
/// (1 um on a 1 m lever arm, or two contact normals 1 urad from parallel), so no intended constraint is
/// read as dependent.
pub const KINEMATIC_RANK: RelTol = RelTol(Ratio::new(1e-9));

/// Transient thermal (spec E5-06, as revised): two ways of computing one implicit-Euler algebra agree
/// when they differ by at most this fraction of the field. 1e-10 (RelTol, dimensionless). The difference
/// is round-off, bounded by steps x eps x the condition number of `A = C/dt + K + H`: 100 x 2.2e-16 x
/// 4e3, about 1e-10 at that condition number; the one-tet system is far below it (2e-11 measured at
/// k = 1e6, CR 3067), so the bound has margin.
pub const TRANSIENT_ALGEBRA_REL: RelTol = RelTol(Ratio::new(1e-10));

/// The fields agree after `(rho cp, dt, times)` become `(2 rho cp, 2 dt, 2 times)` when they differ by at
/// most this fraction (spec E5-06). 1e-10 (RelTol, dimensionless). `C/dt` is the same matrix, so only
/// round-off differs, the same bound as `TRANSIENT_ALGEBRA_REL`.
pub const TRANSIENT_SCALE_REL: RelTol = RelTol(Ratio::new(1e-10));

/// An output time is on the step grid when `|t/dt - round(t/dt)| <= this * round(t/dt)` (spec E5-06
/// item 3). 1e-9 (RelTol, dimensionless). `t/dt` of two f64s differs from an integer by round-off near
/// 1e-16 relative, and 1e-9 still tells consecutive multiples apart up to 1e8 steps; a looser bound would
/// accept an off-grid request.
pub const TRANSIENT_STEP_REL: RelTol = RelTol(Ratio::new(1e-9));

/// A `job.dat` table belongs to an output time when its printed time differs from the output time by at
/// most this fraction of it (spec E5-06). 1e-7 (RelTol, dimensionless). ccx prints the time to 8
/// significant digits, up to 5e-8 relative, so 1e-7 holds with a factor 2. Consecutive tables differ by
/// 1/n relative, so above 6.7e6 steps two can be within it, and the nearest is taken, which is the right one
/// up to 1e7 steps. `TRANSIENT_STEP_REL` (1e-9) would reject a valid table.
pub const TRANSIENT_CCX_TIME_REL: RelTol = RelTol(Ratio::new(1e-7));

/// rumi's transient field and CalculiX's `*HEAT TRANSFER, DIRECT` agree on one mesh when every node differs
/// by at most this, in K (spec E5-06, O2 of plan #3128). 5e-2 K (TempTol, kelvin): 3 times the largest
/// difference measured at dt = 1 s, 1.651e-2 K (at 10 s; 5.169e-3 K at 20 s and 5.237e-3 K at 40 s), on the
/// bar (Tet4, 5 mm; `bar_transient_matches_calculix`), 4.953e-2 K rounded up to 5 times a power of ten.
/// At dt = 0.25 s the largest are 1.777e-2, 4.602e-3 and 5.435e-3 K. The gap is the lumped capacity matrix
/// against CalculiX's consistent one, and peaks early, while the front crosses the mesh.
pub const TRANSIENT_XCHECK_T: TempTol = TempTol(Temperature::new(5e-2));

/// The Richardson value `2 T_{dt/2} - T_dt` of the transient bar and the 400-term Carslaw and Jaeger
/// slab series agree when they differ by at most this, in K (spec E5-06, O3 of plan #3128;
/// `bar_matches_the_slab_series_after_richardson`). 1e-2 K (TempTol, kelvin): 3 times rumi's measured
/// Richardson residual at the insulated end at 40 s, 3.22e-3 K (dt = 1 and 0.5 s, the lumped matrix on the
/// bar, Tet4 at 5 mm; Richardson 353.65372 K, series 353.65694 K), 9.66e-3 K rounded up to 1 times a power
/// of ten. CalculiX's residual on the same pair was 0.0154 K (spike #3054): the lumped matrix's spatial
/// error is smaller here than CalculiX's consistent one.
pub const TRANSIENT_SLAB_T: TempTol = TempTol(Temperature::new(1e-2));

/// The open interval the ratio `(T_dt - T_dt/2) / (T_dt/2 - T_dt/4)` of successive differences must lie in
/// for a first-order scheme (spec E5-06, O3; `error_is_first_order_in_dt`). (1.7, 2.3), dimensionless:
/// halving dt halves the error, so first order gives 2; CalculiX on the same mesh measured 1.907 (spike
/// #3054), inside by 0.2, and a second-order scheme gives 4, a zeroth-order one 1.
pub const TRANSIENT_ORDER_RATIO: (Ratio, Ratio) = (Ratio::new(1.7), Ratio::new(2.3));

/// Each difference of the order test must be at least this, in K (spec E5-06, O3;
/// `error_is_first_order_in_dt`), or the ratio is noise. 1e-2 K (TempTol, kelvin): 100 times the 1e-4 K
/// print resolution of CalculiX's `job.dat` (spike #3054). `nodal.json` prints full f64, so for rumi this
/// is a margin against noise, not a resolution; the spike's differences were 5600 times the resolution.
pub const TRANSIENT_ORDER_SIGNAL_T: TempTol = TempTol(Temperature::new(1e-2));

/// The transient field after 30 slowest time constants equals `thermal_steady`'s when each node differs by
/// at most this, in K (spec E5-06, O3; `long_time_limit_equals_thermal_steady`). 1e-9 K (TempTol,
/// kelvin): backward Euler decays as `(1 + dt/tau)^-N`, at dt = tau/10 and 30 tau `1.1^-300` is 4e-13 of
/// the 100 K step, 4e-11 K; two Cholesky solves of one K differ by round-off near 1e-12 of the step,
/// 1e-10 K, one decade under the bound.
pub const TRANSIENT_STEADY_T: TempTol = TempTol(Temperature::new(1e-9));

/// A lumped transient field leaves `[T0, T1]` by at most this, in K (spec E5-06 item 2, O3;
/// `lumped_field_stays_between_its_extremes`). 3e-2 K (TempTol, kelvin): the measured excursion, 2.844e-2 K
/// at step 2 of dt = 0.01 s on the bar (Tet4, 5 mm; z = 0 held at 400 K, 300 K initial, insulated; 1.907e-2 K
/// at step 1), rounded up to one digit. A nonzero excursion means the bar's K has a positive off-diagonal
/// (no M-matrix), the case spec E5-06 item 2 replaces the 1e-9 K bound for; it is 0.03 percent of the
/// 100 K step, under the rule's 0.1 K limit.
pub const TRANSIENT_BOUND_T: TempTol = TempTol(Temperature::new(3e-2));

/// How far a material's tensor inputs may be from what they must be exactly and still be accepted
/// (`rumi_fem::GeneralMaterial::check`, `ConductivityTensor::check`; ADR-0065). 1e-9 (dimensionless,
/// relative). A stiffness, an expansion or a conductivity matrix is symmetric when each pair of mirrored
/// entries differs by at most this times the matrix's largest entry; a material frame is orthonormal when
/// each dot product of two of its axes is within this of 0, or of 1 for an axis with itself (the axes are
/// unit vectors, so the bound is already relative). A matrix rotated or inverted in `f64`, and a triad
/// built from `sin` and `cos`, meet both to about 1e-15, so 1e-9 is six decades above round-off. An
/// error δ in a frame or in a symmetric pair moves every strain by about δ, so whatever is accepted is
/// four decades inside the cross-check tolerance `XCHECK_U_REL` (1e-5); a matrix or a triad typed to
/// fewer than nine digits is refused, never silently used. Also the bound on a part frame's axes
/// (`rumi_parts`, spec E4-18): unit and orthogonal within it, else refused, never normalised.
pub const MATERIAL_TENSOR: RelTol = RelTol(Ratio::new(1e-9));

/// The shift of the modal eigen-solve (`rumi_fem::solve_modes`, ADR-0066), as a fraction of the scale
/// `tr(K) / tr(M)`: `K + μ M` is factored with `μ` this times that scale. 2⁻²⁶, the square root of the
/// `f64` machine epsilon (dimensionless, relative). The scale is a mean of the diagonal Rayleigh
/// quotients, near the top of the spectrum, and round-off in `K x` is the machine epsilon times it; the
/// square root balances the two things a shift costs: the factorization of a free body's `K + μ M` has a
/// condition number of about the inverse of this (half of double precision kept in the rigid
/// directions), and a mode converges at `(λ_i + μ) / (λ_{q+1} + μ)`, which is the unshifted rate for
/// every mode less than seven decades in `λ` below the scale.
pub const MODAL_SHIFT: RelTol = RelTol(Ratio::new(1.490_116_119_384_765_6e-8));

/// A mode is a rigid-body mode, reported at exactly 0 Hz, when its eigenvalue is at most this times
/// `tr(K) / tr(M)`, or the mode's own scale where that is larger ([`MODAL_ROUND_OFF`]), and the supports leave that many rigid-body motions (`rumi_fem::solve_modes`, ADR-0066, ADR-0105). 2⁻³⁹, the machine epsilon to the power ¾
/// (dimensionless, relative): the geometric mean of the round-off level of a computed eigenvalue (the
/// machine epsilon times the scale, times a small count) and of [`MODAL_SHIFT`], four decades from
/// each, so a round-off value is never read as a frequency. A real mode under it, whose frequency is under a millionth of the mesh's own top
/// frequency, is told apart by the count of motions.
pub const MODAL_RIGID: RelTol = RelTol(Ratio::new(1.818_989_403_545_856_5e-12));

/// The modal eigen-solve stops when each wanted mode's residual
/// `‖K φ − λ M φ‖₂ / max(‖K φ‖₂, μ ‖M φ‖₂)` is at most this (`rumi_fem::solve_modes`, ADR-0066). 1e-6
/// (dimensionless, relative). An eigenvalue is then right to about the square of it, 1e-12, and a shape to about it
/// over the relative gap to the next mode. The floor round-off leaves is the machine epsilon times `tr(K) / tr(M)`
/// over the larger of
/// `λ` and `μ`: [`MODAL_SHIFT`] itself, 1.5e-8, times a small count for a rigid-body mode, and less for an
/// elastic mode within seven decades of the scale, so 1e-6 is more than a decade above the floor and five
/// decades tighter than the 1e-1 a wrong mode leaves.
pub const MODAL_RESIDUAL: RelTol = RelTol(Ratio::new(1e-6));

/// The modal eigen-solve also wants each wanted elastic eigenvalue to have moved by at most this
/// fraction of itself in the last iteration (`rumi_fem::solve_modes`, ADR-0066). 1e-9 (dimensionless,
/// relative): 5e-10 in the frequency, two decades below the seven digits CalculiX prints
/// (`XCHECK_U_REL`'s note). An eigenvalue converges with the square of the residual, so this is met
/// before [`MODAL_RESIDUAL`] unless the iteration is slow, which is the case it guards: a small change
/// with a large residual is a slow iteration, not a converged one. A rigid-body mode is exempt (its
/// value is round-off and is reported as zero, [`MODAL_RIGID`]), and one far below the scale may move by [`MODAL_ROUND_OFF`].
pub const MODAL_EIGENVALUE: RelTol = RelTol(Ratio::new(1e-9));

/// A mode of the modal eigen-solve that passes [`MODAL_RESIDUAL`] only by its own scale must also balance through the inverse:
/// `‖φ − (λ + μ) (K + μ M)⁻¹ M φ‖_M · (λ + μ) / λ` is at most the residual, or the mode's own rounding ([`MODAL_ROUND_OFF`] times its scale over its
/// eigenvalue) where that is more, and never more than this (`rumi_fem::solve_modes`, ADR-0108). 1e-5 (dimensionless, relative): ten times
/// [`MODAL_RESIDUAL`], and the ratio stays when a caller gives another residual. Rounding limits this measure as well: with the residual alone, 22 of
/// 1,018 measured models more are refused, 10 of them one bar of 800 times its thickness. With ten times for every mode, 5 of the 638 that the solve
/// before ADR-0108 finished get shapes up to 5 times less accurate.
pub const MODAL_INVERSE_RESIDUAL: RelTol = RelTol(Ratio::new(1e-5));

/// An elastic eigenvalue of the modal eigen-solve has settled, too, when it moved by at most this times the mode's scale in the last iteration
/// (`rumi_fem::solve_modes`, ADR-0105). 2⁻⁵², the `f64` machine epsilon (dimensionless, relative): the round-off level of a computed
/// eigenvalue. The scale is `tr(K) / tr(M)` with each component weighted by its square in the mode, and at least the whole mesh's: a light and
/// fine part beside a heavy and coarse one rounds by its own. For an eigenvalue under 2.2e-7 of that scale it is more than [`MODAL_EIGENVALUE`] of itself, which such a mode meets only by
/// luck. Measured on cantilevers of 1300 and 2000 mm: a converged eigenvalue still moves by up to 0.18 of this per iteration.
pub const MODAL_ROUND_OFF: RelTol = RelTol(Ratio::new(f64::EPSILON));

/// Two conditions on the rigid-body motions of a mesh, a held component or a node that two bodies share, are one when they differ by at most
/// this (`rumi_fem::solve_modes`, ADR-0105). 2⁻¹⁹, 1.9e-6 (dimensionless; the rows are translations and rotations times the body's size): a
/// support that is this much of the size off a line. The stiffness it gives goes with the square, 3.6e-12 of the body's own, which is about
/// [`MODAL_RIGID`]: a smaller offset leaves a motion that the solve cannot tell from a free one, and typed or rounded coordinates have such offsets. On a
/// fine mesh, whose scale is higher, an offset up to a few times this can still be refused as too low ([`MODAL_LEAST`]). On a body stretched over 100
/// times the count can be one too many; it is only a cap, for a mode at 0 Hz must lie under [`MODAL_RIGID`] as well.
pub const MODAL_MOTION_RANK: RelTol = RelTol(Ratio::new(1.907_348_632_812_5e-6));

/// An elastic eigenvalue of the modal eigen-solve at or under this times the mode's scale ([`MODAL_ROUND_OFF`]) is refused, not reported
/// (`rumi_fem::solve_modes`, ADR-0105). 2⁻⁴⁶, 64 times [`MODAL_ROUND_OFF`] (dimensionless, relative): that allowance is then at most 1/64 of
/// the eigenvalue, so under 1% of the frequency. Measured at twice this value (a cantilever 10 m long and 10 mm thick in cells of 10 mm): 3e-4
/// above beam theory, as at 6 m. A rigid-body mode, whose value is round-off, is known from the supports instead and may lie under it.
pub const MODAL_LEAST: RelTol = RelTol(Ratio::new(64.0 * f64::EPSILON));

/// The most iterations the modal eigen-solve takes before it fails (`rumi_fem::solve_modes`,
/// ADR-0066). A count. A mode converges by the factor `λ_n / λ_{n+9}` in its residual per iteration
/// (eight guard vectors): 0.9, a dense cluster of nine modes within 10% in `λ`, needs 130 iterations
/// for six decades. 300 is twice that. After 20 iterations the solve searches a wider space and converges faster than that (ADR-0105):
/// a held plate whose lowest twelve modes lie within 5.2% in `λ` takes 40 iterations. Past 300 the solve says which condition failed.
pub const MODAL_MAX_ITERATIONS: usize = 300;

/// How many iterations without a new lowest residual by the mesh's scale the modal eigen-solve goes on for, before it takes modes that only their own
/// scales let pass (`rumi_fem::solve_modes`, ADR-0108). A count. While that residual falls, the modes still get better. Of the 638 measured models that
/// the solve before ADR-0108 finished, 16 get a less accurate shape without a wait, by up to 1.9 times, 1 with a wait of 5 and none with 10.
pub const MODAL_WAIT: usize = 10;

/// The most modes one modal eigen-solve computes (`rumi_fem::solve_modes`, ADR-0066). A count. The
/// subspace iteration keeps about six blocks of `count + 8` vectors over the free components, 48 bytes
/// per component and vector: 100 modes on the 5e5 components of the largest mesh the gate's static runs
/// use (the mirror of `fixtures/mirror/` at 2.5 mm) is 2.6 GB beside the factor's 8 GB, the most a laptop
/// holds. A solve that takes more than 20 iterations keeps up to eleven blocks (ADR-0105), 4.8 GB there. The ADR scopes subspace iteration to the ten to thirty modes a mount study asks for and points
/// to Lanczos past a hundred; 100 is three times the top of that scope. Past it the request is refused
/// before anything is assembled (review of row `modal`: `modes: 100000` would have tried about 240 GB).
pub const MODAL_MAX_MODES: usize = 100;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_split_lies_between_the_measured_rim_offsets() {
        let split = BAND_SPLIT.length().value();
        assert!(split > 3.3e-6, "OCCT does not split a rim 3.3e-6 mm off");
        assert!(split < 8.6e-5, "OCCT splits a rim 8.6e-5 mm off");
        assert!(split < IMPORT_BOOLEAN.length().value());
    }

    /// Given the angle that tells an edge of the part from a smooth face, and the surface mesher's default angle; then they are equal, so
    /// naming the first changed no mesh.
    /// oracle: property the user's "Approve all groups", 2026-12-26: every default stays at its value
    #[test]
    fn the_feature_angle_is_the_default_surface_angle() {
        assert_eq!(FEATURE_ANGLE.radians(), MESH_ANGLE.radians());
        assert_eq!(FEATURE_ANGLE.radians(), 0.3);
    }

    #[test]
    fn modal_shift_and_rigid_threshold_are_powers_of_the_machine_epsilon() {
        // oracle: closed-form eps = 2^-52, so its square root is 2^-26 and its power 3/4 is 2^-39,
        // both exact in f64; the rigid threshold is the geometric mean of eps and the shift
        let shift = MODAL_SHIFT.ratio().value();
        let rigid = MODAL_RIGID.ratio().value();
        assert_eq!(shift * shift, f64::EPSILON);
        assert_eq!(rigid * rigid, f64::EPSILON * shift);
        assert!(MODAL_RESIDUAL.ratio().value() > 10.0 * shift);
        assert!(MODAL_EIGENVALUE.ratio().value() < MODAL_RESIDUAL.ratio().value());
        const { assert!(MODAL_MAX_ITERATIONS >= 260) };
    }

    /// Given the limit through the inverse and the residual; then the first is ten times the second, and the wait for a better residual is ten
    /// iterations, far under the most that a solve may take.
    /// oracle: spec ADR-0108 (sentences 3 and 4)
    #[test]
    fn a_mode_that_rounding_hides_may_miss_the_residual_ten_times() {
        assert_eq!(MODAL_INVERSE_RESIDUAL.ratio().value(), 1e-5);
        assert_eq!(MODAL_RESIDUAL.ratio().value(), 1e-6);
        assert_eq!(MODAL_WAIT, 10);
        const { assert!(MODAL_WAIT < MODAL_MAX_ITERATIONS) };
    }

    #[test]
    fn modal_max_modes_covers_the_adr_s_scope() {
        // oracle: spec ADR-0066 (subspace iteration for the ten to thirty modes of a mount study, Lanczos
        // past a hundred): the maximum covers the scope and stays under the hundreds
        const { assert!(MODAL_MAX_MODES >= 30 && MODAL_MAX_MODES <= 100) };
    }

    #[test]
    fn kinematic_rank_sits_between_round_off_and_a_real_lever_arm() {
        // oracle: closed-form the round-off of a dense elimination, n * cond * eps, for the largest
        // system the kinematic level is written for (60 unknowns, condition 1e3): a decade clear of it
        let rank = KINEMATIC_RANK.ratio().value();
        assert!(rank > 10.0 * 60.0 * 1e3 * f64::EPSILON);
        // 1 um on a 1 m lever arm, the smallest ratio of lengths a mount is drawn with
        assert!(rank < 1e-6);
    }

    #[test]
    fn an_accepted_pretension_tilt_slides_the_cut_by_at_most_the_cross_check_share_of_its_opening()
    {
        // oracle: closed-form the slide across a cut whose normal is tilted by t, as a share of its opening, is t
        // (tan t to t^3 / 3), which CalculiX 2.23 gave at 1e-1 to 1e-5 rad (CR #3413)
        let tilt = PRETENSION_TILT.radians();
        assert_eq!(tilt, 1e-5);
        assert!(tilt <= XCHECK_U_REL.ratio().value());
    }

    #[test]
    fn pretension_shank_bound_is_twice_the_joints_miss_and_above_the_halved_miss() {
        // oracle: reference #3347's measurement: the joint's shank-stress miss 0.002462 at 3 mm, 0.000346 at 1.5 mm
        let shank = PRETENSION_SHANK_REL.ratio().value();
        assert_eq!(shank, 0.00493);
        assert!(shank >= 2.0 * 0.002462);
        assert!(shank > 0.000346);
        assert!(shank > TIE_COLLOCATION_REL.ratio().value());
    }

    #[test]
    fn tie_constants_sit_between_round_off_and_the_cross_check() {
        // oracle: reference row AR's measurements (#3057, #3058): hand checks 7.6e-16 to 1e-14, the tied
        // Tet10 bar's uniform-strain miss at 5 mm 1.415e-4
        let (tie, round_off) = (
            TIE_COLLOCATION_REL.ratio().value(),
            MPC_ROUND_OFF_REL.ratio().value(),
        );
        assert_eq!(tie, 2e-4);
        assert_eq!(round_off, 1e-12);
        assert!(tie > 1.415e-4);
        assert!(round_off > 1e-14);
        assert!(round_off < XCHECK_U_REL.ratio().value());
        assert!(XCHECK_U_REL.ratio().value() < tie);
    }

    #[test]
    fn a_repaired_tet10_is_clear_of_a_false_stress_peak_and_may_stay_curved() {
        // oracle: measurement ADR-0100's table of limits: 0.03 of the straight element's det J is the least that gave no
        // false peak; at 1 no edge could stay curved
        let share = TET10_REPAIRED.value();
        assert!(share > 0.03 && share < 1.0);
    }

    #[test]
    fn material_tensor_sits_between_round_off_and_the_cross_check() {
        // oracle: closed-form a 6 x 6 congruence in f64 loses a few hundred ulps at most; the
        // cross-check's relative bound is what an accepted error must stay well inside
        let tol = MATERIAL_TENSOR.ratio().value();
        assert!(tol > 1e3 * f64::EPSILON);
        assert!(tol < 1e-3 * XCHECK_U_REL.ratio().value());
    }

    #[test]
    fn dist_and_param_tol_round_trip() {
        let x = Length::new(0.25);
        assert_eq!(DistTol::new(x).length(), x);
        let p = Param::new(0.125);
        assert_eq!(ParamTol::new(p).param(), p);
    }

    #[test]
    fn ang_tol_accepts_a_positive_finite_angle_only() {
        assert_eq!(AngTol::new(0.25).unwrap().radians(), 0.25);
        for bad in [0.0, -0.1, f64::NAN, f64::INFINITY] {
            assert!(AngTol::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn oracle_bbox_tess_is_above_the_measured_gaps() {
        // oracle: fixture the sphere's tessellation gap, 5.95e-3 mm (`fixtures/step/sphere.oracle.json`)
        assert!(ORACLE_BBOX < ORACLE_BBOX_TESS);
        assert!(ORACLE_BBOX_TESS.length().value() > 5.95e-3);
    }

    #[test]
    fn oracle_bbox_rel_covers_the_measured_pad_and_stays_small() {
        // oracle: CR #1636, Gmsh's pad 4.62e-6 mm on CTC 3 rc's 485 mm box
        let rel = ORACLE_BBOX_REL.ratio().value();
        assert!(rel * 485.0 > 4.62e-6);
        assert!(rel < 1e-7);
    }

    #[test]
    fn param_tol_is_dimensionless() {
        // A `ParamTol` reads back as a `Param`, never a `Length`; the constants are ordered
        // round-off above the basis zero, and both are far under any step taken on purpose.
        let round_off: Param = KNOT_ROUND_OFF.param();
        let zero: Param = BASIS_ZERO.param();
        assert_eq!(zero.value(), f64::EPSILON);
        assert!(zero.value() > 0.0);
        assert!(zero < round_off);
        assert!(round_off.value() <= 1e-9);
        assert!(NURBS_ORACLE < NURBS_FD_ORACLE);
        assert!(NURBS_FD_ORACLE < ROUNDED_4DP);
        assert!(NURBS_FD_STEP.param().value() > 0.0);
        assert!(NURBS_ORACLE < ROUNDED_4DP);
        assert!(ROUNDED_4DP < ROUNDED_3DP);
    }

    #[test]
    fn inversion_tolerances_are_tighter_than_coincident() {
        assert!(INVERT_POINT.length().value() > 0.0);
        assert!(INVERT_POINT < COINCIDENT);
        assert!(INVERT_COSINE.ratio().value() > 0.0);
        assert!(INVERT_COSINE.ratio().value() < 1.0);
    }

    #[test]
    fn pole_tie_is_a_micro_radian() {
        assert_eq!(POLE_TIE.radians(), 1e-6);
    }

    #[test]
    fn xcheck_tolerances_are_positive() {
        assert!(XCHECK_T.kelvin().value() > 0.0);
        assert!(XCHECK_U_REL.ratio().value() > 0.0);
    }

    #[test]
    fn probe_is_under_half_the_lens_barrel_gap() {
        let gap_mm = 0.0022;
        assert!(PROBE.length().value() < gap_mm / 2.0);
        assert!(PROBE.length().value() > COINCIDENT.length().value());
    }

    #[test]
    fn import_boolean_is_between_coincident_and_probe() {
        assert!(COINCIDENT <= IMPORT_BOOLEAN);
        assert!(IMPORT_BOOLEAN <= PROBE);
    }

    #[test]
    fn import_cooke_is_above_import_boolean_and_the_measured_gap() {
        // oracle: measurement #1152, Cooke solid 3 face 0 edge 0 lies up to 1.253 um (1.253e-3 mm) off its face
        assert!(IMPORT_BOOLEAN < IMPORT_COOKE);
        assert!(IMPORT_COOKE.length().value() > 1.253e-3);
        assert!(IMPORT_COOKE < FACET_SAG);
    }

    #[test]
    fn import_heal_is_above_the_gap_fixture_and_the_cooke_and_below_the_facet_sag() {
        // oracle: spec E3-10: IMPORT_COOKE < IMPORT_HEAL < FACET_SAG, above gap.py's 10 um vertex gap
        assert!(IMPORT_COOKE < IMPORT_HEAL);
        assert!(IMPORT_HEAL < FACET_SAG);
        assert!(IMPORT_HEAL.length().value() > 1e-2);
    }

    #[test]
    fn facet_sag_is_between_probe_and_a_millimetre() {
        assert!(PROBE < FACET_SAG);
        assert!(FACET_SAG.length().value() < 1.0);
    }

    #[test]
    fn planar_snap_is_between_float_noise_and_coincident() {
        // Above the round-off of a coordinate on a 1 m part (about 1e-13 mm), far below COINCIDENT and MESH_CHORD.
        assert!(PLANAR_SNAP.length().value() > 1e-13);
        assert!(PLANAR_SNAP.length().value() * 100.0 < COINCIDENT.length().value());
        assert!(PLANAR_SNAP < MESH_CHORD);
    }

    #[test]
    fn mass_tolerances_are_ordered() {
        // The B-spline class is the loosest: a fitted pcurve and OCCT's coarser GProp add to the quadrature.
        assert!(MASS_OCCT_REL < MASS_OCCT_BSPLINE_REL);
        assert!(MASS_ONSHAPE_REL < MASS_OCCT_BSPLINE_REL);
        assert!(MASS_OCCT_REL.ratio().value() > 0.0);
    }

    #[test]
    fn mesh_occt_rel_is_between_the_mass_tolerances() {
        // A polyhedron's chord deficit is far above a quadrature's error and below a B-spline fit's.
        assert!(MASS_OCCT_REL < MESH_OCCT_REL);
        assert!(MESH_OCCT_REL < MASS_OCCT_BSPLINE_REL);
        // The volume bound on the sphere fixture: 3 * chord / R with R = 10 mm, under the constant.
        assert!(3.0 * MESH_CHORD.length().value() / 10.0 < MESH_OCCT_REL.ratio().value());
    }

    #[test]
    fn mesh_area_rel_grows_as_the_face_shrinks_and_is_no_looser_than_mesh_occt_rel_at_10_mm() {
        let at = |r: f64| mesh_area_rel(Length::new(r)).ratio().value();
        // At R = 10 mm, where MESH_OCCT_REL's derivation holds: no looser, and about 4 s / R.
        assert!(at(10.0) <= MESH_OCCT_REL.ratio().value());
        let sag = MESH_CHORD.length().value();
        assert!(3.0 * sag / 10.0 < at(10.0) && at(10.0) < 5.0 * sag / 10.0);
        // Larger as R falls, strictly, until MESH_ANGLE binds (R = 0.9 mm), then flat.
        assert!(at(1.5) > at(10.0));
        assert!(at(5.0) > at(10.0));
        assert!(at(1.5) > at(5.0));
        assert_eq!(at(0.5), at(0.1));
        assert_eq!(at(0.0), at(0.1));
        assert_eq!(at(0.1), 1.0 - MESH_ANGLE.radians().cos());
    }

    #[test]
    fn brep_tolerance_floor_is_below_default() {
        // ADR-0027: the floor is below the default, which is the decade of `COINCIDENT`, and the
        // default is below the import tolerance a builder takes as its ceiling.
        assert!(BREP_FLOOR < BREP_DEFAULT);
        assert!(BREP_FLOOR.length().value() > 0.0);
        assert_eq!(BREP_DEFAULT, COINCIDENT);
        assert!(BREP_DEFAULT < IMPORT_BOOLEAN);
    }

    #[test]
    fn merge_constants_are_the_specs() {
        // oracle: spec E4-09, "The constants" table (CR #3486, ADR-0095, the user's values, 2026-12-26)
        assert_eq!(IMPROVE_MERGE_TRY_BELOW, R6_MIN_DIHEDRAL);
        assert!(IMPROVE_MERGE_TRY_BELOW < IMPROVE_INSERT_BELOW);
        assert_eq!(IMPROVE_MERGE_TRIES, 3);
        assert_eq!(IMPROVE_MERGE_AROUND_TRIES, 8);
        assert_eq!(IMPROVE_MERGE_AROUND_MAX, 2_000);
    }

    #[test]
    fn volume_mesher_constants_have_their_unit_and_range() {
        // oracle: spec E4-09, "The constants" table (values as measured in #2458)
        let deg = std::f64::consts::PI / 180.0;
        let close = |a: f64, b: f64| (a - b).abs() < CONSTANT_ANGLE_CLOSE.radians();
        // angles, rad
        assert_eq!(IMPROVE_MIN_GAIN.radians(), 1e-6);
        assert_eq!(IMPROVE_ROUND_GAIN.radians(), 1e-4);
        assert!(IMPROVE_MIN_GAIN < IMPROVE_ROUND_GAIN);
        assert!(close(IMPROVE_SMOOTH_BELOW.radians(), 30.0 * deg));
        assert!(close(IMPROVE_TOPO_BELOW.radians(), 30.0 * deg));
        assert!(close(IMPROVE_INSERT_BELOW.radians(), 25.0 * deg));
        assert!(close(R6_MIN_DIHEDRAL.radians(), 15.0 * deg));
        assert!(close(OVERLAY_MIN_ANGLE.radians(), 20.0 * deg));
        // the bar is below every pass threshold, insertion starts lowest
        assert!(R6_MIN_DIHEDRAL < IMPROVE_INSERT_BELOW);
        assert!(IMPROVE_INSERT_BELOW < IMPROVE_TOPO_BELOW);
        // counts
        assert_eq!(IMPROVE_MAX_RING_REMOVE, 7);
        assert_eq!(IMPROVE_MAX_RING_SPLIT, 24);
        assert_eq!(IMPROVE_MAX_ROUNDS, 40);
        assert_eq!(IMPROVE_PATIENCE, 3);
        assert!(close(IMPROVE_STALL_GAIN.radians(), deg));
        assert!(IMPROVE_ROUND_GAIN < IMPROVE_STALL_GAIN);
        assert_eq!(SMOOTH_ITERATIONS, 6);
        assert_eq!(OVERLAY_POINT_BUDGET, 10_000);
        // dimensionless ladders: strictly decreasing, in (0, 1]
        assert_eq!(SMOOTH_STEPS, [0.4, 0.2, 0.1, 0.05, 0.02, 0.01]);
        assert!(SMOOTH_STEPS.windows(2).all(|w| w[0] > w[1]));
        assert_eq!(SMOOTH_PULLS, [1.0, 0.5, 0.25]);
        assert!(SMOOTH_PULLS.windows(2).all(|w| w[0] > w[1]));
        // parametric window inside (0, 1)
        let (lo, hi) = SPLIT_WINDOW;
        assert_eq!((lo.param().value(), hi.param().value()), (0.05, 0.95));
        // floors
        assert_eq!(BISECTOR_DIR_FLOOR.ratio().value(), 1e-6);
        assert_eq!(BISECTOR_DEN_FLOOR, 1e-12);
        assert_eq!(OVERLAY_AREA_FACTOR.ratio().value(), 1.5);
    }

    #[test]
    fn a_computed_acos_keeps_the_order_of_cosines_further_apart_than_the_slack() {
        // oracle: property `acos` decreases, so of two cosines the larger has the smaller angle; the computed one is right to
        // one last place, so it can miss that only within 4 EPSILON. 2 million random cosines, and the four whose upper
        // neighbor has the larger computed `acos` on Apple's libm (measured 2026-12-23)
        let slack = ACOS_ORDER_SLACK.ratio().value();
        assert_eq!(slack, 4.0 * f64::EPSILON);
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let random = (0..2_000_000).map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        });
        let measured = [
            -0.7423329028841847,
            -0.6975146982096314,
            -0.6910966808370127,
            -0.7448012647197371,
        ];
        for c in measured.into_iter().chain(random) {
            let far = (c + slack).next_up();
            assert!(far > 1.0 || far.acos() <= c.acos(), "{c} and {far}");
        }
    }

    #[test]
    fn a_refused_facet_has_eight_split_rounds() {
        // oracle: the user's answer on the Steiner CR (#3294, E4-07 step 6.2 (5), 2026-12-18): "Approve, cap 8"
        assert_eq!(FACET_SPLIT_ROUNDS, 8);
    }

    #[test]
    fn the_restoring_step_has_six_split_rounds() {
        // oracle: the user's answer on #3223 (CR (A'), E4-08 step 1): `RESTORE_SPLIT_ROUNDS` = 6
        assert_eq!(RESTORE_SPLIT_ROUNDS, 6);
    }

    #[test]
    fn the_other_split_rounds_are_six_too() {
        // oracle: spec E4-09, "Split to recover" and "Shared splits", and its swaps on a bonded face: 6 rounds each
        for rounds in [WALL_SPLIT_ROUNDS, SHARED_SPLIT_ROUNDS, SHARED_SWAP_ROUNDS] {
            assert_eq!(rounds, 6);
        }
    }

    #[test]
    fn the_interior_size_grows_at_the_users_slope() {
        // oracle: the user's answer on CR #3370 (row graded-size, ADR-0083, 2026-12-17): `GRADE_SLOPE` = 0.35
        assert_eq!(GRADE_SLOPE.value(), 0.35);
    }

    #[test]
    fn overlay_test_bounds_keep_their_literals() {
        // oracle: user ADR-0051 (the literals the tests carried, #2571)
        assert_eq!(OVERLAY_TEST_AREA_ABS, 1e-9);
        assert_eq!(CONSTANT_ANGLE_CLOSE.radians(), 1e-12);
    }
}
