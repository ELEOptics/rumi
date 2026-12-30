// oracle: closed-form the frustum `pi h (R^2 + R r + r^2) / 3`, the countersunk plate `7200 - 36 pi - 316 pi / 3`
// mm^3, and its faces, edges and turns counted by hand from the shapes (`fixtures/step/cone/truncated.py`)
//! #3526 (plan #3557, O1): a cone cut off before its apex, written by OpenCASCADE with a seam edge, reads with no
//! edge that no trim uses.

use std::f64::consts::PI;
use std::path::PathBuf;

use rumi_brep::mass;
use rumi_core::tolerance::{IMPORT_BOOLEAN, MASS_OCCT_REL};
use rumi_validate::{BrepChecks, Validate};

/// Given `cone/<stem>.step`; when it is read; then the full B-rep check passes, the solid has `counts` faces,
/// edges and turns, and its exact volume is `volume` within `MASS_OCCT_REL`.
fn reads(stem: &str, counts: (usize, usize, usize), volume: f64) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/cone")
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
    let tol = MASS_OCCT_REL.ratio().value() * volume.abs().max(1.0);
    assert!(
        (got - volume).abs() <= tol,
        "{stem}: volume {got}, closed form {volume}"
    );
}

#[test]
fn a_truncated_cone_reads_with_no_unused_edge() {
    let volume = PI * 10.0 * (10.0 * 10.0 + 10.0 * 5.0 + 5.0 * 5.0) / 3.0;
    reads("frustum", (3, 2, 1), volume);
}

#[test]
fn a_countersunk_plate_reads_with_no_unused_edge() {
    let volume = 7200.0 - 36.0 * PI - 316.0 * PI / 3.0;
    reads("countersunk", (8, 15, 2), volume);
}
