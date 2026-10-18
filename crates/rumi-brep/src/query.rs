//! B-rep queries (spec E3-05, E3-06 "Bounding box").

use std::collections::BTreeSet;

use rumi_core::Error;
use rumi_core::tolerance::{BREP_DEFAULT, COINCIDENT, INVERT_POINT};
use rumi_core::units::{Length, Param, Point3};
use rumi_predicates::{Orientation, orient3d};

use crate::{Brep, EdgeId, Face, FaceId, SolidId};

/// Samples per knot span, on an edge, a surface direction and a pcurve (spec E3-06, "Bounding box").
const SAMPLES_PER_SPAN: usize = 16;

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
        return Err(failed("solid has no edge or curved face to bound".into()));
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
    let region = Region::new(brep, f)?;
    let tol = f
        .loops
        .iter()
        .flat_map(|l| brep.loop_(*l).trims.iter())
        .filter_map(|t| brep.trim(*t).edge)
        .map(|e| brep.edge(e).tolerance.length().value())
        .fold(BREP_DEFAULT.length().value(), f64::max);
    let ((u0, u1), (v0, v1)) = surface.domains();
    let (su, sv) = surface.spans();
    let grid = |s: &[Param], a: Param, z: Param| {
        let mut k: Vec<f64> = s.iter().map(|p| p.value()).collect();
        if k.len() < 2 {
            k = vec![a.value(), z.value()];
        }
        subdivide(&k)
    };
    let target = xyz(point);
    let dist = |q: [f64; 3]| {
        (0..3)
            .map(|c| (q[c] - target[c]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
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

fn failed(detail: String) -> Error {
    Error::Failed {
        what: "brep bbox",
        detail,
    }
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
    let mut knots = vec![a];
    knots.extend(
        curve
            .spans()
            .iter()
            .map(|k| k.value())
            .filter(|k| *k > a && *k < z),
    );
    knots.push(z);
    let at = |t: f64| {
        curve
            .evaluate(Param::new(t))
            .map(xyz)
            .map_err(|err| failed(format!("edge curve: {err}")))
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
struct Polygon {
    points: Vec<[f64; 2]>,
    lo: [f64; 2],
    hi: [f64; 2],
}

/// A face's loops and the periods of its closed surface directions.
struct Region {
    polygons: Vec<Polygon>,
    period: [Option<f64>; 2],
}

impl Region {
    fn new(brep: &Brep, f: &Face) -> Result<Self, Error> {
        let mut polygons = Vec::new();
        for l in &f.loops {
            let mut points = Vec::new();
            for t in &brep.loop_(*l).trims {
                let t = brep.trim(*t);
                let c = brep.curve2d(t.curve);
                let (a, z) = (t.domain.0.value(), t.domain.1.value());
                let mut knots = vec![a];
                knots.extend(
                    c.spans()
                        .iter()
                        .map(|k| k.value())
                        .filter(|k| *k > a && *k < z),
                );
                knots.push(z);
                for u in subdivide(&knots) {
                    let q = c
                        .evaluate(Param::new(u))
                        .map_err(|e| failed(format!("pcurve: {e}")))?;
                    points.push([q.x.value(), q.y.value()]);
                }
            }
            let mut lo = [f64::INFINITY; 2];
            let mut hi = [f64::NEG_INFINITY; 2];
            for q in &points {
                for k in 0..2 {
                    lo[k] = lo[k].min(q[k]);
                    hi[k] = hi[k].max(q[k]);
                }
            }
            polygons.push(Polygon { points, lo, hi });
        }
        Ok(Self {
            polygons,
            period: surface_periods(brep, f)?,
        })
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

/// The period of each surface direction in which the surface closes on itself, else `None`.
fn surface_periods(brep: &Brep, f: &Face) -> Result<[Option<f64>; 2], Error> {
    let s = brep.surface(f.surface);
    let ((u0, u1), (v0, v1)) = s.domains();
    let at = |u: f64, v: f64| {
        s.evaluate(Param::new(u), Param::new(v))
            .map(xyz)
            .map_err(|e| failed(format!("surface: {e}")))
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
    let region = Region::new(brep, f)?;
    let ((u0, u1), (v0, v1)) = surface.domains();
    let (su, sv) = surface.spans();
    let grid = |s: &[Param], a: Param, z: Param| {
        let mut k: Vec<f64> = s.iter().map(|p| p.value()).collect();
        if k.len() < 2 {
            k = vec![a.value(), z.value()];
        }
        subdivide(&k)
    };
    let mut best = Extremes::<2>::new();
    for u in grid(&su, u0, u1) {
        for v in grid(&sv, v0, v1) {
            if !region.contains([u, v]) {
                continue;
            }
            let p = surface
                .evaluate(Param::new(u), Param::new(v))
                .map(xyz)
                .map_err(|e| failed(format!("surface: {e}")))?;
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
                    .map_err(|e| failed(format!("surface: {e}")))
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
    use rumi_core::tolerance::ORACLE_BBOX;
    use rumi_core::units::{Length, Param, Point2, Vector3};
    use rumi_nurbs::{Curve2D, Curve3D, Frame, Surface, circle_arc_3d, sphere_patch};
    use std::f64::consts::{FRAC_PI_2, PI, TAU};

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

    /// A planar quad face: the square [0, 10]^2 in z = 0, its pcurves the unit square counter-clockwise.
    fn quad() -> (Brep, FaceId) {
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
            .map(|c| b.add_vertex(pt3(c[0] * 10., c[1] * 10., 0.)))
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
            let e = b.add_edge(c3, (p(0.), p(1.)), [vs[i], vs[(i + 1) % 4]]);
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
        let f = b.add_face(surf, false, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        (b.build().unwrap(), f)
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
}
