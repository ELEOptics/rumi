//! Point inversion on a surface: Newton on `|S(u, v) - P|`, Piegl and Tiller §6.1.

use crate::{Error, Surface};
use rumi_core::tolerance::{COINCIDENT, INVERT_COSINE, INVERT_POINT};
use rumi_core::units::{Param, Point3};

/// Newton steps before giving up. Quadratic convergence needs a handful from a guess in the right
/// patch; this is a stop for a divergent or cycling iterate, not a tolerance.
const MAX_ITERATIONS: usize = 100;

/// Smallest fraction of a Newton step tried when the full step lengthens the distance: 2^-30.
const BACKTRACK_FLOOR: f64 = 9.3e-10;

type V = [f64; 3];

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}

/// One parameter direction: its domain and whether the surface closes on itself along it.
#[derive(Clone, Copy)]
struct Axis {
    lo: f64,
    hi: f64,
    closed: bool,
}

impl Axis {
    /// Wrapped into the domain when closed, else clamped to it.
    fn fit(self, t: f64) -> f64 {
        if self.closed {
            self.lo + (t - self.lo).rem_euclid(self.hi - self.lo)
        } else {
            t.clamp(self.lo, self.hi)
        }
    }
    /// True when `t` is on an open edge and the residual `r = S - P` pushes the iterate out of the
    /// domain: moving inward would only lengthen it (`s` is the tangent along this axis).
    fn pinned(self, t: f64, s: V, r: V) -> bool {
        let g = dot(s, r);
        !self.closed && ((t == self.lo && g > 0.0) || (t == self.hi && g < 0.0))
    }
}

impl Surface {
    /// True when the surface closes along `u` (else `v`): its two end edges coincide.
    fn closes(&self, along_u: bool) -> Result<bool, Error> {
        let ((u0, u1), (v0, v1)) = self.domains();
        let coincident = COINCIDENT.length().value();
        let eval = |u, v| {
            self.evaluate(u, v)
                .map_err(|e| Error::Inversion(e.to_string()))
        };
        for f in [0.0, 0.5, 1.0] {
            let (p, q) = if along_u {
                let v = Param::new(v0.value() + f * (v1.value() - v0.value()));
                (eval(u0, v)?, eval(u1, v)?)
            } else {
                let u = Param::new(u0.value() + f * (u1.value() - u0.value()));
                (eval(u, v0)?, eval(u, v1)?)
            };
            let d = [
                p.x.value() - q.x.value(),
                p.y.value() - q.y.value(),
                p.z.value() - q.z.value(),
            ];
            if norm(d) > coincident {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The parameters `(u, v)` of the point on the surface nearest `point`, found by Newton from
    /// `guess` (Piegl and Tiller §6.1). Stops on `INVERT_POINT` (the iterate is on the point),
    /// `INVERT_COSINE` (the residual is normal to the surface), a step that moves the point by less
    /// than `INVERT_POINT`, or a step that leaves the iterate where clamping to the domain put it
    /// (the nearest point is on the edge). A parameter is clamped to the domain, wrapped across the
    /// seam in a closed direction. A singular Jacobian (pole, apex) or no convergence is
    /// `Error::Inversion`. A plane, cylinder, cone, sphere or torus inverts in closed form (`Surface::analytic`),
    /// never failing, a pole or apex keeping the guess's `u`.
    pub fn invert(&self, point: Point3, guess: (Param, Param)) -> Result<(Param, Param), Error> {
        if let Some(kind) = &self.analytic {
            return Ok(self.analytic_invert(kind, point, guess));
        }
        let ((u0, u1), (v0, v1)) = self.domains();
        let axis_u = Axis {
            lo: u0.value(),
            hi: u1.value(),
            closed: self.closes(true)?,
        };
        let axis_v = Axis {
            lo: v0.value(),
            hi: v1.value(),
            closed: self.closes(false)?,
        };
        let target = [point.x.value(), point.y.value(), point.z.value()];
        let eps_point = INVERT_POINT.length().value();
        let eps_cos = INVERT_COSINE.ratio().value();
        let fail = |e: rumi_core::Error| Error::Inversion(e.to_string());
        let (mut u, mut v) = (axis_u.fit(guess.0.value()), axis_v.fit(guess.1.value()));
        let mut converged = false;
        for _ in 0..MAX_ITERATIONS {
            let d = self
                .partial_rows(Param::new(u), Param::new(v), 2)
                .map_err(fail)?;
            let r: V = std::array::from_fn(|i| d[0][i] - target[i]);
            let (su, sv, suu, suv, svv) = (d[1], d[2], d[3], d[4], d[5]);
            let rn = norm(r);
            // Test 1: the iterate is on the point.
            if rn <= eps_point {
                converged = true;
                break;
            }
            // Test 2: the residual is normal to the surface, or pinned against an edge.
            let (fu, fv) = (dot(su, r), dot(sv, r));
            let flat = |f: f64, s: V| norm(s) == 0.0 || f.abs() <= eps_cos * norm(s) * rn;
            if (flat(fu, su) || axis_u.pinned(u, su, r))
                && (flat(fv, sv) || axis_v.pinned(v, sv, r))
            {
                converged = true;
                break;
            }
            // Newton's Jacobian J (du, dv) = -(S_u . r, S_v . r); where it is not positive definite
            // (a far guess on a curved patch: the step would climb to a maximum) drop the second
            // derivative terms, which is the always positive definite Gauss-Newton matrix.
            let mut j00 = dot(su, su) + dot(r, suu);
            let mut j01 = dot(su, sv) + dot(r, suv);
            let mut j11 = dot(sv, sv) + dot(r, svv);
            if j00 <= 0.0 || j00 * j11 - j01 * j01 <= 0.0 {
                (j00, j01, j11) = (dot(su, su), dot(su, sv), dot(sv, sv));
            }
            let det = j00 * j11 - j01 * j01;
            let (pu, pv) = (axis_u.pinned(u, su, r), axis_v.pinned(v, sv, r));
            // An axis pinned against its edge stays; the other moves alone.
            let (du, dv) = match (pu, pv) {
                (true, _) if j11 > 0.0 => (0.0, -fv / j11),
                (_, true) if j00 > 0.0 => (-fu / j00, 0.0),
                _ if det.is_finite() && det > 0.0 => {
                    ((-fu * j11 + fv * j01) / det, (-fv * j00 + fu * j01) / det)
                }
                _ => {
                    return Err(Error::Inversion(format!(
                        "singular Jacobian at ({u}, {v}), a pole or an apex"
                    )));
                }
            };
            // Backtrack until the distance does not grow.
            let gap2 = |u: f64, v: f64| -> Result<f64, Error> {
                let s = self
                    .partial_rows(Param::new(u), Param::new(v), 0)
                    .map_err(fail)?;
                Ok(norm(std::array::from_fn(|i| s[0][i] - target[i])).powi(2))
            };
            let here = rn * rn;
            let mut t = 1.0;
            let mut next = None;
            while t >= BACKTRACK_FLOOR {
                let (cu, cv) = (axis_u.fit(u + t * du), axis_v.fit(v + t * dv));
                if gap2(cu, cv)? <= here {
                    next = Some((cu, cv, t));
                    break;
                }
                t /= 2.0;
            }
            // No step shortens the distance: this is the minimum to round-off.
            let Some((u_new, v_new, t)) = next else {
                converged = true;
                break;
            };
            // Test 4: the step moves the point by less than the coincidence distance.
            let moved: V = std::array::from_fn(|i| t * (du * su[i] + dv * sv[i]));
            let stalled = u_new == u && v_new == v;
            (u, v) = (u_new, v_new);
            if stalled || norm(moved) <= eps_point {
                converged = true;
                break;
            }
        }
        if converged {
            Ok((Param::new(u), Param::new(v)))
        } else {
            Err(Error::Inversion(format!(
                "no convergence in {MAX_ITERATIONS} steps, stopped at ({u}, {v})"
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Frame, cylinder_patch};
    use rumi_core::tolerance::INVERT_POINT;
    use rumi_core::units::{Length, Vector3};

    fn p(v: f64) -> Param {
        Param::new(v)
    }
    fn l(v: f64) -> Length {
        Length::new(v)
    }
    fn pt(c: [f64; 3]) -> Point3 {
        Point3 {
            x: l(c[0]),
            y: l(c[1]),
            z: l(c[2]),
        }
    }
    fn tol() -> f64 {
        INVERT_POINT.length().value()
    }

    #[test]
    fn plane_point_inverts_exactly() {
        // P(u, v) = O + u a + v b over [0, 1]^2, a and b not perpendicular nor unit.
        let (o, a, b) = ([1.0, -2.0, 3.0], [2.0, 0.5, 0.0], [0.3, 1.5, 1.0]);
        let at =
            |u: f64, v: f64| -> [f64; 3] { std::array::from_fn(|i| o[i] + u * a[i] + v * b[i]) };
        let k = [0.0, 0.0, 1.0, 1.0].map(p).to_vec();
        let net = vec![
            vec![pt(at(0.0, 0.0)), pt(at(0.0, 1.0))],
            vec![pt(at(1.0, 0.0)), pt(at(1.0, 1.0))],
        ];
        let s = Surface::new(1, 1, k.clone(), k, net, None).unwrap();
        let (u, v) = s.invert(pt(at(0.3, 0.7)), (p(0.9), p(0.1))).unwrap();
        assert!((u.value() - 0.3).abs() <= tol(), "u = {}", u.value());
        assert!((v.value() - 0.7).abs() <= tol(), "v = {}", v.value());
        // A point off the plane inverts to its foot, the closest point.
        let n = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let q: [f64; 3] = std::array::from_fn(|i| at(0.6, 0.2)[i] + n[i]);
        let (u, v) = s.invert(pt(q), (p(0.1), p(0.9))).unwrap();
        assert!((u.value() - 0.6).abs() <= tol() && (v.value() - 0.2).abs() <= tol());
        // A point beyond the edge clamps to it.
        let (u, _) = s.invert(pt(at(1.5, 0.5)), (p(0.5), p(0.5))).unwrap();
        assert_eq!(u, p(1.0));
    }

    #[test]
    fn cylinder_point_inverts_to_its_angle() {
        let f = Frame {
            origin: pt([1.0, -2.0, 3.0]),
            x_axis: Vector3 {
                x: l(1.0),
                y: l(0.0),
                z: l(0.0),
            },
            z_axis: Vector3 {
                x: l(0.0),
                y: l(0.0),
                z: l(1.0),
            },
        };
        let r = 2.0;
        let on = |ang: f64, h: f64| pt([1.0 + r * ang.cos(), -2.0 + r * ang.sin(), 3.0 + h]);
        // Half turn: the knots sit at 0, pi/2, pi, where the parameter is the angle.
        let s = cylinder_patch(
            &f,
            l(r),
            (p(0.0), p(std::f64::consts::PI)),
            (l(0.0), l(5.0)),
        )
        .unwrap();
        let half_pi = std::f64::consts::FRAC_PI_2;
        let (u, v) = s.invert(on(half_pi, 4.0), (p(0.3), p(1.0))).unwrap();
        assert!((u.value() - half_pi).abs() <= tol(), "u = {}", u.value());
        assert!((v.value() - 4.0).abs() <= tol());
        // Off a knot the parameter is not the angle, but the surface point there is the target.
        let target = on(1.0, 2.5);
        let (u, v) = s.invert(target, (p(2.5), p(0.5))).unwrap();
        let q = s.evaluate(u, v).unwrap();
        let d = ((q.x.value() - target.x.value()).powi(2)
            + (q.y.value() - target.y.value()).powi(2)
            + (q.z.value() - target.z.value()).powi(2))
        .sqrt();
        assert!(d <= tol(), "gap {d}");
        // A full turn is closed: a point just past the seam inverts near u = 0, not stuck at 2 pi.
        let full = cylinder_patch(
            &f,
            l(r),
            (p(0.0), p(std::f64::consts::TAU)),
            (l(0.0), l(5.0)),
        )
        .unwrap();
        let (u, _) = full.invert(on(0.1, 1.0), (p(6.2), p(1.0))).unwrap();
        assert!(u.value() < 0.5, "u = {}", u.value());
    }
}
