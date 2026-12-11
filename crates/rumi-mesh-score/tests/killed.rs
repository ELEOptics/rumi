//! Row pole-face (AZ's review backlog): a model whose process is killed from outside (the out-of-memory killer, a
//! user's `kill -9`) long before its CPU budget could run out ends as crashed, not as over budget.
//!
//! oracle: property POSIX `setrlimit(RLIMIT_CPU)` counts CPU time, which a single-threaded process (the scorer's
//! child) spends no faster than wall time: a `SIGKILL` before the wall clock reaches the budget is not the limit's.
//! `nist_ctc_01` takes over 900 s of meshing at its size (measured on row AZ, 2026-12-09).

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rumi_mesh_score::{Model, Options, Outcome, score};

/// Given `nist_ctc_01` under a 600 s CPU budget, its process killed with `SIGKILL` from outside within a second or
/// two; when scored; then it is crashed by signal 9.
#[test]
fn a_model_killed_from_outside_is_crashed_not_over_budget() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-killed");
    std::fs::create_dir_all(&dir).expect("the test's directory");
    // A name no other process carries, so `pkill -f` finds only this test's child.
    let model = dir.join("killed-from-outside-ctc01.stp");
    let nist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    std::fs::copy(nist.join("nist_ctc_01_asme1_rd.stp"), &model).expect("the model's copy");
    let options = Options {
        cpu: Duration::from_secs(600),
        jobs: 1,
        ..Options::default()
    };
    let done = AtomicBool::new(false);
    let entries = std::thread::scope(|s| {
        s.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(500));
                let _ = Command::new("pkill")
                    .args(["-KILL", "-f", "killed-from-outside-ctc01.stp"])
                    .status();
            }
        });
        let entries = score(
            &[Model::Step(model.clone())],
            &options,
            env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
            &dir,
        );
        done.store(true, Ordering::Relaxed);
        entries
    });
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].outcome, Outcome::Crashed("signal 9".into()));
}
