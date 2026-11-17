//! Analytic surface kinds inside [`Surface`] (spec E1-06, Surface row): plane, cylinder and
//! sphere in their own parameters, with closed-form `evaluate` and `partials`.
//!
//! A kind is stored over a box and keeps the patch it replaces, so `domains`, `spans`, `degrees`
//! and `is_rational` answer as that patch and every consumer runs unchanged.

use crate::analytic::{Frame, axes, cylinder_patch, sphere_patch};
use crate::{Error, Surface};
use rumi_core::Error as CoreError;
use rumi_core::units::{Length, Param, Point3, Vector3};
use std::f64::consts::FRAC_PI_2;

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
    /// `o + r (cos v (cos u x + sin u y) + sin v z)`: `u` the longitude, `v` the latitude.
    Sphere {
        /// Origin and axes; the poles lie on `z_axis`.
        frame: Frame,
        /// The radius.
        radius: Length,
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
    /// `v = +pi/2` when the box reaches them. A plane and a cylinder have none, a patch reports none.
    pub fn poles(&self) -> Vec<Pole> {
        let Some(Analytic::Sphere { frame, radius }) = &self.analytic else {
            return Vec::new();
        };
        let (_, (v0, v1)) = self.domains();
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

    /// Closed-form `[S, S_u, S_v, S_uu, S_uv, S_vv]` prefix for an analytic kind.
    pub(crate) fn analytic_rows(
        &self,
        kind: &Analytic,
        u: Param,
        v: Param,
        order: usize,
    ) -> Result<Vec<V>, CoreError> {
        let ((u0, u1), (v0, v1)) = self.domains();
        for (p, (a, b)) in [(u, (u0, u1)), (v, (v0, v1))] {
            if !(a.value() <= p.value() && p.value() <= b.value()) {
                return Err(Error::OutOfDomain {
                    param: p,
                    first: a,
                    last: b,
                }
                .into());
            }
        }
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
    use rumi_core::tolerance::{NURBS_FD_ORACLE, NURBS_FD_STEP, NURBS_ORACLE, RelTol};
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
}
