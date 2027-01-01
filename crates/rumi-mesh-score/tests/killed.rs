//! Row pole-face (AZ's review backlog): a model whose process is killed from outside (the out-of-memory killer, a
//! user's `kill -9`) long before its CPU budget could run out ends as crashed, not as over budget.
//!
//! oracle: property POSIX `setrlimit(RLIMIT_CPU)` counts CPU time, which a single-threaded process (the scorer's
//! child) spends no faster than wall time: a `SIGKILL` before the wall clock reaches the budget is not the limit's.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use rumi_mesh_score::{Model, Options, Outcome, score};

/// Given a child that sends itself `SIGKILL` at once, under a 600 s CPU budget; when a model is scored with it;
/// then the model is crashed by signal 9.
#[test]
fn a_model_killed_from_outside_is_crashed_not_over_budget() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-killed");
    std::fs::create_dir_all(&dir).expect("the test's directory");
    let exe = dir.join("killed-at-once.sh");
    std::fs::write(&exe, "#!/bin/sh\nkill -KILL $$\n").expect("the child script");
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))
        .expect("the child's mode");
    let nist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let options = Options {
        cpu: Duration::from_secs(600),
        jobs: 1,
        ..Options::default()
    };
    let entries = score(
        &[Model::Step(nist.join("nist_ctc_01_asme1_rd.stp"))],
        &options,
        &exe,
        &dir,
    );
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].outcome, Outcome::Crashed("signal 9".into()));
}
