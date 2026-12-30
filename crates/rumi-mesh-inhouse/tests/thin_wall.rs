//! Row graded-surface, the user's "Thin-wall cap, prototype" (2026-12-19): a face with an opposed face closer than the
//! size `h` takes a surface size of at most `k t`, `t` the wall's thickness, so the tets that span the wall are not
//! flat by construction.
//!
//! oracle: closed-form (the bound below). A tet with a face on a surface triangle of inradius `r` and its fourth node inside a wall of
//! thickness `t` has a dihedral of at most atan(t / r) at that face. A uniform surface at `h` has triangles of inradius
//! up to h / (2 sqrt 3) (the equilateral triangle of side h), so any mesh that keeps one of them on the wall has its
//! worst dihedral at most atan(2 sqrt(3) t / h): 13.0 degrees for the 2 mm plate at 30 mm. A worst dihedral above
//! that bound says no tet stands on such a triangle. fixture `fixtures/step/thin/thin_plate.step`, a 120 x 120 x 2 mm box
//! (`thin_plate.geo`, Gmsh 4.15.2).

use std::path::PathBuf;

use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_core::units::Length;
use rumi_mesh_inhouse::{Spec, mesh_solids, mesh_step};
use rumi_validate::{BrepChecks, Validate};

/// Given the 2 mm plate meshed at 30 mm; when `mesh_step` meshes it; then the volume mesh's worst dihedral is above
/// atan(2 sqrt(3) t / h), the most a tet on a uniform 30 mm triangle of the plate can reach. Red until the thin-wall cap
/// lands: 4.18 degrees at d8f0c2bd (2,866 tets).
#[test]
fn a_thin_plate_is_meshed_with_no_tet_flat_across_it() {
    let step =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/thin/thin_plate.step");
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("thin_wall");
    let _ = std::fs::remove_dir_all(&runs);
    let (t, h) = (2.0f64, 30.0f64);
    let spec = Spec {
        max_edge: Length::new(h),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let (_, mesh) = mesh_step(&step, &spec, &runs).expect("the plate meshes");
    let worst = rumi_validate::inspect(&mesh)
        .tets()
        .iter()
        .map(|q| q.min_dihedral.radians())
        .fold(f64::INFINITY, f64::min);
    let bound = (2.0 * 3f64.sqrt() * t / h).atan();
    assert!(
        worst > bound,
        "worst dihedral {:.2} deg, not above {:.2} deg ({} tets)",
        worst.to_degrees(),
        bound.to_degrees(),
        mesh.tets.len()
    );
}

/// Given a 360 x 360 x 0.3 mm sheet at 30 mm, a wall 100 times thinner than the size, whose cap would ask for 0.9 mm
/// triangles over all of it, some 700,000; when it is meshed; then it meshes, every checker passing, as it does without the
/// cap.
/// oracle: closed-form an equilateral triangle of side 0.9 mm is 0.35 mm^2 and the sheet's two sides 259,200 mm^2;
/// property `rumi-validate`'s checks; fixture `fixtures/step/thin/sheet.step` (`sheet.geo`, Gmsh 4.15.2)
#[test]
fn a_sheet_too_thin_for_the_cap_is_meshed_without_it() {
    let step =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/thin/sheet.step");
    let bytes = std::fs::read(step).expect("the fixture");
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("reads");
    let spec = Spec {
        max_edge: Length::new(30.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let mesh = mesh_solids(&model, &spec).expect("the sheet meshes");
    let report = mesh.validate();
    assert!(report.is_pass(), "{report}");
}
