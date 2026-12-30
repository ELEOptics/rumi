// oracle: closed-form volume and area of a sphere wedge and of an obliquely cut cylinder; property a face's box contains its own trims (agent_docs/specs/E4-05-surface-mesher.md, "The analytic box"); fixture fixtures/step/review-2298/make.py (Gmsh occ)
//! Regression tests for three findings of the review of PR #2298 (plan #2278). Each reads a valid solid that the
//! corpus does not hold; none of them asserts a recorded number.
//!
//! 1. `a_sphere_lune_wider_than_a_half_turn_reads_its_own_side`: two meridians that meet at both poles.
//! 2. `a_torus_face_with_a_hole_beside_tube_angle_pi_reads`: an inner loop a tube period from the outer one.
//! 3. `a_cylinder_face_box_contains_its_oblique_rim`: a rim whose height peaks between the box's samples.

use std::f64::consts::PI;
use std::path::PathBuf;

use rumi_brep::{Brep, FaceId, TrimKind};
use rumi_core::tolerance::{IMPORT_BOOLEAN, KNOT_ROUND_OFF, MASS_OCCT_REL};
use rumi_core::units::Param;
use rumi_nurbs::Analytic;
use rumi_validate::{BrepChecks, Validate};

mod common;
use common::mass_of;

fn read(stem: &str) -> Result<rumi_step::StepModel, rumi_step::Error> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/review-2298")
        .join(format!("{stem}.step"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks)
}

fn faces(b: &Brep) -> Vec<FaceId> {
    b.solid_ids()
        .flat_map(|s| b.solid(s).shells.clone())
        .flat_map(|sh| b.shell(sh).faces.clone())
        .collect()
}

/// `|got - want| <= MASS_OCCT_REL * max(1, |want|)`.
fn close(got: f64, want: f64) -> bool {
    (got - want).abs() <= MASS_OCCT_REL.ratio().value() * want.abs().max(1.0)
}

/// Finding 1. `wedge.step` is a sphere of radius 5 mm with a 90 degree wedge removed: its spherical face is the
/// 270 degree lune between two meridians, and its two flat faces are half discs.
///
/// oracle: closed-form volume `(3/4) (4/3) pi r^3 = pi r^3`, area `3 pi r^2 + 2 (pi r^2 / 2) = 4 pi r^2`
#[test]
fn a_sphere_lune_wider_than_a_half_turn_reads_its_own_side() {
    let model = read("wedge").unwrap_or_else(|e| panic!("wedge: {e}"));
    let b = &model.solids[0].brep;
    let report = b.validate();
    assert!(report.is_pass(), "wedge: {report}");
    let r: f64 = 5.0;
    let m = mass_of(b, b.solid_ids().next().unwrap());
    assert!(
        close(m.volume, PI * r.powi(3)),
        "wedge volume {} mm^3, want {}",
        m.volume,
        PI * r.powi(3)
    );
    assert!(
        close(m.area, 4.0 * PI * r * r),
        "wedge area {} mm^2, want {}",
        m.area,
        4.0 * PI * r * r
    );
}

/// Finding 2. A cylinder of radius 10 mm with a ring groove (a torus of major radius 10.5 mm, minor 1 mm) and a
/// radial hole of radius 0.25 mm drilled into the groove 0.5 mm above (`groove_above`) or below (`groove_below`)
/// its bottom. The groove is one torus face that straddles tube angle pi: its two rims and the hole, three loops (no seam).
///
/// oracle: property both solids are valid and differ by a mirror in z, so both read and pass the full check
#[test]
fn a_torus_face_with_a_hole_beside_tube_angle_pi_reads() {
    let mut failures = Vec::new();
    for stem in ["groove_above", "groove_below"] {
        match read(stem) {
            Err(e) => failures.push(format!("{stem}: {e}")),
            Ok(model) => {
                let b = &model.solids[0].brep;
                let report = b.validate();
                if !report.is_pass() {
                    failures.push(format!("{stem}: {report}"));
                }
                let holed = faces(b).into_iter().any(|f| {
                    let face = b.face(f);
                    matches!(
                        b.surface(face.surface).analytic(),
                        Some(Analytic::Torus { .. })
                    ) && face.loops.len() == 3
                });
                if !holed {
                    failures.push(format!("{stem}: no torus face with three loops"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Finding 3. `oblique.step` is a cylinder of radius 10 mm about z cut by a 45 degree plane through (0, 0, 20)
/// whose normal's azimuth is 0.3 rad, so the wall's upper rim is an ellipse from z = 10 to z = 30 mm whose top is
/// off the seam. Every trim of an analytic face stays inside the face's box in a direction that is not periodic
/// (spec E4-05, "The analytic box": "inside the box by the reader's construction"), at 1024 fractions of the trim.
///
/// oracle: property a trim's `v` lies in its surface's `v` range; closed-form volume `pi r^2 * 20`
#[test]
fn a_cylinder_face_box_contains_its_oblique_rim() {
    let model = read("oblique").unwrap_or_else(|e| panic!("oblique: {e}"));
    let b = &model.solids[0].brep;
    let report = b.validate();
    assert!(report.is_pass(), "oblique: {report}");
    let slack = KNOT_ROUND_OFF.param().value();
    let mut worst: f64 = 0.0;
    let mut cylinder_trims = 0;
    for f in faces(b) {
        let face = b.face(f);
        let surface = b.surface(face.surface);
        if !matches!(surface.analytic(), Some(Analytic::Cylinder { .. })) {
            continue;
        }
        let (_, (v0, v1)) = surface.domains();
        for &l in &face.loops {
            for &t in &b.loop_(l).trims {
                let trim = b.trim(t);
                if trim.kind == TrimKind::Singular {
                    continue;
                }
                cylinder_trims += 1;
                let (d0, d1) = (trim.domain.0.value(), trim.domain.1.value());
                for k in 0..=1024 {
                    let s = d0 + (d1 - d0) * f64::from(k) / 1024.0;
                    let v = b
                        .curve2d(trim.curve)
                        .evaluate(Param::new(s))
                        .unwrap()
                        .y
                        .value();
                    worst = worst.max(v0.value() - v).max(v - v1.value());
                }
            }
        }
    }
    assert!(cylinder_trims > 0, "oblique: no cylinder trim");
    let m = rumi_brep::mass::properties(b, b.solid_ids().next().unwrap());
    println!("oblique: worst excursion {worst:e} mm, mass {m:?}");
    assert!(
        worst <= slack * 30.0,
        "oblique: a trim leaves its face's v range by {worst:e} mm"
    );
    let m = m.unwrap_or_else(|e| panic!("oblique: mass: {e}"));
    let want = PI * 100.0 * 20.0;
    assert!(
        close(m.volume.value(), want),
        "oblique volume {} mm^3, want {want}",
        m.volume.value()
    );
}
