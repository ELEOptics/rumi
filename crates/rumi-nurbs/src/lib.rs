//! NURBS curves and surfaces (spec E1-05, `CONVENTIONS.md` NURBS and surfaces).
//!
//! Constructors check degree, knots, control points and weights; a value that exists passes every
//! check. Curves and surfaces evaluate to second order; a higher order returns
//! `rumi_core::Error::NotImplemented`.

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "tested against the paper; no evaluator needs the rest of it"
    )
)]
mod basis;
mod curve;
mod surface;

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

fn check_weights(weights: &Option<Vec<Ratio>>, n: usize) -> Result<(), Error> {
    if let Some(ws) = weights {
        if ws.len() != n {
            return Err(Error::Weights(format!(
                "{} weights for {n} points",
                ws.len()
            )));
        }
        ws.iter().try_for_each(|&w| check_weight(w))?;
    }
    Ok(())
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

/// A NURBS curve in the plane (a pcurve).
#[derive(Debug, Clone, PartialEq)]
pub struct Curve2D {
    degree: usize,
    knots: Vec<Param>,
    control_points: Vec<Point2>,
    weights: Option<Vec<Ratio>>,
}

/// A NURBS curve in space.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve3D {
    degree: usize,
    knots: Vec<Param>,
    control_points: Vec<Point3>,
    weights: Option<Vec<Ratio>>,
}

/// A tensor-product NURBS surface; `control_points[i][j]`, `i` along `u`, `j` along `v`.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    degrees: (usize, usize),
    knots_u: Vec<Param>,
    knots_v: Vec<Param>,
    control_points: Vec<Vec<Point3>>,
    weights: Option<Vec<Vec<Ratio>>>,
}

impl Curve2D {
    /// Build a curve, checking the spec's preconditions.
    pub fn new(
        degree: usize,
        knots: Vec<Param>,
        control_points: Vec<Point2>,
        weights: Option<Vec<Ratio>>,
    ) -> Result<Self, Error> {
        check_knots(degree, &knots, control_points.len())?;
        for q in &control_points {
            check_finite(&[q.x.value(), q.y.value()])?;
        }
        check_weights(&weights, control_points.len())?;
        Ok(Self {
            degree,
            knots,
            control_points,
            weights,
        })
    }
    /// The degree.
    pub fn degree(&self) -> usize {
        self.degree
    }
    /// The parameter domain `[knots[degree], knots[n + 1]]`.
    pub fn domain(&self) -> (Param, Param) {
        (
            self.knots[self.degree],
            self.knots[self.control_points.len()],
        )
    }
    /// True when weights were given.
    pub fn is_rational(&self) -> bool {
        self.weights.is_some()
    }
    /// The point at `u`.
    pub fn evaluate(&self, u: Param) -> Result<Point2, CoreError> {
        let c = self.derivative_rows(u, 0)?[0];
        Ok(Point2 {
            x: Length::new(c[0]),
            y: Length::new(c[1]),
        })
    }
    /// Derivatives `0..=order` at `u` (`order` at most 2, else `NotImplemented`), `out[0]` the
    /// position as a vector; components are mm per `Param^k` for the `k`th (A3.2, A4.2).
    pub fn derivatives(&self, u: Param, order: usize) -> Result<Vec<Vector2>, CoreError> {
        Ok(self
            .derivative_rows(u, order)?
            .into_iter()
            .map(|c| Vector2 {
                x: Length::new(c[0]),
                y: Length::new(c[1]),
            })
            .collect())
    }
    fn derivative_rows(&self, u: Param, order: usize) -> Result<Vec<[f64; 2]>, CoreError> {
        if order > MAX_DERIVATIVE_ORDER {
            return Err(not_implemented("nurbs curve derivatives above order 2"));
        }
        let knots: Vec<f64> = self.knots.iter().map(|k| k.value()).collect();
        let points: Vec<[f64; 2]> = self
            .control_points
            .iter()
            .map(|q| [q.x.value(), q.y.value()])
            .collect();
        let weights: Option<Vec<f64>> = self
            .weights
            .as_ref()
            .map(|ws| ws.iter().map(|w| w.value()).collect());
        Ok(curve::derivatives(
            self.degree,
            &knots,
            &points,
            weights.as_deref(),
            u.value(),
            order,
        )?)
    }
}

impl Curve3D {
    /// Build a curve, checking the spec's preconditions.
    pub fn new(
        degree: usize,
        knots: Vec<Param>,
        control_points: Vec<Point3>,
        weights: Option<Vec<Ratio>>,
    ) -> Result<Self, Error> {
        check_knots(degree, &knots, control_points.len())?;
        for q in &control_points {
            check_finite(&[q.x.value(), q.y.value(), q.z.value()])?;
        }
        check_weights(&weights, control_points.len())?;
        Ok(Self {
            degree,
            knots,
            control_points,
            weights,
        })
    }
    /// The degree.
    pub fn degree(&self) -> usize {
        self.degree
    }
    /// The parameter domain `[knots[degree], knots[n + 1]]`.
    pub fn domain(&self) -> (Param, Param) {
        (
            self.knots[self.degree],
            self.knots[self.control_points.len()],
        )
    }
    /// True when weights were given.
    pub fn is_rational(&self) -> bool {
        self.weights.is_some()
    }
    /// The point at `u`.
    pub fn evaluate(&self, u: Param) -> Result<Point3, CoreError> {
        let c = self.derivative_rows(u, 0)?[0];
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
            .derivative_rows(u, order)?
            .into_iter()
            .map(|c| Vector3 {
                x: Length::new(c[0]),
                y: Length::new(c[1]),
                z: Length::new(c[2]),
            })
            .collect())
    }
    fn derivative_rows(&self, u: Param, order: usize) -> Result<Vec<[f64; 3]>, CoreError> {
        if order > MAX_DERIVATIVE_ORDER {
            return Err(not_implemented("nurbs curve derivatives above order 2"));
        }
        let knots: Vec<f64> = self.knots.iter().map(|k| k.value()).collect();
        let points: Vec<[f64; 3]> = self
            .control_points
            .iter()
            .map(|q| [q.x.value(), q.y.value(), q.z.value()])
            .collect();
        let weights: Option<Vec<f64>> = self
            .weights
            .as_ref()
            .map(|ws| ws.iter().map(|w| w.value()).collect());
        Ok(curve::derivatives(
            self.degree,
            &knots,
            &points,
            weights.as_deref(),
            u.value(),
            order,
        )?)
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
        Ok(Self {
            degrees: (degree_u, degree_v),
            knots_u,
            knots_v,
            control_points,
            weights,
        })
    }
    /// The degrees `(u, v)`.
    pub fn degrees(&self) -> (usize, usize) {
        self.degrees
    }
    /// The parameter domains `((u_min, u_max), (v_min, v_max))`.
    pub fn domains(&self) -> ((Param, Param), (Param, Param)) {
        let (du, dv) = self.degrees;
        let nu = self.control_points.len();
        let nv = self.control_points[0].len();
        (
            (self.knots_u[du], self.knots_u[nu]),
            (self.knots_v[dv], self.knots_v[nv]),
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
        let knots_u: Vec<f64> = self.knots_u.iter().map(|k| k.value()).collect();
        let knots_v: Vec<f64> = self.knots_v.iter().map(|k| k.value()).collect();
        let points: Vec<Vec<[f64; 3]>> = self
            .control_points
            .iter()
            .map(|row| {
                row.iter()
                    .map(|q| [q.x.value(), q.y.value(), q.z.value()])
                    .collect()
            })
            .collect();
        let weights: Option<Vec<Vec<f64>>> = self.weights.as_ref().map(|ws| {
            ws.iter()
                .map(|r| r.iter().map(|w| w.value()).collect())
                .collect()
        });
        Ok(surface::partials(
            self.degrees,
            &knots_u,
            &knots_v,
            &points,
            weights.as_deref(),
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
