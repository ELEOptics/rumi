//! M1 acceptance (plan 1449): the committed NIST tier is scored against its recorded OCCT oracle.
//!
//! oracle: reference OCCT through `step_import` (rumi-mesh-gmsh), recorded beside each model

/// Every model of `fixtures/step/nist/` OCCT reads is matched or refused with a typed `Error`,
/// none reads and mismatches, and the scoreboard JSON is written.
#[test]
#[ignore = "#1457: the scoreboard (#1456) and the committed tier (#1455) land first"]
fn committed_tier_scores() {
    unimplemented!("scored by #1456 over the tier #1455 commits");
}

/// Every STEP file of `fixtures/step/nist/` has its `step_import` record (`.oracle.json` and `.mass.json`) or the
/// `.occt-refused.json` of a file OCCT refused, and each record parses.
#[test]
fn nist_records_cover_every_file() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let parse = |p: std::path::PathBuf| {
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        serde_json::from_str::<serde_json::Value>(&text)
            .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    };
    let mut steps = 0;
    for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if !matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("stp" | "step")
        ) {
            continue;
        }
        steps += 1;
        let with = |ext: &str| {
            dir.join(format!(
                "{}.{ext}",
                path.file_stem().unwrap().to_string_lossy()
            ))
        };
        if with("occt-refused.json").exists() {
            parse(with("occt-refused.json"));
        } else {
            parse(with("oracle.json"));
            parse(with("mass.json"));
        }
    }
    assert!(steps > 0, "no STEP file in {}", dir.display());
}
