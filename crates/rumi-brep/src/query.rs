//! B-rep queries (spec E3-05, E3-06 "Bounding box").

use std::collections::BTreeSet;

use rumi_core::Error;
use rumi_core::tolerance::{BREP_DEFAULT, COINCIDENT, INVERT_COSINE, INVERT_POINT};
use rumi_core::units::{Length, Param, Point3, Vector3};
use rumi_nurbs::Curve3D;
use rumi_predicates::{Orientation, orient3d};

use crate::{Brep, EdgeId, Face, FaceId, LoopId, SolidId};

/// Samples per knot span, on an edge, a surface direction and a pcurve (spec E3-06, "Bounding box").
const SAMPLES_PER_SPAN: usize = 16;

/// Local minima of an edge's sampled distance that the closest-point Newton starts from.
const START_MINIMA: usize = 3;

/// Newton iterations before a refinement is given up and the sample kept.
const NEWTON_STEPS: usize = 30;

/// The axis-aligned box of a solid, `(min, max)` (spec E3-06, "Bounding box").
///
/// The box of a point set, computed from the model with no tessellation: each edge sampled at its knots
/// and 16 points per span; each non-planar face (anything but a non-rational degree-(1,1) patch) on its
/// knot grid at 16 points per span in each direction, a sample kept only when its `(u, v)` is inside the
/// face's loops. Inside is a non-zero winding number over the loops' pcurve polygons (16 points per span),
/// each orientation an exact `orient3d` of points lifted to 3D (there is no `orient2d`); a point on a
/// boundary counts inside. A loop is tested at every whole period of a closed surface that its uv box
/// reaches, so a pcurve outside the domain, or across a seam, still counts. Each axis's extremes are then
/// refined by Newton from the best sample (`dx/dt = 0` on an edge, `dx/du = dx/dv = 0` on a face, the result
/// kept only when it lies inside the domain and the loops); a refinement that fails keeps the sample.
///
/// # Errors
/// `Failed` when a curve or surface cannot be evaluated.
pub fn bbox(brep: &Brep, solid: SolidId) -> Result<(Point3, Point3), Error> {
    let faces: Vec<&Face> = brep
        .solid(solid)
        .shells
        .iter()
        .flat_map(|s| brep.shell(*s).faces.iter().map(|f| brep.face(*f)))
        .collect();
    let edges: BTreeSet<EdgeId> = faces
        .iter()
        .flat_map(|f| f.loops.iter())
        .flat_map(|l| brep.loop_(*l).trims.iter())
        .filter_map(|t| brep.trim(*t).edge)
        .collect();
    let mut acc = Acc::default();
    for e in edges {
        edge_points(brep, e, &mut acc)?;
    }
    for f in faces {
        face_points(brep, f, &mut acc)?;
    }
    if acc.lo[0] > acc.hi[0] {
        return Err(Error::Failed {
            what: "brep bbox",
            detail: "solid has no edge or curved face to bound".into(),
        });
    }
    let pt = |a: [f64; 3]| Point3 {
        x: Length::new(a[0]),
        y: Length::new(a[1]),
        z: Length::new(a[2]),
    };
    Ok((pt(acc.lo), pt(acc.hi)))
}

/// The axis-aligned box of one face, `(min, max)`: [`bbox`]'s rule on the face's edges and, when it is not
/// planar, its surface samples inside its loops (spec E3-09 v2, row `step-faces`, for the extent a face match
/// derives its direction tolerance from).
///
/// # Errors
/// `Failed` when a curve or surface cannot be evaluated, or the face has no edge and is planar.
pub fn face_bbox(brep: &Brep, face: FaceId) -> Result<(Point3, Point3), Error> {
    let f = brep.face(face);
    let edges: BTreeSet<EdgeId> = f
        .loops
        .iter()
        .flat_map(|l| brep.loop_(*l).trims.iter())
        .filter_map(|t| brep.trim(*t).edge)
        .collect();
    let mut acc = Acc::default();
    for e in edges {
        edge_points(brep, e, &mut acc)?;
    }
    face_points(brep, f, &mut acc)?;
    if acc.lo[0] > acc.hi[0] {
        return Err(Error::Failed {
            what: "brep bbox",
            detail: format!(
                "face {} has no edge or curved surface to bound",
                face.index()
            ),
        });
    }
    let pt = |a: [f64; 3]| Point3 {
        x: Length::new(a[0]),
        y: Length::new(a[1]),
        z: Length::new(a[2]),
    };
    Ok((pt(acc.lo), pt(acc.hi)))
}

/// Whether `point` is on the face (spec E3-05, "point_on_face").
///
/// The point is inverted onto the surface by `Surface::invert` from the nearest sample of the knot grid
/// (16 points per span in each direction); it is on the face when that surface point is within the face
/// tolerance (the largest `Edge.tolerance` on the face's loops, `BREP_DEFAULT` for a face with no edge) and
/// its `(u, v)` is inside the loops (the winding test of [`bbox`]; a point on a loop is inside). At a pole
/// inversion fails; the start then answers if it is itself within the tolerance.
///
/// # Errors
/// `Failed` when a curve or surface cannot be evaluated, or inversion does not converge and no grid sample
/// is inside the loops.
pub fn point_on_face(brep: &Brep, face: FaceId, point: Point3) -> Result<bool, Error> {
    let f = brep.face(face);
    let fail = |detail: String| Error::Failed {
        what: "brep point_on_face",
        detail,
    };
    let surface = brep.surface(f.surface);
    let region = Region::new(brep, f, "brep point_on_face")?;
    let tol = f
        .loops
        .iter()
        .flat_map(|l| brep.loop_(*l).trims.iter())
        .filter_map(|t| brep.trim(*t).edge)
        .map(|e| brep.edge(e).tolerance.length().value())
        .reduce(f64::max)
        .unwrap_or(BREP_DEFAULT.length().value());
    let ((u0, u1), (v0, v1)) = surface.domains();
    let (su, sv) = surface.spans();
    let target = xyz(point);
    let dist = |q: [f64; 3]| dist3(q, target);
    let at = |u: f64, v: f64| {
        surface
            .evaluate(Param::new(u), Param::new(v))
            .map(xyz)
            .map_err(|e| fail(format!("surface: {e}")))
    };
    let (gu, gv) = (grid(&su, u0, u1), grid(&sv, v0, v1));
    let mut start = ([gu[0], gv[0]], f64::INFINITY);
    let mut any_inside = false;
    for &u in &gu {
        for &v in &gv {
            let d = dist(at(u, v)?);
            if d < start.1 {
                start = ([u, v], d);
            }
        }
    }
    let uv = match surface.invert(point, (Param::new(start.0[0]), Param::new(start.0[1]))) {
        Ok((u, v)) => [u.value(), v.value()],
        Err(e) => {
            if start.1 <= tol {
                return Ok(region.contains(start.0));
            }
            for &u in &gu {
                for &v in &gv {
                    any_inside |= region.contains([u, v]);
                }
            }
            return if any_inside {
                Ok(false)
            } else {
                Err(fail(format!("inversion: {e}")))
            };
        }
    };
    Ok(dist(at(uv[0], uv[1])?) <= tol && region.contains(uv))
}

/// The nearest point of a face to a query point (spec E3-05, "closest_point").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClosestPoint {
    /// The point: the surface at `uv`.
    pub point: Point3,
    /// Its surface parameters. On an edge, the trim's `(u, v)` at the edge parameter, moved by whole periods
    /// into the surface domain in each closed direction.
    pub uv: (Param, Param),
    /// Distance from the query point to `point`.
    pub distance: Length,
    /// The edge and its curve parameter when the point is on a loop.
    pub on_edge: Option<(EdgeId, Param)>,
}

/// What [`closest_point`] reads of a face whatever the query point: its loop polygons, and its knot-grid
/// samples (16 per span), each with its surface point and whether it is inside the loops.
#[derive(Clone)]
pub(crate) struct Sweep {
    region: Region,
    samples: Vec<([f64; 2], [f64; 3], bool)>,
    /// Each loop edge's [`edge_samples`], in loop and trim order; `Err` is the failure's detail, raised where
    /// the query reaches the edge, as when it sampled the edge itself.
    edges: Vec<Result<EdgeSamples, String>>,
}

/// An edge's samples: each parameter with its curve point.
type EdgeSamples = Vec<(f64, [f64; 3])>;

impl Sweep {
    fn new(brep: &Brep, f: &Face) -> Result<Self, Error> {
        let surface = brep.surface(f.surface);
        let region = Region::new(brep, f, "brep closest_point")?;
        let ((u0, u1), (v0, v1)) = surface.domains();
        let (su, sv) = surface.spans();
        let mut samples = Vec::new();
        for &u in &grid(&su, u0, u1) {
            for &v in &grid(&sv, v0, v1) {
                let q = surface
                    .evaluate(Param::new(u), Param::new(v))
                    .map(xyz)
                    .map_err(|e| Error::Failed {
                        what: "brep closest_point",
                        detail: format!("surface: {e}"),
                    })?;
                samples.push(([u, v], q, region.contains([u, v])));
            }
        }
        let mut edges = Vec::new();
        for l in &f.loops {
            for t in &brep.loop_(*l).trims {
                if let Some(eid) = brep.trim(*t).edge {
                    let e = brep.edge(eid);
                    edges.push(edge_samples(
                        brep.curve3d(e.curve),
                        (e.domain.0.value(), e.domain.1.value()),
                    ));
                }
            }
        }
        #[cfg(test)]
        SWEEPS_BUILT.with(|n| n.set(n.get() + 1));
        Ok(Self {
            region,
            samples,
            edges,
        })
    }
}

#[cfg(test)]
thread_local! {
    /// The sweeps this thread has built, for the tests that the `Brep` keeps them.
    static SWEEPS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The edges this thread has sampled for `nearest_on_edge`.
    static EDGES_SAMPLED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A `Brep`'s [`Sweep`] per face, each built at the face's first [`closest_point`] and kept: a `Brep` starts with
/// none (`BrepBuilder` queries none while building), and changes after `build()` only by `move_vertex` and
/// `set_face_tags`, which clear it. A sweep that fails to
/// build is not kept, so each query fails as it did.
#[derive(Clone, Default)]
pub(crate) struct Sweeps(std::sync::OnceLock<Box<[std::sync::OnceLock<Sweep>]>>);

impl Sweeps {
    fn of(brep: &Brep, face: FaceId) -> Result<&Sweep, Error> {
        let all = brep.sweeps.0.get_or_init(|| {
            brep.faces
                .iter()
                .map(|_| std::sync::OnceLock::new())
                .collect()
        });
        debug_assert_eq!(
            all.len(),
            brep.faces.len(),
            "a Brep's faces changed after a query"
        );
        let slot = &all[face.index()];
        if let Some(s) = slot.get() {
            return Ok(s);
        }
        let s = Sweep::new(brep, brep.face(face))?;
        Ok(slot.get_or_init(|| s))
    }
}

/// The nearest point of the trimmed face to `point` (spec E3-05, "closest_point").
///
/// Interior candidate: the knot-grid sample (16 per span) nearest the point among those inside the loops,
/// then `Surface::invert` from it, kept when inside the loops. Boundary candidate: every edge of every loop
/// sampled at 16 per span, each of the three best local minima refined by 1D Newton on
/// `(C(t) - P) . C'(t) = 0`; its `uv` is the pcurve's, replaced by the surface's inverse of the edge point when
/// the pcurve's surface point misses it (an exported, fitted pcurve), and its `point` is the surface at that
/// `uv`, so `distance` measures to the face even for an edge off it. The nearer wins; a local minimum from the best start, not a proven global one.
///
/// # Errors
/// `Failed` when a curve or surface cannot be evaluated, or the face has no candidate at all.
pub fn closest_point(brep: &Brep, face: FaceId, point: Point3) -> Result<ClosestPoint, Error> {
    let fail = |detail: String| Error::Failed {
        what: "brep closest_point",
        detail,
    };
    let f = brep.face(face);
    let surface = brep.surface(f.surface);
    let sweep = Sweeps::of(brep, face)?;
    let region = &sweep.region;
    let target = xyz(point);
    let dist = |q: [f64; 3]| dist3(q, target);
    let pt = |q: [f64; 3]| Point3 {
        x: Length::new(q[0]),
        y: Length::new(q[1]),
        z: Length::new(q[2]),
    };
    let mut best: Option<ClosestPoint> = None;
    let mut offer = |c: ClosestPoint| {
        // An edge candidate wins a tie: an interior point clamped onto a loop is the edge's point.
        let slack = if c.on_edge.is_some() {
            INVERT_POINT.length().value()
        } else {
            0.0
        };
        if best.is_none_or(|b| c.distance.value() < b.distance.value() + slack) {
            best = Some(c);
        }
    };

    // Interior candidate.
    let ((u0, u1), (v0, v1)) = surface.domains();
    let at = |u: f64, v: f64| {
        surface
            .evaluate(Param::new(u), Param::new(v))
            .map(xyz)
            .map_err(|e| fail(format!("surface: {e}")))
    };
    let mut start: Option<([f64; 2], f64)> = None;
    for &(uv, q, inside) in &sweep.samples {
        let d = dist(q);
        if start.is_none_or(|s| d < s.1) && inside {
            start = Some((uv, d));
        }
    }
    if let Some((s, d)) = start {
        let uv = match surface.invert(point, (Param::new(s[0]), Param::new(s[1]))) {
            Ok((u, v)) => Some([u.value(), v.value()]),
            // A pole: keep the sample.
            Err(_) => None,
        };
        let (uv, q, d) = match uv {
            Some(uv) => {
                let q = at(uv[0], uv[1])?;
                (uv, q, dist(q))
            }
            None => (s, at(s[0], s[1])?, d),
        };
        if region.contains(uv) {
            offer(ClosestPoint {
                point: pt(q),
                uv: (Param::new(uv[0]), Param::new(uv[1])),
                distance: Length::new(d),
                on_edge: None,
            });
        }
    }

    // Boundary candidates.
    let mut sampled = sweep.edges.iter();
    for l in &f.loops {
        for t in &brep.loop_(*l).trims {
            let trim = brep.trim(*t);
            let Some(eid) = trim.edge else { continue };
            let e = brep.edge(eid);
            let curve = brep.curve3d(e.curve);
            let (a, z) = (e.domain.0.value(), e.domain.1.value());
            let edge = sampled.next().ok_or_else(|| {
                fail("the kept sweep has fewer edges than the face's loops".to_string())
            })?;
            let edge = edge.as_ref().map_err(|detail| fail(detail.clone()))?;
            let t = nearest_on_sampled_edge(curve, (a, z), edge, target)?;
            let cat = |t: f64| {
                curve
                    .evaluate(Param::new(t))
                    .map(xyz)
                    .map_err(|err| fail(format!("edge curve: {err}")))
            };
            let q = cat(t)?;
            // The trim's pcurve parameter at the edge parameter `t`.
            let s = (t - a) / (z - a);
            let (ta, tz) = (trim.domain.0.value(), trim.domain.1.value());
            let tp = if trim.reversed {
                tz - s * (tz - ta)
            } else {
                ta + s * (tz - ta)
            };
            let uv = brep
                .curve2d(trim.curve)
                .evaluate(Param::new(tp))
                .map_err(|err| fail(format!("pcurve: {err}")))?;
            let lo = [u0.value(), v0.value()];
            // Into the domain before any evaluation: wrapped by whole periods in a closed direction,
            // clamped in an open one (a fitted pcurve can end a hair outside it).
            let fit = |uv: [f64; 2]| {
                let w = region.wrap(uv, lo);
                [w[0].clamp(lo[0], u1.value()), w[1].clamp(lo[1], v1.value())]
            };
            let mut uv = fit([uv.x.value(), uv.y.value()]);
            // A fitted pcurve can sit off the edge's 3D point: when its surface point misses `q`, take the
            // surface's own inverse of `q` from there, kept only if it lands nearer to `q`.
            let gap = |uv: [f64; 2]| -> Result<f64, Error> {
                let r = at(uv[0], uv[1])?;
                Ok(dist3(r, q))
            };
            let miss = gap(uv)?;
            if miss > INVERT_POINT.length().value()
                && let Ok((u, v)) = surface.invert(pt(q), (Param::new(uv[0]), Param::new(uv[1])))
            {
                let inv = fit([u.value(), v.value()]);
                if gap(inv).is_ok_and(|g| g < miss) {
                    uv = inv;
                }
            }
            // The point is the surface's at `uv`, so `distance` measures to the face even when the edge
            // lies off it.
            let sq = at(uv[0], uv[1])?;
            offer(ClosestPoint {
                point: pt(sq),
                uv: (Param::new(uv[0]), Param::new(uv[1])),
                distance: Length::new(dist(sq)),
                on_edge: Some((eid, Param::new(t))),
            });
        }
    }
    best.ok_or_else(|| fail("the face has no point to measure".to_string()))
}

/// [`nearest_on_sampled_edge`] on the edge's own [`edge_samples`] (for the tests).
#[cfg(test)]
fn nearest_on_edge(curve: &Curve3D, (a, z): (f64, f64), target: [f64; 3]) -> Result<f64, Error> {
    let sampled = edge_samples(curve, (a, z)).map_err(|detail| Error::Failed {
        what: "brep closest_point",
        detail,
    })?;
    nearest_on_sampled_edge(curve, (a, z), &sampled, target)
}

/// The edge's samples for [`nearest_on_sampled_edge`], each parameter with its curve point: the knots of `(a, z)`
/// subdivided, 16 per span. `Err` is the failure's detail.
fn edge_samples(curve: &Curve3D, (a, z): (f64, f64)) -> Result<EdgeSamples, String> {
    #[cfg(test)]
    EDGES_SAMPLED.with(|n| n.set(n.get() + 1));
    subdivide(&edge_knots(&curve.spans(), a, z))
        .into_iter()
        .map(|t| {
            curve
                .evaluate(Param::new(t))
                .map(|c| (t, xyz(c)))
                .map_err(|err| format!("edge curve: {err}"))
        })
        .collect()
}

/// The edge parameter nearest `target`, from the edge's [`edge_samples`]: from each of the (at most)
/// `START_MINIMA` best local minima of the sampled distance, the sample refined by at most `NEWTON_STEPS` Newton
/// steps (the sample itself when Newton ends farther than it); the nearest result. Several starts because the
/// ends of a closed edge sample alike and Newton, clamped to the domain, cannot cross the seam from the wrong end.
fn nearest_on_sampled_edge(
    curve: &Curve3D,
    (a, z): (f64, f64),
    sampled: &[(f64, [f64; 3])],
    target: [f64; 3],
) -> Result<f64, Error> {
    let dist = |c: [f64; 3]| dist3(c, target);
    let cat = |t: f64| {
        curve
            .evaluate(Param::new(t))
            .map(xyz)
            .map_err(|err| Error::Failed {
                what: "brep closest_point",
                detail: format!("edge curve: {err}"),
            })
    };
    let samples: Vec<(f64, f64)> = sampled.iter().map(|&(t, c)| (t, dist(c))).collect();
    let mut starts: Vec<(f64, f64)> = (0..samples.len())
        .filter(|&i| {
            (i == 0 || samples[i].1 <= samples[i - 1].1)
                && (i + 1 == samples.len() || samples[i].1 <= samples[i + 1].1)
        })
        .map(|i| samples[i])
        .collect();
    starts.sort_by(|p, q| p.1.total_cmp(&q.1));
    starts.truncate(START_MINIMA);
    let mut best = (a, f64::INFINITY);
    for (sample_t, dmin) in starts {
        let mut t = sample_t;
        for _ in 0..NEWTON_STEPS {
            let Ok(d) = curve.derivatives(Param::new(t), 2) else {
                break;
            };
            let (c, d1, d2) = (cat(t)?, xyz_v(&d[1]), xyz_v(&d[2]));
            let r: Vec<f64> = (0..3).map(|k| c[k] - target[k]).collect();
            let g: f64 = (0..3).map(|k| r[k] * d1[k]).sum();
            let h: f64 = (0..3).map(|k| d1[k] * d1[k] + r[k] * d2[k]).sum();
            if h <= 0.0 {
                break;
            }
            let next = (t - g / h).clamp(a, z);
            let step = (next - t).abs();
            t = next;
            if step * d1.iter().map(|x| x * x).sum::<f64>().sqrt() <= INVERT_POINT.length().value()
            {
                break;
            }
        }
        // Newton ended farther than its sample: keep the sample.
        let mut d = dist(cat(t)?);
        if d > dmin {
            (t, d) = (sample_t, dmin);
        }
        if d < best.1 {
            best = (t, d);
        }
    }
    Ok(best.0)
}

/// The unit outward normal at `(u, v)` (spec E3-05, "face_normal"): `S_u x S_v`, negated when the face is
/// reversed.
///
/// # Errors
/// `Failed` when `(u, v)` is outside the surface domain, the surface cannot be evaluated, or at a pole or
/// apex: when `|S_u x S_v| <= INVERT_COSINE * |S_u| |S_v|` (parallel tangents) or when
/// `min(|S_u|, |S_v|) <= INVERT_COSINE * max(|S_u|, |S_v|)` (one tangent collapses, as at a sphere's pole).
pub fn face_normal(brep: &Brep, face: FaceId, u: Param, v: Param) -> Result<Vector3, Error> {
    let fail = |detail: String| Error::Failed {
        what: "brep face_normal",
        detail,
    };
    let f = brep.face(face);
    let surface = brep.surface(f.surface);
    let ((u0, u1), (v0, v1)) = surface.domains();
    if !(u >= u0 && u <= u1 && v >= v0 && v <= v1) {
        return Err(fail(format!(
            "({u:?}, {v:?}) is outside the surface domain"
        )));
    }
    let d = surface
        .partials(u, v, 1)
        .map_err(|e| fail(format!("surface: {e}")))?;
    let (a, b) = (xyz_v(&d[1]), xyz_v(&d[2]));
    let n = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let len = |x: [f64; 3]| x.iter().map(|c| c * c).sum::<f64>().sqrt();
    let l = len(n);
    let (la, lb) = (len(a), len(b));
    let c = INVERT_COSINE.ratio().value();
    if l <= c * la * lb || la.min(lb) <= c * la.max(lb) {
        return Err(fail(
            "the tangents are parallel or one vanishes (a pole or apex)".to_string(),
        ));
    }
    let sign = if f.reversed { -1.0 } else { 1.0 };
    Ok(Vector3 {
        x: Length::new(sign * n[0] / l),
        y: Length::new(sign * n[1] / l),
        z: Length::new(sign * n[2] / l),
    })
}

/// The unit tangent `C'(t) / |C'(t)|` of the edge's curve at `t`, in the direction of increasing `t` (spec
/// E3-05, "edge_tangent"). A trim's travel direction is the edge's or its reverse; the caller flips.
///
/// # Errors
/// `Failed` when `t` is outside the edge's domain, the curve cannot be evaluated, or `C'(t)` is zero.
pub fn edge_tangent(brep: &Brep, edge: EdgeId, t: Param) -> Result<Vector3, Error> {
    let fail = |detail: String| Error::Failed {
        what: "brep edge_tangent",
        detail,
    };
    let e = brep.edge(edge);
    if !(t >= e.domain.0 && t <= e.domain.1) {
        return Err(fail(format!("{t:?} is outside the edge's domain")));
    }
    let d = brep
        .curve3d(e.curve)
        .derivatives(t, 1)
        .map_err(|err| fail(format!("edge curve: {err}")))?;
    let c = xyz_v(&d[1]);
    let l = c.iter().map(|x| x * x).sum::<f64>().sqrt();
    if l == 0.0 {
        return Err(fail("the derivative is zero".to_string()));
    }
    Ok(Vector3 {
        x: Length::new(c[0] / l),
        y: Length::new(c[1] / l),
        z: Length::new(c[2] / l),
    })
}

/// The running box.
struct Acc {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Default for Acc {
    fn default() -> Self {
        Self {
            lo: [f64::INFINITY; 3],
            hi: [f64::NEG_INFINITY; 3],
        }
    }
}

impl Acc {
    fn add(&mut self, p: [f64; 3]) {
        for (c, x) in p.iter().enumerate() {
            self.lo[c] = self.lo[c].min(*x);
            self.hi[c] = self.hi[c].max(*x);
        }
    }
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

/// Euclidean distance between two points.
fn dist3(p: [f64; 3], q: [f64; 3]) -> f64 {
    (0..3).map(|c| (p[c] - q[c]).powi(2)).sum::<f64>().sqrt()
}

/// The sample parameters of one surface direction: `spans` (or the domain `a..z` when it has fewer than two
/// knots) subdivided.
fn grid(spans: &[Param], a: Param, z: Param) -> Vec<f64> {
    let mut k: Vec<f64> = spans.iter().map(|p| p.value()).collect();
    if k.len() < 2 {
        k = vec![a.value(), z.value()];
    }
    subdivide(&k)
}

/// The knots of a curve's `spans` (a 3D edge curve or a 2D pcurve) strictly inside `(a, z)`, between the
/// domain ends `a` and `z`.
fn edge_knots(spans: &[Param], a: f64, z: f64) -> Vec<f64> {
    let mut knots = vec![a];
    knots.extend(spans.iter().map(|k| k.value()).filter(|k| *k > a && *k < z));
    knots.push(z);
    knots
}

/// `SAMPLES_PER_SPAN` equal steps across each consecutive pair of `knots`, the last knot included.
fn subdivide(knots: &[f64]) -> Vec<f64> {
    let mut out = Vec::new();
    for w in knots.windows(2) {
        for i in 0..SAMPLES_PER_SPAN {
            out.push(w[0] + (w[1] - w[0]) * i as f64 / SAMPLES_PER_SPAN as f64);
        }
    }
    out.extend(knots.last());
    out
}

/// The best sample of one axis side: its coordinate and where.
#[derive(Clone, Copy)]
struct Best<const N: usize> {
    value: f64,
    at: [f64; N],
}

/// Tracks the six extreme samples (min and max of each axis).
struct Extremes<const N: usize>([Option<Best<N>>; 6]);

impl<const N: usize> Extremes<N> {
    fn new() -> Self {
        Self([None; 6])
    }
    fn offer(&mut self, p: [f64; 3], at: [f64; N]) {
        for (c, x) in p.iter().enumerate() {
            for (side, sign) in [(0, -1.0), (1, 1.0)] {
                let slot = &mut self.0[2 * c + side];
                if slot.is_none_or(|b| sign * x > sign * b.value) {
                    *slot = Some(Best { value: *x, at });
                }
            }
        }
    }
}

fn edge_points(brep: &Brep, id: EdgeId, acc: &mut Acc) -> Result<(), Error> {
    let e = brep.edge(id);
    let curve = brep.curve3d(e.curve);
    let (a, z) = (e.domain.0.value(), e.domain.1.value());
    let knots = edge_knots(&curve.spans(), a, z);
    let at = |t: f64| {
        curve
            .evaluate(Param::new(t))
            .map(xyz)
            .map_err(|err| Error::Failed {
                what: "brep bbox",
                detail: format!("edge curve: {err}"),
            })
    };
    let mut best = Extremes::<1>::new();
    for t in subdivide(&knots) {
        let p = at(t)?;
        acc.add(p);
        best.offer(p, [t]);
    }
    for (slot, b) in best.0.iter().enumerate() {
        let (c, b) = (slot / 2, b.expect("an edge has samples"));
        let mut t = b.at[0];
        for _ in 0..NEWTON_STEPS {
            let Ok(d) = curve.derivatives(Param::new(t), 2) else {
                break;
            };
            let (g, h) = (xyz_v(&d[1])[c], xyz_v(&d[2])[c]);
            if h == 0.0 {
                break;
            }
            let next = t - g / h;
            if !(next >= a && next <= z) {
                break;
            }
            let (before, after) = (at(t)?, at(next)?);
            t = next;
            acc.add(after);
            if (after[c] - before[c]).abs() <= INVERT_POINT.length().value() {
                break;
            }
        }
    }
    Ok(())
}

/// One loop's pcurve polygon and its uv box.
#[derive(Clone)]
struct Polygon {
    points: Vec<[f64; 2]>,
    lo: [f64; 2],
    hi: [f64; 2],
}

/// A face's loops and the periods of its closed surface directions.
#[derive(Clone)]
struct Region {
    polygons: Vec<Polygon>,
    period: [Option<f64>; 2],
}

impl Region {
    /// `uv` moved by whole periods into the surface domain, in each closed direction.
    fn wrap(&self, uv: [f64; 2], lo: [f64; 2]) -> [f64; 2] {
        wrap_f64(self.period, uv, lo)
    }

    fn new(brep: &Brep, f: &Face, what: &'static str) -> Result<Self, Error> {
        let period = periods_f64(brep, f, what)?;
        let mut rings = Vec::new();
        let mut turning = Vec::new();
        for l in &f.loops {
            let mut points = Vec::new();
            for t in &brep.loop_(*l).trims {
                let t = brep.trim(*t);
                let c = brep.curve2d(t.curve);
                let (a, z) = (t.domain.0.value(), t.domain.1.value());
                for u in subdivide(&edge_knots(&c.spans(), a, z)) {
                    let q = c.evaluate(Param::new(u)).map_err(|e| Error::Failed {
                        what,
                        detail: format!("pcurve: {e}"),
                    })?;
                    points.push([q.x.value(), q.y.value()]);
                }
            }
            // The ends of a loop that doesn't turn come from two pcurve ends and can differ in their last digits;
            // `winding` counts no segment there unless the polygon is closed. A turning loop stays open: its
            // ends are a period apart, and an unpaired one must get no chord across the face.
            let turned = turns(brep, *l)?;
            if turned == [0, 0]
                && let Some(&first) = points.first()
                && points.last() != Some(&first)
            {
                points.push(first);
            }
            rings.push(points);
            turning.push(turned);
        }
        // Two loops that turn once in one direction, opposite ways, are one closed polygon: the first, then
        // the second moved by whole periods to start where the first ends. The two joining segments are a
        // period apart and run opposite ways, so `contains`' tiling by periods cancels them.
        for k in 0..2 {
            let find = |n: i32| turning.iter().position(|t| t[k] == n && t[1 - k] == 0);
            let (Some(a), Some(b), Some(w)) = (find(1), find(-1), period[k]) else {
                continue;
            };
            let end = rings[a].last().expect("a loop has points")[k];
            let start = rings[b].first().expect("a loop has points")[k];
            let shift = ((end - start) / w).round() * w;
            let joined: Vec<[f64; 2]> = rings[b]
                .iter()
                .map(|q| {
                    let mut q = *q;
                    q[k] += shift;
                    q
                })
                .collect();
            let first = rings[a][0];
            rings[a].extend(joined);
            rings[a].push(first);
            rings.remove(b);
            break;
        }
        let polygons = rings
            .into_iter()
            .map(|points| {
                let mut lo = [f64::INFINITY; 2];
                let mut hi = [f64::NEG_INFINITY; 2];
                for q in &points {
                    for k in 0..2 {
                        lo[k] = lo[k].min(q[k]);
                        hi[k] = hi[k].max(q[k]);
                    }
                }
                Polygon { points, lo, hi }
            })
            .collect();
        Ok(Self { polygons, period })
    }

    /// Whether `(u, v)` has a non-zero winding number over the loops, each loop at every whole period
    /// its uv box reaches; a point on a polygon counts inside.
    fn contains(&self, uv: [f64; 2]) -> bool {
        let shifts = |k: usize, p: &Polygon| -> Vec<f64> {
            match self.period[k] {
                None => vec![0.0],
                Some(w) => {
                    let first = ((p.lo[k] - uv[k]) / w).ceil() as i64;
                    let last = ((p.hi[k] - uv[k]) / w).floor() as i64;
                    (first..=last).map(|n| n as f64 * w).collect()
                }
            }
        };
        let mut w = 0;
        for p in &self.polygons {
            for du in shifts(0, p) {
                for dv in shifts(1, p) {
                    let q = [uv[0] + du, uv[1] + dv];
                    if q[0] < p.lo[0] || q[0] > p.hi[0] || q[1] < p.lo[1] || q[1] > p.hi[1] {
                        continue;
                    }
                    match winding(&p.points, q) {
                        None => return true,
                        Some(n) => w += n,
                    }
                }
            }
        }
        w != 0
    }
}

/// `uv` moved by whole periods into the domain that starts at `lo`, in each direction with a period;
/// the other direction is returned as given. `period` is `surface_periods`' answer.
pub fn wrap_period(period: [Option<Param>; 2], uv: [Param; 2], lo: [Param; 2]) -> [Param; 2] {
    let w = wrap_f64(
        period.map(|p| p.map(Param::value)),
        uv.map(Param::value),
        lo.map(Param::value),
    );
    w.map(Param::new)
}

fn wrap_f64(period: [Option<f64>; 2], uv: [f64; 2], lo: [f64; 2]) -> [f64; 2] {
    let mut out = uv;
    for k in 0..2 {
        if let Some(p) = period[k] {
            out[k] = lo[k] + (uv[k] - lo[k]).rem_euclid(p);
        }
    }
    out
}

/// The period (the domain's length) of each surface direction in which the surface closes on itself,
/// else `None`. `what` names the caller in the error.
pub fn surface_periods(
    brep: &Brep,
    f: &Face,
    what: &'static str,
) -> Result<[Option<Param>; 2], Error> {
    Ok(periods_f64(brep, f, what)?.map(|p| p.map(Param::new)))
}

/// The whole periods the pcurves of loop `lp` travel in `u` and in `v`, as the telescoped sum: each trim's travel
/// and each joint's gap add to zero round the loop, so the loop's travel is minus the whole periods the joints
/// hold, `-sum(round(gap / period))` over every joint, the closing one included; 0 in a direction the surface
/// does not close. Exact by construction: the only `Failed` is a pcurve the surface cannot evaluate.
pub fn turns(brep: &Brep, lp: LoopId) -> Result<[i32; 2], Error> {
    let fail = |detail: String| Error::Failed {
        what: "brep turns",
        detail,
    };
    let l = brep.loop_(lp);
    let period = periods_f64(brep, brep.face(l.face), "brep turns")?;
    let ends = l
        .trims
        .iter()
        .map(|id| {
            let t = brep.trim(*id);
            let c = brep.curve2d(t.curve);
            let at = |s: Param| {
                c.evaluate(s)
                    .map(|q| [q.x.value(), q.y.value()])
                    .map_err(|e| fail(format!("pcurve: {e}")))
            };
            Ok((at(t.domain.0)?, at(t.domain.1)?))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let mut out = [0; 2];
    for k in 0..2 {
        let Some(p) = period[k] else { continue };
        let mut n = 0.0;
        for (i, (_, z)) in ends.iter().enumerate() {
            let next = &ends[(i + 1) % ends.len()].0;
            n -= ((next[k] - z[k]) / p).round();
        }
        out[k] = n as i32;
    }
    Ok(out)
}

fn periods_f64(brep: &Brep, f: &Face, what: &'static str) -> Result<[Option<f64>; 2], Error> {
    let s = brep.surface(f.surface);
    let ((u0, u1), (v0, v1)) = s.domains();
    let at = |u: f64, v: f64| {
        s.evaluate(Param::new(u), Param::new(v))
            .map(xyz)
            .map_err(|e| Error::Failed {
                what,
                detail: format!("surface: {e}"),
            })
    };
    let tol = COINCIDENT.length().value();
    let closed = |a: [f64; 3], b: [f64; 3]| (0..3).all(|c| (a[c] - b[c]).abs() <= tol);
    let (u0, u1, v0, v1) = (u0.value(), u1.value(), v0.value(), v1.value());
    let mut closed_u = true;
    let mut closed_v = true;
    for k in 0..=4 {
        let t = k as f64 / 4.0;
        closed_u &= closed(at(u0, v0 + (v1 - v0) * t)?, at(u1, v0 + (v1 - v0) * t)?);
        closed_v &= closed(at(u0 + (u1 - u0) * t, v0)?, at(u0 + (u1 - u0) * t, v1)?);
    }
    Ok([closed_u.then_some(u1 - u0), closed_v.then_some(v1 - v0)])
}

fn face_points(brep: &Brep, f: &Face, acc: &mut Acc) -> Result<(), Error> {
    let surface = brep.surface(f.surface);
    if surface.degrees() == (1, 1) && !surface.is_rational() {
        return Ok(());
    }
    let region = Region::new(brep, f, "brep bbox")?;
    let ((u0, u1), (v0, v1)) = surface.domains();
    let (su, sv) = surface.spans();
    let mut best = Extremes::<2>::new();
    for u in grid(&su, u0, u1) {
        for v in grid(&sv, v0, v1) {
            if !region.contains([u, v]) {
                continue;
            }
            let p = surface
                .evaluate(Param::new(u), Param::new(v))
                .map(xyz)
                .map_err(|e| Error::Failed {
                    what: "brep bbox",
                    detail: format!("surface: {e}"),
                })?;
            acc.add(p);
            best.offer(p, [u, v]);
        }
    }
    let dom = [(u0.value(), u1.value()), (v0.value(), v1.value())];
    for (slot, b) in best.0.iter().enumerate() {
        let Some(b) = b else { continue };
        let c = slot / 2;
        let mut uv = b.at;
        for _ in 0..NEWTON_STEPS {
            let Ok(d) = surface.partials(Param::new(uv[0]), Param::new(uv[1]), 2) else {
                break;
            };
            let comp = |v: &rumi_core::units::Vector3| xyz_v(v)[c];
            let (gu, gv) = (comp(&d[1]), comp(&d[2]));
            let (huu, huv, hvv) = (comp(&d[3]), comp(&d[4]), comp(&d[5]));
            let det = huu * hvv - huv * huv;
            if det == 0.0 {
                break;
            }
            let next = [
                uv[0] - (hvv * gu - huv * gv) / det,
                uv[1] - (huu * gv - huv * gu) / det,
            ];
            let inside = (0..2).all(|k| next[k] >= dom[k].0 && next[k] <= dom[k].1);
            if !inside || !region.contains(next) {
                break;
            }
            let at = |q: [f64; 2]| {
                surface
                    .evaluate(Param::new(q[0]), Param::new(q[1]))
                    .map(xyz)
                    .map_err(|e| Error::Failed {
                        what: "brep bbox",
                        detail: format!("surface: {e}"),
                    })
            };
            let (before, after) = (at(uv)?, at(next)?);
            uv = next;
            acc.add(after);
            if (after[c] - before[c]).abs() <= INVERT_POINT.length().value() {
                break;
            }
        }
    }
    Ok(())
}

fn xyz_v(v: &rumi_core::units::Vector3) -> [f64; 3] {
    [v.x.value(), v.y.value(), v.z.value()]
}

/// The winding number of the closed polygon about `p`; `None` when `p` is on a segment.
fn winding(poly: &[[f64; 2]], p: [f64; 2]) -> Option<i32> {
    let lift = |q: [f64; 2], z: f64| Point3 {
        x: Length::new(q[0]),
        y: Length::new(q[1]),
        z: Length::new(z),
    };
    // Counter-clockwise a, b, p is positive: p above the plane of a, b, p lifted.
    let side =
        |a: [f64; 2], b: [f64; 2]| orient3d(lift(a, 0.0), lift(b, 0.0), lift(p, 0.0), lift(p, 1.0));
    let mut w = 0;
    for s in poly.windows(2) {
        let (a, b) = (s[0], s[1]);
        let o = side(a, b);
        if o == Orientation::Zero
            && p[0] >= a[0].min(b[0])
            && p[0] <= a[0].max(b[0])
            && p[1] >= a[1].min(b[1])
            && p[1] <= a[1].max(b[1])
        {
            return None;
        }
        if a[1] <= p[1] {
            if b[1] > p[1] && o == Orientation::Positive {
                w += 1;
            }
        } else if b[1] <= p[1] && o == Orientation::Negative {
            w -= 1;
        }
    }
    Some(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BrepBuilder, LoopKind, NoChecker, TrimInput, TrimKind};
    use rumi_core::tolerance::{DistTol, ORACLE_BBOX};
    use rumi_core::units::{Length, Param, Point2, Vector3};
    use rumi_nurbs::{
        Curve2D, Curve3D, Frame, Surface, circle_arc_3d, cylinder_patch, sphere_patch,
    };
    use std::f64::consts::{FRAC_PI_2, PI, TAU};

    // oracle: closed-form the interior knots of [0, 0.25, 0.5, 1] over (0.1, 0.9) are 0.25 and 0.5, ends kept
    #[test]
    fn edge_knots_keeps_ends_and_drops_outside_knots() {
        let spans: Vec<Param> = [0.0, 0.25, 0.5, 1.0].map(Param::new).to_vec();
        assert_eq!(edge_knots(&spans, 0.1, 0.9), vec![0.1, 0.25, 0.5, 0.9]);
        let at_ends: Vec<Param> = [0.1, 0.5, 0.9].map(Param::new).to_vec();
        assert_eq!(edge_knots(&at_ends, 0.1, 0.9), vec![0.1, 0.5, 0.9]);
    }

    fn pt3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    fn dir(x: f64, y: f64, z: f64) -> Vector3 {
        Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A one-face whole sphere about the origin whose frame X axis is turned `angle` about Z, so the seam
    /// meridian is at `angle`. Every pcurve is shifted by `u_shift` in `u` (a whole period, or none).
    fn whole_sphere(radius: f64, angle: f64, u_shift: f64) -> (Brep, SolidId) {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let (c, s) = (angle.cos(), angle.sin());
        let frame = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: dir(c, s, 0.),
            z_axis: dir(0., 0., 1.),
        };
        let surf = b.add_surface(
            sphere_patch(
                &frame,
                Length::new(radius),
                (p(0.), p(TAU)),
                (p(-FRAC_PI_2), p(FRAC_PI_2)),
            )
            .unwrap(),
        );
        // The seam meridian from the north pole through the frame's X axis to the south pole: its plane's
        // normal is Z x X.
        let meridian = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: dir(0., 0., 1.),
            z_axis: dir(-s, c, 0.),
        };
        let c3 =
            b.add_curve3d(circle_arc_3d(&meridian, Length::new(radius), p(0.), p(PI)).unwrap());
        let north = b.add_vertex(pt3(0., 0., radius));
        let south = b.add_vertex(pt3(0., 0., -radius));
        let seam = b.add_edge(c3, (p(0.), p(PI)), [north, south]);
        let seg = |b: &mut BrepBuilder, a: [f64; 2], z: [f64; 2]| {
            let q = |v: [f64; 2]| Point2 {
                x: Length::new(v[0] + u_shift),
                y: Length::new(v[1]),
            };
            b.add_curve2d(
                Curve2D::new(1, [0., 0., 1., 1.].map(p).to_vec(), vec![q(a), q(z)], None).unwrap(),
            )
        };
        let trim = |edge, vertices, reversed, kind, curve| TrimInput {
            edge,
            vertices,
            reversed,
            kind,
            curve,
            domain: (p(0.), p(1.)),
        };
        let (h, t) = (FRAC_PI_2, TAU);
        let bottom = seg(&mut b, [0., -h], [t, -h]);
        let right = seg(&mut b, [t, -h], [t, h]);
        let top = seg(&mut b, [t, h], [0., h]);
        let left = seg(&mut b, [0., h], [0., -h]);
        let trims = vec![
            b.add_trim(trim(
                None,
                [south, south],
                false,
                Some(TrimKind::Singular),
                bottom,
            )),
            b.add_trim(trim(Some(seam), [south, north], true, None, right)),
            b.add_trim(trim(
                None,
                [north, north],
                false,
                Some(TrimKind::Singular),
                top,
            )),
            b.add_trim(trim(Some(seam), [north, south], false, None, left)),
        ];
        let l = b.add_loop(LoopKind::Outer, trims);
        let f = b.add_face(surf, false, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        let solid = b.add_solid(vec![sh]);
        (b.build().unwrap(), solid)
    }

    /// A one-face cylinder of radius 10 whose only loop is the bottom rim, its pcurve a line in `u` from 0 to
    /// `travel` at height 0 (a whole period is a rim; a fraction is a partial arc, which does not turn).
    fn rim_loop(travel: f64) -> (Brep, crate::LoopId) {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let frame = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let surf = b.add_surface(
            cylinder_patch(
                &frame,
                Length::new(10.),
                (p(0.), p(TAU)),
                (Length::new(0.), Length::new(5.)),
            )
            .unwrap(),
        );
        let c3 =
            b.add_curve3d(circle_arc_3d(&frame, Length::new(10.), p(0.), p(travel.abs())).unwrap());
        let v = b.add_vertex(pt3(10., 0., 0.));
        let end = if travel.abs() < TAU {
            b.add_vertex(pt3(10. * travel.abs().cos(), 10. * travel.abs().sin(), 0.))
        } else {
            v
        };
        let e = b.add_edge(c3, (p(0.), p(travel.abs())), [v, end]);
        let q = |x: f64| Point2 {
            x: Length::new(x),
            y: Length::new(0.),
        };
        let c2 = b.add_curve2d(
            Curve2D::new(
                1,
                [0., 0., 1., 1.].map(p).to_vec(),
                vec![q(0.), q(travel)],
                None,
            )
            .unwrap(),
        );
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: if travel < 0. { [end, v] } else { [v, end] },
            reversed: travel < 0.,
            kind: None,
            curve: c2,
            domain: (p(0.), p(1.)),
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        let f = b.add_face(surf, false, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        let brep = b
            .build()
            .unwrap_or_else(|e| panic!("travel {travel}: {e:?}"));
        let lp = brep.shells()[0]
            .faces
            .iter()
            .map(|f| brep.face(*f).loops[0])
            .next()
            .unwrap();
        (brep, lp)
    }

    /// The bottom rim of a radius 10 cylinder as two half arcs, the second's pcurve one period back (`u` from
    /// pi - 2 pi to 2 pi - 2 pi): its joint with the first is a gap of -2 pi.
    fn two_arc_rim() -> (Brep, crate::LoopId) {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let frame = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let surf = b.add_surface(
            cylinder_patch(
                &frame,
                Length::new(10.),
                (p(0.), p(TAU)),
                (Length::new(0.), Length::new(5.)),
            )
            .unwrap(),
        );
        let c3 = b.add_curve3d(circle_arc_3d(&frame, Length::new(10.), p(0.), p(TAU)).unwrap());
        let v0 = b.add_vertex(pt3(10., 0., 0.));
        let v1 = b.add_vertex(pt3(-10., 0., 0.));
        let e0 = b.add_edge(c3, (p(0.), p(PI)), [v0, v1]);
        let e1 = b.add_edge(c3, (p(PI), p(TAU)), [v1, v0]);
        let line = |b: &mut BrepBuilder, a: f64, z: f64| {
            let q = |x: f64| Point2 {
                x: Length::new(x),
                y: Length::new(0.),
            };
            b.add_curve2d(
                Curve2D::new(1, [0., 0., 1., 1.].map(p).to_vec(), vec![q(a), q(z)], None).unwrap(),
            )
        };
        let (c0, c1) = (line(&mut b, 0., PI), line(&mut b, PI - TAU, 0.));
        let trim = |edge, vertices, curve| TrimInput {
            edge: Some(edge),
            vertices,
            reversed: false,
            kind: None,
            curve,
            domain: (p(0.), p(1.)),
        };
        let t0 = b.add_trim(trim(e0, [v0, v1], c0));
        let t1 = b.add_trim(trim(e1, [v1, v0], c1));
        let l = b.add_loop(LoopKind::Outer, vec![t0, t1]);
        let f = b.add_face(surf, false, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        let brep = b.build().unwrap();
        let lp = brep.faces()[0].loops[0];
        (brep, lp)
    }

    #[test]
    fn turns_counts_whole_periods() {
        // oracle: closed-form a rim pcurve from u = 0 to u = 2 pi travels one period of the cylinder's u
        // (period 2 pi), one the other way travels minus one, a quarter arc and the sphere's loop (+2 pi, -2 pi) none, and a rim in two
        // arcs, the second a period back, one
        let (b, l) = rim_loop(TAU);
        assert_eq!(turns(&b, l).unwrap(), [1, 0]);
        let (b, l) = rim_loop(-TAU);
        assert_eq!(turns(&b, l).unwrap(), [-1, 0]);
        let (b, l) = rim_loop(TAU / 4.0);
        assert_eq!(turns(&b, l).unwrap(), [0, 0]);
        let (b, l) = two_arc_rim();
        assert_eq!(turns(&b, l).unwrap(), [1, 0]);
        let (b, _) = whole_sphere(10.0, 0.3, 0.0);
        let l = b.faces()[0].loops[0];
        assert_eq!(turns(&b, l).unwrap(), [0, 0]);
    }

    #[test]
    fn turns_is_minus_the_whole_periods_the_joints_hold() {
        // oracle: closed-form a loop's pcurve travel and its joint gaps sum to zero round the loop, so the turns are minus
        // the joints' whole periods: a rim in two arcs whose second starts a period back has that period at the
        // mid-loop joint (+1), a rim of one period back has it at the closing joint (-1), an arc of no jump none
        let (b, l) = two_arc_rim();
        assert_eq!(turns(&b, l).unwrap(), [1, 0]);
        let (b, l) = rim_loop(-TAU);
        assert_eq!(turns(&b, l).unwrap(), [-1, 0]);
        let (b, l) = rim_loop(TAU / 3.0);
        assert_eq!(turns(&b, l).unwrap(), [0, 0]);
    }

    /// A face on `surf` (closed in `u` over `[0, 2 pi]`) with no seam edge: rim `bottom` at `v = lo` turning
    /// `+1` from `u = 0` and rim `top` at `v = hi` turning `-1` from `u = pi/2 + 2 pi` (so the rims start at
    /// different `u`); with `hole`, a clockwise rectangle over `u` in `[-pi/2, pi/2]` (across the closing
    /// line) and `v` in `[hole.0, hole.1]`.
    fn seam_free_band(surf: Surface, (lo, hi): (f64, f64), hole: Option<(f64, f64)>) -> Brep {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let sid = b.add_surface(surf.clone());
        let at = |u: f64, v: f64| surf.evaluate(p(u.rem_euclid(TAU)), p(v)).unwrap();
        // An arc of the circle of constant `v`, from `u = from` over `sweep`.
        let arc = |b: &mut BrepBuilder, from: f64, sweep: f64, v: f64, up: bool| {
            let c = at(0., v);
            let radius = c.x.value().hypot(c.y.value());
            let frame = Frame {
                origin: pt3(0., 0., c.z.value()),
                x_axis: dir(from.cos(), from.sin(), 0.),
                z_axis: dir(0., 0., if up { 1. } else { -1. }),
            };
            b.add_curve3d(circle_arc_3d(&frame, Length::new(radius), p(0.), p(sweep)).unwrap())
        };
        let line2 = |b: &mut BrepBuilder, a: [f64; 2], z: [f64; 2]| {
            let q = |v: [f64; 2]| Point2 {
                x: Length::new(v[0]),
                y: Length::new(v[1]),
            };
            b.add_curve2d(
                Curve2D::new(1, [0., 0., 1., 1.].map(p).to_vec(), vec![q(a), q(z)], None).unwrap(),
            )
        };
        let trim = |edge, vertices, reversed, curve| TrimInput {
            edge: Some(edge),
            vertices,
            reversed,
            kind: None,
            curve,
            domain: (p(0.), p(1.)),
        };
        let mut loops = Vec::new();
        for (i, (u, v)) in [(0.0, lo), (FRAC_PI_2 + TAU, hi)].into_iter().enumerate() {
            let down = i == 1;
            let c3 = arc(&mut b, u, TAU, v, true);
            let vx = b.add_vertex(at(u, v));
            let e = b.add_edge(c3, (p(0.), p(TAU)), [vx, vx]);
            let c2 = if down {
                line2(&mut b, [u, v], [u - TAU, v])
            } else {
                line2(&mut b, [u, v], [u + TAU, v])
            };
            let t = b.add_trim(trim(e, [vx, vx], down, c2));
            loops.push(b.add_loop(
                if down {
                    LoopKind::Inner
                } else {
                    LoopKind::Outer
                },
                vec![t],
            ));
        }
        if let Some((v0, v1)) = hole {
            // Over `u` in `[-pi/2, pi/2]`, in quarter arcs so each edge's parameter is its surface's.
            let q = FRAC_PI_2;
            let mut trims = Vec::new();
            let mut piece = |b: &mut BrepBuilder, from: [f64; 2], to: [f64; 2], reversed: bool| {
                let (lo, hi) = if reversed { (to, from) } else { (from, to) };
                let c3 = if lo[1] == hi[1] {
                    arc(b, lo[0], q, lo[1], true)
                } else {
                    let (p0, p1) = (at(lo[0], lo[1]), at(hi[0], hi[1]));
                    b.add_curve3d(
                        Curve3D::new(1, [0., 0., 1., 1.].map(p).to_vec(), vec![p0, p1], None)
                            .unwrap(),
                    )
                };
                let dom = if lo[1] == hi[1] {
                    (p(0.), p(q))
                } else {
                    (p(0.), p(1.))
                };
                let vs = [
                    b.add_vertex(at(lo[0], lo[1])),
                    b.add_vertex(at(hi[0], hi[1])),
                ];
                let e = b.add_edge(c3, dom, vs);
                let c2 = line2(b, from, to);
                let vertices = if reversed { [vs[1], vs[0]] } else { vs };
                trims.push(b.add_trim(trim(e, vertices, reversed, c2)));
            };
            piece(&mut b, [-q, v0], [-q, v1], false);
            piece(&mut b, [-q, v1], [0., v1], false);
            piece(&mut b, [0., v1], [q, v1], false);
            piece(&mut b, [q, v1], [q, v0], true);
            piece(&mut b, [q, v0], [0., v0], true);
            piece(&mut b, [0., v0], [-q, v0], true);
            loops.push(b.add_loop(LoopKind::Inner, trims));
        }
        let f = b.add_face(sid, false, loops, None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        b.build().unwrap()
    }

    fn polar(r: f64, angle: f64, z: f64) -> Point3 {
        pt3(r * angle.cos(), r * angle.sin(), z)
    }

    fn cylinder_band(hole: Option<(f64, f64)>) -> Brep {
        let frame = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let surf = cylinder_patch(
            &frame,
            Length::new(10.),
            (Param::new(0.), Param::new(TAU)),
            (Length::new(0.), Length::new(12.)),
        )
        .unwrap();
        seam_free_band(surf, (0., 12.), hole)
    }

    #[test]
    fn seam_free_cylinder_answers() {
        // oracle: closed-form a point of the cylinder of radius 10 between its two rims, at any angle, is on
        // the face the rims bound
        let b = cylinder_band(None);
        let id = b.shells()[0].faces[0];
        for angle in [0.1, 1.0, 3.0, 5.0, 6.2] {
            assert!(
                point_on_face(&b, id, polar(10., angle, 6.0)).unwrap(),
                "{angle}"
            );
        }
    }

    #[test]
    fn seam_free_cylinder_closest_point_and_bbox() {
        // oracle: closed-form the nearest point of the cylinder of radius 10 over z in 0..12 to (r, a, z) with
        // z in range is (10, a, z) at r - 10; above the top rim it is the rim point (10, a, 12) at
        // hypot(r - 10, z - 12); the box is [-10, 10] in x and y and [0, 12] in z
        let b = cylinder_band(None);
        let id = b.shells()[0].faces[0];
        let tol = ORACLE_BBOX.length().value();
        for (angle, z, want_z) in [(0.0, 6.0, 6.0), (0.0, 13.0, 12.0), (3.0, 13.0, 12.0)] {
            let c = closest_point(&b, id, polar(15., angle, z)).unwrap();
            let want = polar(10., angle, want_z);
            for (g, w) in [
                (c.point.x, want.x),
                (c.point.y, want.y),
                (c.point.z, want.z),
            ] {
                assert!((g.value() - w.value()).abs() <= tol, "{angle} {z}: {c:?}");
            }
            let d = 5.0_f64.hypot(z - want_z);
            assert!((c.distance.value() - d).abs() <= tol, "{angle} {z}: {c:?}");
        }
        let (lo, hi) = bbox(&b, b.solid_ids().next().unwrap()).unwrap();
        for (g, w) in [
            (lo.x, -10.),
            (lo.y, -10.),
            (lo.z, 0.),
            (hi.x, 10.),
            (hi.y, 10.),
            (hi.z, 12.),
        ] {
            assert!((g.value() - w).abs() <= tol, "box {lo:?} {hi:?}");
        }
    }

    #[test]
    fn seam_free_cylinder_closing_line_and_past_a_rim() {
        // oracle: closed-form a point of the cylinder of radius 10 at angle 0 (the closing line), or at 2 pi,
        // is on the face over z in 0..12; one above the top rim or below the bottom rim is not
        let b = cylinder_band(None);
        let id = b.shells()[0].faces[0];
        for angle in [0.0, TAU] {
            assert!(
                point_on_face(&b, id, polar(10., angle, 6.0)).unwrap(),
                "{angle}"
            );
            for z in [13.0, -1.0] {
                assert!(
                    !point_on_face(&b, id, polar(10., angle, z)).unwrap(),
                    "{angle} {z}"
                );
            }
        }
    }

    #[test]
    fn seam_free_sphere_answers() {
        // oracle: closed-form a point of the sphere of radius 10 between the latitudes +-0.5 is on the face
        // the two rims bound, and one above the top rim is not
        let frame = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let surf = sphere_patch(
            &frame,
            Length::new(10.),
            (Param::new(0.), Param::new(TAU)),
            (Param::new(-FRAC_PI_2), Param::new(FRAC_PI_2)),
        )
        .unwrap();
        let b = seam_free_band(surf, (-0.5, 0.5), None);
        let id = b.shells()[0].faces[0];
        for angle in [0.1, 3.0, 6.2] {
            let on = |lat: f64| polar(10. * lat.cos(), angle, 10. * lat.sin());
            assert!(point_on_face(&b, id, on(0.2)).unwrap(), "{angle}");
            assert!(!point_on_face(&b, id, on(1.0)).unwrap(), "{angle}");
        }
    }

    /// The sphere band over `v` in `[-0.5, 0.5]` and the latitude of its rims. The patch's `v` is a rational
    /// parameter, not the latitude angle, so the rims lie at the latitude of the surface point there.
    fn sphere_band() -> (Brep, f64) {
        let frame = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let surf = sphere_patch(
            &frame,
            Length::new(10.),
            (Param::new(0.), Param::new(TAU)),
            (Param::new(-FRAC_PI_2), Param::new(FRAC_PI_2)),
        )
        .unwrap();
        let top = surf.evaluate(Param::new(0.), Param::new(0.5)).unwrap();
        let rim = top.z.value().atan2(top.x.value());
        (seam_free_band(surf, (-0.5, 0.5), None), rim)
    }

    #[test]
    fn seam_free_sphere_closest_point_and_bbox() {
        // oracle: closed-form the nearest point of the sphere of radius 10 to a point at radius 15 and latitude
        // t, t within the band's +-0.5, is the radial one at distance 5; above the top rim (t = 1.0) it is the rim
        // point at the rim latitude m, at sqrt(15^2 + 10^2 - 2 * 15 * 10 * cos(1 - m)); the box is [-10, 10] in x and y
        // (the equator is inside the band) and +-10 sin m in z
        let (b, rim) = sphere_band();
        let id = b.shells()[0].faces[0];
        let tol = ORACLE_BBOX.length().value();
        for (angle, lat, want_lat) in [
            (0.0, 0.2, 0.2),
            (3.0, 0.2, 0.2),
            (0.0, 1.0, rim),
            (3.0, 1.0, rim),
        ] {
            let q = pt3(
                15. * f64::cos(lat) * f64::cos(angle),
                15. * f64::cos(lat) * f64::sin(angle),
                15. * f64::sin(lat),
            );
            let c = closest_point(&b, id, q).unwrap();
            let want = polar(10. * f64::cos(want_lat), angle, 10. * f64::sin(want_lat));
            for (g, w) in [
                (c.point.x, want.x),
                (c.point.y, want.y),
                (c.point.z, want.z),
            ] {
                assert!((g.value() - w.value()).abs() <= tol, "{angle} {lat}: {c:?}");
            }
            let d = (225.0_f64 + 100. - 300. * f64::cos(lat - want_lat)).sqrt();
            assert!(
                (c.distance.value() - d).abs() <= tol,
                "{angle} {lat}: {c:?}"
            );
        }
        let (lo, hi) = bbox(&b, b.solid_ids().next().unwrap()).unwrap();
        let h = 10. * rim.sin();
        for (g, w) in [
            (lo.x, -10.),
            (lo.y, -10.),
            (lo.z, -h),
            (hi.x, 10.),
            (hi.y, 10.),
            (hi.z, h),
        ] {
            assert!((g.value() - w).abs() <= tol, "box {lo:?} {hi:?}");
        }
    }

    #[test]
    fn seam_free_sphere_closing_line() {
        // oracle: closed-form a point of the sphere of radius 10 at angle 0 (the closing line), or at 2 pi, is on
        // the face between the latitudes +-0.5; one at latitude 1.0 is not
        let (b, _) = sphere_band();
        let id = b.shells()[0].faces[0];
        for angle in [0.0, TAU] {
            let on = |lat: f64| polar(10. * lat.cos(), angle, 10. * lat.sin());
            assert!(point_on_face(&b, id, on(0.2)).unwrap(), "{angle}");
            assert!(point_on_face(&b, id, on(-0.2)).unwrap(), "{angle}");
            assert!(!point_on_face(&b, id, on(1.0)).unwrap(), "{angle}");
        }
    }

    #[test]
    fn a_hole_across_the_closing_line_is_outside() {
        // oracle: closed-form a hole over u in [-0.3, 0.3], z in [5, 7] of a cylinder of radius 10 holds the
        // points at angles -1.0, -0.1, 0.1 and 1.0 (across the closing line), and not those at angles 2 to 4
        // or at 0.1 off its heights
        let b = cylinder_band(Some((5., 7.)));
        let id = b.shells()[0].faces[0];
        for angle in [0.1, -0.1, 1.0, -1.0] {
            assert!(
                !point_on_face(&b, id, polar(10., angle, 6.0)).unwrap(),
                "{angle}"
            );
        }
        for (angle, z) in [(2.0, 6.0), (0.1, 4.0), (-0.1, 8.0), (3.0, 6.0), (4.0, 6.0)] {
            assert!(
                point_on_face(&b, id, polar(10., angle, z)).unwrap(),
                "{angle} {z}"
            );
        }
    }

    fn assert_box(got: (Point3, Point3), r: f64) {
        let tol = ORACLE_BBOX.length().value();
        let (lo, hi) = got;
        for (g, want) in [
            (lo.x, -r),
            (lo.y, -r),
            (lo.z, -r),
            (hi.x, r),
            (hi.y, r),
            (hi.z, r),
        ] {
            assert!((g.value() - want).abs() <= tol, "box {lo:?} {hi:?}");
        }
    }

    #[test]
    fn rotated_sphere_box_reaches_the_axes() {
        // oracle: closed-form a sphere of radius 10 about the origin spans [-10, 10] on every axis
        let (b, s) = whole_sphere(10.0, 0.3, 0.0);
        assert_box(bbox(&b, s).unwrap(), 10.0);
    }

    #[test]
    fn pcurve_beyond_the_period_is_sampled() {
        // oracle: closed-form the same sphere with every pcurve one period past the surface's domain
        let (b, s) = whole_sphere(10.0, 0.3, TAU);
        assert_box(bbox(&b, s).unwrap(), 10.0);
    }

    #[test]
    fn edge_tangent_of_a_circle_is_closed_form() {
        // closed-form: a circle of radius r about Z has tangent (-sin a, cos a, 0) at polar angle a
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let r = 7.5;
        let frame = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let (t0, t1) = (0.25, 2.0);
        let c3 = b.add_curve3d(circle_arc_3d(&frame, Length::new(r), p(t0), p(t1)).unwrap());
        let v0 = b.add_vertex(pt3(r * t0.cos(), r * t0.sin(), 0.));
        let v1 = b.add_vertex(pt3(r * t1.cos(), r * t1.sin(), 0.));
        let edge = b.add_edge(c3, (p(t0), p(t1)), [v0, v1]);
        let brep = b.build().unwrap();
        let tol = rumi_core::tolerance::NURBS_ORACLE.ratio().value();
        for t in [t0, 0.7, 1.0, 1.5, t1] {
            // The arc is a rational quadratic, so `t` is not the angle: read the angle off the point.
            let c = brep
                .curve3d(brep.edge(edge).curve)
                .derivatives(p(t), 0)
                .unwrap();
            let a = xyz_v(&c[0])[1].atan2(xyz_v(&c[0])[0]);
            let got = edge_tangent(&brep, edge, p(t)).unwrap();
            for (g, want) in [(got.x, -a.sin()), (got.y, a.cos()), (got.z, 0.0)] {
                assert!((g.value() - want).abs() <= tol, "t = {t}: {got:?}");
            }
        }
        for t in [t0 - 0.01, t1 + 0.01] {
            assert!(
                matches!(edge_tangent(&brep, edge, p(t)), Err(Error::Failed { .. })),
                "t = {t}"
            );
        }
    }

    /// A planar quad face: the square [0, 10]^2 in z = 0, its pcurves the unit square counter-clockwise.
    fn quad() -> (Brep, FaceId) {
        quad_with(false)
    }

    fn quad_with(reversed: bool) -> (Brep, FaceId) {
        quad_tol(reversed, BREP_DEFAULT)
    }

    /// The quad with every vertex and edge at tolerance `tol`.
    fn quad_tol(reversed: bool, tol: DistTol) -> (Brep, FaceId) {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let surf = b.add_surface(
            Surface::new(
                1,
                1,
                [0., 0., 1., 1.].map(p).to_vec(),
                [0., 0., 1., 1.].map(p).to_vec(),
                vec![
                    vec![pt3(0., 0., 0.), pt3(0., 10., 0.)],
                    vec![pt3(10., 0., 0.), pt3(10., 10., 0.)],
                ],
                None,
            )
            .unwrap(),
        );
        let corners = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        let vs: Vec<_> = corners
            .iter()
            .map(|c| b.add_vertex_tol(pt3(c[0] * 10., c[1] * 10., 0.), tol))
            .collect();
        let mut trims = Vec::new();
        for i in 0..4 {
            let (a, z) = (corners[i], corners[(i + 1) % 4]);
            let c3 = b.add_curve3d(
                Curve3D::new(
                    1,
                    [0., 0., 1., 1.].map(p).to_vec(),
                    vec![
                        pt3(a[0] * 10., a[1] * 10., 0.),
                        pt3(z[0] * 10., z[1] * 10., 0.),
                    ],
                    None,
                )
                .unwrap(),
            );
            let e = b.add_edge_tol(c3, (p(0.), p(1.)), [vs[i], vs[(i + 1) % 4]], tol);
            let q = |v: [f64; 2]| Point2 {
                x: Length::new(v[0]),
                y: Length::new(v[1]),
            };
            let c2 = b.add_curve2d(
                Curve2D::new(1, [0., 0., 1., 1.].map(p).to_vec(), vec![q(a), q(z)], None).unwrap(),
            );
            trims.push(b.add_trim(TrimInput {
                edge: Some(e),
                vertices: [vs[i], vs[(i + 1) % 4]],
                reversed: false,
                kind: None,
                curve: c2,
                domain: (p(0.), p(1.)),
            }));
        }
        let l = b.add_loop(LoopKind::Outer, trims);
        let f = b.add_face(surf, reversed, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        (b.build().unwrap(), f)
    }

    #[test]
    fn query_errors_name_their_query() {
        // oracle: spec E3-05 errors are `Failed { what: "brep <query>" }`
        // A trim domain past its pcurve's cannot be built; set it on the built Brep so the pcurve fails.
        let (mut b, f) = quad();
        b.trims[0].domain = (Param::new(0.), Param::new(2.));
        let what = |e: Option<Error>| match e {
            Some(Error::Failed { what, .. }) => what,
            other => panic!("expected Failed, got {other:?}"),
        };
        let p = pt3(5., 5., 0.);
        assert_eq!(what(point_on_face(&b, f, p).err()), "brep point_on_face");
        assert_eq!(what(closest_point(&b, f, p).err()), "brep closest_point");
    }

    #[test]
    fn closest_point_on_an_edge_returns_the_uv_of_the_surface_point() {
        // oracle: closed-form the plane z = 0 maps (u, v) to (10 u, 10 v, 0). The bottom edge's pcurve is
        // fitted 0.01 off in v (0.1 mm), as an exported pcurve is; the edge itself is exact.
        let (mut b, f) = quad();
        let p = Param::new;
        let q = |x: f64, y: f64| Point2 {
            x: Length::new(x),
            y: Length::new(y),
        };
        let c = b.trims[0].curve.index();
        b.curves2d[c] = Curve2D::new(
            1,
            [0., 0., 1., 1.].map(p).to_vec(),
            vec![q(0., 0.01), q(1., 0.01)],
            None,
        )
        .unwrap();
        let target = pt3(5., 0., 0.);
        let got = closest_point(&b, f, target).unwrap();
        let on = b
            .surface(b.face(f).surface)
            .evaluate(got.uv.0, got.uv.1)
            .unwrap();
        let miss =
            ((on.x.value() - 5.).powi(2) + on.y.value().powi(2) + on.z.value().powi(2)).sqrt();
        assert!(
            miss <= INVERT_POINT.length().value(),
            "uv {:?} is {miss} mm from the point",
            got.uv
        );
    }

    #[test]
    fn closest_point_on_an_edge_off_its_face_measures_to_the_surface() {
        // oracle: closed-form the plane z = 0; edge 0 is a quadratic B-spline along y = 0 at z = 1e-3, so a
        // query on that edge is 1e-3 mm from the plane and its nearest face point is (5, 0, 0)
        let (mut b, f) = quad();
        let p = Param::new;
        let h = 1e-3;
        let c = b.edges[0].curve.index();
        b.curves3d[c] = Curve3D::new(
            2,
            [0., 0., 0., 1., 1., 1.].map(p).to_vec(),
            vec![pt3(0., 0., h), pt3(5., 0., h), pt3(10., 0., h)],
            None,
        )
        .unwrap();
        let got = closest_point(&b, f, pt3(5., 0., h)).unwrap();
        let tol = ORACLE_BBOX.length().value();
        assert!((got.distance.value() - h).abs() <= tol, "{got:?}");
        assert!(got.point.z.value().abs() <= tol, "{got:?}");
        assert!((got.point.x.value() - 5.).abs() <= tol, "{got:?}");
    }

    #[test]
    fn closest_point_keeps_an_inverted_uv_inside_the_domain() {
        // oracle: closed-form the plane z = 0 maps (u, v) to (10 u, 10 v, 0), domain [0, 1]^2. The bottom
        // edge's pcurve is fitted 0.01 below the domain (v = -0.01), as an exported pcurve can be: the
        // query must evaluate and return a uv inside the domain.
        let (mut b, f) = quad();
        let p = Param::new;
        let q = |x: f64, y: f64| Point2 {
            x: Length::new(x),
            y: Length::new(y),
        };
        let c2 = b.trims[0].curve.index();
        b.curves2d[c2] = Curve2D::new(
            1,
            [0., 0., 1., 1.].map(p).to_vec(),
            vec![q(0., -0.01), q(1., -0.01)],
            None,
        )
        .unwrap();
        let got = closest_point(&b, f, pt3(5., 0., 0.)).unwrap();
        for k in [got.uv.0.value(), got.uv.1.value()] {
            assert!(
                (0.0..=1.0).contains(&k),
                "uv {:?} is outside [0, 1]",
                got.uv
            );
        }
    }

    #[test]
    fn point_on_face_inside_outside_and_on_the_boundary() {
        // oracle: closed-form the square [0, 10]^2 in z = 0
        let (b, f) = quad();
        let on = |x, y, z| point_on_face(&b, f, pt3(x, y, z)).unwrap();
        assert!(on(5., 5., 0.), "inside");
        assert!(!on(5., 5., 1.), "1 mm off the plane");
        assert!(!on(15., 5., 0.), "outside the loop");
        assert!(on(10., 5., 0.), "on the loop");
    }

    #[test]
    fn point_on_face_uses_the_edge_tolerance_below_the_default() {
        // oracle: closed-form the square [0, 10]^2 in z = 0 with every edge at 1e-8 mm, below BREP_DEFAULT
        let (b, f) = quad_tol(false, DistTol::new(Length::new(1e-8)));
        let on = |z| point_on_face(&b, f, pt3(5., 5., z)).unwrap();
        assert!(
            !on(1e-7),
            "1e-7 mm off the plane exceeds the 1e-8 edge tolerance"
        );
        assert!(on(1e-9), "1e-9 mm off the plane is within it");
    }

    #[test]
    fn edge_newton_never_ends_farther_than_its_sample() {
        // oracle: property the result is never farther than the best sample. Query points at (almost) the centre of curvature of a quartic Bezier edge, where the
        // distance function is flat along the edge and an undamped Newton step overshoots far away. The
        // result is never farther than the nearest of the per-span samples.
        // The guard returns the sample's own `t`, and `d` is the same formula at that `t`, so the comparison
        // is exact: no tolerance.
        let p = Param::new;
        let mut seed = 12345_u64;
        let mut rnd = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / f64::from(1_u32 << 31) * 20.0 - 10.0
        };
        let mut worst = 0.0_f64;
        for _ in 0..300 {
            let cps: Vec<Point3> = (0..5).map(|_| pt3(rnd(), rnd(), rnd())).collect();
            let curve = Curve3D::new(
                4,
                [0., 0., 0., 0., 0., 1., 1., 1., 1., 1.].map(p).to_vec(),
                cps,
                None,
            )
            .unwrap();
            for _ in 0..20 {
                let t0 = (rnd() + 10.0) / 20.0;
                let ds = curve.derivatives(p(t0), 2).unwrap();
                let (c, d1, d2) = (xyz_v(&ds[0]), xyz_v(&ds[1]), xyz_v(&ds[2]));
                let n1: f64 = d1.iter().map(|x| x * x).sum();
                let proj: f64 = (0..3).map(|k| d2[k] * d1[k]).sum::<f64>() / n1;
                let perp: Vec<f64> = (0..3).map(|k| d2[k] - proj * d1[k]).collect();
                let np: f64 = perp.iter().map(|x| x * x).sum();
                let target: [f64; 3] = std::array::from_fn(|k| {
                    c[k] + perp[k] * n1 / np * (1.0 + rnd() * 0.002) + rnd() * 0.005
                });
                let d = |t: f64| {
                    let c = xyz(curve.evaluate(p(t)).unwrap());
                    (0..3)
                        .map(|k| (c[k] - target[k]).powi(2))
                        .sum::<f64>()
                        .sqrt()
                };
                let t = nearest_on_edge(&curve, (0.0, 1.0), target).unwrap();
                let sample = subdivide(&[0.0, 1.0])
                    .into_iter()
                    .map(d)
                    .fold(f64::INFINITY, f64::min);
                worst = worst.max(d(t) - sample);
            }
        }
        assert!(
            worst <= 0.0,
            "Newton ended {worst} mm farther than its sample"
        );
    }

    #[test]
    fn closest_point_on_a_sphere_is_radial() {
        // oracle: closed-form the nearest point of a sphere of radius 10 to P is R P / |P|, at |P| - R
        let (b, s) = whole_sphere(10.0, 0.3, 0.0);
        let f = b.shell(b.solid(s).shells[0]).faces[0];
        let (px, py, pz) = (20.0_f64, 5.0, 3.0);
        let n = (px * px + py * py + pz * pz).sqrt();
        let c = closest_point(&b, f, pt3(px, py, pz)).unwrap();
        let tol = ORACLE_BBOX.length().value();
        for (g, p) in [(c.point.x, px), (c.point.y, py), (c.point.z, pz)] {
            assert!((g.value() - 10.0 * p / n).abs() <= tol, "{c:?}");
        }
        assert!((c.distance.value() - (n - 10.0)).abs() <= tol, "{c:?}");
        assert!(c.on_edge.is_none(), "{c:?}");
    }

    #[test]
    fn closest_point_uv_is_in_the_domain_after_a_period_shift() {
        // closed-form: the sphere's nearest point is radial, and its uv must be a valid face_normal input
        let (b, s) = whole_sphere(10.0, 0.3, -TAU);
        let f = b.shell(b.solid(s).shells[0]).faces[0];
        let (px, py, pz) = (20.0 * 0.3_f64.cos(), 20.0 * 0.3_f64.sin(), 2.0);
        let c = closest_point(&b, f, pt3(px, py, pz)).unwrap();
        let n = face_normal(&b, f, c.uv.0, c.uv.1).unwrap();
        let r = (px * px + py * py + pz * pz).sqrt();
        let tol = ORACLE_BBOX.length().value();
        for (g, p) in [(n.x.value(), px), (n.y.value(), py), (n.z.value(), pz)] {
            assert!((g - p / r).abs() <= tol, "{n:?}");
        }
    }

    #[test]
    fn closest_point_edge_uv_is_the_pcurve_point_moved_by_whole_periods() {
        // closed-form: the pcurves sit one period below the domain, so the on-edge uv is the trim's pcurve
        // point at t plus a whole number of periods in u (TAU) and nothing in v
        let (b, s) = whole_sphere(10.0, 0.3, -TAU);
        let f = b.shell(b.solid(s).shells[0]).faces[0];
        let (px, py, pz) = (20.0 * 0.3_f64.cos(), 20.0 * 0.3_f64.sin(), 2.0);
        let c = closest_point(&b, f, pt3(px, py, pz)).unwrap();
        let (eid, t) = c.on_edge.expect("the nearest point is on the seam");
        let (u, v) = (c.uv.0.value(), c.uv.1.value());
        assert!((0.0..=TAU).contains(&u), "{c:?}");
        let e = b.edge(eid);
        let s = (t.value() - e.domain.0.value()) / (e.domain.1.value() - e.domain.0.value());
        let tol = rumi_core::tolerance::KNOT_ROUND_OFF.param().value();
        let whole_periods = b
            .loop_(b.face(f).loops[0])
            .trims
            .iter()
            .map(|id| b.trim(*id))
            .filter(|tr| tr.edge == Some(eid))
            .any(|tr| {
                let (ta, tz) = (tr.domain.0.value(), tr.domain.1.value());
                let tp = if tr.reversed {
                    tz - s * (tz - ta)
                } else {
                    ta + s * (tz - ta)
                };
                let raw = b.curve2d(tr.curve).evaluate(Param::new(tp)).unwrap();
                let k = (u - raw.x.value()) / TAU;
                (k - k.round()).abs() * TAU <= tol && (v - raw.y.value()).abs() <= tol
            });
        assert!(whole_periods, "{c:?}");
    }

    /// Query points about a cylinder band of radius 10 and height 10 with a hole: inside, outside, on the axis,
    /// past its ends and beside the hole.
    fn band_queries() -> Vec<Point3> {
        let mut q = Vec::new();
        for i in 0..12 {
            let a = std::f64::consts::TAU * (i as f64 + 0.25) / 12.0;
            for (r, z) in [
                (4.0, 5.0),
                (10.5, 6.0),
                (13.0, -2.0),
                (9.0, 12.0),
                (0.0, 3.0),
            ] {
                q.push(pt3(r * a.cos(), r * a.sin(), z));
            }
        }
        q
    }

    #[test]
    fn closest_point_answers_from_a_kept_sweep_as_from_a_fresh_brep() {
        // oracle: equality with the cold path, row chart-speed. A `Brep` keeps each face's loop polygons and
        // knot-grid samples between `closest_point` calls; every answer must be bit for bit the one a freshly
        // built `Brep`, which has none kept, gives for the same point.
        let warm = cylinder_band(Some((5., 7.)));
        let f = warm.shells()[0].faces[0];
        for p in band_queries() {
            let fresh = cylinder_band(Some((5., 7.)));
            assert_eq!(
                closest_point(&warm, f, p).unwrap(),
                closest_point(&fresh, f, p).unwrap(),
                "{p:?}"
            );
        }
    }

    #[test]
    fn a_built_brep_keeps_no_sweep_and_a_sweep_short_of_its_loops_is_an_error() {
        // oracle: the invariant and the guard, row chart-speed review (findings 1 and 2). A `Brep` from `build()`
        // has kept no sweep. A sweep kept across a change no public path makes (a loop given one more edged trim
        // inside the crate, its last loop's) answers `Failed`, named, and does not panic or pair one edge with another's samples.
        let mut b = cylinder_band(Some((5., 7.)));
        assert!(b.sweeps.0.get().is_none());
        let f = b.shells()[0].faces[0];
        closest_point(&b, f, pt3(4., 0., 5.)).unwrap();
        let l = *b.face(f).loops.last().expect("a loop");
        let extra = *b
            .loop_(l)
            .trims
            .iter()
            .find(|t| b.trim(**t).edge.is_some())
            .expect("an edged trim");
        b.loops[l.index()].trims.push(extra);
        match closest_point(&b, f, pt3(4., 0., 5.)) {
            Err(Error::Failed { what, detail }) => {
                assert_eq!(what, "brep closest_point");
                assert!(detail.contains("fewer edges"), "{detail}");
            }
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    #[test]
    fn closest_point_samples_each_edge_of_a_face_once() {
        // oracle: count, row chart-speed (with the kept sweep, about 90% of ctc_04 rd's `closest_point` time was
        // the edge curves' evaluations, every edge sampled again on every query). Sixty queries of the band
        // sample each of its loops' edges once: the band's edges, counted from its loops.
        let b = cylinder_band(Some((5., 7.)));
        let f = b.shells()[0].faces[0];
        let edges = b
            .face(f)
            .loops
            .iter()
            .flat_map(|l| b.loop_(*l).trims.iter())
            .filter(|t| b.trim(**t).edge.is_some())
            .count();
        let n0 = EDGES_SAMPLED.with(|n| n.get());
        for p in band_queries() {
            closest_point(&b, f, p).unwrap();
        }
        assert_eq!(EDGES_SAMPLED.with(|n| n.get()) - n0, edges);
    }

    #[test]
    fn closest_point_builds_a_faces_sweep_once_and_again_after_a_change() {
        // oracle: count, row chart-speed (ctc_04 rd spent about 22% of its chart face's step 6 rebuilding the
        // face's loop polygons on every `closest_point`). Sixty queries of one face build its sweep once; a clone
        // keeps it; `set_face_tags` and `move_vertex` clear it, and the next query builds it again.
        let built = || SWEEPS_BUILT.with(|n| n.get());
        let mut b = cylinder_band(Some((5., 7.)));
        let f = b.shells()[0].faces[0];
        let n0 = built();
        for p in band_queries() {
            closest_point(&b, f, p).unwrap();
        }
        assert_eq!(built() - n0, 1);
        let c = b.clone();
        closest_point(&c, f, pt3(4., 0., 5.)).unwrap();
        assert_eq!(built() - n0, 1, "a clone keeps the sweep");
        b.set_face_tags(&[(f, "tagged".to_string())]);
        closest_point(&b, f, pt3(4., 0., 5.)).unwrap();
        assert_eq!(built() - n0, 2, "set_face_tags clears it");
        let v = crate::VertexId(0);
        let at = b.vertex(v).point;
        b.move_vertex(v, at);
        closest_point(&b, f, pt3(4., 0., 5.)).unwrap();
        assert_eq!(built() - n0, 3, "move_vertex clears it");
    }

    #[test]
    fn closest_point_outside_the_trim_is_on_an_edge() {
        // oracle: closed-form the square [0, 10]^2 in z = 0; the nearest point to (15, 5, 0) is (10, 5, 0)
        let (b, f) = quad();
        let c = closest_point(&b, f, pt3(15., 5., 0.)).unwrap();
        let tol = ORACLE_BBOX.length().value();
        assert!((c.point.x.value() - 10.).abs() <= tol, "{c:?}");
        assert!((c.point.y.value() - 5.).abs() <= tol, "{c:?}");
        assert!((c.distance.value() - 5.).abs() <= tol, "{c:?}");
        assert!((c.uv.0.value() - 1.).abs() <= tol, "{c:?}");
        assert!((c.uv.1.value() - 0.5).abs() <= tol, "{c:?}");
        assert!(c.on_edge.is_some(), "{c:?}");
    }

    #[test]
    fn normal_is_outward_on_a_reversed_face() {
        // oracle: closed-form the plane z = 0 has S_u x S_v = +Z; a reversed face negates it
        let p = Param::new;
        let tol = ORACLE_BBOX.length().value();
        for (reversed, want) in [(false, 1.0), (true, -1.0)] {
            let (b, f) = quad_with(reversed);
            let n = face_normal(&b, f, p(0.5), p(0.5)).unwrap();
            assert!(
                n.x.value().abs() <= tol && n.y.value().abs() <= tol,
                "{n:?}"
            );
            assert!((n.z.value() - want).abs() <= tol, "{reversed} {n:?}");
        }
    }

    #[test]
    fn face_normal_at_a_pole_is_failed() {
        // oracle: closed-form the sphere's S_u = 0 at v = +-pi/2, so the normal is undefined there
        let (b, s) = whole_sphere(10.0, 0.3, 0.0);
        let f = b.shell(b.solid(s).shells[0]).faces[0];
        for v in [FRAC_PI_2, -FRAC_PI_2] {
            for u in [0.0, 1.0, 2.5, 5.0] {
                let r = face_normal(&b, f, Param::new(u), Param::new(v));
                assert!(matches!(r, Err(Error::Failed { .. })), "u={u} v={v}: {r:?}");
            }
        }
    }
}
