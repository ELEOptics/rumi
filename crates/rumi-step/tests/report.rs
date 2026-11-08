//! Plan #1752 O4: `read` reports what it widened, and refuses an edge beyond `k` times the declared uncertainty.
//!
//! oracle: fixture `fixtures/step/beyond.py` (a 10 mm cube declaring 5e-3 mm, its top edge from (0, 0, 10) to
//! (10, 0, 10) a cubic B-spline whose inner control points are raised normal to the planar top face, so the curve
//! peaks at 0.75 of the raise: 1.5 and 3 times the declared value); closed-form the scripted peak; reference OCCT
//! `step_import` (`beyond.mass.json`) for the mass

use std::path::PathBuf;

use rumi_brep::Widened;
use rumi_core::tolerance::{IMPORT_BOOLEAN, MASS_OCCT_BSPLINE_REL, ORACLE_BBOX};
use rumi_step::StepSolid;
use rumi_validate::BrepChecks;

mod common;
use common::{Mass, MassRecord, mass_of, mass_within, xyz};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

fn bytes(stem: &str) -> Vec<u8> {
    let path = fixtures().join(format!("{stem}.step"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `beyond.py`'s `DECLARED_MM`: the uncertainty the file declares, 5e-3 mm (a hand copy).
const DECLARED_MM: f64 = 5e-3;

/// What `read` kept of `build()`'s widening, largest `to` first. #1767 replaces this helper with the `StepSolid::widened` field #1765 adds.
fn widened(_solid: &StepSolid) -> Vec<Widened> {
    unimplemented!("#1767 replaces this with the StepSolid::widened field #1765 adds")
}

/// The file's declared uncertainty in mm. #1767 replaces this helper with the `StepSolid::declared` field #1765 adds.
fn declared(_solid: &StepSolid) -> Option<f64> {
    unimplemented!("#1767 replaces this with the StepSolid::declared field #1765 adds")
}

/// The report ranks the edge the file puts 1.5 times its declared uncertainty off its face first, with `to` at the
/// scripted peak, past `declared`; a file that declares more than it needs reports nothing.
#[test]
#[ignore = "#1767: skipped until #1765 adds StepSolid::widened and StepSolid::declared, which this test reads"]
fn the_report_ranks_the_offset_edge_first() {
    let model =
        rumi_step::read(&bytes("beyond"), IMPORT_BOOLEAN, BrepChecks).expect("beyond reads");
    let solid = &model.solids[0];
    let declared_mm = declared(solid).expect("beyond declares an uncertainty");
    assert!((declared_mm - DECLARED_MM).abs() <= ORACLE_BBOX.length().value());

    // The offset edge is the one between (0, 0, 10) and (10, 0, 10).
    let brep = &solid.brep;
    let offset_edge = brep
        .edges()
        .iter()
        .position(|e| {
            let ends: Vec<[f64; 3]> = e
                .vertices
                .iter()
                .map(|&v| xyz(brep.vertex(v).point))
                .collect();
            ends.contains(&[0.0, 0.0, 10.0]) && ends.contains(&[10.0, 0.0, 10.0])
        })
        .expect("the top edge along x at y = 0");

    let report = widened(solid);
    assert_eq!(report[0].entity, "edge");
    assert_eq!(report[0].id as usize, offset_edge);
    let to = report[0].to.length().value();
    let want = 1.5 * DECLARED_MM;
    assert!(
        (to - want).abs() <= ORACLE_BBOX.length().value(),
        "to {to} mm, the scripted peak is {want} mm"
    );
    assert!(
        to > declared_mm,
        "{to} mm is not past the declared {declared_mm} mm"
    );

    // The mass is OCCT's: the bump above the top face adds 0.083 mm^3.
    let text =
        std::fs::read_to_string(fixtures().join("beyond.mass.json")).expect("beyond.mass.json");
    let record: MassRecord = serde_json::from_str(&text).expect("json");
    let m = &record.volumes[0];
    let got = mass_of(brep, brep.solid_ids().next().expect("a solid"));
    let want = Mass {
        area: m.area,
        volume: m.volume,
        centroid: m.centroid,
    };
    assert!(
        mass_within(&got, &want, MASS_OCCT_BSPLINE_REL.ratio().value()),
        "{got:?} vs {want:?}"
    );

    // bar.step meets its tolerance everywhere: nothing widened.
    let bar = rumi_step::read(&bytes("bar"), IMPORT_BOOLEAN, BrepChecks).expect("bar reads");
    for s in &bar.solids {
        assert!(widened(s).is_empty(), "bar widened {:?}", widened(s));
    }
}

/// An edge 3 times the declared uncertainty off its face is beyond the ceiling `k` times the declared value sets.
#[test]
#[ignore = "#1767: skipped until #1766 puts the k times declared ceiling in read; today it refuses through the default ceiling, not the k-times rule this test means"]
fn an_edge_beyond_k_times_declared_refuses() {
    match rumi_step::read(&bytes("beyond_far"), IMPORT_BOOLEAN, BrepChecks) {
        Err(rumi_step::Error::PcurveFit { .. }) => {}
        other => panic!("wanted PcurveFit, got {other:?}"),
    }
}
