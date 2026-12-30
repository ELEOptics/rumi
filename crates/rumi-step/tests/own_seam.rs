// oracle: closed-form the loft `1960 pi / 3`, the pipe `40 pi (sqrt 2 + asinh 1)` (Pappus, the parabola's length
// `10 (sqrt 2 + asinh 1)`) and the dome `700 pi / 3` mm^3; reference OpenCASCADE's volume of the holed loft,
// 2021.1405 mm^3, printed by `fixtures/step/closed/closed.py`; faces and edges counted by hand from the shapes
//! #3560 (plan #3559, O1): a closed B-spline face whose loop uses the file's own seam edge both ways, written by
//! OpenCASCADE, reads into a valid solid.

use std::f64::consts::{PI, SQRT_2};
use std::path::PathBuf;

use rumi_brep::mass;
use rumi_core::tolerance::{IMPORT_BOOLEAN, MASS_OCCT_BSPLINE_REL};
use rumi_validate::{BrepChecks, Validate};

/// Given `closed/<stem>.step`; when it is read; then the full B-rep check passes, the solid has `counts` faces,
/// edges and turns, and its exact volume is `volume` within `tol` mm^3.
fn reads(stem: &str, counts: (usize, usize, usize), volume: f64, tol: f64) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/closed")
        .join(format!("{stem}.step"));
    let bytes = std::fs::read(path).expect("the fixture");
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("the fixture reads");

    let summary = model.summary().expect("a summary");
    let [s] = summary.solids.as_slice() else {
        panic!("{stem}: {} solids", summary.solids.len());
    };
    assert_eq!((s.faces, s.edges, s.turns), counts, "{stem}");

    let brep = &model.solids[0].brep;
    let report = brep.validate();
    assert!(report.is_pass(), "{stem}: {report}");
    let solid = brep.solid_ids().next().expect("a solid");
    let got = mass::properties(brep, solid).expect("mass").volume.value();
    assert!(
        (got - volume).abs() <= tol,
        "{stem}: volume {got}, want {volume} within {tol}"
    );
}

/// The volume bound of a surface within the import tolerance of its own, over `area` mm^2.
fn within_import(area: f64) -> f64 {
    IMPORT_BOOLEAN.length().value() * area
}

#[test]
fn an_off_axis_loft_reads() {
    // The curved face's area is at most pi (R + r) times its longest ruling, sqrt(10^2 + 8^2).
    let area = PI * (10.0 + 6.0) * 164.0_f64.sqrt();
    reads("loft", (3, 3, 0), 1960.0 * PI / 3.0, within_import(area));
}

#[test]
fn a_swept_pipe_reads() {
    let length = 10.0 * (SQRT_2 + 1.0_f64.asinh());
    // Pappus: the tube's perimeter times the spine's length.
    let area = 2.0 * PI * 2.0 * length;
    reads("pipe", (3, 3, 0), 4.0 * PI * length, within_import(area));
}

#[test]
fn a_dome_reads_with_its_pole() {
    // The half ellipsoid is convex and inside the half ball of radius 10, so its area is at most 2 pi 100.
    let area = 2.0 * PI * 100.0;
    reads("dome", (2, 2, 0), 700.0 * PI / 3.0, within_import(area));
}

#[test]
fn a_loft_with_a_hole_across_its_seam_reads() {
    let volume = 2021.1405;
    let tol = MASS_OCCT_BSPLINE_REL.ratio().value() * volume;
    // The hole's wall is a full-turn cylinder that reads with no seam edge, so it counts one turn; 7 + 1 is the
    // file's 8 `EDGE_CURVE`s (spec E3-06, "Summary and the oracle comparison").
    reads("loft_hole", (5, 7, 1), volume, tol);
}
