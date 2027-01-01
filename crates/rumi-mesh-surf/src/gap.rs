//! The file's own gaps (spec E4-05, step 6, "File gap"; ADR-0093): an edge or vertex of a face whose tolerance, how far
//! the file puts it off the face, is over the face's chord. The mesh keeps that distance beside it and says so
//! ([`file_gaps`]); it never refuses the part for it.

use rumi_brep::{Brep, EdgeId, FaceId, SolidId, VertexId};
use rumi_core::tolerance::DistTol;
use rumi_core::units::Length;
use std::collections::BTreeMap;

use crate::Params;

/// The edge or vertex a [`FileGap`] is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GapAt {
    /// An edge of the face.
    Edge(EdgeId),
    /// A vertex of the face.
    Vertex(VertexId),
}

impl GapAt {
    /// `edge` or `vertex`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Edge(_) => "edge",
            Self::Vertex(_) => "vertex",
        }
    }
}

impl std::fmt::Display for GapAt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let index = match self {
            Self::Edge(e) => e.index(),
            Self::Vertex(v) => v.index(),
        };
        write!(f, "{} {index}", self.kind())
    }
}

/// An edge or vertex the file puts farther off a face than the face's chord.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FileGap {
    /// The face.
    pub face: FaceId,
    /// Its edge or vertex.
    pub at: GapAt,
    /// How far off the face it may lie: its tolerance.
    pub size: Length,
    /// The chord the face is meshed at.
    pub chord: DistTol,
}

impl FileGap {
    /// The chord the face has no such gap at: `size` rounded up to two significant digits.
    pub fn advised_chord(&self) -> DistTol {
        let size = self.size.value();
        let advised = advised_chord(size).parse().unwrap_or(size);
        DistTol::new(Length::new(advised))
    }
}

/// The file gaps of `solid` meshed at `params` and `chords` (as [`crate::mesh_with_chords`] takes them), the largest first:
/// each edge or vertex of a face whose tolerance is over the face's chord, once per face. Beside one, a triangle may be
/// off the face by the chord plus the gap; everywhere else the chord holds. None when the chord clears every tolerance.
pub fn file_gaps(
    brep: &Brep,
    solid: SolidId,
    params: &Params,
    chords: &BTreeMap<FaceId, DistTol>,
) -> Vec<FileGap> {
    let mut gaps = Vec::new();
    for &shell in &brep.solid(solid).shells {
        for &face in &brep.shell(shell).faces {
            let chord = chords.get(&face).copied().unwrap_or(params.chord);
            gaps.extend(of_face(brep, face, chord.length().value()).into_iter().map(
                |(at, size)| FileGap {
                    face,
                    at,
                    size: Length::new(size),
                    chord,
                },
            ));
        }
    }
    gaps.sort_by(|a, b| b.size.value().total_cmp(&a.size.value()));
    gaps
}

/// The edges and vertices of `face` whose tolerance is over `chord` mm, each once with its tolerance in mm, in the order
/// the face's loops meet them.
pub(crate) fn of_face(brep: &Brep, face: FaceId, chord: f64) -> Vec<(GapAt, f64)> {
    let mut out: Vec<(GapAt, f64)> = Vec::new();
    for &l in &brep.face(face).loops {
        for &t in &brep.loop_(l).trims {
            let trim = brep.trim(t);
            let mut met = Vec::new();
            let mut vertices = trim.vertices.to_vec();
            if let Some(e) = trim.edge {
                met.push((GapAt::Edge(e), brep.edge(e).tolerance));
                vertices.extend(brep.edge(e).vertices);
            }
            met.extend(
                vertices
                    .iter()
                    .map(|&v| (GapAt::Vertex(v), brep.vertex(v).tolerance)),
            );
            for (at, tolerance) in met {
                let size = tolerance.length().value();
                if size > chord && !out.iter().any(|(a, _)| *a == at) {
                    out.push((at, size));
                }
            }
        }
    }
    out
}

/// `tol` rounded up to two significant digits, as text. A `tol` that already is a two-digit value prints as
/// itself; falls back to every digit when float error leaves the rounded text below `tol`.
pub(crate) fn advised_chord(tol: f64) -> String {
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
    use crate::edges::EdgeCache;
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput};
    use rumi_core::units::{Param, Point2, Point3, Vector3};
    use rumi_nurbs::{Curve2D, Curve3D, Frame, circle_arc_3d, cylinder_patch};

    /// The patch's angle, in rad, and height, in mm.
    const ARC: f64 = 0.4;
    const HEIGHT: f64 = 2.0;

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// The face of radius `r` mm about +Z over `ARC` and `HEIGHT`, its bottom edge the curve `bottom` of tolerance `gap` mm,
    /// which ends at the vertices of the two sides within `gap`.
    fn patch(r: f64, bottom: Curve3D, gap: f64) -> (Brep, FaceId) {
        patch_middle(r, bottom, 0.5, gap)
    }

    /// [`patch`], its bottom edge's pcurve a line whose middle control point is the share `w` of the way along it: with `w` 0.5 it
    /// runs at an even speed.
    fn patch_middle(r: f64, bottom: Curve3D, w: f64, gap: f64) -> (Brep, FaceId) {
        // `read` sets no ceiling on an edge's gap either (ADR-0045).
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(DistTol::new(Length::new(HEIGHT)));
        let s = b.add_surface(
            cylinder_patch(
                &frame(0.0),
                Length::new(r),
                (Param::new(0.0), Param::new(ARC)),
                (Length::new(0.0), Length::new(HEIGHT)),
            )
            .unwrap(),
        );
        let at = |a: f64, z: f64| pt(r * a.cos(), r * a.sin(), z);
        let corners = [(0.0, 0.0), (ARC, 0.0), (ARC, HEIGHT), (0.0, HEIGHT)];
        let ends = [bottom.domain().0, bottom.domain().1].map(|t| bottom.evaluate(t).unwrap());
        let tol = DistTol::new(Length::new(gap));
        let vs = [
            b.add_vertex_tol(ends[0], tol),
            b.add_vertex_tol(ends[1], tol),
            b.add_vertex(at(ARC, HEIGHT)),
            b.add_vertex(at(0.0, HEIGHT)),
        ];
        let knots = [0., 0., 1., 1.].map(Param::new).to_vec();
        let line = |a: Point3, z: Point3| Curve3D::new(1, knots.clone(), vec![a, z], None).unwrap();
        let near = rumi_core::tolerance::BREP_DEFAULT;
        // Each edge runs with its parameter increasing; the top is travelled against it.
        let edges = [
            (bottom, 0, 1, false, tol),
            (line(at(ARC, 0.0), at(ARC, HEIGHT)), 1, 2, false, near),
            (arc(r, HEIGHT), 3, 2, true, near),
            (line(at(0.0, HEIGHT), at(0.0, 0.0)), 3, 0, false, near),
        ];
        let uv = |(a, z): (f64, f64)| Point2 {
            x: Length::new(a),
            y: Length::new(z),
        };
        let mut trims = Vec::new();
        for (curve, i, j, reversed, tol) in edges {
            let (from, to) = if reversed { (j, i) } else { (i, j) };
            let domain = curve.domain();
            let c3 = b.add_curve3d(curve);
            let flat = vec![uv(corners[from]), uv(corners[to])];
            let flat = if i == 0 && j == 1 && w != 0.5 {
                let bent = [0., 0., 0., 1., 1., 1.].map(Param::new).to_vec();
                Curve2D::new(2, bent, vec![flat[0], uv((w * ARC, 0.0)), flat[1]], None)
            } else {
                Curve2D::new(1, knots.clone(), flat, None)
            };
            let c2 = b.add_curve2d(flat.unwrap());
            let e = b.add_edge_tol(c3, domain, [vs[i], vs[j]], tol);
            trims.push(b.add_trim(TrimInput {
                edge: Some(e),
                vertices: [vs[from], vs[to]],
                reversed,
                kind: None,
                curve: c2,
                domain: (Param::new(0.0), Param::new(1.0)),
            }));
        }
        let l = b.add_loop(LoopKind::Outer, trims);
        let f = b.add_face(s, false, vec![l], None);
        (b.build().unwrap(), f)
    }

    fn frame(z: f64) -> Frame {
        let v = |x: f64, z: f64| Vector3 {
            x: Length::new(x),
            y: Length::new(0.0),
            z: Length::new(z),
        };
        Frame {
            origin: pt(0., 0., z),
            x_axis: v(1., 0.),
            z_axis: v(0., 1.),
        }
    }

    /// The arc of radius `r` over `ARC` at height `z`.
    fn arc(r: f64, z: f64) -> Curve3D {
        circle_arc_3d(&frame(z), Length::new(r), Param::new(0.0), Param::new(ARC)).unwrap()
    }

    fn at_chord(chord: f64) -> Params {
        Params {
            chord: DistTol::new(Length::new(chord)),
            ..Params::default()
        }
    }

    /// The corners of each triangle of `face`.
    fn triangles(brep: &Brep, face: FaceId, params: &Params) -> Vec<[[f64; 3]; 3]> {
        let vertices = (0..brep.vertices().len()).map(|i| {
            let mut all = brep.edges().iter().flat_map(|e| e.vertices);
            all.find(|v| v.index() == i).unwrap()
        });
        let mut cache = EdgeCache::new(brep, vertices, params);
        let tris = crate::face::triangulate(brep, face, &mut cache, params)
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(cache.take_asks().is_empty());
        let nodes = cache.positions();
        tris.iter()
            .map(|t| t.map(|i| [nodes[i].x, nodes[i].y, nodes[i].z].map(Length::value)))
            .collect()
    }

    fn centroid(t: &[[f64; 3]; 3]) -> [f64; 3] {
        [0, 1, 2].map(|k| t.iter().map(|c| c[k]).sum::<f64>() / 3.0)
    }

    /// How far `p` is off the cylinder of radius `r` about +Z.
    fn off(r: f64, p: [f64; 3]) -> f64 {
        (p[0].hypot(p[1]) - r).abs()
    }

    fn length(p: [f64; 3], q: [f64; 3]) -> f64 {
        (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt()
    }

    /// Whether a corner of `t` is on the bottom edge.
    fn at_gap(t: &[[f64; 3]; 3]) -> bool {
        t.iter().any(|c| c[2].abs() < HEIGHT * 1e-9)
    }

    /// Given a cylinder face whose bottom edge the file puts 0.05 mm outside it, five times the chord; when it is meshed at a size
    /// that gives it triangles away from that edge;
    /// then it ends, a triangle at that edge is over the chord and within the chord plus the gap, and with its corners put
    /// back on the face it is within the chord; every other triangle is within the chord.
    /// oracle: closed-form a cylinder about +Z: a point is off it by its distance from the axis less the radius, and the
    /// raised edge's corners go back to the face along that radius (spec E4-05, step 6, "File gap")
    #[test]
    fn a_triangle_at_a_file_gap_is_measured_from_its_own_corners() {
        let (r, gap, chord) = (10.0, 0.05, 0.01);
        let (brep, face) = patch(r, arc(r + gap, 0.0), gap);
        let params = Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(HEIGHT / 3.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..at_chord(chord)
        };
        let tris = triangles(&brep, face, &params);
        let mut over = 0;
        for t in &tris {
            let far = off(r, centroid(t));
            if !at_gap(t) {
                assert!(far <= chord, "{far} mm away from the gap");
                continue;
            }
            over += usize::from(far > chord);
            assert!(far <= chord + gap, "{far} mm beside the gap");
            let back = t.map(|c| {
                let k = r / c[0].hypot(c[1]);
                [c[0] * k, c[1] * k, c[2]]
            });
            let sag = off(r, centroid(&back));
            assert!(sag <= chord, "{sag} mm with its corners on the face");
        }
        assert!(over > 0 && tris.iter().any(|t| !at_gap(t)), "{over} over");
    }

    /// Given a cylinder face whose bottom edge the file makes the straight line between its ends, 0.030 mm off it at the middle,
    /// with a parameter that has the middle halfway between two of the samples that `build` measures the edge's tolerance at; when
    /// it is meshed in two pieces, at a chord over that tolerance and at one under it; then the piece's end at the middle, which
    /// is farther off the face than the tolerance, is taken, and the triangles there are within the chord plus the gap. At a chord
    /// too small to cover the difference the edge is still refused.
    /// oracle: closed-form the line is farthest off the cylinder at its middle, by `r (1 - cos(ARC / 2))`, and a
    /// tolerance that is the largest distance over samples beside the middle is less
    #[test]
    fn an_edge_farther_off_its_face_than_its_samples_say_meshes() {
        let r = 1.5;
        let ends = [[r, 0.0], [r * ARC.cos(), r * ARC.sin()]];
        // At (1 - t)^2 P + 2 t (1 - t) ((1 - w) P + w Q) + t^2 Q the middle is where 2 w t (1 - t) + t^2 is a half: w puts it at
        // t, 38.5 of `build`'s 64 steps.
        let t: f64 = 38.5 / 64.0;
        let w = (0.5 - t * t) / (2.0 * t * (1.0 - t));
        let net = [0.0, w, 1.0]
            .map(|s| [0, 1].map(|k| ends[0][k] + s * (ends[1][k] - ends[0][k])))
            .map(|[x, y]| pt(x, y, 0.0));
        let knots = [0., 0., 0., 1., 1., 1.].map(Param::new).to_vec();
        let line = Curve3D::new(2, knots, net.to_vec(), None).unwrap();
        let near = rumi_core::tolerance::BREP_DEFAULT.length().value();
        let (brep, face) = patch_middle(r, line, w, near);
        let farthest = r * (1.0 - (ARC / 2.0).cos());
        let widest = brep.edges().iter().map(|e| e.tolerance.length().value());
        let gap = widest.fold(0.0, f64::max);
        let least = rumi_core::tolerance::COINCIDENT.length().value();
        assert!(gap + least < farthest, "{gap} against {farthest}");
        let sized = |chord: f64| Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(0.5),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..at_chord(chord)
        };
        for chord in [0.05, 0.02] {
            let tris = triangles(&brep, face, &sized(chord));
            let corners = || tris.iter().flatten().filter(|c| c[2].abs() < HEIGHT * 1e-9);
            let most = corners().map(|&c| off(r, c)).fold(0.0, f64::max);
            assert!(most > gap, "no corner at the middle: {most} against {gap}");
            for t in &tris {
                let far = off(r, centroid(t));
                assert!(far <= chord + farthest, "{far} mm at chord {chord}");
            }
        }
        // Farther than the tolerance and the chord together it is refused.
        let params = sized((farthest - gap) / 2.0);
        let vertices = brep.edges().iter().flat_map(|e| e.vertices);
        let mut cache = EdgeCache::new(&brep, vertices, &params);
        let refused = crate::face::triangulate(&brep, face, &mut cache, &params).unwrap_err();
        assert!(refused.to_string().contains("off the face"), "{refused}");
    }

    /// Given a cylinder face of radius 1.5 mm whose bottom edge the file makes the straight line between its ends, 0.030 mm
    /// off it at the middle, over a 0.02 mm chord; when it is meshed; then no points pile up on that one piece, though the
    /// normals at its ends differ by 0.4 rad, over the 0.3 rad limit, and no split may shorten it: every side is at least
    /// `MESH_MIN_PIECE`, and the distance limits hold as above.
    /// oracle: closed-form the line's largest distance off the cylinder is `r (1 - cos(ARC / 2))` = 0.0299 mm and the
    /// normals at its ends differ by `ARC`; its length, 0.596 mm, is under the piece floor 0.030 / tan(1 degree) = 1.72 mm
    #[test]
    fn a_piece_too_short_to_split_does_not_ask_for_a_smaller_turn() {
        let (r, gap, chord) = (1.5, 0.03, 0.02);
        let ends = vec![pt(r, 0., 0.), pt(r * ARC.cos(), r * ARC.sin(), 0.)];
        let knots = [0., 0., 1., 1.].map(Param::new).to_vec();
        let line = Curve3D::new(1, knots, ends, None).unwrap();
        let (brep, face) = patch(r, line, gap);
        let params = at_chord(chord);
        assert!(ARC > params.angle.radians());
        let tris = triangles(&brep, face, &params);
        for t in &tris {
            let far = off(r, centroid(t));
            let limit = if at_gap(t) { chord + gap } else { chord };
            assert!(far <= limit, "{far} mm over {limit} mm");
        }
        let shortest = tris
            .iter()
            .flat_map(|t| (0..3).map(|k| length(t[k], t[(k + 1) % 3])))
            .fold(f64::INFINITY, f64::min);
        let least = rumi_core::tolerance::MESH_MIN_PIECE.length().value();
        assert!(shortest >= least, "a side of {shortest} mm");
    }

    /// Given that cylinder face with its bottom edge 0.05 mm off, so that edge, its two ends and the two sides that meet it there
    /// each have a gap of 0.05 mm; when its gaps are listed at a chord under and over that; then all five are there once at the
    /// first and none at the second, and the chord advised for a gap clears it.
    /// oracle: property a gap is a tolerance over the face's chord (ADR-0093)
    #[test]
    fn a_gap_is_listed_only_under_a_smaller_chord() {
        let (brep, face) = patch(10.0, arc(10.05, 0.0), 0.05);
        let count = |chord: f64| of_face(&brep, face, chord).len();
        assert_eq!([0.01, 0.06].map(count), [5, 0]);
        let gap = FileGap {
            face,
            at: of_face(&brep, face, 0.01)[0].0,
            size: Length::new(0.0501),
            chord: DistTol::new(Length::new(0.01)),
        };
        assert!(matches!(gap.at, GapAt::Edge(_)));
        assert_eq!(gap.advised_chord().length().value(), 0.051);
    }
}
