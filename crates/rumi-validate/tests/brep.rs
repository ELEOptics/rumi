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
        assert_eq!(
            report.ran(),
            [
                Check::Referential,
                Check::EulerPoincare,
                Check::LoopClosure,
                Check::TrimSense
            ],
            "{name}"
        );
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
    assert_eq!(failed, [Check::LoopClosure], "{report}");
}

// O3: the trim-sense and tolerance checks. The tolerance checks are a later item (#784); these three are
// ignored until it lands.

#[test]
#[ignore = "#784: the tolerance checks (VertexOnEdge, PcurveOnEdge) do not exist yet"]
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
#[ignore = "#784: the tolerance checks do not exist yet; flipped-trim failure is only TrimSense once they run"]
fn flipped_trim_sense_fails() {
    let report = unit_box(Defect::FlippedTrim).validate();
    let failed: Vec<Check> = report.violations().iter().map(|v| v.check).collect();
    assert!(failed.contains(&Check::TrimSense), "{report}");
}

#[test]
#[ignore = "#784: the tolerance checks do not exist yet"]
fn vertex_outside_tolerance_fails() {
    let report = unit_box(Defect::VertexMoved).validate();
    let failed: Vec<Check> = report.violations().iter().map(|v| v.check).collect();
    assert!(failed.contains(&Check::VertexOnEdge), "{report}");
}
