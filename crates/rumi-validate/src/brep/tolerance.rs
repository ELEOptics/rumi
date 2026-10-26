//! The vertex and pcurve tolerance checks of a [`Brep`] (spec E1-06, Checkers, `VertexOnEdge`, `PcurveOnEdge`).

use rumi_brep::Brep;
use rumi_brep::query::{surface_periods, wrap_period};
use rumi_core::units::{Param, Point3};

use crate::{Check, Report, Site, Violation};

/// Sample parameters of `PcurveOnEdge`: `s_k = k / N`, `k = 0..=N` (spec E1-06, Checkers). Not a tolerance.
const PCURVE_SAMPLES: usize = 8;

fn dist(a: Point3, b: Point3) -> f64 {
    let (dx, dy, dz) = (
        a.x.value() - b.x.value(),
        a.y.value() - b.y.value(),
        a.z.value() - b.z.value(),
    );
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Each edge's end points (at the ends of its `domain`) are within `max(vertex, edge)` tolerance of the
/// vertices it names. Needs resolved ids (run after `Referential`).
pub(crate) fn vertex_on_edge(b: &Brep, report: &mut Report) {
    report.ran.push(Check::VertexOnEdge);
    for (i, e) in b.edges().iter().enumerate() {
        for (end, at) in [(0, e.domain.0), (1, e.domain.1)] {
            let vid = e.vertices[end];
            let v = b.vertex(vid);
            let tol = v
                .tolerance
                .length()
                .value()
                .max(e.tolerance.length().value());
            let why = match b.curve3d(e.curve).evaluate(at) {
                Ok(p) => {
                    let gap = dist(p, v.point);
                    if gap <= tol {
                        continue;
                    }
                    format!(
                        "edge {i} ends {gap:e} from vertex {}, over the tolerance {tol:e}",
                        vid.index()
                    )
                }
                Err(_) => format!("edge {i}'s curve does not evaluate at an end"),
            };
            report.violations.push(Violation {
                check: Check::VertexOnEdge,
                site: Site::BrepEdge(i),
                why,
            });
        }
    }
}

/// Each non-singular trim's pcurve, mapped through its surface, lies within its edge's tolerance of the
/// edge curve at the sample parameters `s_k`, through the trim-to-edge map (spec E1-06, Trim sense and the
/// trim-to-edge parameter map). Needs resolved ids (run after `Referential`).
pub(crate) fn pcurve_on_edge(b: &Brep, report: &mut Report) {
    report.ran.push(Check::PcurveOnEdge);
    for (ti, t) in b.trims().iter().enumerate() {
        let Some(eid) = t.edge else { continue };
        let e = b.edge(eid);
        let face = b.face(b.loop_(t.loop_).face);
        let surface = b.surface(face.surface);
        // A pcurve may run past a closed direction's domain end: evaluate at `uv` wrapped into the domain
        // (spec E1-06, PcurveOnEdge); an open direction is not wrapped.
        let ((u0, _), (v0, _)) = surface.domains();
        let lo = [u0, v0];
        let periods = match surface_periods(b, face, "PcurveOnEdge") {
            Ok(p) => p,
            Err(err) => {
                report.violations.push(Violation {
                    check: Check::PcurveOnEdge,
                    site: Site::BrepTrim(ti),
                    why: format!("the surface's periods are not found: {err}"),
                });
                continue;
            }
        };
        let (a, z) = (t.domain.0.value(), t.domain.1.value());
        let (c, d) = (e.domain.0.value(), e.domain.1.value());
        let tol = e.tolerance.length().value();
        for k in 0..=PCURVE_SAMPLES {
            let s = k as f64 / PCURVE_SAMPLES as f64;
            let tk = Param::new(a + s * (z - a));
            let ek = Param::new(if t.reversed {
                d - s * (d - c)
            } else {
                c + s * (d - c)
            });
            let why = match (
                b.curve2d(t.curve).evaluate(tk),
                b.curve3d(e.curve).evaluate(ek),
            ) {
                (Ok(uv), Ok(q)) => {
                    let w = wrap_period(
                        periods,
                        [Param::new(uv.x.value()), Param::new(uv.y.value())],
                        lo,
                    );
                    match surface.evaluate(w[0], w[1]) {
                        Ok(p) => {
                            let gap = dist(p, q);
                            if gap <= tol {
                                continue;
                            }
                            format!(
                                "pcurve is {gap:e} from edge {} at sample {k}, over the tolerance {tol:e}",
                                eid.index()
                            )
                        }
                        Err(_) => {
                            format!("the surface does not evaluate at the pcurve at sample {k}")
                        }
                    }
                }
                _ => format!("the pcurve or edge curve does not evaluate at sample {k}"),
            };
            report.violations.push(Violation {
                check: Check::PcurveOnEdge,
                site: Site::BrepTrim(ti),
                why,
            });
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Check;
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput};
    use rumi_core::units::{Length, Param, Point2, Point3, Ratio};
    use rumi_nurbs::{Curve2D, Curve3D, Surface};
    use std::f64::consts::FRAC_PI_2;

    fn p3(x: f64, y: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        }
    }
    fn p2(x: f64, y: f64) -> Point2 {
        Point2 {
            x: Length::new(x),
            y: Length::new(y),
        }
    }
    fn knots() -> Vec<Param> {
        [0., 0., 1., 1.].iter().map(|&v| Param::new(v)).collect()
    }

    /// One trim along the edge (0,0,0)-(1,0,0) over the unit patch z = 0; its pcurve runs at v = `v`.
    fn one_trim(v: f64) -> Brep {
        let mut b = BrepBuilder::new(NoChecker);
        let net = vec![vec![p3(0., 0.), p3(0., 1.)], vec![p3(1., 0.), p3(1., 1.)]];
        let s = b.add_surface(
            Surface::new(1, 1, knots(), knots(), net, None::<Vec<Vec<Ratio>>>).unwrap(),
        );
        let (v0, v1) = (b.add_vertex(p3(0., 0.)), b.add_vertex(p3(1., 0.)));
        let c3 =
            b.add_curve3d(Curve3D::new(1, knots(), vec![p3(0., 0.), p3(1., 0.)], None).unwrap());
        let e = b.add_edge(c3, (Param::new(0.), Param::new(1.)), [v0, v1]);
        let c2 = b.add_curve2d(Curve2D::new(1, knots(), vec![p2(0., v), p2(1., v)], None).unwrap());
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: (Param::new(0.), Param::new(1.)),
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        let f = b.add_face(s, false, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        b.build().expect("builds")
    }

    /// One trim along the unit cylinder's generator at angle -pi/2 (the surface's domain is u in [0, 2 pi],
    /// v in [0, 1]) from height 0 to `h`; its pcurve is the line u = -pi/2, v from 0 to `h`, a whole
    /// period before the domain.
    fn cylinder_trim(h: f64) -> Brep {
        use rumi_nurbs::{Frame, cylinder_patch};
        let pt = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let axis = |x: f64, y: f64, z: f64| rumi_core::units::Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mut b = BrepBuilder::new(NoChecker);
        let frame = Frame {
            origin: pt(0., 0., 0.),
            x_axis: axis(1., 0., 0.),
            z_axis: axis(0., 0., 1.),
        };
        let s = b.add_surface(
            cylinder_patch(
                &frame,
                Length::new(1.),
                (Param::new(0.), Param::new(std::f64::consts::TAU)),
                (Length::new(0.), Length::new(1.)),
            )
            .unwrap(),
        );
        let (x, y) = (0., -1.);
        // The edge ends on the face (height 1 at most); only the pcurve runs past the open end.
        let (bottom, top) = (pt(x, y, 0.), pt(x, y, h.min(1.)));
        let (v0, v1) = (b.add_vertex(bottom), b.add_vertex(top));
        let c3 = b.add_curve3d(Curve3D::new(1, knots(), vec![bottom, top], None).unwrap());
        let e = b.add_edge(c3, (Param::new(0.), Param::new(1.)), [v0, v1]);
        let c2 = b.add_curve2d(
            Curve2D::new(
                1,
                knots(),
                vec![p2(-FRAC_PI_2, 0.), p2(-FRAC_PI_2, h)],
                None,
            )
            .unwrap(),
        );
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: (Param::new(0.), Param::new(1.)),
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        let f = b.add_face(s, false, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        b.build().expect("builds")
    }

    // oracle: closed-form a cylinder's u is periodic, so the pcurve at u = -pi/2 lies on the generator
    // at angle -pi/2 (a knot, so the rational parameter is the angle); v past the open end (height 1) still fails (spec E1-06, PcurveOnEdge)
    #[test]
    fn pcurve_across_a_closed_direction_is_wrapped() {
        let mut ok = Report::default();
        pcurve_on_edge(&cylinder_trim(1.0), &mut ok);
        assert!(ok.violations.is_empty(), "{ok}");
        let mut past = Report::default();
        pcurve_on_edge(&cylinder_trim(1.5), &mut past);
        assert_eq!(past.violations.len(), 1, "{past}");
    }

    // oracle: property, a pcurve through its surface lies on its edge (spec E1-06, PcurveOnEdge)
    #[test]
    fn pcurve_off_its_edge_fails() {
        let mut ok = Report::default();
        pcurve_on_edge(&one_trim(0.0), &mut ok);
        assert!(ok.violations.is_empty(), "{ok}");
        let mut bad = Report::default();
        pcurve_on_edge(&one_trim(0.5), &mut bad);
        assert_eq!(bad.violations.len(), 1, "{bad}");
        assert_eq!(bad.violations[0].check, Check::PcurveOnEdge);
    }
}
