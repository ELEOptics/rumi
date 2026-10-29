//! Plan #1208 O3: a gap `rumi-step` refuses, and OCCT reads.
//!
//! oracle: fixture `fixtures/step/gap.py` (a 10 mm cube, one vertex moved 10 um); reference OCCT `step_import`
//! (`gap.oracle.json`, `gap.mass.json`); closed-form the cube volume, 1000 mm^3

use std::path::PathBuf;

use rumi_brep::BrepError;
use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE, MASS_OCCT_REL};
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

#[test]
fn gap_fixture_is_refused_and_occt_reads_it() {
    let path = fixtures().join("gap.step");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

    // rumi-step refuses the moved corner at both import ceilings.
    for (name, ceiling) in [
        ("IMPORT_BOOLEAN", IMPORT_BOOLEAN),
        ("IMPORT_COOKE", IMPORT_COOKE),
    ] {
        match rumi_step::read(&bytes, ceiling, BrepChecks) {
            Err(rumi_step::Error::Brep(BrepError::ToleranceAboveCeiling {
                entity,
                id,
                needed,
                ..
            })) => {
                assert!(entity == "edge" || entity == "vertex", "{name}: {entity}");
                println!(
                    "{name}: refused, {entity} {id} needs {} mm",
                    needed.length().value()
                );
            }
            other => panic!("{name}: wanted ToleranceAboveCeiling, got {other:?}"),
        }
    }

    // OCCT reads it as one closed cube.
    let oracle = json("gap.oracle.json");
    let volumes = oracle["volumes"].as_array().expect("volumes");
    assert_eq!(volumes.len(), 1);
    assert_eq!(volumes[0]["faces"], 6);
    assert_eq!(volumes[0]["edges"], 12);
    let mass = json("gap.mass.json");
    let volume = mass["volumes"][0]["volume"].as_f64().expect("volume");
    println!(
        "OCCT: {} volume, {} faces, {} edges, volume {volume} mm^3",
        volumes.len(),
        volumes[0]["faces"],
        volumes[0]["edges"]
    );
    assert!((volume - 1000.0).abs() <= MASS_OCCT_REL.ratio().value() * 1000.0_f64.max(1.0));
}

/// `gap.py`'s `MOVED_MM`: the distance the fixture moves one vertex off its edges' ends, 10 um.
const MOVED_MM: f64 = 0.01;

#[test]
fn gap_refusal_needs_the_moved_distance() {
    let path = fixtures().join("gap.step");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    match rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks) {
        Err(rumi_step::Error::Brep(BrepError::ToleranceAboveCeiling { needed, .. })) => {
            // A refusal from the moved corner needs the move less what the ceiling already covers.
            let needed = needed.length().value();
            let floor = MOVED_MM - IMPORT_BOOLEAN.length().value();
            assert!(
                needed >= floor,
                "needs {needed} mm, the move less the ceiling is {floor} mm"
            );
        }
        other => panic!("wanted ToleranceAboveCeiling, got {other:?}"),
    }
}
