//! Plan #1208 O3: a gap `rumi-step` reads and reports in `widened` (ADR-0045), as OCCT reads it.
//!
//! oracle: fixture `fixtures/step/gap.py` (a 10 mm cube, one vertex moved 10 um); reference OCCT `step_import`
//! (`gap.oracle.json`, `gap.mass.json`); closed-form the cube volume, 1000 mm^3

use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, MASS_OCCT_REL, MESH_CHORD};
use rumi_validate::BrepChecks;
use serde_json::Value;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

fn json(name: &str) -> Value {
    let path = fixtures().join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// `gap.py`'s `MOVED_MM`: the distance the fixture moves one vertex off its edges' ends, 10 um.
const MOVED_MM: f64 = 0.01;

#[test]
fn gap_fixture_reads_with_its_gap_reported() {
    let path = fixtures().join("gap.step");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let model =
        rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(model.solids.len(), 1);
    let solid = &model.solids[0];
    let brep = &solid.brep;
    assert_eq!(brep.faces().len(), 6);
    assert_eq!(brep.edges().len(), 12);

    let floor = MOVED_MM - IMPORT_BOOLEAN.length().value();
    let largest = brep
        .vertices()
        .iter()
        .map(|v| v.tolerance.length().value())
        .chain(brep.edges().iter().map(|e| e.tolerance.length().value()))
        .fold(0.0_f64, f64::max);
    assert!(
        largest >= floor,
        "largest tolerance {largest} mm < {floor} mm"
    );
    let first = solid.widened.first().expect("a widened entry");
    assert!(
        first.to.length().value() >= floor,
        "widened[0] {first:?} < {floor} mm"
    );

    let mass = json("gap.mass.json");
    let want = mass["volumes"][0]["volume"].as_f64().expect("volume");
    let got = rumi_brep::mass::properties(brep, brep.solid_ids().next().unwrap())
        .expect("mass properties")
        .volume
        .value();
    assert!((got - want).abs() <= MASS_OCCT_REL.ratio().value() * want.abs());
}

#[test]
fn gap_widening_covers_the_moved_distance() {
    let path = fixtures().join("gap.step");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let model =
        rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
    // A widening needs the move less what the flag threshold already covers.
    let floor = MOVED_MM - IMPORT_BOOLEAN.length().value();
    let widened = &model.solids[0].widened;
    assert!(!widened.is_empty(), "no widened entry");
    assert!(
        widened.iter().any(|w| w.to.length().value() >= floor),
        "no widening reaches {floor} mm: {widened:?}"
    );
}

/// Plan #2051 O3: AD's `seed.py` edit of `nist_ftc_11_asme1_rb`, `#81`'s orientation `.F.` turned `.T.`.
/// The old text must occur once, so a changed fixture fails here and not as a silent no-op.
fn flipped_nist_ftc_11() -> Vec<u8> {
    const OLD: &str = "#81=ORIENTED_EDGE('',*,*,#80,.F.);";
    let path = fixtures().join("nist/nist_ftc_11_asme1_rb.stp");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(text.matches(OLD).count(), 1, "{OLD} must occur once");
    text.replace(OLD, "#81=ORIENTED_EDGE('',*,*,#80,.T.);")
        .into_bytes()
}

#[test]
#[ignore = "#2059: the reader refuses the flipped loop (LoopNotClosed) instead of widening its edge"]
fn a_flipped_oriented_edge_is_flagged_by_its_loop_closure() {
    // oracle: fixture AD's seeded table (plan #1994, #2000): a 201 mm loop-closure distance on the flipped copy.
    let model = rumi_step::read(&flipped_nist_ftc_11(), IMPORT_BOOLEAN, BrepChecks)
        .unwrap_or_else(|e| panic!("{e}"));
    let solid = &model.solids[0];
    let brep = &solid.brep;
    // Face #95 is the first face of the closed shell (`#188=CLOSED_SHELL('',(#95,...))`).
    let shell = brep.shell(brep.solid(brep.solid_ids().next().unwrap()).shells[0]);
    let face = brep.face(shell.faces[0]);
    let outer = brep.loop_(face.loops[0]);
    let on_outer = |id: u32| {
        outer
            .trims
            .iter()
            .any(|&t| brep.trim(t).edge.is_some_and(|e| e.index() as u32 == id))
    };
    assert!(
        solid.widened.iter().any(|w| w.entity == "edge"
            && w.to.length().value() > MESH_CHORD.length().value()
            && on_outer(w.id)),
        "no edge above MESH_CHORD on face #95's outer bound: {:?}",
        solid.widened
    );
}
