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
