//! The surface mesher of a `rumi-brep` solid (spec E4-05).

mod chart;
pub mod edges;
pub mod face;
mod gap;
mod refine;

use rumi_brep::{Brep, FaceId, LoopKind, SolidId, TrimKind};
use rumi_core::Error;
use rumi_core::tolerance::{
    AngTol, COINCIDENT, DistTol, GRADE_SLOPE, MESH_ANGLE, MESH_CHORD, MESH_THIN_K, MESH_THIN_LEAST,
};
use rumi_core::units::{Angle, Length, Ratio};
use rumi_mesh::SurfaceMesh;
use std::collections::{BTreeMap, BTreeSet};

pub use crate::gap::{FileGap, GapAt, file_gaps};
use crate::size_field::SizeField;

mod size_field;
mod thin;

/// The insertion budget of one face, in points (a count, not a tolerance). 100 000. At the default chord of
/// 0.01 mm the densest face estimated in spec E4-05 needs about 1000 inserted points; the budget is two decades
/// above, so a face over it is mis-sampled or degenerate, not large.
pub const DEFAULT_FACE_BUDGET: usize = 100_000;

/// The size the caller wants on top of `chord` and `angle` (spec E4-05, `Params::sizing`). Both fields are
/// required and have no default: they are the caller's size and floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizing {
    /// `h`: no edge piece is longer than this, as a chord.
    pub max_edge: Length,
    /// The smallest triangle angle step 6 aims for. At most 30 degrees.
    pub min_angle: Angle,
}

/// The largest `Sizing::min_angle`, 30 degrees, in rad (spec E4-05, Inputs).
const MAX_MIN_ANGLE: f64 = std::f64::consts::FRAC_PI_6;

/// What the mesh must meet, and the insertion budget of one face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// The largest distance from the true surface to a triangle at its centroid, and the largest sag of an
    /// edge's chord.
    pub chord: DistTol,
    /// The largest angle between the face normals at two corners of one triangle.
    pub angle: AngTol,
    /// The most points inserted into one face before it is reported as over budget. Over [`DEFAULT_FACE_BUDGET`] it is also the most
    /// pieces of one edge and points on one face's boundary, which are otherwise at most that.
    pub max_points_per_face: usize,
    /// When `Some`, every edge is cut into equal pieces of at most `max_edge`; `None` bisects (spec E4-05, step 2).
    pub sizing: Option<Sizing>,
}

impl Default for Params {
    /// `MESH_CHORD`, `MESH_ANGLE`, `DEFAULT_FACE_BUDGET` and no sizing.
    fn default() -> Self {
        Self {
            chord: MESH_CHORD,
            angle: MESH_ANGLE,
            max_points_per_face: DEFAULT_FACE_BUDGET,
            sizing: None,
        }
    }
}

/// How a sized mesh is made finer at thin walls, and how fast it grows from there (spec E4-05, the thin-wall cap): a
/// caller's `growth` and `thin_walls`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grading {
    /// How much the size may grow, per unit of distance from a thin wall. Finite and above zero.
    pub growth: Ratio,
    /// Which walls count as thin, and their size; `None` leaves every wall at the mesh size.
    pub thin_walls: Option<ThinWalls>,
}

impl Default for Grading {
    /// `GRADE_SLOPE` and [`ThinWalls::default`].
    fn default() -> Self {
        Self {
            growth: GRADE_SLOPE,
            thin_walls: Some(ThinWalls::default()),
        }
    }
}

/// The walls the thin-wall cap treats, and the size it gives them (spec E4-05).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinWalls {
    /// The size of a triangle on a thin wall per unit of the wall's thickness. Finite and above zero. Only a wall this makes finer
    /// than the mesh size is treated.
    pub size_per_thickness: Ratio,
    /// The thinnest wall treated, per unit of the mesh size: a thinner one costs too much and is meshed as without the cap.
    /// From zero to one over `size_per_thickness`.
    pub thinnest_per_size: Ratio,
}

impl Default for ThinWalls {
    /// `MESH_THIN_K`, and `MESH_THIN_LEAST` over it (1/30).
    fn default() -> Self {
        Self {
            size_per_thickness: MESH_THIN_K,
            thinnest_per_size: Ratio::new(MESH_THIN_LEAST.value() / MESH_THIN_K.value()),
        }
    }
}

impl Grading {
    /// # Errors
    /// `Error::Failed` `"mesh-surf grading"` for a value outside the range its field names.
    pub fn check(&self) -> Result<(), Error> {
        let bad = |detail: String| {
            Err(Error::Failed {
                what: "mesh-surf grading",
                detail,
            })
        };
        let above_zero = |v: f64| v.is_finite() && v > 0.0;
        let growth = self.growth.value();
        if !above_zero(growth) {
            return bad(format!("growth: {growth} must be finite and above zero"));
        }
        if let Some(thin) = &self.thin_walls {
            let (k, m) = (
                thin.size_per_thickness.value(),
                thin.thinnest_per_size.value(),
            );
            if !above_zero(k) {
                return bad(format!(
                    "thin_walls.size_per_thickness: {k} must be finite and above zero"
                ));
            }
            if !(m >= 0.0 && m <= 1.0 / k) {
                return bad(format!(
                    "thin_walls.thinnest_per_size: {m} must be from 0 to 1 / size_per_thickness ({}), above which no wall is treated; left out, it is 1/{:.0}",
                    limit_text(1.0 / k),
                    1.0 / ThinWalls::default().thinnest_per_size.value()
                ));
            }
        }
        Ok(())
    }
}

/// `limit` to six digits, rounded down, so that the number written is itself within the limit.
fn limit_text(limit: f64) -> f64 {
    if !limit.is_finite() {
        return limit;
    }
    let step = 10f64.powf(limit.log10().floor() - 5.0);
    let down = (limit / step).floor() * step;
    // Its shortest decimal, without the product's round-off.
    format!("{down:.5e}").parse().unwrap_or(down)
}

/// The most rounds of boundary-piece splitting before a face still asking is `Failed` (spec E4-05, step 6,
/// "Termination"; a count, not a tolerance). 120 (CR #3150; 60 until then): with a face's asks collected across its passes
/// the worst measured is 19 rounds (NIST stc_08 at a twentieth of the diagonal, 2026-12-11), and without that the same
/// parts needed 100 to 107, so 120 is over six times the worst and past the old serial tail: a mesh that reaches it is
/// not settling.
pub const SPLIT_ROUND_CAP: usize = 120;

const SLIT: Error = Error::NotImplemented {
    what: "rumi_mesh_surf::mesh: slit loop or trim",
};

/// Meshes the boundary of `solid` into a watertight triangle surface, triangles by face tag.
///
/// Every face is triangulated over the shared edge nodes of one [`edges::EdgeCache`], so two faces meeting at
/// an edge use the same node ids and no coordinate merge is made. A face's tag is its `Face::tag`, or
/// `brep:<face index>` when it has none (ADR-0032). Debug builds run `Check::SURFACE` on the result.
///
/// An edge or vertex the file puts farther off a face than the chord is meshed too: beside it a triangle may be off the
/// face by the chord plus that gap ([`file_gaps`] lists them, for the caller to warn of; ADR-0093).
///
/// # Errors
/// `Error::Failed` when `params` has a chord or angle that is not finite and above zero, or a `sizing` outside its range, a face or edge cannot be
/// meshed, a given tag equals a generated one (ADR-0032), or (debug builds) the mesh fails a surface check;
/// `Error::NotImplemented` for a slit loop or trim and for what `face::triangulate` does not yet mesh.
pub fn mesh(brep: &Brep, solid: SolidId, params: &Params) -> Result<SurfaceMesh, Error> {
    mesh_with_report(brep, solid, params).map(|(m, _)| m)
}

/// What a sized mesh's boundary-piece splits did (spec E4-05, step 6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SplitReport {
    /// The rounds of faces triangulated: 1 when no face asked for a split.
    pub rounds: usize,
    /// Each piece split: its two end nodes (smaller first) and the node at its midpoint, as numbered in the returned mesh.
    pub pieces: Vec<SplitPiece>,
    /// The pieces too short to split (`MESH_MIN_PIECE`): counted here, never an error.
    pub refused: usize,
}

/// One boundary piece step 6 split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitPiece {
    /// The piece's end nodes, the smaller first.
    pub ends: [usize; 2],
    /// The node at its arc-length midpoint: shared by both faces of a mated edge, or in the one face of a seam edge (ADR-0050).
    pub node: usize,
}

/// The vertices of `trim` that get a mesh node: its edge's, or a `Singular` trim's own, a pole no edge reaches.
pub(crate) fn trim_vertices(brep: &Brep, trim: rumi_brep::TrimId) -> Vec<rumi_brep::VertexId> {
    let t = brep.trim(trim);
    match t.edge {
        Some(e) => brep.edge(e).vertices.to_vec(),
        None if t.kind == TrimKind::Singular => vec![t.vertices[0]],
        None => Vec::new(),
    }
}

/// As [`mesh`], and the [`SplitReport`] of the boundary-piece splits.
///
/// # Errors
/// As [`mesh`].
pub fn mesh_with_report(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
) -> Result<(SurfaceMesh, SplitReport), Error> {
    mesh_capped(brep, solid, params, SPLIT_ROUND_CAP)
}

/// As [`mesh_with_report`], each face of `chords` meshed at its own chord in place of `params.chord` (B2 of #3325): its
/// interior's triangles and its cut at that chord, and each of its edges at the smallest chord of the edge's faces, so a
/// curve between two faces of different chords is sampled once, at the finer. A face not in `chords` is meshed at
/// `params.chord`, so an empty map is [`mesh_with_report`].
///
/// # Errors
/// As [`mesh`], and `Error::Failed` (`mesh-surf params`) when a face of `chords` is not one of the solid's or its chord
/// is not finite and above zero.
pub fn mesh_with_chords(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
) -> Result<(SurfaceMesh, SplitReport), Error> {
    mesh_chords_capped(brep, solid, params, chords, SPLIT_ROUND_CAP)
}

/// [`mesh_with_report`] with the round cap `cap` in place of [`SPLIT_ROUND_CAP`].
pub(crate) fn mesh_capped(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    cap: usize,
) -> Result<(SurfaceMesh, SplitReport), Error> {
    mesh_chords_capped(brep, solid, params, &BTreeMap::new(), cap)
}

/// What solids that bond share, so that an edge two of them have is cut alike in both ([`Self::extend`], [`mesh_shared`]):
/// the walls of each, meshed at its size h, that are thinner than h over `MESH_THIN_K` (row graded-surface, the thin-wall
/// cap), as a point and the surface size it asks for; and the boundary pieces each had split ([`Self::extend_splits`]).
#[derive(Debug, Clone, Default)]
pub struct SharedSizing {
    points: Vec<[f64; 3]>,
    sizes: Vec<f64>,
    /// The two ends and the new node of each piece split, a piece before its halves.
    splits: Vec<[[f64; 3]; 3]>,
}

impl SharedSizing {
    /// No wall is thin enough to ask for a size under h, and no piece is to be split.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty() && self.splits.is_empty()
    }

    /// Adds the walls and the splits of `other`.
    pub fn extend(&mut self, other: &SharedSizing) {
        self.points.extend_from_slice(&other.points);
        self.sizes.extend_from_slice(&other.sizes);
        self.splits.extend_from_slice(&other.splits);
    }

    /// Adds the pieces `pieces` split in `mesh` ([`SplitReport::pieces`], in its order) that are not there yet, within
    /// `COINCIDENT`, and says whether there were any. [`mesh_shared`] splits each solid's own copy of them first.
    pub fn extend_splits<'a>(
        &mut self,
        mesh: &SurfaceMesh,
        pieces: impl IntoIterator<Item = &'a SplitPiece>,
    ) -> bool {
        let before = self.splits.len();
        for piece in pieces {
            let [a, b, m] = [piece.ends[0], piece.ends[1], piece.node].map(|i| xyz(mesh.nodes[i]));
            if !self
                .splits
                .iter()
                .any(|s| same_ends([s[0], s[1]], [a, b]) && coincide(s[2], m))
            {
                self.splits.push([a, b, m]);
            }
        }
        self.splits.len() > before
    }
}

fn xyz(p: rumi_core::units::Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

/// Whether two points are within `COINCIDENT`.
fn coincide(p: [f64; 3], q: [f64; 3]) -> bool {
    let d2: f64 = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum();
    d2.sqrt() <= rumi_core::tolerance::COINCIDENT.length().value()
}

/// Whether two pieces have the same two ends, either way round, within `COINCIDENT`.
fn same_ends([a, b]: [[f64; 3]; 2], [p, q]: [[f64; 3]; 2]) -> bool {
    (coincide(a, p) && coincide(b, q)) || (coincide(a, q) && coincide(b, p))
}

/// [`mesh_with_chords`] without the thin-wall cap: the surface at `params`, and the thin walls it has (none when `params`
/// has no `sizing`). [`mesh_shared`] with those walls is what [`mesh_with_chords`] returns when there are any, and
/// this surface when there are none.
///
/// # Errors
/// As [`mesh_with_chords`].
pub fn mesh_alone(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
) -> Result<(SurfaceMesh, SplitReport, SharedSizing), Error> {
    mesh_alone_graded(brep, solid, params, chords, &Grading::default())
}

/// [`mesh_alone`] with the thin walls `grading.thin_walls` says: none when it is `None`.
///
/// # Errors
/// [`Grading::check`]'s, then as [`mesh_with_chords`].
pub fn mesh_alone_graded(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
    grading: &Grading,
) -> Result<(SurfaceMesh, SplitReport, SharedSizing), Error> {
    grading.check()?;
    alone_capped(brep, solid, params, chords, SPLIT_ROUND_CAP, grading)
}

/// [`mesh_with_chords`] under the thin walls `walls`, whichever solids they are of: every edge piece and triangle is
/// graded by the one field h_s(x) = min(h, min_i(s_i + `GRADE_SLOPE` |x - p_i|)) over them. The field is a function of the
/// point alone, so two solids meshed under the same walls grade a common edge alike. With no `sizing` or no wall it is
/// [`mesh_alone`]' surface.
///
/// # Errors
/// As [`mesh_with_chords`].
pub fn mesh_shared(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
    walls: &SharedSizing,
) -> Result<(SurfaceMesh, SplitReport), Error> {
    mesh_shared_graded(brep, solid, params, chords, walls, &Grading::default())
}

/// [`mesh_shared`] with the field growing at `grading.growth`.
///
/// # Errors
/// [`Grading::check`]'s, then as [`mesh_with_chords`].
pub fn mesh_shared_graded(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
    walls: &SharedSizing,
    grading: &Grading,
) -> Result<(SurfaceMesh, SplitReport), Error> {
    grading.check()?;
    shared_capped(
        brep,
        solid,
        params,
        chords,
        SPLIT_ROUND_CAP,
        walls,
        grading.growth,
    )
}

/// [`mesh_with_chords`] with the round cap `cap` in place of [`SPLIT_ROUND_CAP`]. A sized mesh takes the thin-wall cap
/// (row graded-surface): the surface is meshed once at its size, and where it has thin walls ([`thin::points`]) it is
/// meshed again under the field graded from them.
fn mesh_chords_capped(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
    cap: usize,
) -> Result<(SurfaceMesh, SplitReport), Error> {
    let grading = Grading::default();
    let (mesh, report, walls) = alone_capped(brep, solid, params, chords, cap, &grading)?;
    if walls.is_empty() {
        return Ok((mesh, report));
    }
    shared_capped(brep, solid, params, chords, cap, &walls, grading.growth)
}

/// [`mesh_alone`] with the round cap `cap`.
fn alone_capped(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
    cap: usize,
    grading: &Grading,
) -> Result<(SurfaceMesh, SplitReport, SharedSizing), Error> {
    let (mesh, report) = mesh_in_field(brep, solid, params, chords, cap, None, &[])?;
    let walls = match (params.sizing, &grading.thin_walls) {
        (Some(s), Some(thin)) => {
            let (points, sizes) = thin::points_of(&mesh, s.max_edge.value(), thin);
            SharedSizing {
                points,
                sizes,
                splits: Vec::new(),
            }
        }
        _ => SharedSizing::default(),
    };
    Ok((mesh, report, walls))
}

/// [`mesh_shared`] with the round cap `cap`.
fn shared_capped(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
    cap: usize,
    walls: &SharedSizing,
    growth: Ratio,
) -> Result<(SurfaceMesh, SplitReport), Error> {
    let field = params.sizing.filter(|_| !walls.points.is_empty()).map(|s| {
        SizeField::new(
            walls.points.clone(),
            walls.sizes.clone(),
            s.max_edge.value(),
            growth.value(),
        )
    });
    let capped = field.is_some();
    mesh_in_field(brep, solid, params, chords, cap, field, &walls.splits).map_err(|e| match e {
        Error::Failed { what, detail } if capped => Error::Failed {
            what,
            detail: format!(
                "{detail}, under the thin-wall cap ({} points, the least size {:.3} mm)",
                walls.points.len(),
                walls.sizes.iter().copied().fold(f64::INFINITY, f64::min)
            ),
        },
        e => e,
    })
}

/// One pass of [`mesh_chords_capped`]: the surface at `params`, its edges and faces graded by `field` when given,
/// the pieces `given` that it has (their ends and the node of the split) split before any face is triangulated.
fn mesh_in_field(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
    cap: usize,
    field: Option<SizeField>,
    given: &[[[f64; 3]; 3]],
) -> Result<(SurfaceMesh, SplitReport), Error> {
    let chord = params.chord.length().value();
    let angle = params.angle.radians();
    if !(chord.is_finite() && chord > 0.0 && angle.is_finite() && angle > 0.0) {
        return Err(Error::Failed {
            what: "mesh-surf params",
            detail: format!(
                "chord {chord} mm and angle {angle} rad must both be finite and above zero"
            ),
        });
    }
    if let Some(sz) = params.sizing {
        let (h, a) = (sz.max_edge.value(), sz.min_angle.value());
        if !(h.is_finite() && h > 0.0 && a.is_finite() && a > 0.0 && a <= MAX_MIN_ANGLE) {
            return Err(Error::Failed {
                what: "mesh-surf params",
                detail: format!(
                    "sizing: max_edge {h} mm must be finite and above zero, and min_angle {a} rad finite, above zero and at most {MAX_MIN_ANGLE} rad (30 degrees)"
                ),
            });
        }
    }
    let solid_shells = &brep.solid(solid).shells;
    let faces: Vec<FaceId> = solid_shells
        .iter()
        .flat_map(|&s| brep.shell(s).faces.iter().copied())
        .collect();
    for (&f, c) in chords {
        let c = c.length().value();
        if !faces.contains(&f) {
            return Err(Error::Failed {
                what: "mesh-surf params",
                detail: format!(
                    "face {}: a chord is given for a face that is not the solid's",
                    f.index()
                ),
            });
        }
        if !(c.is_finite() && c > 0.0) {
            return Err(Error::Failed {
                what: "mesh-surf params",
                detail: format!(
                    "face {}: chord {c} mm must be finite and above zero",
                    f.index()
                ),
            });
        }
    }
    let face_chord = |f: FaceId| chords.get(&f).map_or(chord, |c| c.length().value());
    let mut vertices = BTreeSet::new();
    for &f in &faces {
        for &l in &brep.face(f).loops {
            if brep.loop_(l).kind == LoopKind::Slit {
                return Err(SLIT);
            }
            for &t in &brep.loop_(l).trims {
                if brep.trim(t).kind == TrimKind::Slit {
                    return Err(SLIT);
                }
                vertices.extend(trim_vertices(brep, t));
            }
        }
    }
    let mut cache = edges::EdgeCache::new(brep, vertices, params);
    // B2 of #3325: each given face's chord, and each of its edges at the smallest chord of the edge's faces.
    if !chords.is_empty() {
        let mut edge_chords: BTreeMap<rumi_brep::EdgeId, f64> = BTreeMap::new();
        for &f in &faces {
            for &l in &brep.face(f).loops {
                for &t in &brep.loop_(l).trims {
                    if let Some(e) = brep.trim(t).edge {
                        let c = edge_chords.entry(e).or_insert(f64::INFINITY);
                        *c = c.min(face_chord(f));
                    }
                }
            }
        }
        let face_chords = chords
            .iter()
            .map(|(&f, c)| (f, c.length().value()))
            .collect();
        cache.set_chords(face_chords, edge_chords);
    }
    cache.field = field;
    let tag_of = |f: FaceId| {
        brep.face(f)
            .tag
            .clone()
            .unwrap_or_else(|| format!("brep:{}", f.index()))
    };
    let generated: BTreeSet<String> = faces
        .iter()
        .filter(|&&f| brep.face(f).tag.is_none())
        .map(|f| format!("brep:{}", f.index()))
        .collect();
    for &f in &faces {
        if brep
            .face(f)
            .tag
            .as_ref()
            .is_some_and(|t| generated.contains(t))
        {
            return Err(Error::Failed {
                what: "mesh-surf tag",
                detail: format!(
                    "face {}: a given tag equals a generated `brep:<i>` tag",
                    f.index()
                ),
            });
        }
    }
    // Spec E4-05, step 6, "Boundary-piece split": a face whose step 6 asks for a boundary piece to be split is abandoned
    // for the round (its triangles discarded); the asks of the round are applied together after its last face, and the
    // faces that asked and the faces of each split edge are triangulated again, until no face asks.
    let mut edge_faces: BTreeMap<rumi_brep::EdgeId, Vec<FaceId>> = BTreeMap::new();
    for &f in &faces {
        for &l in &brep.face(f).loops {
            for &t in &brep.loop_(l).trims {
                if let Some(e) = brep.trim(t).edge {
                    let v = edge_faces.entry(e).or_default();
                    if !v.contains(&f) {
                        v.push(f);
                    }
                }
            }
        }
    }
    let mut results: BTreeMap<FaceId, Vec<[usize; 3]>> = BTreeMap::new();
    let mut todo: Vec<FaceId> = faces.clone();
    let mut splits = cache.split_given(edge_faces.keys().copied(), given)?;
    let mut rounds = 0usize;
    loop {
        rounds += 1;
        let mut want: BTreeSet<[usize; 2]> = BTreeSet::new();
        let mut asking: Vec<FaceId> = Vec::new();
        for &f in &todo {
            let own = Params {
                chord: chords.get(&f).copied().unwrap_or(params.chord),
                ..*params
            };
            let tris = face::triangulate(brep, f, &mut cache, &own)?;
            let asks = cache.take_asks();
            if asks.is_empty() {
                results.insert(f, tris);
            } else {
                results.remove(&f);
                asking.push(f);
                want.extend(asks);
            }
        }
        let Some(&first) = asking.first() else {
            break;
        };
        if rounds >= cap {
            return Err(Error::Failed {
                what: "mesh-surf face",
                detail: format!(
                    "face {} still asks to split a boundary piece after the round cap of {cap}",
                    first.index()
                ),
            });
        }
        let mut again: BTreeSet<FaceId> = asking.into_iter().collect();
        let (done, redo) = split_wanted(&mut cache, want, &edge_faces)?;
        splits.extend(done);
        for g in redo {
            results.remove(&g);
            again.insert(g);
        }
        todo = faces
            .iter()
            .copied()
            .filter(|f| again.contains(f))
            .collect();
    }
    let face_tris: Vec<(FaceId, Vec<[usize; 3]>)> = faces
        .iter()
        .map(|&f| (f, results.remove(&f).unwrap_or_default()))
        .collect();
    let mut positions = cache.positions().to_vec();
    snap_to_planes(
        brep,
        face_tris.iter().map(|(f, t)| (*f, t.as_slice())),
        &mut positions,
    );
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for (f, tris) in face_tris {
        boundary.entry(tag_of(f)).or_default().extend(tris);
    }
    // A triangulation abandoned for a split took node ids no triangle uses: number the used nodes again, in order.
    let mut renumber: Option<Vec<usize>> = None;
    if rounds > 1 {
        let used: BTreeSet<usize> = boundary.values().flatten().flatten().copied().collect();
        let mut map = vec![usize::MAX; positions.len()];
        let mut kept_positions = Vec::with_capacity(used.len());
        for &u in &used {
            map[u] = kept_positions.len();
            kept_positions.push(positions[u]);
        }
        for t in boundary.values_mut().flatten() {
            *t = t.map(|i| map[i]);
        }
        positions = kept_positions;
        renumber = Some(map);
    }
    let renumbered = |i: usize| renumber.as_ref().map_or(i, |m| m[i]);
    let report = SplitReport {
        rounds,
        pieces: splits
            .into_iter()
            .map(|(ends, node)| SplitPiece {
                ends: ends.map(renumbered),
                node: renumbered(node),
            })
            .collect(),
        refused: cache.refused(),
    };
    let shells = solid_shells
        .iter()
        .map(|&s| {
            let mut tags: Vec<String> = Vec::new();
            for &f in &brep.shell(s).faces {
                let t = tag_of(f);
                if !tags.contains(&t) {
                    tags.push(t);
                }
            }
            tags
        })
        .collect();
    let m = SurfaceMesh {
        nodes: positions,
        boundary,
        shells,
        genus: solid_shells.iter().map(|&s| brep.shell(s).genus).collect(),
    };
    #[cfg(debug_assertions)]
    {
        use rumi_validate::Validate;
        let report = m.validate();
        if !report.is_pass() {
            return Err(Error::Failed {
                what: "mesh-surf surface check",
                detail: report.to_string(),
            });
        }
    }
    Ok((m, report))
}

/// The pieces split (each with its new node) and the faces to triangulate again.
type Splits = (Vec<([usize; 2], usize)>, BTreeSet<FaceId>);

/// Splits each piece in `want`: returns each as (piece, new node) and the faces to triangulate again, those of a
/// split edge (`edge_faces`) and the face of a split cut.
fn split_wanted(
    cache: &mut edges::EdgeCache<'_>,
    want: BTreeSet<[usize; 2]>,
    edge_faces: &BTreeMap<rumi_brep::EdgeId, Vec<FaceId>>,
) -> Result<Splits, Error> {
    let mut done = Vec::new();
    let mut redo = BTreeSet::new();
    for piece in want {
        for (what, node) in cache.split_piece(piece)? {
            done.push((piece, node));
            match what {
                edges::Split::Edge(e) => redo.extend(edge_faces.get(&e).into_iter().flatten()),
                edges::Split::Cut(f) => {
                    redo.insert(f);
                }
            }
        }
    }
    Ok((done, redo))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gap::advised_chord;
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput, TrimKind};
    use rumi_core::units::{Length, Param, Point2, Point3, Ratio};
    use rumi_nurbs::{Curve2D, Curve3D, Surface};

    fn p3(x: f64, y: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        }
    }

    fn knots() -> Vec<Param> {
        [0.0, 0.0, 1.0, 1.0].map(Param::new).to_vec()
    }

    /// A one-face solid on the plane z = 0 whose single triangular loop has kind `loop_kind` and whose trims
    /// have kind `trim_kind`.
    fn triangle(loop_kind: LoopKind, trim_kind: Option<TrimKind>) -> (Brep, SolidId) {
        triangles(loop_kind, trim_kind, &[None])
    }

    /// As [`triangle`], with one such face per entry of `tags`, each carrying that tag.
    fn triangles(
        loop_kind: LoopKind,
        trim_kind: Option<TrimKind>,
        tags: &[Option<&str>],
    ) -> (Brep, SolidId) {
        tolerant_triangles(loop_kind, trim_kind, tags, &[])
    }

    /// As [`triangles`], with edge 0 of face `i` given tolerance `edge_tols[i]` mm when present.
    fn tolerant_triangles(
        loop_kind: LoopKind,
        trim_kind: Option<TrimKind>,
        tags: &[Option<&str>],
        edge_tols: &[f64],
    ) -> (Brep, SolidId) {
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(DistTol::new(Length::new(1.0)));
        let mut faces = Vec::new();
        for (fi, tag) in tags.iter().enumerate() {
            let net = vec![
                vec![p3(0., 0.), p3(0., 10.)],
                vec![p3(10., 0.), p3(10., 10.)],
            ];
            let s = b.add_surface(
                Surface::new(1, 1, knots(), knots(), net, None::<Vec<Vec<Ratio>>>).unwrap(),
            );
            let poly = [[0., 0.], [10., 0.], [0., 10.]];
            let vs: Vec<_> = poly.iter().map(|p| b.add_vertex(p3(p[0], p[1]))).collect();
            let uv = |q: [f64; 2]| Point2 {
                x: Length::new(q[0] / 10.0),
                y: Length::new(q[1] / 10.0),
            };
            let mut trims = Vec::new();
            for i in 0..3 {
                let (j, a, z) = ((i + 1) % 3, poly[i], poly[(i + 1) % 3]);
                let c3 = b.add_curve3d(
                    Curve3D::new(1, knots(), vec![p3(a[0], a[1]), p3(z[0], z[1])], None).unwrap(),
                );
                let c2 = b.add_curve2d(Curve2D::new(1, knots(), vec![uv(a), uv(z)], None).unwrap());
                let dom = (Param::new(0.0), Param::new(1.0));
                let e = match edge_tols.get(fi).filter(|_| i == 0) {
                    Some(&t) => {
                        b.add_edge_tol(c3, dom, [vs[i], vs[j]], DistTol::new(Length::new(t)))
                    }
                    None => b.add_edge(c3, dom, [vs[i], vs[j]]),
                };
                trims.push(b.add_trim(TrimInput {
                    edge: Some(e),
                    vertices: [vs[i], vs[j]],
                    reversed: false,
                    kind: trim_kind,
                    curve: c2,
                    domain: (Param::new(0.0), Param::new(1.0)),
                }));
            }
            let l = b.add_loop(loop_kind, trims);
            faces.push(b.add_face(s, false, vec![l], tag.map(str::to_string)));
        }
        let sh = b.add_shell(faces, 0);
        let so = b.add_solid(vec![sh]);
        (b.build().unwrap(), so)
    }

    fn tag_error(brep: &Brep, solid: SolidId) -> Option<Error> {
        mesh(brep, solid, &Params::default()).err().filter(|e| {
            matches!(
                e,
                Error::Failed {
                    what: "mesh-surf tag",
                    ..
                }
            )
        })
    }

    #[test]
    fn a_tagged_face_carrying_a_tag_no_face_generates_is_not_a_collision() {
        // Face 0 is tagged `brep:0`; no face is untagged, so none generates `brep:0`.
        let (brep, solid) = triangles(LoopKind::Outer, None, &[Some("brep:0")]);
        let err = tag_error(&brep, solid);
        assert!(err.is_none(), "{err:?}");
    }

    #[test]
    fn a_given_tag_equal_to_an_untagged_faces_generated_tag_is_failed() {
        // Face 1 is untagged and generates `brep:1`, which face 0 carries.
        let (brep, solid) = triangles(LoopKind::Outer, None, &[Some("brep:1"), None]);
        assert!(tag_error(&brep, solid).is_some());
    }

    fn refused(brep: &Brep, solid: SolidId, params: &Params) -> Error {
        mesh(brep, solid, params).unwrap_err()
    }

    #[test]
    fn a_nan_chord_is_failed() {
        let (brep, solid) = triangle(LoopKind::Outer, None);
        let params = Params {
            chord: DistTol::new(rumi_core::units::Length::new(f64::NAN)),
            ..Params::default()
        };
        let err = refused(&brep, solid, &params);
        assert!(
            matches!(
                err,
                Error::Failed {
                    what: "mesh-surf params",
                    ..
                }
            ),
            "{err:?}"
        );
    }

    #[test]
    fn a_sizing_out_of_range_is_failed() {
        let (brep, solid) = triangle(LoopKind::Outer, None);
        let ok = Angle::new(20f64.to_radians());
        let h = Length::new(1.0);
        let bad = [
            (Length::new(0.0), ok),
            (Length::new(f64::NAN), ok),
            (Length::new(f64::INFINITY), ok),
            (h, Angle::new(0.0)),
            (h, Angle::new(f64::NAN)),
            (h, Angle::new(31f64.to_radians())),
        ];
        for (max_edge, min_angle) in bad {
            let params = Params {
                sizing: Some(Sizing {
                    max_edge,
                    min_angle,
                }),
                ..Params::default()
            };
            let err = refused(&brep, solid, &params);
            assert!(
                matches!(
                    err,
                    Error::Failed {
                        what: "mesh-surf params",
                        ..
                    }
                ),
                "{max_edge:?} {min_angle:?}: {err:?}"
            );
        }
    }

    #[test]
    fn a_zero_or_negative_chord_is_failed() {
        let (brep, solid) = triangle(LoopKind::Outer, None);
        for c in [0.0, -1.0, f64::INFINITY] {
            let params = Params {
                chord: DistTol::new(rumi_core::units::Length::new(c)),
                ..Params::default()
            };
            let err = refused(&brep, solid, &params);
            assert!(
                matches!(
                    err,
                    Error::Failed {
                        what: "mesh-surf params",
                        ..
                    }
                ),
                "{c}: {err:?}"
            );
        }
    }

    #[test]
    fn a_slit_loop_or_trim_is_not_implemented() {
        for (lk, tk) in [
            (LoopKind::Slit, None),
            (LoopKind::Outer, Some(TrimKind::Slit)),
        ] {
            let (brep, solid) = triangle(lk, tk);
            let err = refused(&brep, solid, &Params::default());
            assert!(
                matches!(
                    err,
                    Error::NotImplemented {
                        what: "rumi_mesh_surf::mesh: slit loop or trim"
                    }
                ),
                "{lk:?} {tk:?}: {err:?}"
            );
        }
    }

    /// The name is from before ADR-0093: a gap over the chord is listed, not refused.
    #[test]
    fn a_widened_apex_vertex_is_refused() {
        // A triangle loop with a fourth, edgeless trim at an apex vertex used by no edge, widened to 0.5 mm.
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(DistTol::new(Length::new(1.0)));
        let net = vec![
            vec![p3(0., 0.), p3(0., 10.)],
            vec![p3(10., 0.), p3(10., 10.)],
        ];
        let s = b.add_surface(
            Surface::new(1, 1, knots(), knots(), net, None::<Vec<Vec<Ratio>>>).unwrap(),
        );
        let poly = [[0., 0.], [10., 0.], [0., 10.]];
        let vs: Vec<_> = poly.iter().map(|p| b.add_vertex(p3(p[0], p[1]))).collect();
        let apex = b.add_vertex_tol(p3(0., 0.), DistTol::new(Length::new(0.5)));
        let uv = |q: [f64; 2]| Point2 {
            x: Length::new(q[0] / 10.0),
            y: Length::new(q[1] / 10.0),
        };
        let mut trims = Vec::new();
        for i in 0..3 {
            let (j, a, z) = ((i + 1) % 3, poly[i], poly[(i + 1) % 3]);
            let c3 = b.add_curve3d(
                Curve3D::new(1, knots(), vec![p3(a[0], a[1]), p3(z[0], z[1])], None).unwrap(),
            );
            let c2 = b.add_curve2d(Curve2D::new(1, knots(), vec![uv(a), uv(z)], None).unwrap());
            let e = b.add_edge(c3, (Param::new(0.0), Param::new(1.0)), [vs[i], vs[j]]);
            trims.push(b.add_trim(TrimInput {
                edge: Some(e),
                vertices: [vs[i], vs[j]],
                reversed: false,
                kind: None,
                curve: c2,
                domain: (Param::new(0.0), Param::new(1.0)),
            }));
        }
        let c2 = b
            .add_curve2d(Curve2D::new(1, knots(), vec![uv([0., 0.]), uv([0., 0.])], None).unwrap());
        trims.push(b.add_trim(TrimInput {
            edge: None,
            vertices: [apex, apex],
            reversed: false,
            kind: None,
            curve: c2,
            domain: (Param::new(0.0), Param::new(1.0)),
        }));
        let l = b.add_loop(LoopKind::Outer, trims);
        let f = b.add_face(s, false, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        let so = b.add_solid(vec![sh]);
        let brep = b.build().unwrap();
        let params = Params {
            chord: DistTol::new(Length::new(0.01)),
            ..Params::default()
        };
        let gaps = file_gaps(&brep, so, &params, &BTreeMap::new());
        assert_eq!(gaps.len(), 1, "{gaps:?}");
        assert_eq!(gaps[0].at.to_string(), "vertex 3");
    }

    /// The name is from before ADR-0093: the list of gaps names the largest first.
    #[test]
    fn the_refusal_names_the_largest_tolerance_across_faces() {
        // Face 0's edge (0.02 mm) is met first; face 1's edge 3 (0.05 mm) is the larger.
        let (brep, solid) = tolerant_triangles(LoopKind::Outer, None, &[None, None], &[0.02, 0.05]);
        let params = Params {
            chord: DistTol::new(Length::new(0.01)),
            ..Params::default()
        };
        let gaps = file_gaps(&brep, solid, &params, &BTreeMap::new());
        let named: Vec<_> = gaps
            .iter()
            .map(|g| (g.face.index(), g.at.to_string()))
            .collect();
        assert_eq!(
            named,
            [(1, "edge 3".to_string()), (0, "edge 0".to_string())]
        );
        assert_eq!(gaps[0].advised_chord().length().value(), 0.05);
    }

    #[test]
    fn an_exact_two_digit_tolerance_is_advised_as_itself() {
        assert_eq!(advised_chord(3e-6), "3.0e-6");
        assert_eq!(advised_chord(1.1e-6), "1.1e-6");
        assert_eq!(advised_chord(5.7e-7), "5.7e-7");
    }

    #[test]
    fn the_advised_chord_rounds_up_to_two_digits() {
        assert_eq!(advised_chord(7.500000000000284e-3), "7.6e-3");
        assert_eq!(advised_chord(0.05), "5.0e-2");
    }

    #[test]
    fn a_cut_split_is_reported_and_its_face_redone() {
        let (brep, _) = triangle(LoopKind::Outer, None);
        let face = brep.loops()[0].face;
        let vs: Vec<_> = brep.edges().iter().flat_map(|e| e.vertices).collect();
        let mut cache = edges::EdgeCache::new(&brep, vs, &Params::default());
        let end = |node: usize, uv: [f64; 2]| edges::CutEnd { node, uv };
        let cut = cache
            .cut(face, [end(0, [0.0, 0.0]), end(2, [0.0, 1.0])])
            .unwrap()
            .clone();
        let key = edges::piece_key(cut.nodes[0], cut.nodes[1]);
        let (done, redo) =
            split_wanted(&mut cache, BTreeSet::from([key]), &BTreeMap::new()).unwrap();
        assert_eq!(done, vec![(key, cache.positions().len() - 1)]);
        assert_eq!(redo, BTreeSet::from([face]));
    }

    /// Given a 10 mm edge of tolerance 0.01 mm under a thin wall that asks for 0.05 mm at its middle; when it is sampled;
    /// then no piece is shorter than half the piece floor of that tolerance, while without the tolerance some are.
    /// oracle: closed-form spec E4-05 step 6's "Smallest piece" (CR #3377): a piece under tol / tan(`MESH_PIECE_TURN`), 0.573 mm
    /// here, is not split, and a split halves a straight piece
    #[test]
    fn grading_does_not_split_a_piece_under_its_edges_tolerance_floor() {
        let params = Params {
            sizing: Some(Sizing {
                max_edge: Length::new(10.0),
                min_angle: Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        };
        let shortest = |tol: f64| {
            let (brep, solid) = tolerant_triangles(LoopKind::Outer, None, &[None], &[tol]);
            let face = brep.shell(brep.solid(solid).shells[0]).faces[0];
            let edge = brep
                .loop_(brep.face(face).loops[0])
                .trims
                .iter()
                .filter_map(|&t| brep.trim(t).edge)
                .find(|&e| brep.edge(e).tolerance.length().value() == tol)
                .expect("the edge");
            let ends = brep.edge(edge).vertices;
            let mid = ends.map(|v| brep.vertex(v).point);
            let mid = [
                0.5 * (mid[0].x.value() + mid[1].x.value()),
                0.5 * (mid[0].y.value() + mid[1].y.value()),
                0.5 * (mid[0].z.value() + mid[1].z.value()),
            ];
            let mut cache = edges::EdgeCache::new(&brep, ends, &params);
            cache.field = Some(SizeField::new(
                vec![mid],
                vec![0.05],
                10.0,
                rumi_core::tolerance::GRADE_SLOPE.value(),
            ));
            let points = cache.samples(edge).expect("samples").points.clone();
            points
                .windows(2)
                .map(|w| {
                    ((w[0].x.value() - w[1].x.value()).powi(2)
                        + (w[0].y.value() - w[1].y.value()).powi(2))
                    .sqrt()
                })
                .fold(f64::INFINITY, f64::min)
        };
        let floor = 0.01 / rumi_core::tolerance::MESH_PIECE_TURN.radians().tan();
        assert!(shortest(0.01) >= 0.5 * floor, "{} mm", shortest(0.01));
        assert!(shortest(1e-6) < 0.5 * floor, "{} mm", shortest(1e-6));
    }

    /// Given one triangular face of 10 mm sides meshed at 10 mm under a thin wall that asks for 0.01 mm at its corner, with a
    /// budget of 5 points; when it goes over the budget; then the error says the pass ran under the thin-wall cap, with its one point
    /// and that size; and without the wall the face's error does not name the cap.
    /// oracle: closed-form the walls given
    #[test]
    fn an_error_under_the_thin_wall_cap_names_it() {
        let (brep, solid) = triangle(LoopKind::Outer, None);
        let params = Params {
            sizing: Some(Sizing {
                max_edge: Length::new(10.0),
                min_angle: Angle::new(20f64.to_radians()),
            }),
            max_points_per_face: 5,
            ..Params::default()
        };
        let mut walls = SharedSizing::default();
        let mesh = |walls: &SharedSizing| {
            mesh_shared(&brep, solid, &params, &BTreeMap::new(), walls).map(|_| ())
        };
        // One open face is no closed surface, so there is an error without a wall too.
        let open = format!("{:?}", mesh(&walls).expect_err("an open surface"));
        assert!(!open.contains("thin-wall cap"), "{open}");
        walls.extend(&SharedSizing {
            points: vec![[0.0, 0.0, 0.0]],
            sizes: vec![0.01],
            splits: vec![],
        });
        match mesh(&walls) {
            Err(Error::Failed { detail, .. }) => assert!(
                detail.contains("budget of 5")
                    && detail
                        .ends_with("under the thin-wall cap (1 points, the least size 0.010 mm)"),
                "{detail}"
            ),
            other => panic!("expected the budget, got {other:?}"),
        }
    }
}

/// The thin-wall cap on a whole surface (row graded-surface).
#[cfg(test)]
mod thin_wall_tests {
    use super::*;
    use rumi_core::Length;
    use rumi_validate::Validate;

    const H: f64 = 20.0;

    /// A tube of 100 mm, 40 mm outside radius and the wall `t`, meshed by `mesh_alone` at `H`.
    fn tube(t: f64) -> (rumi_parts::Part, Params) {
        let part = rumi_parts::PartSpec::Spacer(rumi_parts::Ring {
            name: "ring".into(),
            frame: rumi_parts::axis_frame(),
            inner_radius: Length::new(40.0 - t),
            outer_radius: Length::new(40.0),
            length: Length::new(100.0),
        })
        .build(rumi_brep::NoChecker)
        .expect("the tube builds");
        let params = Params {
            sizing: Some(Sizing {
                max_edge: Length::new(H),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        };
        (part, params)
    }

    /// Given a tube with a 25 mm wall at 20 mm; when it is meshed; then no wall is thin, and the mesh is the one with no
    /// size field, node for node.
    /// oracle: closed-form 3 x 25 mm is not under 20 mm; identity the pass without a field is the mesher before the cap
    #[test]
    fn a_part_with_no_thin_wall_is_meshed_as_without_the_cap() {
        let (part, params) = tube(25.0);
        let none = BTreeMap::new();
        let (mesh, report, walls) =
            mesh_alone(&part.brep, part.solid(), &params, &none).expect("the tube meshes");
        assert!(walls.is_empty());
        let plain = mesh_in_field(
            &part.brep,
            part.solid(),
            &params,
            &none,
            SPLIT_ROUND_CAP,
            None,
            &[],
        )
        .expect("the tube meshes");
        assert_eq!((&mesh, &report), (&plain.0, &plain.1));
        let whole = mesh_with_chords(&part.brep, part.solid(), &params, &none).expect("meshes");
        assert_eq!((mesh, report), whole);
    }

    /// Given the default grading; then the least size it asks for is `MESH_THIN_LEAST` of the mesh size to the bit, so naming the
    /// thinnest wall changed no mesh, and a tube with a 2 mm wall is meshed alike with and without the default given.
    /// oracle: property the user's "Approve all groups", 2026-12-26: every default stays at its value
    #[test]
    fn the_default_grading_is_the_mesh_without_one() {
        let thin = ThinWalls::default();
        assert_eq!(
            thin.size_per_thickness.value() * thin.thinnest_per_size.value(),
            MESH_THIN_LEAST.value()
        );
        let (part, params) = tube(2.0);
        let none = BTreeMap::new();
        let at = Grading::default();
        let (_, _, walls) = mesh_alone_graded(&part.brep, part.solid(), &params, &none, &at)
            .expect("meshes at its size");
        let given = mesh_shared_graded(&part.brep, part.solid(), &params, &none, &walls, &at)
            .expect("meshes under its walls");
        let plain = mesh_with_chords(&part.brep, part.solid(), &params, &none).expect("meshes");
        assert_eq!(given, plain);
    }

    /// Given a tube with a 2 mm wall at 20 mm; when its thin walls are off, or the thinnest treated is 2.5 mm; then it has none.
    /// With a size of 4 per thickness the least size asked for is 4/3 of the default's. Given a thick
    /// tube with one point of 1 mm; with a growth of 0.1 it has more triangles than with 0.35.
    /// oracle: closed-form 2 mm is under 0.125 x 20 mm; the size is `size_per_thickness` x t; metamorphic a field that grows slower
    /// is nowhere larger
    #[test]
    fn a_given_grading_reaches_the_mesh() {
        let (part, params) = tube(2.0);
        let none = BTreeMap::new();
        let walls = |thin_walls: Option<ThinWalls>| {
            let at = Grading {
                thin_walls,
                ..Grading::default()
            };
            mesh_alone_graded(&part.brep, part.solid(), &params, &none, &at)
                .expect("meshes at its size")
                .2
        };
        assert!(walls(None).is_empty());
        assert!(
            walls(Some(ThinWalls {
                thinnest_per_size: Ratio::new(0.125),
                ..ThinWalls::default()
            }))
            .is_empty()
        );
        let least = |w: &SharedSizing| w.sizes.iter().copied().fold(f64::INFINITY, f64::min);
        let of_3 = walls(Some(ThinWalls::default()));
        let of_4 = walls(Some(ThinWalls {
            size_per_thickness: Ratio::new(4.0),
            ..ThinWalls::default()
        }));
        let off = least(&of_4) - 4.0 / 3.0 * least(&of_3);
        assert!(off.abs() <= COINCIDENT.length().value(), "{off} mm");
        // A thick tube with one point where 1 mm is asked for: the size grows from there.
        let (thick, params) = tube(25.0);
        let point = SharedSizing {
            points: vec![[40.0, 0.0, 0.0]],
            sizes: vec![1.0],
            splits: Vec::new(),
        };
        let triangles = |growth: f64| {
            let at = Grading {
                growth: Ratio::new(growth),
                ..Grading::default()
            };
            mesh_shared_graded(&thick.brep, thick.solid(), &params, &none, &point, &at)
                .expect("meshes under the point")
                .0
                .boundary
                .values()
                .map(Vec::len)
                .sum::<usize>()
        };
        let (slow, default) = (triangles(0.1), triangles(0.35));
        assert!(slow > default, "{slow} against {default}");
    }

    /// Given a grading with one value out of its range; when a tube is meshed with it; then it is refused, naming the value.
    /// oracle: property each range as `Grading` and `ThinWalls` state it
    #[test]
    fn a_grading_out_of_range_is_refused_by_name() {
        let (part, params) = tube(2.0);
        let thin = |k: f64, m: f64| Grading {
            thin_walls: Some(ThinWalls {
                size_per_thickness: Ratio::new(k),
                thinnest_per_size: Ratio::new(m),
            }),
            ..Grading::default()
        };
        let growth = |g: f64| Grading {
            growth: Ratio::new(g),
            ..Grading::default()
        };
        for (at, name) in [
            (growth(0.0), "growth"),
            (growth(-1.0), "growth"),
            (growth(f64::NAN), "growth"),
            (growth(f64::INFINITY), "growth"),
            (thin(0.0, 0.0), "size_per_thickness"),
            (thin(f64::NAN, 0.0), "size_per_thickness"),
            (thin(3.0, -0.1), "thinnest_per_size"),
            (thin(3.0, 0.34), "thinnest_per_size"),
            (thin(3.0, f64::NAN), "thinnest_per_size"),
        ] {
            let none = BTreeMap::new();
            match mesh_alone_graded(&part.brep, part.solid(), &params, &none, &at) {
                Err(Error::Failed { detail, .. }) => assert!(detail.contains(name), "{detail}"),
                other => panic!("{name}: expected a refusal, got {other:?}"),
            }
        }
    }

    /// Given sizes per thickness from 1e-9 to 1e9; when a thinnest wall over the limit is refused; then the limit the text gives is itself
    /// accepted, and at most a thousandth under the true one.
    /// oracle: property the refusal's own limit
    #[test]
    fn the_limit_a_refusal_gives_is_accepted() {
        let at = |k: f64, m: f64| Grading {
            thin_walls: Some(ThinWalls {
                size_per_thickness: Ratio::new(k),
                thinnest_per_size: Ratio::new(m),
            }),
            ..Grading::default()
        };
        for k in (1..=200).map(f64::from).chain([1e-9, 0.001, 0.7, 1e9]) {
            let Err(Error::Failed { detail, .. }) = at(k, 2.0 / k).check() else {
                panic!("{k}: expected a refusal");
            };
            let limit = detail.split_once("size_per_thickness (").unwrap().1;
            let limit: f64 = limit.split_once(')').unwrap().0.parse().unwrap();
            assert!(at(k, limit).check().is_ok(), "{k}: {detail}");
            assert!(limit > 0.999 / k, "{k}: {detail}");
        }
    }

    /// Given a tube with a 2 mm wall at 20 mm; when it is meshed twice; then the two are equal, closed and valid, and no
    /// triangle's longest side is over `MESH_GRADE_TOO_BIG` times the size its thin walls ask for at its centroid.
    /// oracle: closed-form the size field, min(h, s + `GRADE_SLOPE` x distance) over the walls' points, summed here point by
    /// point; property two runs agree; `rumi-validate`'s surface checks
    #[test]
    fn a_thin_tube_is_graded_to_its_wall_and_the_same_twice() {
        let (part, params) = tube(2.0);
        let run = || {
            let none = BTreeMap::new();
            let (_, _, walls) =
                mesh_alone(&part.brep, part.solid(), &params, &none).expect("meshes at its size");
            let (mesh, _) = mesh_shared(&part.brep, part.solid(), &params, &none, &walls)
                .expect("meshes under its walls");
            (mesh, walls)
        };
        let ((mesh, walls), (again, _)) = (run(), run());
        assert_eq!(mesh, again);
        let report = mesh.validate();
        assert!(report.is_pass(), "{report}");
        let slope = rumi_core::tolerance::GRADE_SLOPE.value();
        let dist =
            |p: [f64; 3], q: [f64; 3]| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
        for t in mesh.boundary.values().flatten() {
            let v = t.map(|i| xyz(mesh.nodes[i]));
            let c = [0, 1, 2].map(|k| (v[0][k] + v[1][k] + v[2][k]) / 3.0);
            let size = walls
                .points
                .iter()
                .zip(&walls.sizes)
                .map(|(p, s)| s + slope * dist(*p, c))
                .fold(H, f64::min);
            let longest = dist(v[0], v[1]).max(dist(v[1], v[2])).max(dist(v[2], v[0]));
            let most = rumi_core::tolerance::MESH_GRADE_TOO_BIG.value() * size;
            assert!(longest <= most, "{longest} mm at {c:?}, over {most} mm");
        }
    }
}

/// The two-use pieces of a full-turn face (its cut, or a seam edge), spec E4-05 step 6 as amended by CR #3296.
#[cfg(test)]
mod two_use_tests {
    use super::*;
    use rumi_core::Length;

    /// A `rumi_parts::Ring` (inner and outer radius, length, mm) meshed by `mesh_capped` at `mesh_parts`' params (the
    /// size 46.5 mm, 20 degrees) under a round cap, and the number of its nodes within `COINCIDENT` of the cylinders'
    /// cut (y = 0, x > 0) and off it.
    fn ring(inner: f64, outer: f64, length: f64, cap: usize) -> Result<(usize, usize), Error> {
        let part = rumi_parts::PartSpec::Spacer(rumi_parts::Ring {
            name: "ring".into(),
            frame: rumi_parts::axis_frame(),
            inner_radius: Length::new(inner),
            outer_radius: Length::new(outer),
            length: Length::new(length),
        })
        .build(rumi_brep::NoChecker)
        .expect("the ring builds");
        let params = Params {
            sizing: Some(Sizing {
                max_edge: Length::new(46.5),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        };
        let (m, report) = mesh_capped(&part.brep, part.solid(), &params, cap)?;
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        let near = m
            .nodes
            .iter()
            .filter(|n| n.x.value() > 0.0 && n.y.value() != 0.0 && n.y.value().abs() < coincident)
            .count();
        Ok((report.rounds, near))
    }

    /// Given the ring 17.5 x 40 x 100 at 46.5 mm, whose bore asked for its cut to be split round after round (#3296);
    /// when it is meshed under a cap of 12 split rounds; then it finishes, with no node within `COINCIDENT` of the cut
    /// off it.
    /// oracle: property spec E4-05 step 6's termination as amended by CR #3296 (a two-use piece is not asked for a
    /// point across it, and a point within `COINCIDENT` of one is on it); the ring reproduction of #3296
    #[test]
    fn a_ring_bore_settles_within_twelve_split_rounds() {
        let (rounds, near) =
            ring(17.5, 40.0, 100.0, 12).expect("the ring meshes within 12 split rounds");
        assert!(rounds <= 12, "{rounds} rounds");
        assert_eq!(near, 0, "nodes within COINCIDENT of the cut and off it");
    }

    /// Given the ring 15 x 40 x 100 at 46.5 mm, where refusing a two-use piece's asks without the on-piece rule left
    /// three nodes a hair off the cut, which the tet mesher then read as coincident points; when it is meshed; then no
    /// node is within `COINCIDENT` of the cut and off it.
    /// oracle: property spec E4-05 step 6 as amended by CR #3296 (a point within `COINCIDENT` of a two-use piece is on
    /// it, so asks as a point off the face rather than going in beside it); the case measured for the CR, (15, 1.22e-11, 34.115) against the cut
    /// node (15, 0, 34.115)
    #[test]
    fn no_node_lands_a_hair_off_a_ring_cut() {
        let (_, near) = ring(15.0, 40.0, 100.0, SPLIT_ROUND_CAP).expect("the ring meshes");
        assert_eq!(near, 0, "nodes within COINCIDENT of the cut and off it");
    }
}

/// Spec E4-05 Outputs (the plane snap, flat-faces CR): every node of a face whose surface is a plane normal to an axis
/// takes the plane's coordinate exactly. A vertex or edge sample rounded off it (an inch file's import, a rational edge
/// evaluated in f64) is moved onto it, by at most `COINCIDENT`; a node farther off is left where it is (within its edge's
/// or vertex's tolerance, over the chord at a file gap, [`file_gaps`]).
/// ADR-0040's facet split needs a planar patch's triangles exactly coplanar, so an ulp off the plane breaks the patch.
/// A node on two such faces lies on both planes, normal to two different axes, and takes both coordinates.
fn snap_to_planes<'a>(
    brep: &Brep,
    faces: impl IntoIterator<Item = (FaceId, &'a [[usize; 3]])>,
    nodes: &mut [rumi_core::units::Point3],
) {
    for (f, tris) in faces {
        let Some(rumi_nurbs::Analytic::Plane { frame }) =
            brep.surface(brep.face(f).surface).analytic()
        else {
            continue;
        };
        let n = [frame.z_axis.x, frame.z_axis.y, frame.z_axis.z].map(Length::value);
        let Some(k) = (0..3).find(|&k| n[k].abs() == 1.0 && (0..3).all(|j| j == k || n[j] == 0.0))
        else {
            continue;
        };
        let c = [frame.origin.x, frame.origin.y, frame.origin.z][k];
        for &i in tris.iter().flatten() {
            let q = &mut nodes[i];
            let at = match k {
                0 => &mut q.x,
                1 => &mut q.y,
                _ => &mut q.z,
            };
            if (at.value() - c.value()).abs() <= COINCIDENT.length().value() {
                *at = c;
            }
        }
    }
}

/// The plane snap, spec E4-05 Outputs as amended by the flat-faces CR: a node of a face on a plane normal to an axis
/// has the plane's coordinate exactly, a move of at most `COINCIDENT`.
#[cfg(test)]
mod plane_snap_tests {
    use super::*;
    use rumi_brep::{BrepBuilder, NoChecker, TrimInput};
    use rumi_core::units::{Param, Point2, Point3, Vector3};
    use rumi_nurbs::{Curve2D, Curve3D, Frame, Surface};

    fn knots() -> Vec<Param> {
        [0.0, 0.0, 1.0, 1.0].map(Param::new).to_vec()
    }

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    fn v(x: f64, y: f64, z: f64) -> Vector3 {
        Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A one-face solid, and its face, on the plane z = `PLANE`, a triangle with corners (0, 0), (10, 0) and (0, 10) whose vertices sit
    /// at the heights `z`, joined by straight edges.
    fn triangle_at(z: [f64; 3]) -> (Brep, FaceId) {
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(DistTol::new(Length::new(1.0)));
        let frame = Frame {
            origin: p(0.0, 0.0, PLANE),
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 0.0, 1.0),
        };
        let s = b.add_surface(
            Surface::plane(
                &frame,
                (Length::new(0.0), Length::new(10.0)),
                (Length::new(0.0), Length::new(10.0)),
            )
            .unwrap(),
        );
        let xy = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
        let corners: Vec<Point3> = (0..3).map(|i| p(xy[i][0], xy[i][1], z[i])).collect();
        let vs: Vec<_> = corners.iter().map(|&c| b.add_vertex(c)).collect();
        let uv = |q: [f64; 2]| Point2 {
            x: Length::new(q[0]),
            y: Length::new(q[1]),
        };
        let dom = (Param::new(0.0), Param::new(1.0));
        let mut trims = Vec::new();
        for i in 0..3 {
            let j = (i + 1) % 3;
            let c3 = b
                .add_curve3d(Curve3D::new(1, knots(), vec![corners[i], corners[j]], None).unwrap());
            let c2 =
                b.add_curve2d(Curve2D::new(1, knots(), vec![uv(xy[i]), uv(xy[j])], None).unwrap());
            let e = b.add_edge(c3, dom, [vs[i], vs[j]]);
            trims.push(b.add_trim(TrimInput {
                edge: Some(e),
                vertices: [vs[i], vs[j]],
                reversed: false,
                kind: None,
                curve: c2,
                domain: dom,
            }));
        }
        let l = b.add_loop(LoopKind::Outer, trims);
        let f = b.add_face(s, false, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        (b.build().unwrap(), f)
    }

    const PLANE: f64 = 10.0;

    /// Given a triangle on z = 10 whose corner (0, 0) is an ulp above the plane (an inch file's rounding) and whose
    /// corner (10, 0) is 10 x `COINCIDENT` above it; when its nodes are snapped; then the first corner's node is on the
    /// plane exactly and the second is left where it is.
    #[test]
    fn a_node_within_coincident_of_its_faces_axis_plane_is_moved_onto_it_and_one_farther_is_not() {
        let ulp = f64::from_bits(PLANE.to_bits() + 1);
        let far = PLANE + 10.0 * COINCIDENT.length().value();
        let z = [ulp, far, PLANE];
        let (brep, face) = triangle_at(z);
        let mut nodes = vec![p(0.0, 0.0, z[0]), p(10.0, 0.0, z[1]), p(0.0, 10.0, z[2])];
        snap_to_planes(&brep, [(face, &[[0, 1, 2]][..])], &mut nodes);
        assert_eq!(nodes[0].z.value(), PLANE, "an ulp off is snapped");
        assert_eq!(nodes[1].z.value(), far, "10 x COINCIDENT off is not moved");
        assert_eq!(nodes[2].z.value(), PLANE);
    }
}
