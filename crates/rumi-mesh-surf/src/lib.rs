//! The surface mesher of a `rumi-brep` solid (spec E4-05).

mod chart;
pub mod edges;
pub mod face;
mod refine;

use rumi_brep::{Brep, FaceId, LoopKind, SolidId, TrimKind};
use rumi_core::Error;
use rumi_core::tolerance::{AngTol, DistTol, MESH_ANGLE, MESH_CHORD};
use rumi_core::units::{Angle, Length};
use rumi_mesh::SurfaceMesh;
use std::collections::{BTreeMap, BTreeSet};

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
    /// The most points inserted into one face before it is reported as over budget.
    pub max_points_per_face: usize,
    /// When `Some`, every edge is cut into equal pieces of at most `max_edge`; `None` bisects (spec E4-05, step 2).
    pub sizing: Option<Sizing>,
}

impl Default for Params {
    /// `MESH_CHORD`, `MESH_ANGLE`, `DEFAULT_FACE_BUDGET` and no sizing.
    fn default() -> Self {
        Self {
            // SCRATCH (#3325): `RUMI_SCRATCH_CHORD` (mm) replaces the default chord, to measure what it costs.
            chord: std::env::var("RUMI_SCRATCH_CHORD").map_or(MESH_CHORD, |c| {
                DistTol::new(rumi_core::Length::new(c.parse().unwrap()))
            }),
            angle: MESH_ANGLE,
            max_points_per_face: DEFAULT_FACE_BUDGET,
            sizing: None,
        }
    }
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
/// # Errors
/// `Error::Failed` when `params` has a chord or angle that is not finite and above zero, or a `sizing` outside its range, a face has an edge or
/// vertex tolerance above the chord (`what` is `mesh-surf gap`), a face or edge cannot be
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

/// [`mesh_with_report`] with the round cap `cap` in place of [`SPLIT_ROUND_CAP`].
pub(crate) fn mesh_capped(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    cap: usize,
) -> Result<(SurfaceMesh, SplitReport), Error> {
    // SCRATCH (#3325, B1): `RUMI_CHORD_PER_SIZE` = k makes a sized mesh's chord max(chord, k * max_edge).
    let scratch_params;
    let params = match (std::env::var("RUMI_CHORD_PER_SIZE"), params.sizing) {
        (Ok(k), Some(sz)) => {
            let c = params
                .chord
                .length()
                .value()
                .max(k.parse::<f64>().unwrap() * sz.max_edge.value());
            scratch_params = Params {
                chord: DistTol::new(rumi_core::Length::new(c)),
                ..params.clone()
            };
            &scratch_params
        }
        _ => params,
    };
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
    // The largest tolerance over the chord across all faces, so the advised chord clears every one.
    let mut worst: Option<(usize, &str, usize, f64)> = None;
    for &f in &faces {
        for &l in &brep.face(f).loops {
            for &t in &brep.loop_(l).trims {
                let trim = brep.trim(t);
                let mut over = Vec::new();
                let mut vs = trim.vertices.to_vec();
                if let Some(e) = trim.edge {
                    over.push(("edge", e.index(), brep.edge(e).tolerance.length().value()));
                    vs.extend(brep.edge(e).vertices);
                }
                over.extend(vs.iter().map(|&v| {
                    (
                        "vertex",
                        v.index(),
                        brep.vertex(v).tolerance.length().value(),
                    )
                }));
                for (what, i, tol) in over {
                    if tol > chord && worst.is_none_or(|w| tol > w.3) {
                        worst = Some((f.index(), what, i, tol));
                    }
                }
            }
        }
    }
    if let Some((face, what, i, tol)) = worst {
        let advised = advised_chord(tol);
        return Err(Error::Failed {
            what: "mesh-surf gap",
            detail: format!(
                "face {face}: {what} {i} tolerance {tol:.1e} mm exceeds the chord {chord:.1e} mm; mesh at a chord of at least {advised} mm, or read with read_healed"
            ),
        });
    }
    let mut cache = edges::EdgeCache::new(brep, vertices, params);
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
    let mut splits: Vec<([usize; 2], usize)> = Vec::new();
    let mut rounds = 0usize;
    loop {
        rounds += 1;
        let mut want: BTreeSet<[usize; 2]> = BTreeSet::new();
        let mut asking: Vec<FaceId> = Vec::new();
        for &f in &todo {
            // SCRATCH (#3296): each face's triangulation time and size, per round.
            let t0 = std::time::Instant::now();
            if refine::scratch_face_log() {
                eprintln!("FACELOG start face {} round {rounds}", f.index());
            }
            let tris = face::triangulate(brep, f, &mut cache, params)?;
            if refine::scratch_face_log() {
                eprintln!(
                    "FACELOG done face {} round {rounds}: {} triangles in {:.2} s",
                    f.index(),
                    tris.len(),
                    t0.elapsed().as_secs_f64()
                );
            }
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
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for &f in &faces {
        boundary
            .entry(tag_of(f))
            .or_default()
            .extend(results.remove(&f).unwrap_or_default());
    }
    // A triangulation abandoned for a split took node ids no triangle uses: number the used nodes again, in order.
    let mut positions = cache.positions().to_vec();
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

/// `tol` rounded up to two significant digits, as text. A `tol` that already is a two-digit value prints as
/// itself; falls back to every digit when float error leaves the rounded text below `tol`.
fn advised_chord(tol: f64) -> String {
    let nearest = format!("{tol:.1e}");
    if nearest.parse::<f64>().is_ok_and(|v| v >= tol) {
        return nearest;
    }
    let m = 10f64.powi(tol.log10().floor() as i32 - 1);
    let advised = format!("{:.1e}", (tol / m).ceil() * m);
    if advised.parse::<f64>().is_ok_and(|v| v >= tol) {
        advised
    } else {
        format!("{tol:e}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        match refused(&brep, so, &params) {
            Error::Failed { what, detail } => {
                assert_eq!(what, "mesh-surf gap", "{detail}");
                assert!(detail.contains("vertex 3"), "{detail}");
            }
            e => panic!("wanted mesh-surf gap, got {e:?}"),
        }
    }

    #[test]
    fn the_refusal_names_the_largest_tolerance_across_faces() {
        // Face 0's edge (0.02 mm) is met first; face 1's edge 3 (0.05 mm) is the larger.
        let (brep, solid) = tolerant_triangles(LoopKind::Outer, None, &[None, None], &[0.02, 0.05]);
        let params = Params {
            chord: DistTol::new(Length::new(0.01)),
            ..Params::default()
        };
        match refused(&brep, solid, &params) {
            Error::Failed { what, detail } => {
                assert_eq!(what, "mesh-surf gap", "{detail}");
                assert!(detail.contains("face 1: edge 3"), "{detail}");
                assert!(detail.contains("at least 5.0e-2 mm"), "{detail}");
            }
            e => panic!("wanted mesh-surf gap, got {e:?}"),
        }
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
}

/// SCRATCH (#3296): a ring's surface by `mesh_capped`, from `SCRATCH_SURF` = "inner,outer,length,size,cap" (mm and a
/// round cap), at `mesh_parts`' params (the size, 20 degrees). Prints the result, the time and the rounds, and per tag
/// the triangles, the worst 3D angle and the triangles under 20 degrees, all and with two nodes on the cut (y = 0, x > 0).
// oracle: measurement a printout of the run, asserting nothing
#[cfg(test)]
mod scratch_seam {
    use super::*;

    #[test]
    fn scratch_surf_ring() {
        let Ok(spec) = std::env::var("SCRATCH_SURF") else {
            return;
        };
        let v: Vec<f64> = spec.split(',').map(|x| x.parse().unwrap()).collect();
        let part = rumi_parts::PartSpec::Spacer(rumi_parts::Ring {
            name: "ring".into(),
            frame: rumi_parts::axis_frame(),
            inner_radius: rumi_core::Length::new(v[0]),
            outer_radius: rumi_core::Length::new(v[1]),
            length: rumi_core::Length::new(v[2]),
        })
        .build(rumi_brep::NoChecker)
        .unwrap();
        let params = Params {
            sizing: Some(Sizing {
                max_edge: rumi_core::Length::new(v[3]),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            chord: std::env::var("SCRATCH_CHORD").map_or(Params::default().chord, |c| {
                rumi_core::tolerance::DistTol::new(rumi_core::Length::new(c.parse().unwrap()))
            }),
            ..Params::default()
        };
        let t = std::time::Instant::now();
        let r = mesh_capped(&part.brep, part.solid(), &params, v[4] as usize);
        let secs = t.elapsed().as_secs_f64();
        let (m, rep) = match r {
            Ok(x) => x,
            Err(e) => {
                eprintln!("SURF {spec}: error {e} in {secs:.1} s");
                return;
            }
        };
        eprintln!(
            "SURF {spec}: meshed in {secs:.1} s, {} rounds, {} nodes",
            rep.rounds,
            m.nodes.len()
        );
        let p = |i: usize| {
            [
                m.nodes[i].x.value(),
                m.nodes[i].y.value(),
                m.nodes[i].z.value(),
            ]
        };
        let on_cut = |i: usize| p(i)[1] == 0.0 && p(i)[0] > 0.0;
        let near = (0..m.nodes.len())
            .filter(|&i| {
                p(i)[0] > 0.0
                    && p(i)[1] != 0.0
                    && p(i)[1].abs() < rumi_core::tolerance::COINCIDENT.length().value()
            })
            .count();
        let mut dup = 0;
        for i in 0..m.nodes.len() {
            for j in i + 1..m.nodes.len() {
                let d = (0..3)
                    .map(|k| (p(i)[k] - p(j)[k]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                if d < rumi_core::tolerance::COINCIDENT.length().value() {
                    dup += 1;
                }
            }
        }
        eprintln!(
            "SURF {spec}: nodes within COINCIDENT of the cut and off it: {near}; node pairs within COINCIDENT: {dup}"
        );
        // SCRATCH (#3325): each face's triangles' mean extent around the axis (r times the angle) and along it.
        for (tag, tris) in &m.boundary {
            let (mut arc, mut ax, mut n) = (0.0, 0.0, 0.0);
            for t in tris {
                let q = t.map(p);
                let rr = q.iter().map(|x| x[0].hypot(x[1])).sum::<f64>() / 3.0;
                if (q[0][2] - q[1][2]).abs().max((q[1][2] - q[2][2]).abs()) < 1e-9
                    && rr > 0.0
                    && q.iter().all(|x| (x[0].hypot(x[1]) - rr).abs() > 1e-6)
                {
                    continue;
                }
                let a: Vec<f64> = q.iter().map(|x| x[1].atan2(x[0])).collect();
                let mut span = 0.0f64;
                for i in 0..3 {
                    for j in 0..3 {
                        let mut d = (a[i] - a[j]).abs();
                        if d > std::f64::consts::PI {
                            d = 2.0 * std::f64::consts::PI - d;
                        }
                        span = span.max(d);
                    }
                }
                let zs = q.iter().map(|x| x[2]);
                let dz = zs.clone().fold(f64::MIN, f64::max) - zs.fold(f64::MAX, f64::min);
                arc += rr * span;
                ax += dz;
                n += 1.0;
            }
            if n > 0.0 {
                eprintln!(
                    "SHAPE {tag}: {} triangles, mean arc {:.3} mm, mean axial {:.3} mm",
                    tris.len(),
                    arc / n,
                    ax / n
                );
            }
        }
        for (tag, tris) in &m.boundary {
            let (mut worst, mut under, mut under_cut, mut worst_cut) = (180.0f64, 0, 0, 180.0f64);
            for t in tris {
                let q = t.map(p);
                let ang = (0..3)
                    .map(|k| {
                        let (a, b, c) = (q[k], q[(k + 1) % 3], q[(k + 2) % 3]);
                        let u = [0, 1, 2].map(|j| b[j] - a[j]);
                        let w = [0, 1, 2].map(|j| c[j] - a[j]);
                        let d = u[0] * w[0] + u[1] * w[1] + u[2] * w[2];
                        let n = (u.iter().map(|x| x * x).sum::<f64>()
                            * w.iter().map(|x| x * x).sum::<f64>())
                        .sqrt();
                        (d / n).clamp(-1.0, 1.0).acos().to_degrees()
                    })
                    .fold(180.0f64, f64::min);
                worst = worst.min(ang);
                let cut = t.iter().filter(|&&i| on_cut(i)).count() >= 2;
                if cut {
                    worst_cut = worst_cut.min(ang);
                }
                if ang < 20.0 {
                    under += 1;
                    if cut {
                        under_cut += 1;
                    }
                }
            }
            eprintln!(
                "SURF {spec} {tag}: {} triangles, worst {worst:.4} deg, under 20: {under} ({under_cut} on the cut), worst on the cut {worst_cut:.4}",
                tris.len()
            );
        }
    }
}
