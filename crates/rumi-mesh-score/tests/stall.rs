//! CR #3299 (spec E4-09, `improve`'s end tests; `IMPROVE_STALL_GAIN`, the user's "Approve as written
//! (Recommended)", 2026-12-15): a part whose `improve` adds bad tets every round while its worst tet barely moves
//! ends inside the committed tier's budget instead of running it out.
//!
//! oracle: measurement CR #3299's table (2026-12-15): nist_ftc_09_asme1_rd at the committed baseline's size
//! (0.05 of the diagonal) and CPU budget, through the scorer as `committed.rs` runs it: without the rule `improve`
//! runs 11 rounds and the scorer kills it `over-budget`; with it the pass ends after round 0, well inside the budget,
//! and the run returns `refused:boundary` (#3293), or `under-bar` with CR #3300's boundary check (the CR's table gives `improve`'s release times). The assertion is that it
//! is neither over budget nor a crash, so it holds whatever outcome ftc_09 reaches inside the budget (it was "refused or
//! better in R11's order" until ADR-0084 put a timeout above a refusal). It keeps that size explicitly although the baseline now gives
//! ftc_09 its own (CR #3319), because that is what keeps it a test of rule B: measured with a fire marker, the rule
//! fires after round 0 at 16.909 mm and never at 1.76784 mm, where `improve` converges.
//!
//! Since the thin-wall cap (CR #3414) ftc_09 passes at 16.909 mm with the rule or without it, so this test no longer proves
//! the rule: `rumi-mesh-inhouse`'s `tests/stall_rule.rs` does. This one still checks that ftc_09 ends inside the budget.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_mesh_score::{Baseline, Model, Options, Outcome, score};

/// Given ftc_09 and the committed baseline's options (its size over the diagonal, not ftc_09's own, and its `cpu_s`);
/// when it is scored alone in its own
/// process; then it is not killed over budget: its outcome is neither over budget nor a crash (a refusal is allowed).
#[test]
fn a_stalled_improve_ends_inside_the_committed_budget() {
    let nist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let base = Baseline::from_json(
        &std::fs::read_to_string(nist.join("inhouse.baseline.json")).expect("the baseline"),
    )
    .expect("a baseline");
    let entry = score(
        &[Model::Step(nist.join("nist_ftc_09_asme1_rd.stp"))],
        &Options {
            sizes: BTreeMap::new(),
            ..base.options()
        },
        env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
        // Alone, so nothing is written under it.
        &PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-stall"),
    )
    .remove(0);
    println!("{}", entry.line());
    assert!(
        !matches!(entry.outcome, Outcome::OverBudget | Outcome::Crashed(_)),
        "{}: {} after {:?}",
        entry.model,
        entry.outcome.kind(),
        entry.elapsed
    );
}
