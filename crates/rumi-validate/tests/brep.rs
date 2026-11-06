//! O2 of plan #774: the box and the seamed cylinder pass the B-rep topology and loop-closure checks, a
//! box missing a face fails topology, an open loop fails closure.
//!
//! oracle: closed-form a cube's 8 vertices, 12 edges, 6 faces and the seamed cylinder's 2, 3, 3 (Euler-Poincare,
//! Mantyla ch. 2: V - E + F = 2 for both); property: closure and topology on programmatic fixtures (spec E1-06)

mod fixtures;

use fixtures::{Defect, unit_box, unit_cylinder};
use rumi_validate::{Check, Validate};

/// Every edge has two trims of opposite sense (`CONVENTIONS.md` Orientation).
fn assert_opposite_senses(b: &rumi_brep::Brep) {
    for (i, e) in b.edges().iter().enumerate() {
        let senses: Vec<bool> = e.trims.iter().map(|&t| b.trim(t).reversed).collect();
        assert_eq!(senses.len(), 2, "edge {i}");
        assert_ne!(senses[0], senses[1], "edge {i}");
    }
}

#[test]
fn box_counts() {
    let b = unit_box(Defect::None);
    assert_eq!(
        (b.vertices().len(), b.edges().len(), b.faces().len()),
        (8, 12, 6)
    );
    assert_eq!((b.loops().len(), b.trims().len()), (6, 24));
    assert_eq!((b.shells().len(), b.solids().len()), (1, 1));
    assert_opposite_senses(&b);
}

#[test]
fn cylinder_counts() {
    let c = unit_cylinder();
    assert_eq!(
        (c.vertices().len(), c.edges().len(), c.faces().len()),
        (2, 3, 3)
    );
    assert_eq!((c.loops().len(), c.trims().len()), (3, 6));
    assert_eq!((c.shells().len(), c.solids().len()), (1, 1));
    assert_opposite_senses(&c);
}

#[test]
fn box_and_cylinder_pass_topology_and_closure() {
    for (name, b) in [
        ("box", unit_box(Defect::None)),
        ("cylinder", unit_cylinder()),
    ] {
        let report = b.validate();
        assert_eq!(report.ran(), Check::BREP, "{name}");
        assert!(report.is_pass(), "{name}: {report}");
    }
}

#[test]
fn box_missing_a_face_fails_topology() {
    let report = unit_box(Defect::MissingFace).validate();
    assert!(!report.is_pass());
    let failed: Vec<Check> = report.violations().iter().map(|v| v.check).collect();
    assert!(failed.contains(&Check::EulerPoincare), "{report}");
}

#[test]
fn open_loop_fails_closure() {
    let report = unit_box(Defect::OpenLoop).validate();
    let failed: Vec<Check> = report.violations().iter().map(|v| v.check).collect();
    assert_eq!(
        failed,
        [Check::LoopClosure, Check::PcurveOnEdge],
        "{report}"
    );
}

// O3: the trim-sense and tolerance checks.

#[test]
fn box_and_cylinder_pass_senses_and_tolerances() {
    for (name, b) in [
        ("box", unit_box(Defect::None)),
        ("cylinder", unit_cylinder()),
    ] {
        let report = b.validate();
        assert_eq!(report.ran(), Check::BREP, "{name}");
        assert!(report.is_pass(), "{name}: {report}");
    }
}

#[test]
fn flipped_trim_sense_fails() {
    let report = unit_box(Defect::FlippedTrim).validate();
    let failed: Vec<Check> = report.violations().iter().map(|v| v.check).collect();
    assert!(failed.contains(&Check::TrimSense), "{report}");
}

#[test]
fn vertex_outside_tolerance_fails() {
    let report = unit_box(Defect::VertexMoved).validate();
    let failed: Vec<Check> = report.violations().iter().map(|v| v.check).collect();
    assert!(failed.contains(&Check::VertexOnEdge), "{report}");
}

#[test]
fn loop_closure_reports_a_pcurve_a_period_off() {
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput};
    use rumi_core::units::{Length, Param, Point2, Point3, Ratio};
    use rumi_nurbs::{Curve2D, Curve3D, Surface};

    // oracle: closed form, a square prism closed in u (period 4): S(0, v) = S(4, v), so a side loop whose
    // second pcurve starts a whole period off meets its neighbour in 3D, but not in parameter space.
    // Pins what #1737 relies on: LoopClosure compares abs(du) without wrapping periods.
    let p3 = |x: f64, y: f64, z: f64| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    let p2 = |x: f64, y: f64| Point2 {
        x: Length::new(x),
        y: Length::new(y),
    };
    let ku = [0., 0., 1., 2., 3., 4., 4.].map(Param::new).to_vec();
    let kv = [0., 0., 1., 1.].map(Param::new).to_vec();
    let c = [(0., 0.), (1., 0.), (1., 1.), (0., 1.), (0., 0.)];
    let net = c
        .iter()
        .map(|&(x, y)| vec![p3(x, y, 0.), p3(x, y, 1.)])
        .collect();
    let mut b = BrepBuilder::new(NoChecker);
    let s = b.add_surface(Surface::new(1, 1, ku, kv, net, None::<Vec<Vec<Ratio>>>).unwrap());
    let k = || [0., 0., 1., 2., 2.].map(Param::new).to_vec();
    let dom = (Param::new(0.0), Param::new(2.0));
    let line3 = |q: [(f64, f64); 3]| {
        let pts = q.iter().map(|&(x, y)| p3(x, y, 0.)).collect();
        Curve3D::new(1, k(), pts, None).unwrap()
    };
    let line2 = |u0: f64| {
        let pts = (0..3).map(|i| p2(u0 + i as f64, 0.)).collect();
        Curve2D::new(1, k(), pts, None).unwrap()
    };
    let c_a = b.add_curve3d(line3([c[2], c[3], c[4]]));
    let c_b = b.add_curve3d(line3([c[0], c[1], c[2]]));
    // The first trim ends at u = 4, the second starts at u = 0: a period apart.
    let (p_a, p_b) = (b.add_curve2d(line2(2.)), b.add_curve2d(line2(0.)));
    let (v0, v1) = (b.add_vertex(p3(1., 1., 0.)), b.add_vertex(p3(0., 0., 0.)));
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
    let brep = b.build().expect("builds");

    let report = brep.validate();
    let failed: Vec<Check> = report.violations().iter().map(|v| v.check).collect();
    assert!(failed.contains(&Check::LoopClosure), "{report}");
}
