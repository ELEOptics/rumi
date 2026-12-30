//! Row AZ (roadmap R11, E4-11): the committed tier (`fixtures/step/nist/`, `rumi-step`'s `tests/corpus.rs`) scored
//! with `mesher: inhouse` in the gate, against the committed baseline `fixtures/step/nist/inhouse.baseline.json`, with
//! Gmsh on the same geometry at the same size as the reference.
//!
//! oracle: property R11: the scoreboard is JSON in a run, one entry per model with its outcome, size, time, and for a
//! mesh its count, min dihedral and max aspect; no model's outcome is later in R11's order than its baseline's;
//! reference Gmsh 4.15.2 on each model at the same size, recorded beside it (Gmsh refuses some of this tier).

use std::path::PathBuf;

use rumi_mesh_score::{Baseline, Model, Options, read_board, regressions, score, write_board};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The host's 1-minute load average as the system gives it (`/proc/loadavg` on Linux, `sysctl -n vm.loadavg` on macOS),
/// or `None`. Printed beside the tier's lines, so a model over its CPU budget on a loaded host reads as such (the
/// user's "Keep sharing", 2026-12-17: the farm's hosts stay shared, and such a model is re-run by hand).
fn load_1min() -> Option<String> {
    let text = std::fs::read_to_string("/proc/loadavg").ok().or_else(|| {
        let out = std::process::Command::new("sysctl")
            .args(["-n", "vm.loadavg"])
            .output()
            .ok()?;
        String::from_utf8(out.stdout).ok()
    })?;
    text.split_whitespace()
        .find(|w| w.parse::<f64>().is_ok())
        .map(str::to_string)
}

/// Given the committed tier and its baseline; when each model is scored in its own process under the baseline's
/// budget, with Gmsh as reference; then the board is a run's `scoreboard.json` that reads back the same, every model
/// has an entry with its size and Gmsh's reference (kept for a model killed over budget), and nothing regressed.
#[test]
fn the_committed_tier_has_not_regressed() {
    let nist = root().join("fixtures/step/nist");
    let base = Baseline::from_json(
        &std::fs::read_to_string(nist.join("inhouse.baseline.json")).expect("the baseline"),
    )
    .expect("a baseline");
    let mut models: Vec<Model> = std::fs::read_dir(&nist)
        .expect("the tier")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "stp"))
        .map(Model::Step)
        .collect();
    models.sort_by_key(Model::name);
    assert_eq!(models.len(), 8, "the committed tier");
    let options = Options {
        reference: true,
        jobs: 3,
        ..base.options()
    };
    // Gmsh's reference runs and the board's run, under cargo's target tmp dir; a fixed name, emptied first.
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-committed");
    let _ = std::fs::remove_dir_all(&runs);
    let load_before = load_1min().unwrap_or_else(|| "unknown".into());
    let entries = score(
        &models,
        &options,
        env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
        &runs,
    );

    let run = write_board(&entries, &options, &runs).expect("the board's run");
    let back = read_board(&run.dir).expect("the board");
    assert_eq!(back, entries, "the board reads back");
    let _ = std::fs::remove_dir_all(&runs);

    println!(
        "host: load {load_before} over 1 min before the tier, {} after, {} logical CPUs",
        load_1min().unwrap_or_else(|| "unknown".into()),
        std::thread::available_parallelism().map_or_else(|_| "unknown".into(), |n| n.to_string())
    );
    for e in &entries {
        println!("{}", e.line());
        assert!(
            e.reference.is_some(),
            "{}: Gmsh's reference is recorded",
            e.model
        );
        assert!(e.size.value() > 0.0, "{}: its size is recorded", e.model);
    }
    let found = regressions(&base, &entries);
    assert!(found.is_empty(), "regressions: {found:#?}");
}
