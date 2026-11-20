//! Plan #1208 O4: `read_healed` closes the gap fixture's vertex gap by a move, and heals the Cooke at
//! `IMPORT_COOKE`, without moving a surface or a B-spline curve.
//!
//! oracle: fixture `fixtures/step/gap.py` (a 10 mm cube, one vertex moved 10 um); measurement #1153 (the
//! Cooke's largest edge-to-face gap, 1.253 um); metamorphic, the healed geometry against the unhealed read's

use std::path::PathBuf;

use rumi_brep::Brep;
use rumi_core::tolerance::{BREP_DEFAULT, IMPORT_BOOLEAN, IMPORT_COOKE, IMPORT_HEAL};
use rumi_core::units::Param;
use rumi_validate::{BrepChecks, Validate};

/// `gap.py`'s `MOVED_MM`: the distance the fixture moves one vertex off its edges' ends, 10 um.
const MOVED_MM: f64 = 0.01;

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Largest distance between `a` and `b` over five parameters of `a`'s domain; infinite if the domains differ.
fn curve3_gap(a: &rumi_nurbs::Curve3D, b: &rumi_nurbs::Curve3D) -> f64 {
    if a == b {
        return 0.0;
    }
    let (lo, hi) = a.domain();
    if (lo, hi) != b.domain() {
        return f64::INFINITY;
    }
    (0..=4)
        .map(|k| {
            let u = Param::new(lo.value() + (hi.value() - lo.value()) * f64::from(k) / 4.0);
            let (p, q) = (a.evaluate(u).unwrap(), b.evaluate(u).unwrap());
            let d =
                |x: rumi_core::units::Length, y: rumi_core::units::Length| x.value() - y.value();
            (d(p.x, q.x).powi(2) + d(p.y, q.y).powi(2) + d(p.z, q.z).powi(2)).sqrt()
        })
        .fold(0.0, f64::max)
}

fn curve2_gap(a: &rumi_nurbs::Curve2D, b: &rumi_nurbs::Curve2D) -> f64 {
    if a == b {
        return 0.0;
    }
    let (lo, hi) = a.domain();
    if (lo, hi) != b.domain() {
        return f64::INFINITY;
    }
    (0..=4)
        .map(|k| {
            let u = Param::new(lo.value() + (hi.value() - lo.value()) * f64::from(k) / 4.0);
            let (p, q) = (a.evaluate(u).unwrap(), b.evaluate(u).unwrap());
            ((p.x.value() - q.x.value()).powi(2) + (p.y.value() - q.y.value()).powi(2)).sqrt()
        })
        .fold(0.0, f64::max)
}

/// Largest distance between `a` and `b` at the same parameters over a 3 x 3 grid of their common domain: a
/// plane patch's extent follows its edges' samples, so only the surface itself, not its extent, must not move.
fn surface_gap(a: &rumi_nurbs::Surface, b: &rumi_nurbs::Surface) -> f64 {
    if a == b {
        return 0.0;
    }
    let ((au, av), (bu, bv)) = (a.domains(), b.domains());
    let span = |x: (Param, Param), y: (Param, Param)| {
        (x.0.value().max(y.0.value()), x.1.value().min(y.1.value()))
    };
    let (u, v) = (span(au, bu), span(av, bv));
    let mut worst = 0.0_f64;
    for i in 0..=2 {
        for j in 0..=2 {
            let at = |r: (f64, f64), k: i32| Param::new(r.0 + (r.1 - r.0) * f64::from(k) / 2.0);
            let (p, q) = (
                a.evaluate(at(u, i), at(v, j)).unwrap(),
                b.evaluate(at(u, i), at(v, j)).unwrap(),
            );
            let d =
                |x: rumi_core::units::Length, y: rumi_core::units::Length| x.value() - y.value();
            worst =
                worst.max((d(p.x, q.x).powi(2) + d(p.y, q.y).powi(2) + d(p.z, q.z).powi(2)).sqrt());
        }
    }
    worst
}

/// Healing moves no surface, and no 3D curve or pcurve by more than `slack` (the distance a `LINE` edge moves
/// with its healed end, CR #1328; a B-spline edge moves not at all).
fn assert_same_geometry(what: &str, healed: &Brep, unhealed: &Brep, slack: f64) {
    assert_eq!(healed.surfaces().len(), unhealed.surfaces().len(), "{what}");
    for (i, (a, b)) in healed
        .surfaces()
        .iter()
        .zip(unhealed.surfaces())
        .enumerate()
    {
        let d = surface_gap(a, b);
        assert!(
            d <= BREP_DEFAULT.length().value(),
            "{what}: surface {i} moved {d} mm"
        );
    }
    assert_eq!(healed.curves3d().len(), unhealed.curves3d().len(), "{what}");
    assert_eq!(healed.curves2d().len(), unhealed.curves2d().len(), "{what}");
    for (i, (a, b)) in healed
        .curves3d()
        .iter()
        .zip(unhealed.curves3d())
        .enumerate()
    {
        let d = curve3_gap(a, b);
        assert!(d <= slack, "{what}: 3D curve {i} moved {d} mm");
    }
    for (i, (a, b)) in healed
        .curves2d()
        .iter()
        .zip(unhealed.curves2d())
        .enumerate()
    {
        let d = curve2_gap(a, b);
        assert!(d <= slack, "{what}: pcurve {i} moved {d} mm");
    }
}

#[test]
fn gap_fixture_heals_and_reports() {
    let bytes = fixture("gap.step");
    let healed = rumi_step::read_healed(&bytes, IMPORT_BOOLEAN, IMPORT_HEAL, BrepChecks)
        .unwrap_or_else(|e| panic!("{e}"));
    let unhealed =
        rumi_step::read(&bytes, IMPORT_HEAL, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(healed.model.solids.len(), 1);
    assert_eq!(healed.reports.len(), 1);
    eprintln!("gap solid 0: {:?}", healed.reports[0]);
    let brep = &healed.model.solids[0].brep;
    let report = brep.validate();
    assert!(report.is_pass(), "{report}");

    let [moved] = healed.reports[0].moved.as_slice() else {
        panic!("wanted one Moved, got {:?}", healed.reports[0].moved);
    };
    let eps = BREP_DEFAULT.length().value();
    assert!(
        (moved.distance.value() - MOVED_MM).abs() <= eps,
        "moved {} mm, gap.py moved {MOVED_MM} mm",
        moved.distance.value()
    );
    // It is the vertex gap.py moved: the cube's (0, 0, 10) corner, shifted MOVED_MM in +z.
    let expected = [0.0, 0.0, 10.0 + MOVED_MM];
    let before = [moved.before.x, moved.before.y, moved.before.z].map(|c| c.value());
    for (axis, (b, e)) in before.iter().zip(expected).enumerate() {
        assert!(
            (b - e).abs() <= eps,
            "moved.before axis {axis} is {b} mm, gap.py's shifted corner has {e} mm"
        );
    }
    // The vertex keeps the import tolerance: it was moved, not widened.
    let v = &brep.vertices()[moved.vertex as usize];
    assert_eq!(
        v.tolerance, IMPORT_BOOLEAN,
        "vertex {} was widened",
        moved.vertex
    );
    assert_same_geometry("gap", brep, &unhealed.solids[0].brep, MOVED_MM + eps);
}

#[test]
fn cooke_heals_without_moving_a_surface() {
    let bytes = fixture("Cooke Triplet Barrel Demo.step");
    // Plan O4 (CR #1343): the Cooke is healed at `IMPORT_COOKE`, the tolerance `read` uses for it (#1155).
    let healed = rumi_step::read_healed(&bytes, IMPORT_COOKE, IMPORT_HEAL, BrepChecks)
        .unwrap_or_else(|e| panic!("{e}"));
    let unhealed =
        rumi_step::read(&bytes, IMPORT_COOKE, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(healed.model.solids.len(), unhealed.solids.len());
    assert_eq!(healed.reports.len(), healed.model.solids.len());
    for (k, s) in healed.model.solids.iter().enumerate() {
        let report = s.brep.validate();
        assert!(report.is_pass(), "solid {k}: {report}");
        eprintln!("cooke solid {k}: {:?}", healed.reports[k]);
        // A Moved entry stays within the vertices' own gaps, which `IMPORT_COOKE` covers.
        for m in &healed.reports[k].moved {
            assert!(
                m.distance.value() <= IMPORT_COOKE.length().value(),
                "solid {k}: vertex {} moved {} mm",
                m.vertex,
                m.distance.value()
            );
        }
        // No edge or vertex tolerance past the ceiling.
        let brep = &s.brep;
        let ceiling = IMPORT_COOKE.length().value();
        for (i, v) in brep.vertices().iter().enumerate() {
            let t = v.tolerance.length().value();
            assert!(t <= ceiling, "solid {k}: vertex {i} tolerance {t} mm");
        }
        for (i, e) in brep.edges().iter().enumerate() {
            let t = e.tolerance.length().value();
            assert!(t <= ceiling, "solid {k}: edge {i} tolerance {t} mm");
        }
        // The Cooke has no `LINE` (CR #1343), so its slack is zero: surfaces, 3D curves and pcurves equal the unhealed read's.
        assert_same_geometry(
            &format!("solid {k}"),
            &s.brep,
            &unhealed.solids[k].brep,
            0.0,
        );
    }
}
