//! Analytic surface kinds inside [`Surface`] (spec E1-06, Surface row): plane, cylinder, cone,
//! sphere and torus in their own parameters, with closed-form `evaluate` and `partials`.
//!
//! A kind is stored over a box and keeps the patch it replaces, so `domains`, `spans`, `degrees`
//! and `is_rational` answer as that patch and every consumer runs unchanged.

use crate::analytic::{
    Frame, apex_cone_patch, axes, cone_patch, cylinder_patch, sphere_patch, torus_patch,
};
use crate::{Error, Surface};
use rumi_core::Error as CoreError;
use rumi_core::tolerance::{COINCIDENT, KNOT_ROUND_OFF};
use rumi_core::units::{Length, Param, Point3, Vector3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Which analytic kind a [`Surface`] is, with its frame (orthonormal axes) and radius.
#[derive(Debug, Clone, PartialEq)]
pub enum Analytic {
    /// `o + u x + v y`, both parameters lengths.
    Plane {
        /// Origin and axes; the normal is `z_axis`.
        frame: Frame,
    },
    /// `o + r (cos u x + sin u y) + v z`: `u` the angle, `v` the height.
    Cylinder {
        /// Origin and axes; the axis is `z_axis`.
        frame: Frame,
        /// The radius.
        radius: Length,
    },
    /// `o + (r + v tan a)(cos u x + sin u y) + v z`: `u` the angle, `v` the height; `radius` 0 puts
    /// the apex at the origin (`v = 0`).
    Cone {
        /// Origin and axes; the axis is `z_axis`.
        frame: Frame,
        /// The radius at height 0; 0 for an apex cone.
        radius: Length,
        /// The half angle `a` between the axis and a generator.
        half_angle: Param,
    },
    /// `o + r (cos v (cos u x + sin u y) + sin v z)`: `u` the longitude, `v` the latitude.
    Sphere {
        /// Origin and axes; the poles lie on `z_axis`.
        frame: Frame,
        /// The radius.
        radius: Length,
    },
    /// `o + (R + r cos v)(cos u x + sin u y) + r sin v z`: `u` the angle about the axis, `v` the
    /// tube angle.
    Torus {
        /// Origin and axes; the axis is `z_axis`.
        frame: Frame,
        /// The major radius `R`, axis to tube centre.
        major: Length,
        /// The minor radius `r`, the tube's.
        minor: Length,
    },
}

/// A boundary row of a surface's box that collapses to one point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pole {
    /// The coordinate the row fixes: 0 for `u`, 1 for `v`.
    pub axis: usize,
    /// That coordinate's value, a box end.
    pub value: Param,
    /// The point the row collapses to.
    pub point: Point3,
}

type V = [f64; 3];

fn normalised(frame: &Frame) -> Result<Frame, Error> {
    let (o, [x, _, z]) = axes(frame)?;
    let v = |a: V| Vector3 {
        x: Length::new(a[0]),
        y: Length::new(a[1]),
        z: Length::new(a[2]),
    };
    Ok(Frame {
        origin: Point3 {
            x: Length::new(o[0]),
            y: Length::new(o[1]),
            z: Length::new(o[2]),
        },
        x_axis: v(x),
        z_axis: v(z),
    })
}

impl Surface {
    fn analytic_kind(patch: Surface, kind: Analytic) -> Surface {
        Surface {
            analytic: Some(kind),
            ..patch
        }
    }

    /// A plane through the frame's origin, `u` along `x_axis` over `u` and `v` along `y` over
    /// `v` (lengths, `u.0 < u.1`).
    pub fn plane(frame: &Frame, u: (Length, Length), v: (Length, Length)) -> Result<Self, Error> {
        let frame = normalised(frame)?;
        let (o, [x, y, _]) = axes(&frame)?;
        for (n, (a, b)) in [("u", u), ("v", v)] {
            if !(a.value().is_finite() && b.value().is_finite() && b.value() > a.value()) {
                return Err(Error::Analytic(format!(
                    "plane {n} range is empty or not finite"
                )));
            }
        }
        let at = |s: f64, t: f64| Point3 {
            x: Length::new(o[0] + s * x[0] + t * y[0]),
            y: Length::new(o[1] + s * x[1] + t * y[1]),
            z: Length::new(o[2] + s * x[2] + t * y[2]),
        };
        let (u0, u1, v0, v1) = (u.0.value(), u.1.value(), v.0.value(), v.1.value());
        let ks = |a: f64, b: f64| [a, a, b, b].map(Param::new).to_vec();
        let patch = Surface::new(
            1,
            1,
            ks(u0, u1),
            ks(v0, v1),
            vec![vec![at(u0, v0), at(u0, v1)], vec![at(u1, v0), at(u1, v1)]],
            None,
        )?;
        Ok(Self::analytic_kind(patch, Analytic::Plane { frame }))
    }

    /// A cylinder of `radius` about the frame's z axis, `u` the angle over `angle` (sweep in
    /// `(0, 2 pi]`), `v` the height over `height`.
    pub fn cylinder(
        frame: &Frame,
        radius: Length,
        angle: (Param, Param),
        height: (Length, Length),
    ) -> Result<Self, Error> {
        let patch = cylinder_patch(frame, radius, angle, height)?;
        let frame = normalised(frame)?;
        Ok(Self::analytic_kind(
            patch,
            Analytic::Cylinder { frame, radius },
        ))
    }

    /// A cone about the frame's z axis: radius `radius` at height 0, growing by `tan(half_angle)`
    /// per unit height, `u` the angle over `angle`, `v` the height over `height`. With `radius`
    /// 0 and a height range that has 0 at an end, the apex is that end's row (`v = 0`).
    pub fn cone(
        frame: &Frame,
        radius: Length,
        half_angle: Param,
        angle: (Param, Param),
        height: (Length, Length),
    ) -> Result<Self, Error> {
        let apex = radius.value() == 0.0 && (height.0.value() == 0.0 || height.1.value() == 0.0);
        let patch = if apex {
            apex_cone_patch(frame, half_angle, angle, height)?
        } else {
            cone_patch(frame, radius, half_angle, angle, height)?
        };
        let frame = normalised(frame)?;
        Ok(Self::analytic_kind(
            patch,
            Analytic::Cone {
                frame,
                radius,
                half_angle,
            },
        ))
    }

    /// A torus about the frame's z axis, tube circle of radius `minor` centred `major` from the
    /// axis (`major > minor`), `u` the angle about the axis over `angle`, `v` the tube angle over
    /// `tube` (from the xy plane, outward at 0), each sweep in `(0, 2 pi]`.
    pub fn torus(
        frame: &Frame,
        major: Length,
        minor: Length,
        angle: (Param, Param),
        tube: (Param, Param),
    ) -> Result<Self, Error> {
        let patch = torus_patch(frame, major, minor, angle, tube)?;
        let frame = normalised(frame)?;
        Ok(Self::analytic_kind(
            patch,
            Analytic::Torus {
                frame,
                major,
                minor,
            },
        ))
    }

    /// A sphere of `radius` about the frame's origin, `u` the longitude over `longitude`, `v`
    /// the latitude over `latitude` (within `[-pi/2, pi/2]`).
    pub fn sphere(
        frame: &Frame,
        radius: Length,
        longitude: (Param, Param),
        latitude: (Param, Param),
    ) -> Result<Self, Error> {
        let patch = sphere_patch(frame, radius, longitude, latitude)?;
        let frame = normalised(frame)?;
        Ok(Self::analytic_kind(
            patch,
            Analytic::Sphere { frame, radius },
        ))
    }

    /// The analytic kind and its frame, `None` for a patch.
    pub fn analytic(&self) -> Option<&Analytic> {
        self.analytic.as_ref()
    }

    /// The known collapsed rows inside the box, exact and unsampled: a sphere's `v = -pi/2` and
    /// `v = +pi/2` when the box reaches them, an apex cone's `v = 0` (the apex, the frame's origin)
    /// when the box ends there. A plane, cylinder and torus have none, a patch reports none.
    pub fn poles(&self) -> Vec<Pole> {
        let (_, (v0, v1)) = self.domains();
        let (frame, radius) = match &self.analytic {
            Some(Analytic::Sphere { frame, radius }) => (frame, radius),
            Some(Analytic::Cone { frame, radius, .. }) if radius.value() == 0.0 => {
                return [v0, v1]
                    .into_iter()
                    .filter(|v| v.value() == 0.0)
                    .map(|v| Pole {
                        axis: 1,
                        value: v,
                        point: frame.origin,
                    })
                    .collect();
            }
            _ => return Vec::new(),
        };
        let (o, z, r) = (frame.origin, frame.z_axis, radius.value());
        [(v0.value(), -FRAC_PI_2, -r), (v1.value(), FRAC_PI_2, r)]
            .into_iter()
            .filter(|(v, end, _)| v == end)
            .map(|(v, _, h)| Pole {
                axis: 1,
                value: Param::new(v),
                point: Point3 {
                    x: Length::new(o.x.value() + h * z.x.value()),
                    y: Length::new(o.y.value() + h * z.y.value()),
                    z: Length::new(o.z.value() + h * z.z.value()),
                },
            })
            .collect()
    }

    /// Closed-form inverse: projection onto the plane, `atan2` about the
    /// axis, latitude on the sphere, the foot on the generator line for the cone, the tube angle
    /// `atan2(height, rho - R)` for the torus. Parameters are clamped to the box, an angle wrapped into it
    /// by whole turns (nearest end when the box is partial). On the axis (a pole) the angle is
    /// the guess's `u`, clamped to the box.
    pub(crate) fn analytic_invert(
        &self,
        kind: &Analytic,
        point: Point3,
        guess: (Param, Param),
    ) -> (Param, Param) {
        let ((u0, u1), (v0, v1)) = self.domains();
        let frame = match kind {
            Analytic::Plane { frame }
            | Analytic::Cylinder { frame, .. }
            | Analytic::Cone { frame, .. }
            | Analytic::Sphere { frame, .. }
            | Analytic::Torus { frame, .. } => frame,
        };
        let d = [
            point.x.value() - frame.origin.x.value(),
            point.y.value() - frame.origin.y.value(),
            point.z.value() - frame.origin.z.value(),
        ];
        let col = |a: &Vector3| [a.x.value(), a.y.value(), a.z.value()];
        let dot = |a: V, b: V| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (x, z) = (col(&frame.x_axis), col(&frame.z_axis));
        let y = [
            z[1] * x[2] - z[2] * x[1],
            z[2] * x[0] - z[0] * x[2],
            z[0] * x[1] - z[1] * x[0],
        ];
        let (lx, ly, lz) = (dot(d, x), dot(d, y), dot(d, z));
        let (u0, u1, v0, v1) = (u0.value(), u1.value(), v0.value(), v1.value());
        let rho = lx.hypot(ly);
        let on_axis = rho <= COINCIDENT.length().value();
        // `a` wrapped into `[lo, hi]` by whole turns; the nearer end when the box is partial.
        let wrap = |a: f64, lo: f64, hi: f64| {
            let w = lo + (a - lo).rem_euclid(TAU);
            if w <= hi {
                w
            } else if w - hi <= lo + TAU - w {
                hi
            } else {
                lo
            }
        };
        let angle = |g: f64| wrap(if on_axis { g } else { ly.atan2(lx) }, u0, u1);
        let (u, v) = match kind {
            // The foot on the generator line (rho, height) = (R + v t, v), clamped to the box.
            Analytic::Cone {
                radius, half_angle, ..
            } => {
                let t = half_angle.value().tan();
                let h = ((rho - radius.value()) * t + lz) / (1.0 + t * t);
                (angle(guess.0.value()), h.clamp(v0, v1))
            }
            // The tube angle is the direction from the tube centre circle; on the circle itself
            // (distance 0) the foot is not unique and the tube's outward point stands.
            Analytic::Torus { major, .. } => (
                angle(guess.0.value()),
                wrap(lz.atan2(rho - major.value()), v0, v1),
            ),
            Analytic::Plane { .. } => (lx.clamp(u0, u1), ly.clamp(v0, v1)),
            Analytic::Cylinder { .. } => (angle(guess.0.value()), lz.clamp(v0, v1)),
            Analytic::Sphere { .. } => {
                let lat = if on_axis {
                    FRAC_PI_2.copysign(lz)
                } else {
                    lz.atan2(rho)
                };
                (angle(guess.0.value()), lat.clamp(v0, v1))
            }
        };
        (Param::new(u), Param::new(v))
    }

    /// Closed-form `[S, S_u, S_v, S_uu, S_uv, S_vv]` prefix for an analytic kind.
    pub(crate) fn analytic_rows(
        &self,
        kind: &Analytic,
        u: Param,
        v: Param,
        order: usize,
    ) -> Result<Vec<V>, CoreError> {
        let ((u0, u1), (v0, v1)) = self.domains();
        // The relative slack `basis::span_index` gives a patch: round-off past an end is that end.
        let slack = KNOT_ROUND_OFF.param().value();
        let mut ends = [0.0; 2];
        for (k, (p, (a, b))) in [(u, (u0, u1)), (v, (v0, v1))].into_iter().enumerate() {
            let (x, a_, b_) = (p.value(), a.value(), b.value());
            let tolerance = slack * a_.abs().max(b_.abs()).max(b_ - a_);
            if x.is_nan() || x < a_ - tolerance || x > b_ + tolerance {
                return Err(Error::OutOfDomain {
                    param: p,
                    first: a,
                    last: b,
                }
                .into());
            }
            ends[k] = x.clamp(a_, b_);
        }
        let (u, v) = (Param::new(ends[0]), Param::new(ends[1]));
        let (u, v) = (u.value(), v.value());
        let (su, cu, sv, cv) = (u.sin(), u.cos(), v.sin(), v.cos());
        // Local components (along x, y, z) of S - origin and its partials.
        let (frame, local): (&Frame, Vec<V>) = match kind {
            Analytic::Plane { frame } => (
                frame,
                vec![
                    [u, v, 0.0],
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [0.0; 3],
                    [0.0; 3],
                    [0.0; 3],
                ],
            ),
            Analytic::Cylinder { frame, radius } => {
                let r = radius.value();
                (
                    frame,
                    vec![
                        [r * cu, r * su, v],
                        [-r * su, r * cu, 0.0],
                        [0.0, 0.0, 1.0],
                        [-r * cu, -r * su, 0.0],
                        [0.0; 3],
                        [0.0; 3],
                    ],
                )
            }
            Analytic::Cone {
                frame,
                radius,
                half_angle,
            } => {
                let t = half_angle.value().tan();
                let rr = radius.value() + v * t;
                (
                    frame,
                    vec![
                        [rr * cu, rr * su, v],
                        [-rr * su, rr * cu, 0.0],
                        [t * cu, t * su, 1.0],
                        [-rr * cu, -rr * su, 0.0],
                        [-t * su, t * cu, 0.0],
                        [0.0; 3],
                    ],
                )
            }
            Analytic::Torus {
                frame,
                major,
                minor,
            } => {
                let (r, rho) = (minor.value(), major.value() + minor.value() * cv);
                (
                    frame,
                    vec![
                        [rho * cu, rho * su, r * sv],
                        [-rho * su, rho * cu, 0.0],
                        [-r * sv * cu, -r * sv * su, r * cv],
                        [-rho * cu, -rho * su, 0.0],
                        [r * sv * su, -r * sv * cu, 0.0],
                        [-r * cv * cu, -r * cv * su, -r * sv],
                    ],
                )
            }
            Analytic::Sphere { frame, radius } => {
                let r = radius.value();
                (
                    frame,
                    vec![
                        [r * cv * cu, r * cv * su, r * sv],
                        [-r * cv * su, r * cv * cu, 0.0],
                        [-r * sv * cu, -r * sv * su, r * cv],
                        [-r * cv * cu, -r * cv * su, 0.0],
                        [r * sv * su, -r * sv * cu, 0.0],
                        [-r * cv * cu, -r * cv * su, -r * sv],
                    ],
                )
            }
        };
        let x = [
            frame.x_axis.x.value(),
            frame.x_axis.y.value(),
            frame.x_axis.z.value(),
        ];
        let z = [
            frame.z_axis.x.value(),
            frame.z_axis.y.value(),
            frame.z_axis.z.value(),
        ];
        let y = [
            z[1] * x[2] - z[2] * x[1],
            z[2] * x[0] - z[0] * x[2],
            z[0] * x[1] - z[1] * x[0],
        ];
        let o = [
            frame.origin.x.value(),
            frame.origin.y.value(),
            frame.origin.z.value(),
        ];
        Ok(local
            .into_iter()
            .take(order_len(order))
            .enumerate()
            .map(|(i, l)| {
                let base = if i == 0 { o } else { [0.0; 3] };
                std::array::from_fn(|k| base[k] + l[0] * x[k] + l[1] * y[k] + l[2] * z[k])
            })
            .collect())
    }
}

/// Rows in the prefix for a derivative order: 1, 3 or 6.
fn order_len(order: usize) -> usize {
    [1, 3, 6][order]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::{COINCIDENT, NURBS_FD_ORACLE, NURBS_FD_STEP, NURBS_ORACLE, RelTol};
    use std::f64::consts::PI;

    fn frame() -> Frame {
        let v = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        Frame {
            origin: Point3 {
                x: Length::new(1.0),
                y: Length::new(-2.0),
                z: Length::new(0.5),
            },
            x_axis: v(1.0, 1.0, 0.0),
            z_axis: v(0.0, 0.0, 2.0),
        }
    }
    fn sphere(lat: (f64, f64)) -> Surface {
        Surface::sphere(
            &frame(),
            Length::new(3.0),
            (Param::new(0.0), Param::new(PI)),
            (Param::new(lat.0), Param::new(lat.1)),
        )
        .unwrap()
    }
    fn arr(v: &Vector3) -> [f64; 3] {
        [v.x.value(), v.y.value(), v.z.value()]
    }

    #[test]
    fn analytic_box_takes_knot_round_off_as_a_patch_does() {
        use rumi_core::tolerance::KNOT_ROUND_OFF;
        let (a, h) = (
            (Param::new(0.25), Param::new(1.75)),
            (Length::new(-1.0), Length::new(3.0)),
        );
        let cyl = Surface::cylinder(&frame(), Length::new(2.0), a, h).unwrap();
        let patch = cylinder_patch(&frame(), Length::new(2.0), a, h).unwrap();
        let slack = 0.5 * KNOT_ROUND_OFF.param().value();
        let p = Param::new;
        for (u, v, eu, ev) in [
            (a.0.value() - slack, 0.0, a.0.value(), 0.0),
            (a.1.value() + slack, 0.0, a.1.value(), 0.0),
            (1.0, h.0.value() - slack, 1.0, h.0.value()),
            (1.0, h.1.value() + slack, 1.0, h.1.value()),
        ] {
            let got = cyl.evaluate(p(u), p(v)).unwrap();
            let want = cyl.evaluate(p(eu), p(ev)).unwrap();
            assert_eq!(
                [got.x.value(), got.y.value(), got.z.value()],
                [want.x.value(), want.y.value(), want.z.value()],
                "({u}, {v})"
            );
            assert!(patch.evaluate(p(u), p(v)).is_ok());
            assert!(cyl.partials(p(u), p(v), 2).is_ok());
        }
        for (u, v) in [
            (0.0, 0.0),
            (2.0, 0.0),
            (1.0, -1.1),
            (1.0, 3.1),
            (f64::NAN, 0.0),
        ] {
            for s in [&cyl, &patch] {
                assert!(s.evaluate(p(u), p(v)).is_err(), "({u}, {v})");
            }
        }
    }

    #[test]
    fn sphere_partials_match_differences() {
        let s = sphere((-1.0, 1.0));
        let (u, v) = (0.7, 0.3);
        let h = NURBS_FD_STEP.param().value();
        let near =
            |a: f64, b: f64, tol: RelTol| (a - b).abs() <= tol.ratio().value() * b.abs().max(1.0);
        let rows = |u: f64, v: f64, o: usize| s.partials(Param::new(u), Param::new(v), o).unwrap();
        let at = |u: f64, v: f64| arr(&rows(u, v, 0)[0]);
        let p = rows(u, v, 2);
        // Mid-angle is off the rational patch's knots: the point is on the sphere, to rounding.
        let c = [1.0, -2.0, 0.5];
        let d = at(u, v);
        let rad = (0..3).map(|k| (d[k] - c[k]).powi(2)).sum::<f64>().sqrt();
        assert!(near(rad, 3.0, NURBS_ORACLE), "radius {rad}");
        // The parameters are angles: x = r cos v cos u about the unit frame axes (x rotated 45 deg).
        let (a, b) = (3.0 * v.cos() * u.cos(), 3.0 * v.cos() * u.sin());
        let e = std::f64::consts::FRAC_1_SQRT_2;
        let want = [
            c[0] + a * e - b * e,
            c[1] + a * e + b * e,
            c[2] + 3.0 * v.sin(),
        ];
        for k in 0..3 {
            assert!(
                near(d[k], want[k], NURBS_ORACLE),
                "component {k}: {} vs {}",
                d[k],
                want[k]
            );
        }
        // First partials by central difference of points, second by central difference of the
        // closed-form first partials.
        let first = |u: f64, v: f64| (arr(&rows(u, v, 1)[1]), arr(&rows(u, v, 1)[2]));
        for k in 0..3 {
            let su = (at(u + h, v)[k] - at(u - h, v)[k]) / (2.0 * h);
            let sv = (at(u, v + h)[k] - at(u, v - h)[k]) / (2.0 * h);
            let suu = (first(u + h, v).0[k] - first(u - h, v).0[k]) / (2.0 * h);
            let suv = (first(u, v + h).0[k] - first(u, v - h).0[k]) / (2.0 * h);
            let svv = (first(u, v + h).1[k] - first(u, v - h).1[k]) / (2.0 * h);
            for (got, want) in [
                (arr(&p[1])[k], su),
                (arr(&p[2])[k], sv),
                (arr(&p[3])[k], suu),
                (arr(&p[4])[k], suv),
                (arr(&p[5])[k], svv),
            ] {
                assert!(
                    near(got, want, NURBS_FD_ORACLE),
                    "component {k}: {got} vs {want}"
                );
            }
        }
        assert!(s.partials(Param::new(PI + 0.1), Param::new(v), 0).is_err());
    }

    #[test]
    fn torus_partials_match_differences() {
        let t = Surface::torus(
            &frame(),
            Length::new(5.0),
            Length::new(2.0),
            (Param::new(0.0), Param::new(PI)),
            (Param::new(-1.0), Param::new(2.0)),
        )
        .unwrap();
        assert!(matches!(t.analytic(), Some(Analytic::Torus { .. })));
        let (u, v): (f64, f64) = (0.7, 0.3);
        let h = NURBS_FD_STEP.param().value();
        let near =
            |a: f64, b: f64, tol: RelTol| (a - b).abs() <= tol.ratio().value() * b.abs().max(1.0);
        let rows = |u: f64, v: f64, o: usize| t.partials(Param::new(u), Param::new(v), o).unwrap();
        let at = |u: f64, v: f64| arr(&rows(u, v, 0)[0]);
        let p = rows(u, v, 2);
        // x = (R + r cos v) cos u about the unit frame axes (x rotated 45 deg), z = r sin v.
        let rho = 5.0 + 2.0 * v.cos();
        let (a, b) = (rho * u.cos(), rho * u.sin());
        let e = std::f64::consts::FRAC_1_SQRT_2;
        let want = [
            1.0 + a * e - b * e,
            -2.0 + a * e + b * e,
            0.5 + 2.0 * v.sin(),
        ];
        let d = at(u, v);
        for k in 0..3 {
            assert!(near(d[k], want[k], NURBS_ORACLE), "point {k}");
        }
        let first = |u: f64, v: f64| (arr(&rows(u, v, 1)[1]), arr(&rows(u, v, 1)[2]));
        for k in 0..3 {
            let su = (at(u + h, v)[k] - at(u - h, v)[k]) / (2.0 * h);
            let sv = (at(u, v + h)[k] - at(u, v - h)[k]) / (2.0 * h);
            let suu = (first(u + h, v).0[k] - first(u - h, v).0[k]) / (2.0 * h);
            let suv = (first(u, v + h).0[k] - first(u, v - h).0[k]) / (2.0 * h);
            let svv = (first(u, v + h).1[k] - first(u, v - h).1[k]) / (2.0 * h);
            for (got, want) in [
                (arr(&p[1])[k], su),
                (arr(&p[2])[k], sv),
                (arr(&p[3])[k], suu),
                (arr(&p[4])[k], suv),
                (arr(&p[5])[k], svv),
            ] {
                assert!(
                    near(got, want, NURBS_FD_ORACLE),
                    "component {k}: {got} vs {want}"
                );
            }
        }
        assert!(t.poles().is_empty());
        assert!(t.partials(Param::new(PI + 0.1), Param::new(v), 0).is_err());
    }

    #[test]
    fn apex_is_an_exact_row() {
        let ha = Param::new(0.4);
        let ang = (Param::new(0.0), Param::new(PI));
        let apex = |h: (f64, f64)| {
            Surface::cone(
                &frame(),
                Length::new(0.0),
                ha,
                ang,
                (Length::new(h.0), Length::new(h.1)),
            )
            .unwrap()
        };
        let c = apex((0.0, 2.0));
        assert!(matches!(c.analytic(), Some(Analytic::Cone { .. })));
        let poles = c.poles();
        assert_eq!(poles.len(), 1);
        assert_eq!((poles[0].axis, poles[0].value.value()), (1, 0.0));
        assert_eq!(
            arr(&Vector3 {
                x: poles[0].point.x,
                y: poles[0].point.y,
                z: poles[0].point.z
            }),
            [1.0, -2.0, 0.5]
        );
        // Every point of the row is the apex, and the surface is the cone r = v tan(ha).
        for u in [0.0, 1.0, PI] {
            let p = c.evaluate(Param::new(u), Param::new(0.0)).unwrap();
            assert_eq!(
                arr(&Vector3 {
                    x: p.x,
                    y: p.y,
                    z: p.z
                }),
                [1.0, -2.0, 0.5]
            );
        }
        let q = arr(&rows_point(&c, 0.5, 1.5));
        let r = 1.5 * 0.4_f64.tan();
        let e = std::f64::consts::FRAC_1_SQRT_2;
        let (a, b) = (r * 0.5_f64.cos(), r * 0.5_f64.sin());
        let want = [1.0 + a * e - b * e, -2.0 + a * e + b * e, 0.5 + 1.5];
        for k in 0..3 {
            assert!(
                (q[k] - want[k]).abs() <= NURBS_ORACLE.ratio().value() * want[k].abs().max(1.0)
            );
        }
        // The apex at the far end, and a cone that stops short of it, or with a radius.
        let down = Surface::cone(
            &frame(),
            Length::new(0.0),
            Param::new(-0.4),
            ang,
            (Length::new(-2.0), Length::new(0.0)),
        );
        assert_eq!(down.unwrap().poles()[0].value.value(), 0.0);
        let short = Surface::cone(
            &frame(),
            Length::new(0.0),
            ha,
            ang,
            (Length::new(0.5), Length::new(2.0)),
        );
        assert!(short.unwrap().poles().is_empty());
        let wide = Surface::cone(
            &frame(),
            Length::new(1.0),
            ha,
            ang,
            (Length::new(0.0), Length::new(2.0)),
        );
        assert!(wide.unwrap().poles().is_empty());
    }

    fn rows_point(s: &Surface, u: f64, v: f64) -> Vector3 {
        let p = s.evaluate(Param::new(u), Param::new(v)).unwrap();
        Vector3 {
            x: p.x,
            y: p.y,
            z: p.z,
        }
    }

    #[test]
    fn sphere_poles_are_exact_rows() {
        let s = sphere((-FRAC_PI_2, FRAC_PI_2));
        let poles = s.poles();
        assert_eq!(poles.len(), 2);
        assert_eq!((poles[0].axis, poles[0].value.value()), (1, -FRAC_PI_2));
        assert_eq!((poles[1].axis, poles[1].value.value()), (1, FRAC_PI_2));
        // frame z is +Z, origin (1, -2, 0.5), r = 3
        assert_eq!(
            arr(&Vector3 {
                x: poles[1].point.x,
                y: poles[1].point.y,
                z: poles[1].point.z
            }),
            [1.0, -2.0, 3.5]
        );
        assert_eq!(poles[0].point.z.value(), -2.5);
        assert_eq!(sphere((-1.0, FRAC_PI_2)).poles().len(), 1);
        assert!(sphere((-1.0, 1.0)).poles().is_empty());
    }

    fn pt(c: [f64; 3]) -> Point3 {
        Point3 {
            x: Length::new(c[0]),
            y: Length::new(c[1]),
            z: Length::new(c[2]),
        }
    }

    #[test]
    fn cylinder_inverts_any_turn_into_its_box() {
        let f = Frame {
            origin: pt([0.0; 3]),
            x_axis: Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let c = Surface::cylinder(
            &f,
            Length::new(2.0),
            (Param::new(0.0), Param::new(2.0 * PI)),
            (Length::new(-1.0), Length::new(4.0)),
        )
        .unwrap();
        let g = (Param::new(1.0), Param::new(0.0));
        for a in [0.7_f64, 0.7 + 2.0 * PI, 0.7 - 2.0 * PI, -0.3] {
            let p = pt([5.0 * a.cos(), 5.0 * a.sin(), 1.5]);
            let (u, v) = c.invert(p, g).unwrap();
            let want = a.rem_euclid(2.0 * PI);
            assert!(
                (u.value() - want).abs() <= NURBS_ORACLE.ratio().value() * want.abs().max(1.0),
                "u {} vs {want}",
                u.value()
            );
            assert_eq!(v.value(), 1.5);
        }
    }

    #[test]
    fn analytic_invert_returns_its_pair_on_every_kind() {
        let f = frame();
        let pr = |a: f64, b: f64| (Param::new(a), Param::new(b));
        let l = |a: f64, b: f64| (Length::new(a), Length::new(b));
        let surfaces = [
            Surface::plane(&f, l(-2.0, 2.0), l(-3.0, 3.0)).unwrap(),
            Surface::cylinder(&f, Length::new(2.0), pr(0.0, PI), l(-1.0, 4.0)).unwrap(),
            Surface::cone(
                &f,
                Length::new(1.0),
                Param::new(0.3),
                pr(0.0, PI),
                l(0.5, 3.0),
            )
            .unwrap(),
            sphere((-1.0, 1.0)),
            Surface::torus(
                &f,
                Length::new(5.0),
                Length::new(1.0),
                pr(0.0, PI),
                pr(0.0, 2.0),
            )
            .unwrap(),
        ];
        for s in &surfaces {
            let ((u0, u1), (v0, v1)) = s.domains();
            let at = pr(
                0.5 * (u0.value() + u1.value()),
                0.5 * (v0.value() + v1.value()),
            );
            let p = s.evaluate(at.0, at.1).unwrap();
            let kind = s.analytic.as_ref().unwrap();
            let (u, v): (Param, Param) = s.analytic_invert(kind, p, pr(u0.value(), v0.value()));
            let q = s.evaluate(u, v).unwrap();
            let d = ((p.x.value() - q.x.value()).powi(2)
                + (p.y.value() - q.y.value()).powi(2)
                + (p.z.value() - q.z.value()).powi(2))
            .sqrt();
            assert!(d <= COINCIDENT.length().value(), "distance {d}");
        }
    }

    #[test]
    fn sphere_pole_inverts_to_its_row() {
        let s = sphere((-FRAC_PI_2, FRAC_PI_2));
        let top = s.poles()[1].point;
        let (u, v) = s.invert(top, (Param::new(1.2), Param::new(0.3))).unwrap();
        assert_eq!((u.value(), v.value()), (1.2, FRAC_PI_2));
        // Sideways off the pole by half the coincidence distance is still the pole row.
        let mut near_top = top;
        near_top.x = Length::new(near_top.x.value() + COINCIDENT.length().value() / 2.0);
        let (u, v) = s
            .invert(near_top, (Param::new(1.2), Param::new(0.3)))
            .unwrap();
        assert_eq!((u.value(), v.value()), (1.2, FRAC_PI_2));
    }

    #[test]
    fn apex_inverts_to_its_row() {
        let c = Surface::cone(
            &frame(),
            Length::new(0.0),
            Param::new(0.4),
            (Param::new(0.0), Param::new(PI)),
            (Length::new(0.0), Length::new(2.0)),
        )
        .unwrap();
        let apex = c.poles()[0].point;
        let (u, v) = c.invert(apex, (Param::new(1.2), Param::new(1.0))).unwrap();
        assert_eq!((u.value(), v.value()), (1.2, 0.0));
        // Off the apex the cone inverts to the angle and height of a surface point.
        let on = c.evaluate(Param::new(0.5), Param::new(1.5)).unwrap();
        let (u, v) = c.invert(on, (Param::new(2.9), Param::new(0.1))).unwrap();
        let tol = NURBS_ORACLE.ratio().value();
        assert!((u.value() - 0.5).abs() <= tol && (v.value() - 1.5).abs() <= tol);
    }

    #[test]
    fn torus_inverts_across_its_tube_cut() {
        let t = |tube: (f64, f64)| {
            Surface::torus(
                &frame(),
                Length::new(3.0),
                Length::new(1.0),
                (Param::new(0.0), Param::new(2.0 * PI)),
                (Param::new(tube.0), Param::new(tube.1)),
            )
            .unwrap()
        };
        let tol = NURBS_ORACLE.ratio().value();
        let g = (Param::new(0.1), Param::new(0.1));
        // The tube angle -0.4 sits across the cut of a box starting at 0: it inverts to 2 pi - 0.4.
        let full = t((0.0, 2.0 * PI));
        let on = full
            .evaluate(Param::new(1.0), Param::new(2.0 * PI - 0.4))
            .unwrap();
        let (u, v) = full.invert(on, g).unwrap();
        assert!((u.value() - 1.0).abs() <= tol, "u {}", u.value());
        assert!(
            (v.value() - (2.0 * PI - 0.4)).abs() <= tol,
            "v {}",
            v.value()
        );
        // A box that straddles the cut keeps the negative angle.
        let band = t((-1.0, 1.0));
        let on = band.evaluate(Param::new(4.0), Param::new(-0.4)).unwrap();
        let (u, v) = band.invert(on, g).unwrap();
        assert!((u.value() - 4.0).abs() <= tol && (v.value() + 0.4).abs() <= tol);
    }
}
