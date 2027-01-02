//! The lifted `Curve2D` kind (spec E1-06, Pcurve row): a pcurve that is the closed-form inversion
//! of its 3D edge onto an analytic surface, with no fitted curve.
//!
//! `evaluate(s)` inverts `edge(t(s))` onto the [`Analytic`] kind, unwraps each periodic coordinate
//! against the nearest anchor and adds the whole periods, so it is a pure function of `s` and
//! continuous across the angle's cut. It answers `degree`, `spans` and `domain` through a degree-1
//! placeholder over the edge's knot spans, as an analytic `Surface` does through its patch.

use crate::analytic::axes;
use crate::{Analytic, Curve2D, Curve3D, Error, Raw};
use rumi_core::Error as CoreError;
use rumi_core::tolerance::{KNOT_ROUND_OFF, NURBS_FD_STEP};
use rumi_core::units::{Length, Param, Point2, Point3, Vector2};
use std::f64::consts::TAU;

type V = [f64; 3];

/// The fewest anchor intervals `N` (spec E1-06): anchors sit at `s = k / N`, `k = 0..=N`.
const MIN_ANCHOR_INTERVALS: usize = 32;

/// The parts of a lifted [`Curve2D`], as it was built.
#[derive(Debug, Clone, PartialEq)]
pub struct Lifted {
    /// The 3D edge.
    pub edge: Curve3D,
    /// The sub-interval of the edge's domain the trim covers, `first < last`.
    pub sub_domain: (Param, Param),
    /// True when the trim runs against the edge: `s = 0` is the sub-domain's end.
    pub reversed: bool,
    /// The surface's kind, frame and radii (no box).
    pub analytic: Analytic,
    /// Whole periods added to `(u, v)`; `v` only on a torus, 0 elsewhere.
    pub periods: (i32, i32),
    /// The `(u, v)` at `s = k / N` for `k = 0..=N`, `N >= 32`, on one continuous branch.
    pub anchors: Vec<(Param, Param)>,
    /// A sample this close to the frame's axis (a pole or the apex) is on it: its angle is the anchor's.
    pub pole_radius: Length,
}

fn bad(msg: &str) -> Error {
    Error::Analytic(msg.to_string())
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn arr(p: Point3) -> V {
    [p.x.value(), p.y.value(), p.z.value()]
}

impl Curve2D {
    /// A pcurve that is the closed-form inversion of `edge` over `sub_domain` onto `analytic` (a
    /// cylinder, cone, sphere or torus), `reversed` when it runs against the edge. `periods` are
    /// whole turns added to `(u, v)`, and `anchors` the `(u, v)` at `s = k / N`, `N >= 32`, that
    /// each periodic coordinate is unwrapped against. A sample within `pole_radius` of the axis is on it
    /// and keeps its anchor's angle.
    pub fn new_lifted(
        edge: Curve3D,
        sub_domain: (Param, Param),
        reversed: bool,
        analytic: Analytic,
        periods: (i32, i32),
        anchors: Vec<(Param, Param)>,
        pole_radius: Length,
    ) -> Result<Self, Error> {
        let (a, b) = (sub_domain.0.value(), sub_domain.1.value());
        let (d0, d1) = edge.domain();
        if !(a.is_finite() && b.is_finite() && a < b && a >= d0.value() && b <= d1.value()) {
            return Err(bad(
                "lifted sub-domain is empty or outside the edge's domain",
            ));
        }
        let torus = matches!(analytic, Analytic::Torus { .. });
        match &analytic {
            Analytic::Plane { .. } => return Err(bad("a plane's pcurve is not lifted")),
            Analytic::Cylinder { frame, .. }
            | Analytic::Cone { frame, .. }
            | Analytic::Sphere { frame, .. }
            | Analytic::Torus { frame, .. } => {
                axes(frame)?;
            }
        }
        if !torus && periods.1 != 0 {
            return Err(bad("only a torus has a period in v"));
        }
        if anchors.len() <= MIN_ANCHOR_INTERVALS
            || anchors
                .iter()
                .any(|(u, v)| !(u.value().is_finite() && v.value().is_finite()))
        {
            return Err(bad("lifted anchors: fewer than 33 or not finite"));
        }
        if !(pole_radius.value().is_finite() && pole_radius.value() >= 0.0) {
            return Err(bad("lifted pole radius is negative or not finite"));
        }
        // The placeholder: degree 1 over the edge's spans inside the sub-domain, as `s`.
        let mut s: Vec<f64> = edge
            .spans()
            .iter()
            .map(|t| t.value())
            .filter(|&t| t > a && t < b)
            .map(|t| (t - a) / (b - a))
            .map(|x| if reversed { 1.0 - x } else { x })
            .collect();
        s.sort_by(f64::total_cmp);
        s.dedup();
        let mut knots = vec![0.0, 0.0];
        knots.extend(s);
        knots.extend([1.0, 1.0]);
        let zero = vec![[0.0; 2]; knots.len() - 2];
        let knots: Vec<Param> = knots.into_iter().map(Param::new).collect();
        let raw = Raw::new(1, &knots, zero, None)?;
        let parts = Lifted {
            edge,
            sub_domain,
            reversed,
            analytic,
            periods,
            anchors,
            pole_radius,
        };
        Ok(Curve2D(raw, Some(Box::new(parts))))
    }

    /// The parts of a lifted pcurve, `None` for a B-spline.
    pub fn lifted(&self) -> Option<&Lifted> {
        self.1.as_deref()
    }
}

impl Lifted {
    fn check(&self, s: Param) -> Result<f64, Error> {
        let v = s.value();
        // The slack `basis::span_index` allows, on `[0, 1]` where the scale is 1.
        let slack = KNOT_ROUND_OFF.param().value();
        if (-slack..=1.0 + slack).contains(&v) {
            Ok(v.clamp(0.0, 1.0))
        } else {
            Err(Error::OutOfDomain {
                param: s,
                first: Param::new(0.0),
                last: Param::new(1.0),
            })
        }
    }

    /// The edge parameter at `s` and `dt/ds`.
    fn edge_param(&self, s: f64) -> (Param, f64) {
        let (a, b) = (self.sub_domain.0.value(), self.sub_domain.1.value());
        let w = b - a;
        let t = if self.reversed { b - s * w } else { a + s * w };
        (
            Param::new(t.clamp(a, b)),
            if self.reversed { -w } else { w },
        )
    }

    fn frame_axes(&self) -> Result<(V, [V; 3]), Error> {
        match &self.analytic {
            Analytic::Plane { frame }
            | Analytic::Cylinder { frame, .. }
            | Analytic::Cone { frame, .. }
            | Analytic::Sphere { frame, .. }
            | Analytic::Torus { frame, .. } => axes(frame),
        }
    }

    /// `(u, v)` at `s`, unwrapped.
    fn uv(&self, s: f64) -> Result<(f64, f64), CoreError> {
        let (t, _) = self.edge_param(s);
        let p = arr(self.edge.evaluate(t)?);
        let (o, [x, y, z]) = self.frame_axes()?;
        let d = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
        let (lx, ly, lz) = (dot(d, x), dot(d, y), dot(d, z));
        let rho = lx.hypot(ly);
        let n = self.anchors.len() - 1;
        let (au, av) = self.anchors[(s * n as f64).round() as usize];
        let (au, av) = (au.value(), av.value());
        // Off the axis the angle is `atan2`; on it (a pole or the apex) the anchor's own.
        let angle = if rho <= self.pole_radius.value() {
            au
        } else {
            ly.atan2(lx)
        };
        let unwrap = |raw: f64, at: f64| raw + TAU * ((at - raw) / TAU).round();
        let (u, v) = match &self.analytic {
            Analytic::Cylinder { .. } => (angle, lz),
            Analytic::Cone {
                radius, half_angle, ..
            } => {
                let t = half_angle.value().tan();
                (angle, ((rho - radius.value()) * t + lz) / (1.0 + t * t))
            }
            Analytic::Sphere { .. } => (angle, lz.atan2(rho)),
            Analytic::Torus { major, .. } => (angle, unwrap(lz.atan2(rho - major.value()), av)),
            Analytic::Plane { .. } => return Err(bad("a plane's pcurve is not lifted").into()),
        };
        let v = if matches!(self.analytic, Analytic::Torus { .. }) {
            v + TAU * f64::from(self.periods.1)
        } else {
            v
        };
        Ok((unwrap(u, au) + TAU * f64::from(self.periods.0), v))
    }

    /// `(u_s, v_s)` by the chain rule: the edge's tangent through the inversion's Jacobian.
    fn first(&self, s: f64) -> Result<(f64, f64), CoreError> {
        let (t, dtds) = self.edge_param(s);
        let p = arr(self.edge.evaluate(t)?);
        let e = self.edge.derivatives(t, 1)?[1];
        let e = [e.x.value() * dtds, e.y.value() * dtds, e.z.value() * dtds];
        let (o, [x, y, z]) = self.frame_axes()?;
        let d = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
        let (lx, ly, lz) = (dot(d, x), dot(d, y), dot(d, z));
        let (ex, ey, ez) = (dot(e, x), dot(e, y), dot(e, z));
        let rho = lx.hypot(ly);
        // On the axis the angle is undefined: it holds constant within `pole_radius` (as `uv` holds it
        // at the anchor's), so `du` is 0 there. On the axis itself (within `COINCIDENT`) the radial direction is
        // undefined too, and the distance from the axis changes at the edge's speed across it, one-sided: away
        // from the axis in the first half of the trim (it leaves a pole at its start), toward it in the second.
        let on_axis = rho <= rumi_core::tolerance::COINCIDENT.length().value();
        let drho = if on_axis {
            ex.hypot(ey) * if s < 0.5 { 1.0 } else { -1.0 }
        } else {
            (lx * ex + ly * ey) / rho
        };
        let du = if on_axis || rho <= self.pole_radius.value() {
            0.0
        } else {
            (lx * ey - ly * ex) / (rho * rho)
        };
        let dv = match &self.analytic {
            Analytic::Cylinder { .. } => ez,
            Analytic::Cone { half_angle, .. } => {
                let t = half_angle.value().tan();
                (drho * t + ez) / (1.0 + t * t)
            }
            Analytic::Sphere { .. } => (rho * ez - lz * drho) / (rho * rho + lz * lz),
            Analytic::Torus { major, .. } => {
                let q = rho - major.value();
                (q * ez - lz * drho) / (q * q + lz * lz)
            }
            Analytic::Plane { .. } => return Err(bad("a plane's pcurve is not lifted").into()),
        };
        Ok((du, dv))
    }

    pub(crate) fn evaluate(&self, s: Param) -> Result<Point2, CoreError> {
        let (u, v) = self.uv(self.check(s)?)?;
        Ok(Point2 {
            x: Length::new(u),
            y: Length::new(v),
        })
    }

    pub(crate) fn derivatives(&self, s: Param, order: usize) -> Result<Vec<Vector2>, CoreError> {
        if order > crate::MAX_DERIVATIVE_ORDER {
            return Err(crate::not_implemented(
                "nurbs curve derivatives above order 2",
            ));
        }
        let s = self.check(s)?;
        let vec = |(x, y): (f64, f64)| Vector2 {
            x: Length::new(x),
            y: Length::new(y),
        };
        let mut out = vec![vec(self.uv(s)?)];
        if order >= 1 {
            out.push(vec(self.first(s)?));
        }
        if order >= 2 {
            // Central difference of the first derivative, one-sided at an end of the domain.
            let h = NURBS_FD_STEP.param().value();
            let (lo, hi) = ((s - h).max(0.0), (s + h).min(1.0));
            let (a, b) = (self.first(lo)?, self.first(hi)?);
            out.push(vec(((b.0 - a.0) / (hi - lo), (b.1 - a.1) / (hi - lo))));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Frame, circle_arc_3d};
    use rumi_core::tolerance::{NURBS_FD_ORACLE, NURBS_ORACLE};
    use rumi_core::units::Vector3;

    fn frame() -> Frame {
        let v = |x: f64, y: f64, z: f64| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        Frame {
            origin: Point3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(2.0),
            },
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 0.0, 1.0),
        }
    }

    /// A rim of radius 3 at height 2 (the frame's origin plane) from angle `a` to `b`, on a
    /// cylinder of radius 3 about the same axis, anchored on the rim's own unwrapped angle.
    fn rim(a: f64, b: f64, reversed: bool, periods: i32) -> (Curve3D, Curve2D) {
        let edge = circle_arc_3d(&frame(), Length::new(3.0), Param::new(a), Param::new(b)).unwrap();
        let kind = Analytic::Cylinder {
            frame: frame(),
            radius: Length::new(3.0),
        };
        let anchors = (0..=32)
            .map(|k| {
                let f = f64::from(k) / 32.0;
                let t = if reversed {
                    b - f * (b - a)
                } else {
                    a + f * (b - a)
                };
                let p = edge.evaluate(Param::new(t)).unwrap();
                let u = p.y.value().atan2(p.x.value());
                (Param::new(a + (u - a).rem_euclid(TAU)), Param::new(0.0))
            })
            .collect();
        let c = Curve2D::new_lifted(
            edge.clone(),
            (Param::new(a), Param::new(b)),
            reversed,
            kind,
            (periods, 0),
            anchors,
            rumi_core::tolerance::COINCIDENT.length(),
        )
        .unwrap();
        (edge, c)
    }

    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * b.abs().max(1.0)
    }

    /// The meridian of a sphere of radius 3 about +Z in the plane y = 0, from latitude 0.5 rad to `b`, and its lifted
    /// pcurve (`u` = 0), with the radius and the first latitude.
    fn meridian(b: f64, reversed: bool, pole_radius: Length) -> (Curve3D, Curve2D, f64, f64) {
        let v = |x: f64, y: f64, z: f64| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let o = Point3 {
            x: Length::new(0.0),
            y: Length::new(0.0),
            z: Length::new(0.0),
        };
        // The meridian's plane is xz: its x axis is +X, its normal -Y, so its y axis is +Z.
        let mer = Frame {
            origin: o,
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, -1.0, 0.0),
        };
        let sphere = Frame {
            origin: o,
            x_axis: v(1.0, 0.0, 0.0),
            z_axis: v(0.0, 0.0, 1.0),
        };
        let (r, a) = (3.0, 0.5);
        let edge = circle_arc_3d(&mer, Length::new(r), Param::new(a), Param::new(b)).unwrap();
        let anchors = (0..=32)
            .map(|k| {
                let f = f64::from(k) / 32.0;
                let lat = if reversed {
                    b - f * (b - a)
                } else {
                    a + f * (b - a)
                };
                (Param::new(0.0), Param::new(lat))
            })
            .collect();
        let c = Curve2D::new_lifted(
            edge.clone(),
            (Param::new(a), Param::new(b)),
            reversed,
            Analytic::Sphere {
                frame: sphere,
                radius: Length::new(r),
            },
            (0, 0),
            anchors,
            pole_radius,
        )
        .unwrap();
        (edge, c, r, a)
    }

    #[test]
    fn a_trim_end_on_the_pole_has_derivatives() {
        // closed-form: a meridian that ends on the pole is a great circle to its end, so the latitude rate there
        // is the edge's speed over the radius, toward the pole at the trim's end and away from it at its start,
        // and the longitude does not move.
        let b = std::f64::consts::FRAC_PI_2;
        for reversed in [false, true] {
            let (edge, c, r, a) = meridian(b, reversed, rumi_core::tolerance::COINCIDENT.length());
            let s = if reversed { 0.0 } else { 1.0 };
            let d = c.derivatives(Param::new(s), 2).unwrap();
            assert_eq!(d[1].x.value(), 0.0, "du, reversed {reversed}");
            let e = edge.derivatives(Param::new(b), 1).unwrap()[1];
            let speed = (e.x.value().powi(2) + e.y.value().powi(2) + e.z.value().powi(2)).sqrt();
            let want = speed * (b - a) / r * if reversed { -1.0 } else { 1.0 };
            assert!(
                near(d[1].y.value(), want, NURBS_ORACLE.ratio().value()),
                "dv {} vs {want}, reversed {reversed}",
                d[1].y.value()
            );
        }
    }

    #[test]
    fn a_sample_inside_the_pole_radius_has_no_u_rate() {
        // A meridian of a sphere of radius 3, latitude 0.5 rad up to 1e-4 mm short of the pole.
        // The pole radius is the import tolerance, as the reader passes it; the arc stops a tenth of it short.
        let pole_radius = rumi_core::tolerance::IMPORT_BOOLEAN.length();
        let b = std::f64::consts::FRAC_PI_2 - pole_radius.value() / 10.0 / 3.0;
        let (edge, c, r, a) = meridian(b, false, pole_radius);
        let d = c.derivatives(Param::new(1.0), 1).unwrap();
        assert_eq!(d[1].x.value(), 0.0, "du");
        // A meridian is a great circle: the latitude rate is the edge's speed over the radius.
        let e = edge.derivatives(Param::new(b), 1).unwrap()[1];
        let speed = (e.x.value().powi(2) + e.y.value().powi(2) + e.z.value().powi(2)).sqrt();
        assert!(
            near(
                d[1].y.value(),
                speed * (b - a) / r,
                NURBS_ORACLE.ratio().value()
            ),
            "dv {}",
            d[1].y.value()
        );
    }

    #[test]
    fn a_parameter_past_its_end_by_round_off_evaluates() {
        let (_, c) = rim(0.5, 2.0, false, 0);
        let at = |s: f64| c.evaluate(Param::new(s)).unwrap();
        let slack = rumi_core::tolerance::KNOT_ROUND_OFF.param().value();
        let (end, start) = (at(1.0), at(0.0));
        let (past, before) = (at(1.0 + slack / 2.0), at(-slack / 2.0));
        assert_eq!(
            (past.x.value(), past.y.value()),
            (end.x.value(), end.y.value())
        );
        assert_eq!(
            (before.x.value(), before.y.value()),
            (start.x.value(), start.y.value())
        );
        assert!(c.evaluate(Param::new(1.0 + 1e3 * slack)).is_err());
        assert!(c.evaluate(Param::new(f64::NAN)).is_err());
    }

    #[test]
    fn a_rim_on_a_cylinder_is_its_angle_and_height() {
        let (a, b) = (0.5, 2.0);
        let tol = NURBS_ORACLE.ratio().value();
        for reversed in [false, true] {
            let (edge, c) = rim(a, b, reversed, 0);
            for s in [0.0, 0.2, 0.5, 0.77, 1.0] {
                let t = if reversed {
                    b - s * (b - a)
                } else {
                    a + s * (b - a)
                };
                let q = edge.evaluate(Param::new(t)).unwrap();
                let p = c.evaluate(Param::new(s)).unwrap();
                // The rim is r (cos u, sin u) at height v above the frame's origin.
                assert!(near(3.0 * p.x.value().cos(), q.x.value(), tol), "x at {s}");
                assert!(near(3.0 * p.x.value().sin(), q.y.value(), tol), "y at {s}");
                assert!(near(p.y.value() + 2.0, q.z.value(), tol), "v at {s}");
            }
            let end = |s: f64| c.evaluate(Param::new(s)).unwrap().x.value();
            let (first, last) = if reversed { (b, a) } else { (a, b) };
            assert!(near(end(0.0), first, tol) && near(end(1.0), last, tol));
            assert_eq!(c.degree(), 1);
            assert!(!c.is_rational());
            assert_eq!(c.domain(), (Param::new(0.0), Param::new(1.0)));
            let parts = c.lifted().unwrap();
            assert!(parts.reversed == reversed && parts.periods == (0, 0));
        }
    }

    #[test]
    fn derivatives_match_differences() {
        let (_, c) = rim(0.5, 2.0, false, 0);
        let tol = NURBS_FD_ORACLE.ratio().value();
        let s = 0.4;
        let d = c.derivatives(Param::new(s), 2).unwrap();
        let at = |s: f64| c.evaluate(Param::new(s)).unwrap();
        let h = NURBS_FD_STEP.param().value();
        let (lo, hi) = (at(s - h), at(s + h));
        assert!(
            near(
                d[1].x.value(),
                (hi.x.value() - lo.x.value()) / (2.0 * h),
                tol
            ),
            "u_s"
        );
        assert!(
            near(
                d[1].y.value(),
                (hi.y.value() - lo.y.value()) / (2.0 * h),
                tol
            ),
            "v_s"
        );
        // The second derivative by a wider second difference of points.
        let w = 1000.0 * h;
        let (lo, mid, hi) = (at(s - w), at(s), at(s + w));
        let uss = (hi.x.value() - 2.0 * mid.x.value() + lo.x.value()) / (w * w);
        assert!(
            near(d[2].x.value(), uss, tol),
            "u_ss {} vs {uss}",
            d[2].x.value()
        );
        assert!(c.derivatives(Param::new(s), 3).is_err());
        assert!(c.evaluate(Param::new(1.5)).is_err());
    }

    #[test]
    fn a_trim_across_the_cut_stays_continuous() {
        // 5.5 to 7.0 rad crosses the angle's cut at 2 pi; the reversed trim is the same arc.
        let tol = NURBS_ORACLE.ratio().value();
        for reversed in [false, true] {
            let (_, c) = rim(5.5, 7.0, reversed, 0);
            let mut last = c.evaluate(Param::new(0.0)).unwrap().x.value();
            for k in 1..=200 {
                let s = f64::from(k) / 200.0;
                let u = c.evaluate(Param::new(s)).unwrap().x.value();
                // A jump is a whole period: a step short of half of one is none.
                assert!(
                    (u - last).abs() < std::f64::consts::PI,
                    "jump at {s}: {last} -> {u}"
                );
                last = u;
            }
            let want = if reversed { 5.5 } else { 7.0 };
            assert!(near(last, want, tol), "end {last}");
        }
        // A whole period shifts every sample by 2 pi.
        let (_, c) = rim(0.5, 2.0, false, 0);
        let (_, up) = rim(0.5, 2.0, false, 1);
        let a = c.evaluate(Param::new(0.3)).unwrap().x.value();
        let b = up.evaluate(Param::new(0.3)).unwrap().x.value();
        assert!(near(b - a, TAU, tol));
    }
}
