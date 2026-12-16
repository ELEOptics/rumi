//! CR #3299 (spec E4-09, `improve`'s end tests; `IMPROVE_STALL_GAIN`, the user's "Approve as written
//! (Recommended)", 2026-12-15): a part whose `improve` adds bad tets every round while its worst tet barely moves
//! ends inside the committed tier's budget instead of running it out.
//!
//! oracle: measurement CR #3299's table (2026-12-15): nist_ftc_09_asme1_rd at the committed baseline's size
//! (0.05 of the diagonal) and CPU budget, through the scorer as `committed.rs` runs it: without the rule `improve`
//! runs 11 rounds and the scorer kills it `over-budget`; with it the pass ends after round 0 and the run returns
//! `refused:boundary` (#3293), well inside the budget (the CR's table gives `improve`'s release times). The assertion is R11's order, so it
//! holds whatever outcome ftc_09 reaches inside the budget.

use std::path::PathBuf;

use rumi_mesh_score::{Baseline, Model, Outcome, score};

/// Given ftc_09 and the committed baseline's options (its size and its `cpu_s`); when it is scored alone in its own
/// process; then it is not killed over budget: its outcome is `refused` or better in R11's order.
#[test]
fn a_stalled_improve_ends_inside_the_committed_budget() {
    let nist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let base = Baseline::from_json(
        &std::fs::read_to_string(nist.join("inhouse.baseline.json")).expect("the baseline"),
    )
    .expect("a baseline");
    let entry = score(
        &[Model::Step(nist.join("nist_ftc_09_asme1_rd.stp"))],
        &base.options(),
        env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
        // Alone, so nothing is written under it.
        &PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-stall"),
    )
    .remove(0);
    println!("{}", entry.line());
    assert!(
        entry.outcome.rank() <= Outcome::Refused(String::new()).rank(),
        "{}: {} after {:?}",
        entry.model,
        entry.outcome.kind(),
        entry.elapsed
    );
}
