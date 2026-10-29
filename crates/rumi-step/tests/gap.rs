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
#[ignore = "#1211: fixtures/step/gap.step does not exist yet; unskipped by #1212"]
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
