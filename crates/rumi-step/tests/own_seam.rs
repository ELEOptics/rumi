// oracle: closed-form the loft `1960 pi / 3`, the pipe `40 pi (sqrt 2 + asinh 1)` (Pappus, the parabola's length
// `10 (sqrt 2 + asinh 1)`) and the dome `700 pi / 3` mm^3; reference OpenCASCADE's volume of the holed loft,
// 2021.1405 mm^3, printed by `fixtures/step/closed/closed.py`; faces and edges counted by hand from the shapes
//! #3560 (plan #3559, O1): a closed B-spline face whose loop uses the file's own seam edge both ways, written by
//! OpenCASCADE, reads into a valid solid.

use std::f64::consts::{PI, SQRT_2};
use std::path::PathBuf;

use rumi_brep::mass;
use rumi_core::tolerance::{BREP_DEFAULT, IMPORT_BOOLEAN, MASS_OCCT_BSPLINE_REL};
use rumi_step::Error;
use rumi_validate::{BrepChecks, Validate};

/// The text of `closed/<stem>.step`.
fn fixture(stem: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/closed")
        .join(format!("{stem}.step"));
    std::fs::read_to_string(path).expect("the fixture")
}

/// Given `closed/<stem>.step`; when it is read; then as `step_reads`.
fn reads(stem: &str, counts: (usize, usize, usize), volume: f64, tol: f64) {
    step_reads(stem, &fixture(stem), counts, volume, tol);
}

/// Given a STEP text; when it is read; then the full B-rep check passes, the solid has `counts` faces, edges and
/// turns, and its exact volume is `volume` within `tol` mm^3.
fn step_reads(stem: &str, step: &str, counts: (usize, usize, usize), volume: f64, tol: f64) {
    let model =
        rumi_step::read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect("the fixture reads");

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
fn a_dome_reads_whatever_edge_its_loop_starts_at() {
    let step = fixture("dome");
    let listed = "#19 = EDGE_LOOP('',(#20,#67,#105));";
    assert!(step.contains(listed), "the dome's loop");
    let area = 2.0 * PI * 100.0;
    for order in ["(#67,#105,#20)", "(#105,#20,#67)"] {
        let step = step.replace(listed, &format!("#19 = EDGE_LOOP('',{order});"));
        step_reads(
            order,
            &step,
            (2, 2, 0),
            700.0 * PI / 3.0,
            within_import(area),
        );
    }
}

#[test]
fn an_own_seam_loop_outside_the_range_is_refused() {
    // A 1 mm radius hole across the seam of a scaled ball: the face's loop closes but crosses the surface's range.
    let step = fixture("ellipsoid_hole");
    let e = rumi_step::read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks)
        .map(|_| ())
        .unwrap_err();
    assert!(
        matches!(e, Error::Unsupported { id: 34, .. }),
        "want the surface #34 refused, got {e:?}"
    );
}

#[test]
fn a_loft_with_a_hole_across_its_seam_reads() {
    let volume = 2021.1405;
    let tol = MASS_OCCT_BSPLINE_REL.ratio().value() * volume;
    // The hole's wall is a full-turn cylinder that reads with no seam edge, so it counts one turn; 7 + 1 is the
    // file's 8 `EDGE_CURVE`s (spec E3-06, "Summary and the oracle comparison").
    reads("loft_hole", (5, 7, 1), volume, tol);
}

#[test]
fn a_loft_with_a_gap_at_its_seam_reads_and_reports_it() {
    // The seam curve's end point moved in y: the loop misses closing at the top rim by that much.
    let gap = 0.005;
    let step = fixture("loft");
    let end = "#87 = CARTESIAN_POINT('',(10.,4.396062423308E-15,10.));";
    assert!(step.contains(end), "the seam curve's end point");
    let step = step.replace(end, &format!("#87 = CARTESIAN_POINT('',(10.,{gap},10.));"));
    let model = rumi_step::read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks)
        .expect("the edited loft reads");

    let [s] = model.solids.as_slice() else {
        panic!("{} solids", model.solids.len());
    };
    let report = s.brep.validate();
    assert!(report.is_pass(), "{report}");
    assert!(
        s.widened
            .iter()
            .any(|w| w.entity == "edge"
                && w.to.length().value() >= gap - BREP_DEFAULT.length().value()),
        "widened {:?}",
        s.widened
    );
    let solid = s.brep.solid_ids().next().expect("a solid");
    let got = mass::properties(&s.brep, solid)
        .expect("mass")
        .volume
        .value();
    let area = PI * (10.0 + 6.0) * 164.0_f64.sqrt();
    let volume = 1960.0 * PI / 3.0;
    assert!(
        (got - volume).abs() <= gap * area,
        "volume {got}, want {volume} within {}",
        gap * area
    );
}

/// Given `dome.step` with its seam curve's end at the pole moved by `gap` mm along x or y; when it is read; then the
/// B-rep check passes, the solid has 2 faces, 2 edges and no turn, an edge is widened by the gap, and the volume is
/// the dome's within the gap times the dome's area bound.
fn dome_with_a_missed_pole_reads(moved: impl Fn(f64) -> String) {
    let step = fixture("dome");
    let end = "#30 = CARTESIAN_POINT('',(6.123233995737E-16,-1.049831847863E-31,5.));";
    assert!(step.contains(end), "the seam curve's end point");
    for gap in [0.0015, 0.005, 0.05] {
        let step = step.replace(end, &format!("#30 = CARTESIAN_POINT('',{});", moved(gap)));
        let area = 2.0 * PI * 100.0;
        let name = format!("dome, gap {gap}");
        step_reads(&name, &step, (2, 2, 0), 700.0 * PI / 3.0, gap * area);
        let model = rumi_step::read(step.as_bytes(), IMPORT_BOOLEAN, BrepChecks).expect("it reads");
        let widened = &model.solids[0].widened;
        assert!(
            widened.iter().any(|w| w.entity == "edge"
                && w.to.length().value() >= gap - BREP_DEFAULT.length().value()),
            "{name}: widened {widened:?}"
        );
    }
}

#[test]
fn a_dome_whose_seam_misses_its_pole_sideways_reads() {
    dome_with_a_missed_pole_reads(|gap| format!("(6.123233995737E-16,{gap},5.)"));
}

#[test]
fn a_dome_whose_seam_stops_short_of_its_pole_reads() {
    dome_with_a_missed_pole_reads(|gap| format!("({gap},-1.049831847863E-31,5.)"));
}
