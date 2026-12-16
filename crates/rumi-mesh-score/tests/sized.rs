//! CR #3319 (#3293's option (c), the user's "I accept c for ftc_09", 2026-12-15): the committed baseline may give a
//! model its own size, with the rule it was set by, in place of `per_diagonal`; nist ftc_09 gets 1 × its thinnest wall.
//!
//! oracle: spec CR #3319 (the field's shape: `"sizes": {"<model>": {"mm": <size>, "rule": "<the rule>"}}`, every other
//! key or a missing rule refused); measurement CR #3319's timing (ftc_09 at 1.76784 mm in the debug scorer under the
//! tier's 90 CPU s, on a 12-core mini: pass, 273,910 tets, 21.3 deg, 41.1 s alone and 59.9 to 60.4 s with eight copies
//! at once).

use std::path::PathBuf;

use rumi_core::units::Length;
use rumi_mesh_score::{Baseline, Model, Options, Outcome, score};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

fn baseline(sizes: serde_json::Value) -> String {
    serde_json::json!({
        "per_diagonal": 0.05,
        "cpu_s": 90,
        "models": {"bar": "pass"},
        "sizes": sizes,
    })
    .to_string()
}

/// Given a baseline that sizes `bar` (10 x 10 x 100 mm, so 0.05 of its diagonal is 5.05 mm) at 20 mm with its rule;
/// when `bar` is scored under the baseline's options; then its entry is meshed at 20 mm.
#[test]
fn a_size_in_the_baseline_is_the_size_its_model_is_scored_at() {
    let base = Baseline::from_json(&baseline(
        serde_json::json!({"bar": {"mm": 20.0, "rule": "a size for the test"}}),
    ))
    .expect("a baseline");
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-sized");
    let entry = score(
        &[Model::Step(fixtures().join("bar.step"))],
        &base.options(),
        env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
        &runs,
    )
    .remove(0);
    println!("{}", entry.line());
    assert_eq!(entry.size, Length::new(20.0), "{}", entry.line());
}

/// Given a baseline size without its rule, one with an unknown key, one that is not positive, and one for a model the
/// baseline does not list; when each is read; then each is `Failed` `baseline`.
#[test]
fn a_size_without_its_rule_or_with_another_key_is_refused() {
    for sizes in [
        serde_json::json!({"bar": {"mm": 20.0}}),
        serde_json::json!({"bar": {"mm": 20.0, "rule": ""}}),
        serde_json::json!({"bar": {"mm": 20.0, "rule": "r", "per_diagonal": 0.1}}),
        serde_json::json!({"bar": {"mm": 0.0, "rule": "r"}}),
        serde_json::json!({"other": {"mm": 20.0, "rule": "r"}}),
        serde_json::json!({"bar": {"rule": "r"}}),
        serde_json::json!({"bar": {"mm": "20", "rule": "r"}}),
        serde_json::json!({"bar": {"mm": -20.0, "rule": "r"}}),
        serde_json::json!({"bar": {"mm": 20.0, "rule": 7}}),
        serde_json::json!({"bar": 20.0}),
        serde_json::json!([20.0]),
    ] {
        match Baseline::from_json(&baseline(sizes.clone())) {
            Err(rumi_core::Error::Failed {
                what: "baseline", ..
            }) => {}
            other => panic!("{sizes}: {other:?}"),
        }
    }
}

/// Given a baseline that sizes `bar` at 20 mm, and options that also set one size for every model (a repro's
/// `Options::size`) at 10 mm; when `bar`'s size is resolved; then the one size wins, and without it the model's own.
#[test]
fn a_fixed_size_wins_over_the_baselines_own() {
    let base = Baseline::from_json(&baseline(
        serde_json::json!({"bar": {"mm": 20.0, "rule": "a size for the test"}}),
    ))
    .expect("a baseline");
    let own = base.options();
    assert_eq!(own.step_size("bar"), Some(Length::new(20.0)));
    assert_eq!(own.step_size("other"), None);
    let fixed = Options {
        size: Some(Length::new(10.0)),
        ..base.options()
    };
    assert_eq!(fixed.step_size("bar"), Some(Length::new(10.0)));
}

/// Given a baseline file that sizes `bar` at 20 mm; when the binary scores `bar` against it with `--per-diagonal 0.1`
/// (the flag given); then `bar` is meshed at 0.1 of its 101.0 mm diagonal, 10.100 mm, not at its baseline size.
#[test]
fn the_per_diagonal_flag_sets_aside_the_baselines_own_sizes() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-sized-flag");
    std::fs::create_dir_all(&dir).expect("the dir");
    let file = dir.join("baseline.json");
    std::fs::write(
        &file,
        baseline(serde_json::json!({"bar": {"mm": 20.0, "rule": "a size for the test"}})),
    )
    .expect("the baseline file");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_rumi-mesh-score"))
        .args(["score", "--runs"])
        .arg(dir.join("runs"))
        .arg("--baseline")
        .arg(&file)
        .args(["--per-diagonal", "0.1"])
        .arg(fixtures().join("bar.step"))
        .output()
        .expect("the binary runs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    println!("{stdout}");
    assert!(stdout.contains("bar: pass at 10.100 mm"), "{stdout}");
}

/// Given the committed baseline; when nist ftc_09 is scored under its options, as `committed.rs` scores the tier;
/// then it passes R6's bar. `committed.rs` asserts the same through the baseline's entry; this test is CR #3319's
/// red test, which `committed.rs` could not be before the entry changed, and it names the model when it fails.
#[test]
fn ftc_09_passes_under_the_committed_baseline() {
    let nist = fixtures().join("nist");
    let base = Baseline::from_json(
        &std::fs::read_to_string(nist.join("inhouse.baseline.json")).expect("the baseline"),
    )
    .expect("a baseline");
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-sized-ftc09");
    let entry = score(
        &[Model::Step(nist.join("nist_ftc_09_asme1_rd.stp"))],
        &base.options(),
        env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
        &runs,
    )
    .remove(0);
    println!("{}", entry.line());
    assert_eq!(entry.outcome, Outcome::Pass, "{}", entry.line());
}
