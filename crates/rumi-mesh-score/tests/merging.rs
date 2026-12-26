//! CR #3486 (spec E4-09, `improve` step 4; ADR-0095, the user's "Approve proposed (Recommended)", 2026-12-26): the improvement
//! pass takes crowding nodes out, which lifts the worst angle of a real part.
//!
//! oracle: measurement CR #3486's table (2026-12-26): nist_ctc_01_asme1_rd at 0.05 of its diagonal ends at 15.18 degrees
//! without the step and at 19.50 with it. The assertion is that it ends above what it had without, not at a recorded value.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use rumi_mesh_score::{Baseline, Model, Options, score};

/// The worst angle of ctc_01 rd without the step, in degrees, rounded up.
const WITHOUT: f64 = 15.2;

/// Given ctc_01 rd at the committed tier's size, with CPU time to spare (this is no budget test); when it is scored alone; then its
/// mesh passes with a worst angle above the one it had before the pass took nodes out.
#[test]
fn taking_nodes_out_lifts_ctc_01() {
    let nist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/nist");
    let base = Baseline::from_json(
        &std::fs::read_to_string(nist.join("inhouse.baseline.json")).expect("the baseline"),
    )
    .expect("a baseline");
    let entry = score(
        &[Model::Step(nist.join("nist_ctc_01_asme1_rd.stp"))],
        &Options {
            sizes: BTreeMap::new(),
            cpu: Duration::from_secs(600),
            ..base.options()
        },
        env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
        // Alone, so nothing is written under it.
        &PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-merging"),
    )
    .remove(0);
    println!("{}", entry.line());
    let quality = entry.quality.as_ref().expect("a mesh");
    let worst = quality.min_dihedral.value().to_degrees();
    assert!(worst > WITHOUT, "{worst} degrees");
}
