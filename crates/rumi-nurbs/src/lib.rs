//! NURBS curves and surfaces (spec E1-05, `CONVENTIONS.md` NURBS and surfaces).
//!
//! Constructors check degree, knots, control points and weights; a value that exists passes every
//! check. Curves and surfaces evaluate to second order; a higher order returns
//! `rumi_core::Error::NotImplemented`.

mod analytic;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "tested against the paper; no evaluator needs the rest of it"
    )
)]
mod basis;
mod curve;
mod inversion;
mod lifted;
mod own;
mod surface;

pub use analytic::{
    Frame, apex_cone_patch, circle_arc_2d, circle_arc_3d, cone_patch, cylinder_patch,
    ellipse_arc_3d, sphere_patch, torus_patch,
};
pub use lifted::Lifted;
pub use own::{Analytic, Pole};

use rumi_core::Error as CoreError;
use rumi_core::units::{Length, Param, Point2, Point3, Ratio, Vector2, Vector3};

/// Why a curve or surface was rejected, or a parameter refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Degree below 1.
    #[error("degree {0} is below 1")]
    Degree(usize),
    /// Knot vector of the wrong length, decreasing, non-finite or with an empty domain.
    #[error("knots: {0}")]
    Knots(String),
    /// Too few, ragged or non-finite control points.
    #[error("control points: {0}")]
    ControlPoints(String),
    /// Weights of the wrong count or shape, not finite, or not strictly positive.
    #[error("weights: {0}")]
    Weights(String),
    /// An analytic constructor refused its input (radius, angle range, frame, height range).
    #[error("analytic shape: {0}")]
    Analytic(String),
    /// Point inversion did not converge.
    #[error("inversion: {0}")]
    Inversion(String),
    /// An evaluation parameter outside the domain.
    #[error("parameter {} outside [{}, {}]", .param.value(), .first.value(), .last.value())]
    OutOfDomain {
        /// The offending parameter.
        param: Param,
        /// Domain start.
        first: Param,
        /// Domain end.
        last: Param,
    },
}

impl From<Error> for CoreError {
    fn from(e: Error) -> Self {
        CoreError::Failed {
            what: "nurbs",
            detail: e.to_string(),
        }
    }
}

/// Highest curve derivative order the public API serves (spec E1-05 Inputs).
const MAX_DERIVATIVE_ORDER: usize = 2;

fn not_implemented(what: &'static str) -> CoreError {
    CoreError::NotImplemented { what }
}

/// Degree, knots and point count: `knots.len() == n + degree + 1`, `n >= degree + 1`, finite,
/// non-decreasing, non-empty domain `knots[degree] < knots[n]`.
fn check_knots(degree: usize, knots: &[Param], n: usize) -> Result<(), Error> {
    if degree < 1 {
        return Err(Error::Degree(degree));
    }
    if n < degree + 1 {
        return Err(Error::ControlPoints(format!(
            "{n} points, need at least {}",
            degree + 1
        )));
    }
    if knots.len() != n + degree + 1 {
        return Err(Error::Knots(format!(
            "{} knots, need {} for {n} points of degree {degree}",
            knots.len(),
            n + degree + 1
        )));
    }
    if let Some(k) = knots.iter().find(|k| !k.value().is_finite()) {
        return Err(Error::Knots(format!("non-finite knot {}", k.value())));
    }
    if let Some(i) = knots.windows(2).position(|w| w[1] < w[0]) {
        return Err(Error::Knots(format!(
            "decreasing at index {}: {} then {}",
            i + 1,
            knots[i].value(),
            knots[i + 1].value()
        )));
    }
    if knots[degree] >= knots[n] {
        return Err(Error::Knots(format!(
            "empty domain [{}, {}]",
            knots[degree].value(),
            knots[n].value()
        )));
    }
    Ok(())
}

fn check_weight(w: Ratio) -> Result<(), Error> {
    let v = w.value();
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(Error::Weights(format!("{v} is not finite and positive")))
    }
}

fn check_weights(ws: &[Ratio], n: usize) -> Result<(), Error> {
    if ws.len() != n {
        return Err(Error::Weights(format!(
            "{} weights for {n} points",
            ws.len()
        )));
    }
    ws.iter().try_for_each(|&w| check_weight(w))
}

fn check_finite(coords: &[f64]) -> Result<(), Error> {
    match coords.iter().find(|c| !c.is_finite()) {
        Some(c) => Err(Error::ControlPoints(format!("non-finite coordinate {c}"))),
        None => Ok(()),
    }
}

fn check_net(net: &[Vec<Point3>]) -> Result<(usize, usize), Error> {
    let nv = net.first().map_or(0, Vec::len);
    if net.iter().any(|row| row.len() != nv) {
        return Err(Error::ControlPoints("net is not rectangular".into()));
    }
    for q in net.iter().flatten() {
        check_finite(&[q.x.value(), q.y.value(), q.z.value()])?;
    }
    Ok((net.len(), nv))
}

/// The distinct knots in `[knots[degree], knots[n]]`, in order (the domain ends included).
fn distinct_knots(knots: &[f64], degree: usize, n: usize) -> Vec<Param> {
    let mut out: Vec<f64> = Vec::new();
    for &k in &knots[degree..=n] {
        if out.last() != Some(&k) {
            out.push(k);
        }
    }
    out.into_iter().map(Param::new).collect()
}

/// The checked, unit-free data of a curve of dimension `D`, converted once in `new` so evaluation
/// allocates nothing in proportion to the control net.
#[derive(Debug, Clone, PartialEq)]
struct Raw<const D: usize> {
    degree: usize,
    knots: Vec<f64>,
    points: Vec<[f64; D]>,
    weights: Option<Vec<f64>>,
}

impl<const D: usize> Raw<D> {
    /// Check the spec's preconditions and drop the units.
    fn new(
        degree: usize,
        knots: &[Param],
        points: Vec<[f64; D]>,
        weights: Option<&[Ratio]>,
    ) -> Result<Self, Error> {
        check_knots(degree, knots, points.len())?;
        for q in &points {
            check_finite(q)?;
        }
        if let Some(ws) = weights {
            check_weights(ws, points.len())?;
        }
        Ok(Self {
            degree,
            knots: knots.iter().map(|k| k.value()).collect(),
            points,
            weights: weights.map(|ws| ws.iter().map(|w| w.value()).collect()),
        })
    }
    fn domain(&self) -> (Param, Param) {
        (
            Param::new(self.knots[self.degree]),
            Param::new(self.knots[self.points.len()]),
        )
    }
    fn derivative_rows(&self, u: Param, order: usize) -> Result<Vec<[f64; D]>, CoreError> {
        if order > MAX_DERIVATIVE_ORDER {
            return Err(not_implemented("nurbs curve derivatives above order 2"));
        }
        let mut rows = curve::derivatives(
            self.degree,
            &self.knots,
            &self.points,
            self.weights.as_deref(),
            u.value(),
            order,
        )?;
        // Spec E1-05 (the shared coordinate, flat-faces CR): with positive weights each point is a convex combination
        // of the control points (P4.2, P4.3), so a coordinate they all share is the curve's at every parameter and its
        // derivatives' 0 there. A4.1 and A4.2 in f64 round it an ulp or two off, which takes a planar face's edge
        // nodes off the face's plane. Only rounding is removed: a coordinate is constant along a curve exactly when
        // all its control points share it.
        for k in 0..D {
            let c = self.points[0][k];
            if self.points.iter().all(|q| q[k] == c) {
                rows[0][k] = c;
                for r in rows.iter_mut().skip(1) {
                    r[k] = 0.0;
                }
            }
        }
        Ok(rows)
    }
}

/// A NURBS curve in the plane (a pcurve).
#[derive(Debug, Clone, PartialEq)]
pub struct Curve2D(Raw<2>, Option<Box<Lifted>>);

/// A NURBS curve in space.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve3D(Raw<3>);

/// A tensor-product NURBS surface; `control_points[i][j]`, `i` along `u`, `j` along `v`.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    degrees: (usize, usize),
    knots_u: Vec<f64>,
    knots_v: Vec<f64>,
    points: Vec<Vec<[f64; 3]>>,
    weights: Option<Vec<Vec<f64>>>,
    /// The analytic kind, when the surface is one; the fields above then hold the patch it replaces.
    analytic: Option<Analytic>,
}

impl Curve2D {
    /// The distinct knots of the domain, ends included: span `i` is `spans()[i]..spans()[i + 1]`.
    pub fn spans(&self) -> Vec<Param> {
        distinct_knots(&self.0.knots, self.0.degree, self.0.points.len())
    }
    /// Build a curve, checking the spec's preconditions.
    pub fn new(
        degree: usize,
        knots: Vec<Param>,
        control_points: Vec<Point2>,
        weights: Option<Vec<Ratio>>,
    ) -> Result<Self, Error> {
        let points = control_points
            .iter()
            .map(|q| [q.x.value(), q.y.value()])
            .collect();
        Raw::new(degree, &knots, points, weights.as_deref()).map(|r| Self(r, None))
    }
    /// The degree.
    pub fn degree(&self) -> usize {
        self.0.degree
    }
    /// The parameter domain `[knots[degree], knots[n + 1]]`.
    pub fn domain(&self) -> (Param, Param) {
        self.0.domain()
    }
    /// True when weights were given.
    pub fn is_rational(&self) -> bool {
        self.0.weights.is_some()
    }
    /// The point at `u`.
    pub fn evaluate(&self, u: Param) -> Result<Point2, CoreError> {
        if let Some(l) = &self.1 {
            return l.evaluate(u);
        }
        let c = self.0.derivative_rows(u, 0)?[0];
        Ok(Point2 {
            x: Length::new(c[0]),
            y: Length::new(c[1]),
        })
    }
    /// Derivatives `0..=order` at `u` (`order` at most 2, else `NotImplemented`), `out[0]` the
    /// position as a vector; components are mm per `Param^k` for the `k`th (A3.2, A4.2).
    pub fn derivatives(&self, u: Param, order: usize) -> Result<Vec<Vector2>, CoreError> {
        if let Some(l) = &self.1 {
            return l.derivatives(u, order);
        }
        Ok(self
            .0
            .derivative_rows(u, order)?
            .into_iter()
            .map(|c| Vector2 {
                x: Length::new(c[0]),
                y: Length::new(c[1]),
            })
            .collect())
    }
}

impl Curve3D {
    /// The distinct knots of the domain, ends included: span `i` is `spans()[i]..spans()[i + 1]`.
    pub fn spans(&self) -> Vec<Param> {
        distinct_knots(&self.0.knots, self.0.degree, self.0.points.len())
    }
    /// Build a curve, checking the spec's preconditions.
    pub fn new(
        degree: usize,
        knots: Vec<Param>,
        control_points: Vec<Point3>,
        weights: Option<Vec<Ratio>>,
    ) -> Result<Self, Error> {
        let points = control_points
            .iter()
            .map(|q| [q.x.value(), q.y.value(), q.z.value()])
            .collect();
        Raw::new(degree, &knots, points, weights.as_deref()).map(Self)
    }
    /// The degree.
    pub fn degree(&self) -> usize {
        self.0.degree
    }
    /// The parameter domain `[knots[degree], knots[n + 1]]`.
    pub fn domain(&self) -> (Param, Param) {
        self.0.domain()
    }
    /// The full knot vector, as `new` took it.
    pub fn knots(&self) -> Vec<Param> {
        self.0.knots.iter().map(|&k| Param::new(k)).collect()
    }
    /// The control points, as `new` took them.
    pub fn control_points(&self) -> Vec<Point3> {
        self.0
            .points
            .iter()
            .map(|q| Point3 {
                x: Length::new(q[0]),
                y: Length::new(q[1]),
                z: Length::new(q[2]),
            })
            .collect()
    }
    /// The weights, as `new` took them; `None` for a non-rational curve.
    pub fn weights(&self) -> Option<Vec<Ratio>> {
        self.0
            .weights
            .as_ref()
            .map(|ws| ws.iter().map(|&w| Ratio::new(w)).collect())
    }
    /// True when weights were given.
    pub fn is_rational(&self) -> bool {
        self.0.weights.is_some()
    }
    /// The point at `u`.
    pub fn evaluate(&self, u: Param) -> Result<Point3, CoreError> {
        let c = self.0.derivative_rows(u, 0)?[0];
        Ok(Point3 {
            x: Length::new(c[0]),
            y: Length::new(c[1]),
            z: Length::new(c[2]),
        })
    }
    /// Derivatives `0..=order` at `u` (`order` at most 2, else `NotImplemented`), `out[0]` the
    /// position as a vector; components are mm per `Param^k` for the `k`th (A3.2, A4.2).
    pub fn derivatives(&self, u: Param, order: usize) -> Result<Vec<Vector3>, CoreError> {
        Ok(self
            .0
            .derivative_rows(u, order)?
            .into_iter()
            .map(|c| Vector3 {
                x: Length::new(c[0]),
                y: Length::new(c[1]),
                z: Length::new(c[2]),
            })
            .collect())
    }
}

impl Surface {
    /// Build a surface, checking the spec's preconditions.
    pub fn new(
        degree_u: usize,
        degree_v: usize,
        knots_u: Vec<Param>,
        knots_v: Vec<Param>,
        control_points: Vec<Vec<Point3>>,
        weights: Option<Vec<Vec<Ratio>>>,
    ) -> Result<Self, Error> {
        let (nu, nv) = check_net(&control_points)?;
        check_knots(degree_u, &knots_u, nu)?;
        check_knots(degree_v, &knots_v, nv)?;
        if let Some(ws) = &weights {
            if ws.len() != nu || ws.iter().any(|row| row.len() != nv) {
                return Err(Error::Weights(format!("weight net is not {nu} x {nv}")));
            }
            ws.iter().flatten().try_for_each(|&w| check_weight(w))?;
        }
        // Unit-free copies, made once so evaluation allocates nothing in proportion to the net.
        Ok(Self {
            degrees: (degree_u, degree_v),
            knots_u: knots_u.iter().map(|k| k.value()).collect(),
            knots_v: knots_v.iter().map(|k| k.value()).collect(),
            points: control_points
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|q| [q.x.value(), q.y.value(), q.z.value()])
                        .collect()
                })
                .collect(),
            weights: weights.map(|ws| {
                ws.iter()
                    .map(|r| r.iter().map(|w| w.value()).collect())
                    .collect()
            }),
            analytic: None,
        })
    }
    /// The degrees `(u, v)`.
    pub fn degrees(&self) -> (usize, usize) {
        self.degrees
    }
    /// The parameter domains `((u_min, u_max), (v_min, v_max))`.
    pub fn domains(&self) -> ((Param, Param), (Param, Param)) {
        let (du, dv) = self.degrees;
        let nu = self.points.len();
        let nv = self.points[0].len();
        (
            (Param::new(self.knots_u[du]), Param::new(self.knots_u[nu])),
            (Param::new(self.knots_v[dv]), Param::new(self.knots_v[nv])),
        )
    }
    /// The distinct knots of the domain per direction `(u, v)`, ends included.
    pub fn spans(&self) -> (Vec<Param>, Vec<Param>) {
        (
            distinct_knots(&self.knots_u, self.degrees.0, self.points.len()),
            distinct_knots(&self.knots_v, self.degrees.1, self.points[0].len()),
        )
    }
    /// True when weights were given.
    pub fn is_rational(&self) -> bool {
        self.weights.is_some()
    }
    /// The point at `(u, v)`.
    pub fn evaluate(&self, u: Param, v: Param) -> Result<Point3, CoreError> {
        let s = self.partial_rows(u, v, 0)?[0];
        Ok(Point3 {
            x: Length::new(s[0]),
            y: Length::new(s[1]),
            z: Length::new(s[2]),
        })
    }
    /// The prefix of `[S, S_u, S_v, S_uu, S_uv, S_vv]` for `order` (0, 1 or 2; above that
    /// `NotImplemented`), `S` as a vector; components are mm per `Param^k` for a partial of total
    /// order `k` (A3.6, A4.4).
    pub fn partials(&self, u: Param, v: Param, order: usize) -> Result<Vec<Vector3>, CoreError> {
        Ok(self
            .partial_rows(u, v, order)?
            .into_iter()
            .map(|c| Vector3 {
                x: Length::new(c[0]),
                y: Length::new(c[1]),
                z: Length::new(c[2]),
            })
            .collect())
    }
    fn partial_rows(&self, u: Param, v: Param, order: usize) -> Result<Vec<[f64; 3]>, CoreError> {
        if order > MAX_DERIVATIVE_ORDER {
            return Err(not_implemented("nurbs surface partials above order 2"));
        }
        if let Some(kind) = &self.analytic {
            return self.analytic_rows(kind, u, v, order);
        }
        Ok(surface::partials(
            self.degrees,
            &self.knots_u,
            &self.knots_v,
            &self.points,
            self.weights.as_deref(),
            u.value(),
            v.value(),
            order,
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::units::Length;

    fn p(v: f64) -> Param {
        Param::new(v)
    }
    fn pt(x: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(0.0),
            z: Length::new(0.0),
        }
    }
    fn pt2(x: f64) -> Point2 {
        Point2 {
            x: Length::new(x),
            y: Length::new(0.0),
        }
    }
    fn w(v: f64) -> Ratio {
        Ratio::new(v)
    }
    fn clamped() -> Vec<Param> {
        [0.0, 0.0, 0.0, 1.0, 1.0, 1.0].map(p).to_vec()
    }

    #[test]
    fn curve3d_accessors_round_trip_through_new() {
        // closed-form: rebuilding from the accessors gives back the same value, rational or not.
        let pts = vec![pt(0.0), pt(1.0), pt(3.0)];
        let plain = Curve3D::new(2, clamped(), pts.clone(), None).unwrap();
        let rational = Curve3D::new(2, clamped(), pts, Some(vec![w(1.0), w(0.5), w(2.0)])).unwrap();
        assert_eq!(plain.weights(), None);
        for c in [plain, rational] {
            let back =
                Curve3D::new(c.degree(), c.knots(), c.control_points(), c.weights()).unwrap();
            assert_eq!(back, c);
        }
    }

    #[test]
    fn spans_are_the_distinct_knots() {
        // closed-form: a full circle is four quadrant spans; the doubled interior knots count once.
        let c =
            circle_arc_2d(pt2(0.0), Length::new(1.0), p(0.0), p(std::f64::consts::TAU)).unwrap();
        let q = std::f64::consts::FRAC_PI_2;
        let got: Vec<f64> = c.spans().iter().map(|k| k.value()).collect();
        assert_eq!(got.len(), 5);
        for (i, k) in got.iter().enumerate() {
            assert!(
                (k - q * i as f64).abs() < rumi_core::tolerance::KNOT_ROUND_OFF.param().value(),
                "knot {i}: {k}"
            );
        }
    }

    #[test]
    fn curve_rejects_a_decreasing_knot_vector() {
        let knots = [0.0, 0.0, 0.0, 1.0, 0.5, 1.0].map(p).to_vec();
        let pts = vec![pt(0.0), pt(1.0), pt(2.0)];
        assert!(matches!(
            Curve3D::new(2, knots, pts, None),
            Err(Error::Knots(_))
        ));
    }

    #[test]
    fn curve_rejects_a_nonpositive_weight() {
        let pts = vec![pt(0.0), pt(1.0), pt(2.0)];
        let ws = vec![w(1.0), w(0.0), w(1.0)];
        assert!(matches!(
            Curve3D::new(2, clamped(), pts, Some(ws)),
            Err(Error::Weights(_))
        ));
    }

    #[test]
    fn a_valid_curve_reports_degree_domain_and_flag() {
        let c = Curve2D::new(2, clamped(), vec![pt2(0.0), pt2(1.0), pt2(2.0)], None).unwrap();
        assert_eq!(c.degree(), 2);
        assert_eq!(c.domain(), (p(0.0), p(1.0)));
        assert!(!c.is_rational());
    }

    #[test]
    fn constructors_reject_the_other_preconditions() {
        let pts = || vec![pt(0.0), pt(1.0), pt(2.0)];
        assert_eq!(
            Curve3D::new(0, clamped(), pts(), None),
            Err(Error::Degree(0))
        );
        assert!(matches!(
            Curve3D::new(2, clamped()[1..].to_vec(), pts(), None),
            Err(Error::Knots(_))
        ));
        let nan = [0.0, 0.0, 0.0, f64::NAN, 1.0, 1.0].map(p).to_vec();
        assert!(matches!(
            Curve3D::new(2, nan, pts(), None),
            Err(Error::Knots(_))
        ));
        let flat = [1.0; 6].map(p).to_vec();
        assert!(matches!(
            Curve3D::new(2, flat, pts(), None),
            Err(Error::Knots(_))
        ));
        let bad = vec![pt(0.0), pt(f64::INFINITY), pt(2.0)];
        assert!(matches!(
            Curve3D::new(2, clamped(), bad, None),
            Err(Error::ControlPoints(_))
        ));
        assert!(matches!(
            Curve3D::new(2, clamped(), pts(), Some(vec![w(1.0)])),
            Err(Error::Weights(_))
        ));
        let inf = vec![w(1.0), w(f64::INFINITY), w(1.0)];
        assert!(matches!(
            Curve3D::new(2, clamped(), pts(), Some(inf)),
            Err(Error::Weights(_))
        ));
    }

    #[test]
    fn surface_rejects_a_ragged_net_and_a_bad_weight() {
        let ragged = vec![vec![pt(0.0), pt(1.0)], vec![pt(0.0)]];
        let k = [0.0, 0.0, 1.0, 1.0].map(p).to_vec();
        assert!(matches!(
            Surface::new(1, 1, k.clone(), k.clone(), ragged, None),
            Err(Error::ControlPoints(_))
        ));
        let net = vec![vec![pt(0.0), pt(1.0)], vec![pt(0.0), pt(1.0)]];
        let ws = vec![vec![w(1.0), w(-1.0)], vec![w(1.0), w(1.0)]];
        assert!(matches!(
            Surface::new(1, 1, k.clone(), k.clone(), net.clone(), Some(ws)),
            Err(Error::Weights(_))
        ));
        let s = Surface::new(1, 1, k.clone(), k, net, None).unwrap();
        assert_eq!(s.degrees(), (1, 1));
        assert_eq!(s.domains(), ((p(0.0), p(1.0)), (p(0.0), p(1.0))));
        assert!(!s.is_rational());
    }

    #[test]
    fn curve_evaluates_and_refuses_a_parameter_outside_the_domain() {
        let c = Curve2D::new(2, clamped(), vec![pt2(0.0), pt2(1.0), pt2(2.0)], None).unwrap();
        assert_eq!(c.evaluate(p(0.5)).unwrap(), pt2(1.0));
        assert!(matches!(c.evaluate(p(2.0)), Err(CoreError::Failed { .. })));
        let c3 = Curve3D::new(2, clamped(), vec![pt(0.0), pt(1.0), pt(2.0)], None).unwrap();
        assert_eq!(c3.derivatives(p(0.5), 1).unwrap().len(), 2);
    }

    #[test]
    fn derivative_order_above_two_is_not_implemented() {
        let c = Curve2D::new(2, clamped(), vec![pt2(0.0), pt2(1.0), pt2(2.0)], None).unwrap();
        assert_eq!(c.derivatives(p(0.5), 2).unwrap().len(), 3);
        assert!(matches!(
            c.derivatives(p(0.5), 3),
            Err(CoreError::NotImplemented { .. })
        ));
        let c3 = Curve3D::new(2, clamped(), vec![pt(0.0), pt(1.0), pt(2.0)], None).unwrap();
        assert_eq!(c3.derivatives(p(0.5), 2).unwrap().len(), 3);
        assert!(matches!(
            c3.derivatives(p(0.5), 3),
            Err(CoreError::NotImplemented { .. })
        ));
    }

    #[test]
    fn derivative_order_usize_max_is_not_implemented() {
        let c = Curve2D::new(2, clamped(), vec![pt2(0.0), pt2(1.0), pt2(2.0)], None).unwrap();
        assert!(matches!(
            c.derivatives(p(0.5), usize::MAX),
            Err(CoreError::NotImplemented { .. })
        ));
        let c3 = Curve3D::new(2, clamped(), vec![pt(0.0), pt(1.0), pt(2.0)], None).unwrap();
        assert!(matches!(
            c3.derivatives(p(0.5), usize::MAX),
            Err(CoreError::NotImplemented { .. })
        ));
    }

    fn unit_bilinear() -> Surface {
        let k = [0.0, 0.0, 1.0, 1.0].map(p).to_vec();
        let net = vec![vec![pt(0.0), pt(1.0)], vec![pt(2.0), pt(3.0)]];
        Surface::new(1, 1, k.clone(), k, net, None).unwrap()
    }

    #[test]
    fn cylinder_answers_as_its_patch() {
        let f = Frame {
            origin: pt(0.0),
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
        let (a, h) = (
            (p(0.0), p(std::f64::consts::PI)),
            (Length::new(-1.0), Length::new(2.0)),
        );
        let r = Length::new(2.0);
        let c = Surface::cylinder(&f, r, a, h).unwrap();
        let patch = cylinder_patch(&f, r, a, h).unwrap();
        assert_eq!(c.domains(), patch.domains());
        assert_eq!(c.spans(), patch.spans());
        assert_eq!(c.degrees(), patch.degrees());
        assert_eq!(c.is_rational(), patch.is_rational());
        assert!(matches!(c.analytic(), Some(Analytic::Cylinder { .. })));
        assert!(patch.analytic().is_none());
        // At the knots the closed form meets the patch; off them it is exact, the patch is not.
        let q = c.evaluate(p(std::f64::consts::FRAC_PI_2), p(0.0)).unwrap();
        let w = patch
            .evaluate(p(std::f64::consts::FRAC_PI_2), p(0.0))
            .unwrap();
        let near = |a: f64, b: f64| {
            (a - b).abs() <= rumi_core::tolerance::NURBS_ORACLE.ratio().value() * b.abs().max(1.0)
        };
        assert!(near(q.y.value(), w.y.value()) && near(q.y.value(), 2.0));
        let m = c.evaluate(p(0.3), p(0.0)).unwrap();
        assert!(near(m.x.value(), 2.0 * 0.3_f64.cos()));
    }

    #[test]
    fn surface_partials_order_above_two_is_not_implemented() {
        let s = unit_bilinear();
        for order in [3, usize::MAX] {
            assert!(matches!(
                s.partials(p(0.5), p(0.5), order),
                Err(CoreError::NotImplemented { .. })
            ));
        }
    }

    #[test]
    fn surface_refuses_a_parameter_outside_the_domain() {
        let s = unit_bilinear();
        assert!(matches!(
            s.evaluate(p(1.5), p(0.5)),
            Err(CoreError::Failed { .. })
        ));
        assert!(matches!(
            s.partials(p(1.5), p(0.5), 1),
            Err(CoreError::Failed { .. })
        ));
    }

    #[test]
    fn surface_partials_prefix_lengths() {
        let s = unit_bilinear();
        for (order, len) in [(0, 1), (1, 3), (2, 6)] {
            assert_eq!(s.partials(p(0.5), p(0.5), order).unwrap().len(), len);
        }
    }

    #[test]
    fn errors_convert_to_the_core_failed_variant() {
        let e: CoreError = Error::Degree(0).into();
        assert!(matches!(e, CoreError::Failed { what: "nurbs", .. }));
    }
}
