//! Row AZ (roadmap R11, E4-11): a model scored in its own process ends as over budget when its CPU time runs out, and
//! as a refusal of kind `io` when its file is missing; the parent never waits on a model past its budget.
//!
//! oracle: property `ulimit -t` (POSIX `setrlimit(RLIMIT_CPU)`): a process past its CPU limit is ended by `SIGXCPU`
//! or `SIGKILL`; `nist_ctc_01` takes over 900 s of meshing at its size (measured on this row, 2026-12-09).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rumi_mesh_score::{Model, Options, Outcome, score};

/// Given `nist_ctc_01` under one CPU second and a missing file; when scored; then the first is over budget within a
/// few seconds of wall time and the second is refused with kind `io`.
#[test]
fn a_model_past_its_budget_is_over_budget() {
    let nist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let models = [
        Model::Step(nist.join("nist_ctc_01_asme1_rd.stp")),
        Model::Step(nist.join("no_such_model.stp")),
    ];
    let options = Options {
        cpu: Duration::from_secs(1),
        jobs: 2,
        ..Options::default()
    };
    let start = Instant::now();
    let entries = score(
        &models,
        &options,
        env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
        // No reference: nothing is written under it.
        &PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-budget"),
    );
    let outcomes: Vec<(&str, &Outcome)> = entries
        .iter()
        .map(|e| (e.model.as_str(), &e.outcome))
        .collect();
    assert_eq!(
        outcomes,
        vec![
            ("nist_ctc_01_asme1_rd", &Outcome::OverBudget),
            ("no_such_model", &Outcome::Refused("io".into())),
        ]
    );
    assert!(
        start.elapsed() < options.wall(),
        "the parent waited {:?}",
        start.elapsed()
    );
}
