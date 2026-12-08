//! The loop-closure and trim-sense checks of a [`Brep`] (spec E1-06, Checkers, `LoopClosure`, `TrimSense`).

use rumi_brep::{Brep, TrimKind};

use crate::{Check, Report, Site, Violation};

fn fail(report: &mut Report, site: Site, why: String) {
    report.violations.push(Violation {
        check: Check::LoopClosure,
        site,
        why,
    });
}

/// Consecutive trims of each loop meet (cyclic, the last back to the first): the end vertex of one is the
/// start vertex of the next; the pcurve gap is within the larger of the two trims' `ParamTol` in u and in v;
/// and the edge curve's end, accounting for `reversed`, is within `max(vertex, edge)` tolerance of the vertex
/// point. Needs resolved ids (run after `Referential`).
pub(crate) fn loop_closure(b: &Brep, report: &mut Report) {
    report.ran.push(Check::LoopClosure);
    for (id, lp) in b
        .faces()
        .iter()
        .flat_map(|f| f.loops.iter().map(|&id| (id, b.loop_(id))))
    {
        let n = lp.trims.len();
        // The directions in which the loop turns once (`query::turns`): at the closing joint (where `lift_loop`
        // puts the period step) the gap is measured modulo that period. A loop that turns twice, or does not
        // measure, has none, so its whole-period gap stays a failure.
        let turning = rumi_brep::query::turns(b, id).unwrap_or([0; 2]);
        let period = rumi_brep::query::surface_periods(b, b.face(lp.face), "loop closure")
            .map_or([None; 2], |p| p.map(|p| p.map(|p| p.value())));
        for k in 0..n {
            let (ti, tj) = (lp.trims[k], lp.trims[(k + 1) % n]);
            let (i, j) = (b.trim(ti), b.trim(tj));
            let site = || Site::BrepTrim(ti.index());

            if i.vertices[1] != j.vertices[0] {
                fail(
                    report,
                    site(),
                    format!(
                        "ends at vertex {}, but the next trim {} starts at vertex {}",
                        i.vertices[1].index(),
                        tj.index(),
                        j.vertices[0].index()
                    ),
                );
            }

            // Parameter space: pcurve end of `i` against pcurve start of `j`.
            let end = b.curve2d(i.curve).evaluate(i.domain.1);
            let start = b.curve2d(j.curve).evaluate(j.domain.0);
            match (end, start) {
                (Ok(e), Ok(s)) => {
                    let tol_u = i.tolerance[0]
                        .param()
                        .value()
                        .max(j.tolerance[0].param().value());
                    let tol_v = i.tolerance[1]
                        .param()
                        .value()
                        .max(j.tolerance[1].param().value());
                    let mut gap = [s.x.value() - e.x.value(), s.y.value() - e.y.value()];
                    for (d, g) in gap.iter_mut().enumerate() {
                        if let Some(p) = period[d].filter(|_| k + 1 == n && turning[d].abs() == 1) {
                            *g += f64::from(turning[d]) * p;
                        }
                    }
                    let (du, dv) = (gap[0].abs(), gap[1].abs());
                    if du > tol_u || dv > tol_v {
                        fail(
                            report,
                            site(),
                            format!(
                                "pcurve end is ({du:e}, {dv:e}) from the next trim {}'s start, over the tolerance ({tol_u:e}, {tol_v:e})",
                                tj.index()
                            ),
                        );
                    }
                }
                _ => fail(report, site(), "a pcurve end does not evaluate".to_string()),
            }

            // 3D: the edge curve's end at the trim's end against the vertex point.
            if let Some(eid) = i.edge {
                let e = b.edge(eid);
                let at = if i.reversed { e.domain.0 } else { e.domain.1 };
                let v = b.vertex(i.vertices[1]);
                match b.curve3d(e.curve).evaluate(at) {
                    Ok(p) => {
                        let (dx, dy, dz) = (
                            p.x.value() - v.point.x.value(),
                            p.y.value() - v.point.y.value(),
                            p.z.value() - v.point.z.value(),
                        );
                        let gap = (dx * dx + dy * dy + dz * dz).sqrt();
                        let tol = v
                            .tolerance
                            .length()
                            .value()
                            .max(e.tolerance.length().value());
                        if gap > tol {
                            fail(
                                report,
                                site(),
                                format!(
                                    "edge {} ends {gap:e} from vertex {}, over the tolerance {tol:e}",
                                    eid.index(),
                                    i.vertices[1].index()
                                ),
                            );
                        }
                    }
                    Err(_) => fail(
                        report,
                        site(),
                        "the edge curve end does not evaluate".to_string(),
                    ),
                }
            }
        }
    }
}

/// Edges whose trims are not exactly two of opposite sense, from each edge's trim senses (`reversed`): the
/// edge index and why. A seam is one edge used twice in one loop, so the rule is the same. An edge left with
/// one trim by a missing face fails here as well as in `EulerPoincare` (spec E1-06, Checkers).
fn sense_violations(senses: &[Vec<bool>]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (i, s) in senses.iter().enumerate() {
        if s.len() != 2 {
            out.push((i, format!("is used by {} trims, not 2", s.len())));
        } else if s[0] == s[1] {
            out.push((i, "is used twice with the same sense".to_string()));
        }
    }
    out
}

/// Each edge is used by exactly two trims of opposite sense (`CONVENTIONS.md` Orientation), and each
/// `Singular` trim has equal vertices (an edged `Singular` trim already fails `Referential`). Needs resolved
/// ids (run after `Referential`).
pub(crate) fn trim_sense(b: &Brep, report: &mut Report) {
    report.ran.push(Check::TrimSense);
    let senses: Vec<Vec<bool>> = b
        .edges()
        .iter()
        .map(|e| e.trims.iter().map(|&t| b.trim(t).reversed).collect())
        .collect();
    for (i, why) in sense_violations(&senses) {
        report.violations.push(Violation {
            check: Check::TrimSense,
            site: Site::BrepEdge(i),
            why: format!("edge {i} {why}"),
        });
    }
    // A singular trim collapses to a point: equal vertices.
    for (i, t) in b.trims().iter().enumerate() {
        if t.kind == TrimKind::Singular && t.vertices[0] != t.vertices[1] {
            report.violations.push(Violation {
                check: Check::TrimSense,
                site: Site::BrepTrim(i),
                why: format!(
                    "singular trim {i} must have equal vertices, has vertices {} and {}",
                    t.vertices[0].index(),
                    t.vertices[1].index()
                ),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // oracle: property, the spec's sense invariant (every edge has two trims of opposite sense)
    #[test]
    fn same_sense_twice_fails() {
        let v = sense_violations(&[
            vec![false, true],
            vec![true, true],
            vec![false],
            vec![false, true, false],
        ]);
        let at: Vec<usize> = v.iter().map(|x| x.0).collect();
        assert_eq!(at, [1, 2, 3]);
    }

    // oracle: spec E1-06 Checkers, TrimSense (a `Singular` trim has no edge and equal vertices)
    #[test]
    fn singular_trim_with_two_vertices_fails() {
        use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput, TrimKind};
        use rumi_core::units::{Length, Param, Point2, Point3};
        use rumi_nurbs::{Curve2D, Surface};

        let pt = |x: f64| Point3 {
            x: Length::new(x),
            y: Length::new(0.),
            z: Length::new(0.),
        };
        let p2 = |x: f64| Point2 {
            x: Length::new(x),
            y: Length::new(0.),
        };
        let dom = (Param::new(0.), Param::new(1.));
        let mut b = BrepBuilder::new(NoChecker);
        let (v0, v1) = (b.add_vertex(pt(0.)), b.add_vertex(pt(1.)));
        let knots = [0., 0., 1., 1.].map(Param::new).to_vec();
        let pc = b.add_curve2d(Curve2D::new(1, knots, vec![p2(0.), p2(1.)], None).unwrap());
        let input = |vertices| TrimInput {
            edge: None,
            vertices,
            reversed: false,
            kind: Some(TrimKind::Singular),
            curve: pc,
            domain: dom,
        };
        let trims = vec![b.add_trim(input([v0, v0])), b.add_trim(input([v0, v1]))];
        let l = b.add_loop(LoopKind::Outer, trims);
        let k = [0., 0., 1., 1.].map(Param::new).to_vec();
        let patch = Surface::new(
            1,
            1,
            k.clone(),
            k,
            vec![vec![pt(0.), pt(0.)], vec![pt(1.), pt(1.)]],
            None::<Vec<Vec<rumi_core::units::Ratio>>>,
        )
        .unwrap();
        let sf = b.add_surface(patch);
        b.add_face(sf, false, vec![l], None);
        let brep = b.build().expect("builds");
        let mut report = Report::default();
        trim_sense(&brep, &mut report);
        let sites: Vec<&Site> = report.violations().iter().map(|v| &v.site).collect();
        assert_eq!(sites, [&Site::BrepTrim(1)], "{report}");
    }

    // oracle: spec E1-06 Checkers, Referential (an edge's trim kind is Boundary, Seam or Mated by its user count)
    #[test]
    fn edged_singular_trim_fails_referential() {
        use crate::Validate;
        use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput};
        use rumi_core::units::{Length, Param, Point2, Point3};
        use rumi_nurbs::{Curve2D, Curve3D, Surface};

        let pt = |x: f64| Point3 {
            x: Length::new(x),
            y: Length::new(0.),
            z: Length::new(0.),
        };
        let p2 = |x: f64| Point2 {
            x: Length::new(x),
            y: Length::new(0.),
        };
        let dom = (Param::new(0.), Param::new(1.));
        let knots = || [0., 0., 1., 1.].map(Param::new).to_vec();
        let mut b = BrepBuilder::new(NoChecker);
        let (v0, v1) = (b.add_vertex(pt(0.)), b.add_vertex(pt(1.)));
        let c3 = b.add_curve3d(Curve3D::new(1, knots(), vec![pt(0.), pt(1.)], None).unwrap());
        let e = b.add_edge(c3, dom, [v0, v1]);
        let pc = b.add_curve2d(Curve2D::new(1, knots(), vec![p2(0.), p2(1.)], None).unwrap());
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: Some(TrimKind::Singular),
            curve: pc,
            domain: dom,
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        let patch = Surface::new(
            1,
            1,
            knots(),
            knots(),
            vec![vec![pt(0.), pt(0.)], vec![pt(1.), pt(1.)]],
            None::<Vec<Vec<rumi_core::units::Ratio>>>,
        )
        .unwrap();
        let sf = b.add_surface(patch);
        b.add_face(sf, false, vec![l], None);
        let brep = b.build().expect("builds");
        let report = brep.validate();
        let at: Vec<(Check, &Site)> = report
            .violations()
            .iter()
            .map(|v| (v.check, &v.site))
            .collect();
        assert_eq!(at, [(Check::Referential, &Site::BrepTrim(0))], "{report}");
    }

    /// A loop of two arcs on a square prism closed in u (period 4): each arc starts at `u0` and runs `2 * du`
    /// in u.
    fn two_arc_loop(arcs: [(f64, f64); 2]) -> Brep {
        use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput};
        use rumi_core::tolerance::DistTol;
        use rumi_core::units::{Length, Param, Point2, Point3, Ratio};
        use rumi_nurbs::{Curve2D, Curve3D, Surface};

        let p3 = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let p2 = |x: f64| Point2 {
            x: Length::new(x),
            y: Length::new(0.),
        };
        let ku = [0., 0., 1., 2., 3., 4., 4.].map(Param::new).to_vec();
        let kv = [0., 0., 1., 1.].map(Param::new).to_vec();
        let c = [(0., 0.), (1., 0.), (1., 1.), (0., 1.), (0., 0.)];
        let net = c
            .iter()
            .map(|&(x, y)| vec![p3(x, y, 0.), p3(x, y, 1.)])
            .collect();
        // The ceiling is lifted: pcurves outside the knot range do not map onto their edges, and only the
        // pcurve gaps are under test.
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(DistTol::new(Length::new(100.)));
        let s = b.add_surface(Surface::new(1, 1, ku, kv, net, None::<Vec<Vec<Ratio>>>).unwrap());
        let k = || [0., 0., 1., 2., 2.].map(Param::new).to_vec();
        let dom = (Param::new(0.), Param::new(2.));
        let line3 = |q: [(f64, f64); 3]| {
            let pts = q.iter().map(|&(x, y)| p3(x, y, 0.)).collect();
            Curve3D::new(1, k(), pts, None).unwrap()
        };
        let line2 = |(u0, du): (f64, f64)| {
            let pts = (0..3).map(|i| p2(u0 + du * f64::from(i))).collect();
            Curve2D::new(1, k(), pts, None).unwrap()
        };
        let c_a = b.add_curve3d(line3([c[0], c[1], c[2]]));
        let c_b = b.add_curve3d(line3([c[2], c[3], c[4]]));
        let (p_a, p_b) = (b.add_curve2d(line2(arcs[0])), b.add_curve2d(line2(arcs[1])));
        let (v0, v1) = (b.add_vertex(p3(0., 0., 0.)), b.add_vertex(p3(1., 1., 0.)));
        let e_a = b.add_edge(c_a, dom, [v0, v1]);
        let e_b = b.add_edge(c_b, dom, [v1, v0]);
        let trim = |edge, vertices, curve| TrimInput {
            edge: Some(edge),
            vertices,
            reversed: false,
            kind: None,
            curve,
            domain: dom,
        };
        let t_a = b.add_trim(trim(e_a, [v0, v1], p_a));
        let t_b = b.add_trim(trim(e_b, [v1, v0], p_b));
        let l = b.add_loop(LoopKind::Outer, vec![t_a, t_b]);
        b.add_face(s, false, vec![l], None);
        b.build().expect("builds")
    }

    fn closure_sites(brep: &Brep) -> Vec<Site> {
        let mut report = Report::default();
        loop_closure(brep, &mut report);
        report.violations().iter().map(|v| v.site.clone()).collect()
    }

    // oracle: closed form, arcs u 0 to 2 and 2 to 4 on a prism of period 4: the closing joint steps one period
    #[test]
    fn a_turning_loop_closes() {
        assert_eq!(closure_sites(&two_arc_loop([(0., 1.), (2., 1.)])), []);
    }

    // oracle: closed form, arcs u 4 to 6 and 2 to 0: the loop's travel is nil, so a period step is a branch change
    #[test]
    fn a_period_gap_in_a_loop_that_does_not_turn_fails() {
        let sites = closure_sites(&two_arc_loop([(4., 1.), (2., -1.)]));
        assert!(sites.contains(&Site::BrepTrim(1)), "{sites:?}");
    }

    // oracle: closed form, arcs u 0 to 4 and 4 to 8: eight is two periods, and only one is accepted
    #[test]
    fn a_loop_that_turns_twice_fails() {
        let sites = closure_sites(&two_arc_loop([(0., 2.), (4., 2.)]));
        assert!(sites.contains(&Site::BrepTrim(1)), "{sites:?}");
    }
}
