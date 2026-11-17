//! Analytic shapes as rational NURBS: circle arcs (Piegl and Tiller A7.1) and cylinder, cone and
//! sphere patches (A8.1, the arc net swept along a line or revolved).
//!
//! Angles are radians carried as `Param` (rumi-core has no angle type). A patch or arc takes its
//! parameter domain from the angle (or height) range it was built over, so a STEP trim in angle
//! maps to the knot range directly. The parameter is exact at the knots and not proportional to
//! the angle between them (a rational quadratic arc is not angle-parameterised).

use crate::{Curve2D, Curve3D, Error, Surface};
use rumi_core::units::{Length, Param, Point2, Point3, Ratio, Vector3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// A right-handed frame: an origin and two axes. `z_axis` is normalised, `x_axis` is projected
/// perpendicular to it and normalised, `y = z x x`. Components of the axes are direction
/// components (their length is irrelevant, only the direction).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// The origin.
    pub origin: Point3,
    /// The reference direction (angle 0).
    pub x_axis: Vector3,
    /// The axis of revolution or the normal.
    pub z_axis: Vector3,
}

fn bad(msg: impl Into<String>) -> Error {
    Error::Analytic(msg.into())
}

type V = [f64; 3];

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V) -> Result<V, Error> {
    let n = dot(a, a).sqrt();
    if n.is_finite() && n > 0.0 {
        Ok([a[0] / n, a[1] / n, a[2] / n])
    } else {
        Err(bad("frame axis is zero or not finite"))
    }
}

/// Origin and the orthonormal axes `x, y, z`.
pub(crate) fn axes(f: &Frame) -> Result<(V, [V; 3]), Error> {
    let o = [f.origin.x.value(), f.origin.y.value(), f.origin.z.value()];
    let z = unit([f.z_axis.x.value(), f.z_axis.y.value(), f.z_axis.z.value()])?;
    let x0 = unit([f.x_axis.x.value(), f.x_axis.y.value(), f.x_axis.z.value()])?;
    let d = dot(x0, z);
    let x = unit([x0[0] - d * z[0], x0[1] - d * z[1], x0[2] - d * z[2]])
        .map_err(|_| bad("x axis is parallel to the z axis"))?;
    Ok((o, [x, cross(z, x), z]))
}

fn check_radius(r: Length) -> Result<f64, Error> {
    let r = r.value();
    if r.is_finite() && r > 0.0 {
        Ok(r)
    } else {
        Err(bad(format!("radius {r} is not finite and positive")))
    }
}

fn check_range(what: &str, a: f64, b: f64) -> Result<(), Error> {
    if a.is_finite() && b.is_finite() && b > a {
        Ok(())
    } else {
        Err(bad(format!(
            "{what} range [{a}, {b}] is empty or not finite"
        )))
    }
}

/// The unit arc from `start` to `end`: knots over `[start, end]`, points `(cos, sin)` scaled, weights.
struct Arc {
    knots: Vec<f64>,
    points: Vec<[f64; 2]>,
    weights: Vec<f64>,
}

/// A7.1: degree 2, one rational segment per quarter turn at most.
fn unit_arc(start: f64, end: f64) -> Result<Arc, Error> {
    check_range("angle", start, end)?;
    let sweep = end - start;
    if sweep > TAU {
        return Err(bad(format!("sweep {sweep} exceeds 2 pi")));
    }
    let narcs: usize = if sweep <= FRAC_PI_2 {
        1
    } else if sweep <= PI {
        2
    } else if sweep <= 3.0 * FRAC_PI_2 {
        3
    } else {
        4
    };
    let narcs_f = narcs as f64;
    let dtheta = sweep / narcs_f;
    let wm = (dtheta / 2.0).cos();
    let mut points = Vec::with_capacity(2 * narcs + 1);
    let mut weights = Vec::with_capacity(2 * narcs + 1);
    for k in 0..=narcs {
        let a = start + sweep * (k as f64) / narcs_f;
        points.push([a.cos(), a.sin()]);
        weights.push(1.0);
        if k < narcs {
            let m = a + dtheta / 2.0;
            points.push([m.cos() / wm, m.sin() / wm]);
            weights.push(wm);
        }
    }
    let mut knots = vec![start; 3];
    for j in 1..narcs {
        let k = start + sweep * (j as f64) / narcs_f;
        knots.extend([k, k]);
    }
    knots.extend([end; 3]);
    Ok(Arc {
        knots,
        points,
        weights,
    })
}

fn params(v: &[f64]) -> Vec<Param> {
    v.iter().map(|&k| Param::new(k)).collect()
}
fn ratios(v: &[f64]) -> Vec<Ratio> {
    v.iter().map(|&k| Ratio::new(k)).collect()
}
fn pt3(p: V) -> Point3 {
    Point3 {
        x: Length::new(p[0]),
        y: Length::new(p[1]),
        z: Length::new(p[2]),
    }
}

/// A circle arc of `radius` about the frame's origin in its xy plane, from angle `start` to `end`
/// (radians from `x_axis`, counter-clockwise about `z_axis`); the sweep is in `(0, 2 pi]`.
/// Domain `[start, end]`.
pub fn circle_arc_3d(
    frame: &Frame,
    radius: Length,
    start: Param,
    end: Param,
) -> Result<Curve3D, Error> {
    ellipse_arc_3d(frame, radius, radius, start, end)
}

/// An ellipse arc about the frame's origin in its xy plane, semi-axis `major` along `x_axis` and
/// `minor` along its `y` (either may be the longer), from eccentric angle `start` to `end`
/// (point `o + major cos t x + minor sin t y`); the sweep is in `(0, 2 pi]`. Domain `[start, end]`.
/// The unit arc's net scaled by the two radii with the circle's weights (affine invariance).
pub fn ellipse_arc_3d(
    frame: &Frame,
    major: Length,
    minor: Length,
    start: Param,
    end: Param,
) -> Result<Curve3D, Error> {
    let (o, [x, y, _]) = axes(frame)?;
    let rx = check_radius(major)?;
    let ry = check_radius(minor)?;
    let a = unit_arc(start.value(), end.value())?;
    let pts = a
        .points
        .iter()
        .map(|p| {
            let (u, v) = (rx * p[0], ry * p[1]);
            pt3([
                o[0] + u * x[0] + v * y[0],
                o[1] + u * x[1] + v * y[1],
                o[2] + u * x[2] + v * y[2],
            ])
        })
        .collect();
    Curve3D::new(2, params(&a.knots), pts, Some(ratios(&a.weights)))
}

/// A circle arc of `radius` about `center` in the plane, from angle `start` to `end` (radians from
/// +x, counter-clockwise); the sweep is in `(0, 2 pi]`. Domain `[start, end]`.
pub fn circle_arc_2d(
    center: Point2,
    radius: Length,
    start: Param,
    end: Param,
) -> Result<Curve2D, Error> {
    let r = check_radius(radius)?;
    let a = unit_arc(start.value(), end.value())?;
    let pts = a
        .points
        .iter()
        .map(|p| Point2 {
            x: Length::new(center.x.value() + r * p[0]),
            y: Length::new(center.y.value() + r * p[1]),
        })
        .collect();
    Curve2D::new(2, params(&a.knots), pts, Some(ratios(&a.weights)))
}

/// A ruled patch between two circles of radii `radius_at(h)` at axial heights `height.0 < height.1`,
/// over `angle`. `u` is the angle, `v` the height. With `apex`, exactly one row has radius 0
/// (a point), which is still an exact NURBS cone.
fn ruled_patch(
    frame: &Frame,
    angle: (Param, Param),
    height: (Length, Length),
    radius_at: impl Fn(f64) -> f64,
    apex: bool,
) -> Result<Surface, Error> {
    let (o, [x, y, z]) = axes(frame)?;
    let a = unit_arc(angle.0.value(), angle.1.value())?;
    let (h0, h1) = (height.0.value(), height.1.value());
    check_range("height", h0, h1)?;
    let rows = [h0, h1];
    let mut radii = [0.0; 2];
    let mut zero_rows = 0;
    for (r, &h) in radii.iter_mut().zip(&rows) {
        *r = radius_at(h);
        if apex && *r == 0.0 {
            zero_rows += 1;
        } else if !(r.is_finite() && *r > 0.0) {
            return Err(bad(format!("radius {r} at height {h} is not positive")));
        }
    }
    if apex && zero_rows != 1 {
        return Err(bad("an apex patch needs radius 0 on exactly one row"));
    }
    let net = a
        .points
        .iter()
        .map(|p| {
            rows.iter()
                .zip(radii)
                .map(|(&h, r)| {
                    pt3([
                        o[0] + r * (p[0] * x[0] + p[1] * y[0]) + h * z[0],
                        o[1] + r * (p[0] * x[1] + p[1] * y[1]) + h * z[1],
                        o[2] + r * (p[0] * x[2] + p[1] * y[2]) + h * z[2],
                    ])
                })
                .collect()
        })
        .collect();
    let weights = a.weights.iter().map(|&w| ratios(&[w, w])).collect();
    Surface::new(
        2,
        1,
        params(&a.knots),
        params(&[h0, h0, h1, h1]),
        net,
        Some(weights),
    )
}

/// A cylinder patch of `radius` about the frame's z axis, over `angle` (radians, sweep in
/// `(0, 2 pi]`) and axial `height`. `u` is the angle, `v` the height.
pub fn cylinder_patch(
    frame: &Frame,
    radius: Length,
    angle: (Param, Param),
    height: (Length, Length),
) -> Result<Surface, Error> {
    let r = check_radius(radius)?;
    ruled_patch(frame, angle, height, |_| r, false)
}

/// A cone patch about the frame's z axis: radius `radius` at height 0, growing by
/// `tan(half_angle)` per unit height (the STEP convention); `half_angle` in `(-pi/2, pi/2)`.
/// `radius` is 0 or positive, and the radius must stay positive over `height` (a radius-0 cone patch
/// stops short of its apex). `u` is the angle, `v` the height.
pub fn cone_patch(
    frame: &Frame,
    radius: Length,
    half_angle: Param,
    angle: (Param, Param),
    height: (Length, Length),
) -> Result<Surface, Error> {
    let r = if radius.value() == 0.0 {
        0.0
    } else {
        check_radius(radius)?
    };
    let ha = half_angle.value();
    if !(ha.is_finite() && ha.abs() < FRAC_PI_2) {
        return Err(bad(format!("half angle {ha} is outside (-pi/2, pi/2)")));
    }
    let t = ha.tan();
    ruled_patch(frame, angle, height, |h| r + h * t, false)
}

/// A cone patch with its apex at the frame's origin: radius `height * tan(half_angle)`, so the
/// apex row is a single point. `half_angle` is in `(-pi/2, pi/2)` and not 0; `height` must have the
/// apex (0) at exactly one end and the radius positive at the other. `u` is the angle, `v` the height.
pub fn apex_cone_patch(
    frame: &Frame,
    half_angle: Param,
    angle: (Param, Param),
    height: (Length, Length),
) -> Result<Surface, Error> {
    let ha = half_angle.value();
    if !(ha.is_finite() && ha.abs() < FRAC_PI_2) {
        return Err(bad(format!("half angle {ha} is outside (-pi/2, pi/2)")));
    }
    let t = ha.tan();
    ruled_patch(frame, angle, height, |h| h * t, true)
}

/// A sphere patch of `radius` about the frame's origin: `u` the longitude over `longitude`
/// (radians from `x_axis`, sweep in `(0, 2 pi]`), `v` the latitude over `latitude` (radians from
/// the xy plane, within `[-pi/2, pi/2]`).
pub fn sphere_patch(
    frame: &Frame,
    radius: Length,
    longitude: (Param, Param),
    latitude: (Param, Param),
) -> Result<Surface, Error> {
    let r = check_radius(radius)?;
    let (l0, l1) = (latitude.0.value(), latitude.1.value());
    if l0 < -FRAC_PI_2 || l1 > FRAC_PI_2 {
        return Err(bad(format!(
            "latitude [{l0}, {l1}] is outside [-pi/2, pi/2]"
        )));
    }
    revolved_arc_patch(frame, 0.0, r, longitude, latitude)
}

/// A torus patch about the frame's z axis: tube circle of radius `minor` centred `major` from the
/// axis. `u` is the angle about `z_axis` over `angle` (radians from `x_axis`), `v` the tube angle
/// over `tube` (radians from the xy plane, outward at 0); each sweep is in `(0, 2 pi]`. `major`
/// must exceed `minor`.
pub fn torus_patch(
    frame: &Frame,
    major: Length,
    minor: Length,
    angle: (Param, Param),
    tube: (Param, Param),
) -> Result<Surface, Error> {
    let big = check_radius(major)?;
    let small = check_radius(minor)?;
    if big <= small {
        return Err(bad(format!(
            "major radius {big} does not exceed minor radius {small}"
        )));
    }
    revolved_arc_patch(frame, big, small, angle, tube)
}

/// A8.1 net shared by the sphere and the torus: the arc of radius `r` about `(offset, 0)` in the
/// meridian half plane (`rho = offset + r q[0]`, `z = r q[1]`) revolved about the frame's z axis.
fn revolved_arc_patch(
    frame: &Frame,
    offset: f64,
    r: f64,
    revolution: (Param, Param),
    arc: (Param, Param),
) -> Result<Surface, Error> {
    let (o, [x, y, z]) = axes(frame)?;
    let lon = unit_arc(revolution.0.value(), revolution.1.value())?;
    let lat = unit_arc(arc.0.value(), arc.1.value())?;
    let net = lon
        .points
        .iter()
        .map(|p| {
            lat.points
                .iter()
                .map(|q| {
                    // q = (rho, z) of the meridian arc; p = (cos, sin) of the revolution arc.
                    let rho = offset + r * q[0];
                    let (a, b, c) = (rho * p[0], rho * p[1], r * q[1]);
                    pt3([
                        o[0] + a * x[0] + b * y[0] + c * z[0],
                        o[1] + a * x[1] + b * y[1] + c * z[1],
                        o[2] + a * x[2] + b * y[2] + c * z[2],
                    ])
                })
                .collect()
        })
        .collect();
    let weights = lon
        .weights
        .iter()
        .map(|&wu| lat.weights.iter().map(|&wv| Ratio::new(wu * wv)).collect())
        .collect();
    Surface::new(
        2,
        2,
        params(&lon.knots),
        params(&lat.knots),
        net,
        Some(weights),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::NURBS_ORACLE;

    fn p(v: f64) -> Param {
        Param::new(v)
    }
    fn l(v: f64) -> Length {
        Length::new(v)
    }
    fn v3(a: f64, b: f64, c: f64) -> Vector3 {
        Vector3 {
            x: l(a),
            y: l(b),
            z: l(c),
        }
    }
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= NURBS_ORACLE.ratio().value() * b.abs().max(1.0)
    }
    /// A tilted frame with a non-unit, non-perpendicular x axis.
    fn frame() -> Frame {
        Frame {
            origin: pt3([1.0, -2.0, 3.0]),
            x_axis: v3(1.0, 2.0, 0.5),
            z_axis: v3(0.3, -0.4, 2.0),
        }
    }
    fn local(f: &Frame, q: Point3) -> V {
        let (o, [x, y, z]) = axes(f).unwrap();
        let d = [q.x.value() - o[0], q.y.value() - o[1], q.z.value() - o[2]];
        [dot(d, x), dot(d, y), dot(d, z)]
    }
    fn samples(a: Param, b: Param) -> impl Iterator<Item = Param> {
        (0..=20).map(move |i| p(a.value() + (b.value() - a.value()) * f64::from(i) / 20.0))
    }

    #[test]
    fn arc_points_lie_on_the_circle() {
        let f = frame();
        let sweeps = [
            (0.0, 0.3),
            (0.2, 0.2 + FRAC_PI_2),
            (-1.0, 2.0),
            (0.5, 5.5),
            (0.0, TAU),
        ];
        for (s, e) in sweeps {
            let c = circle_arc_3d(&f, l(2.5), p(s), p(e)).unwrap();
            assert_eq!(c.domain(), (p(s), p(e)));
            for u in samples(p(s), p(e)) {
                let q = local(&f, c.evaluate(u).unwrap());
                assert!(near((q[0] * q[0] + q[1] * q[1]).sqrt(), 2.5), "{s} {e}");
                assert!(near(q[2], 0.0));
            }
            // The ends are at the end angles.
            let q0 = local(&f, c.evaluate(p(s)).unwrap());
            let q1 = local(&f, c.evaluate(p(e)).unwrap());
            assert!(near(q0[0], 2.5 * s.cos()) && near(q0[1], 2.5 * s.sin()));
            assert!(near(q1[0], 2.5 * e.cos()) && near(q1[1], 2.5 * e.sin()));

            let c2 = circle_arc_2d(
                Point2 {
                    x: l(1.0),
                    y: l(2.0),
                },
                l(2.5),
                p(s),
                p(e),
            )
            .unwrap();
            for u in samples(p(s), p(e)) {
                let q = c2.evaluate(u).unwrap();
                let (dx, dy) = (q.x.value() - 1.0, q.y.value() - 2.0);
                assert!(near((dx * dx + dy * dy).sqrt(), 2.5));
            }
        }
    }

    #[test]
    fn ellipse_arc_matches_closed_form() {
        let f = frame();
        let (a, b) = (3.0, 1.25);
        for (s, e) in [(0.0, TAU), (0.4, 2.9), (-1.0, 5.0)] {
            let c = ellipse_arc_3d(&f, l(a), l(b), p(s), p(e)).unwrap();
            assert_eq!(c.domain(), (p(s), p(e)));
            let at = |t: f64| {
                let q = local(&f, c.evaluate(p(t)).unwrap());
                (q, [a * t.cos(), b * t.sin()])
            };
            // Exact at the knots: the ends, and a closed ellipse's quarter turns.
            let mut ts = vec![s, e];
            if e - s == TAU {
                ts.extend([FRAC_PI_2, PI, 3.0 * FRAC_PI_2]);
            }
            for t in ts {
                let (q, w) = at(t);
                assert!(
                    near(q[0], w[0]) && near(q[1], w[1]) && near(q[2], 0.0),
                    "{s} {e} {t}"
                );
            }
            // Everywhere on the ellipse.
            for u in samples(p(s), p(e)) {
                let q = local(&f, c.evaluate(u).unwrap());
                assert!(
                    near((q[0] / a).powi(2) + (q[1] / b).powi(2), 1.0),
                    "{s} {e}"
                );
            }
        }
        assert!(ellipse_arc_3d(&f, l(0.0), l(1.0), p(0.0), p(1.0)).is_err());
        assert!(ellipse_arc_3d(&f, l(1.0), l(-1.0), p(0.0), p(1.0)).is_err());
    }

    #[test]
    fn arc_refuses_bad_input() {
        let f = frame();
        assert!(circle_arc_3d(&f, l(1.0), p(0.0), p(TAU + 0.1)).is_err());
        assert!(circle_arc_3d(&f, l(0.0), p(0.0), p(1.0)).is_err());
        assert!(circle_arc_3d(&f, l(1.0), p(1.0), p(1.0)).is_err());
        let degenerate = Frame {
            x_axis: f.z_axis,
            ..f
        };
        assert!(circle_arc_3d(&degenerate, l(1.0), p(0.0), p(1.0)).is_err());
    }

    #[test]
    fn sphere_points_lie_on_the_sphere() {
        let f = frame();
        let cases = [
            ((0.0, TAU), (-FRAC_PI_2, FRAC_PI_2)),
            ((0.3, 2.0), (-0.4, 1.0)),
            ((-1.0, 4.5), (0.1, FRAC_PI_2)),
        ];
        for ((a0, a1), (b0, b1)) in cases {
            let s = sphere_patch(&f, l(3.0), (p(a0), p(a1)), (p(b0), p(b1))).unwrap();
            assert_eq!(s.domains(), ((p(a0), p(a1)), (p(b0), p(b1))));
            for u in samples(p(a0), p(a1)) {
                for v in samples(p(b0), p(b1)) {
                    let q = local(&f, s.evaluate(u, v).unwrap());
                    assert!(near(dot(q, q).sqrt(), 3.0));
                }
            }
            let q = local(&f, s.evaluate(p(a0), p(b0)).unwrap());
            assert!(near(q[2], 3.0 * b0.sin()) && near(q[0], 3.0 * b0.cos() * a0.cos()));
        }
    }

    #[test]
    fn apex_cone_matches_closed_form() {
        let f = frame();
        for ha in [0.4_f64, -0.4] {
            let (h0, h1) = if ha > 0.0 { (0.0, 3.0) } else { (-3.0, 0.0) };
            let s = apex_cone_patch(&f, p(ha), (p(0.4), p(4.0)), (l(h0), l(h1))).unwrap();
            let apex_h = if ha > 0.0 { h0 } else { h1 };
            let rim_h = if ha > 0.0 { h1 } else { h0 };
            for u in samples(p(0.4), p(4.0)) {
                let q = local(&f, s.evaluate(u, p(apex_h)).unwrap());
                assert!(near(q[0], 0.0) && near(q[1], 0.0) && near(q[2], 0.0));
                let q = local(&f, s.evaluate(u, p(rim_h)).unwrap());
                assert!(near(
                    (q[0] * q[0] + q[1] * q[1]).sqrt(),
                    (rim_h * ha.tan()).abs()
                ));
                assert!(near(q[2], rim_h));
                // Skip the apex sample (first when the apex is at h0, last otherwise).
                let all: Vec<_> = samples(p(h0), p(h1)).collect();
                let inner = if ha > 0.0 {
                    &all[1..]
                } else {
                    &all[..all.len() - 1]
                };
                for &v in inner {
                    let q = local(&f, s.evaluate(u, v).unwrap());
                    let rho = (q[0] * q[0] + q[1] * q[1]).sqrt();
                    assert!(near((rho / q[2].abs()).atan(), ha.abs()), "{ha}");
                }
            }
        }
        // A negative radius, a range with no apex row and a flat cone are refused.
        assert!(apex_cone_patch(&f, p(0.4), (p(0.0), p(1.0)), (l(-2.0), l(3.0))).is_err());
        assert!(apex_cone_patch(&f, p(0.4), (p(0.0), p(1.0)), (l(1.0), l(3.0))).is_err());
        assert!(apex_cone_patch(&f, p(0.0), (p(0.0), p(1.0)), (l(0.0), l(3.0))).is_err());
    }

    #[test]
    fn cone_points_lie_on_the_cone() {
        let f = frame();
        let ha = 0.35_f64;
        let s = cone_patch(&f, l(2.0), p(ha), (p(0.4), p(4.0)), (l(-1.0), l(3.0))).unwrap();
        for u in samples(p(0.4), p(4.0)) {
            for v in samples(p(-1.0), p(3.0)) {
                let q = local(&f, s.evaluate(u, v).unwrap());
                assert!(near(
                    (q[0] * q[0] + q[1] * q[1]).sqrt(),
                    2.0 + q[2] * ha.tan()
                ));
                assert!(near(q[2], v.value()));
            }
        }
        let cyl = cylinder_patch(&f, l(2.0), (p(0.0), p(TAU)), (l(0.0), l(5.0))).unwrap();
        for u in samples(p(0.0), p(TAU)) {
            let q = local(&f, cyl.evaluate(u, p(2.0)).unwrap());
            assert!(near((q[0] * q[0] + q[1] * q[1]).sqrt(), 2.0) && near(q[2], 2.0));
        }
        // A cone that closes before the top of the range is refused.
        assert!(cone_patch(&f, l(1.0), p(-0.5), (p(0.0), p(1.0)), (l(0.0), l(5.0))).is_err());
    }

    #[test]
    fn torus_patch_points_lie_on_the_torus() {
        let f = frame();
        let (rr, r) = (5.0_f64, 1.5_f64);
        let cases = [
            ((0.0, TAU), (-PI, PI)),
            ((0.3, 2.0), (-0.4, 1.0)),
            ((-1.0, 4.5), (2.0, 2.0 + 3.0)),
            ((0.0, 1.0), (-PI - 0.5, -0.5)),
        ];
        for ((a0, a1), (b0, b1)) in cases {
            let s = torus_patch(&f, l(rr), l(r), (p(a0), p(a1)), (p(b0), p(b1))).unwrap();
            assert_eq!(s.domains(), ((p(a0), p(a1)), (p(b0), p(b1))));
            for u in samples(p(a0), p(a1)) {
                for v in samples(p(b0), p(b1)) {
                    let q = local(&f, s.evaluate(u, v).unwrap());
                    let d = (q[0] * q[0] + q[1] * q[1]).sqrt() - rr;
                    assert!(near(d * d + q[2] * q[2], r * r));
                }
            }
            for (u, v) in [(a0, b0), (a1, b1), (a0, b1)] {
                let q = local(&f, s.evaluate(p(u), p(v)).unwrap());
                let rho = rr + r * v.cos();
                assert!(near(q[0], rho * u.cos()) && near(q[1], rho * u.sin()));
                assert!(near(q[2], r * v.sin()));
            }
        }
        assert!(torus_patch(&f, l(1.5), l(1.5), (p(0.0), p(1.0)), (p(0.0), p(1.0))).is_err());
        assert!(torus_patch(&f, l(1.0), l(2.0), (p(0.0), p(1.0)), (p(0.0), p(1.0))).is_err());
        assert!(torus_patch(&f, l(5.0), l(0.0), (p(0.0), p(1.0)), (p(0.0), p(1.0))).is_err());
        assert!(torus_patch(&f, l(5.0), l(1.0), (p(0.0), p(TAU + 0.1)), (p(0.0), p(1.0))).is_err());
    }
}
