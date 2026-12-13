//! Row steiner-node (CR #3166): the fetched tier's parts that end at a named limit of boundary recovery.
//!
//! oracle: spec E4-07, Errors and degenerate table, the row of a segment crossed by an in-plane hull edge that edge
//! removal cannot remove, with no vertex encroaching (CR #3166, decided by the user 2026-12-11: "Name the limit, fix
//! later"): such a part is refused with `NoProgress` on the hull face's tag, from the diagnosis of NIST ctc_04 ap203
//! (the notch's mouth in `brep:0`) and stc_10 ap242-e2 (the plane x = 141.5, `brep:0`).

use std::path::PathBuf;
use std::time::Duration;

use rumi_mesh_score::{Model, Options, Outcome, score};

/// Given the fetched tier (`RUMI_CORPUS`, ADR-0034) and the two parts the limit names; when each is scored at a
/// twentieth of its diagonal with CPU time enough to reach the tet stage; then each is refused by the tet stage with
/// `NoProgress` on `brep:0`, not meshed, crashed or killed over budget.
#[test]
#[ignore = "#3166: the limit's CR; the fetched tier runs by hand for good (ADR-0034): from the repo root, RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-mesh-score --test limits -- --ignored, about 15 CPU min"]
fn the_coplanar_crossing_parts_are_refused_with_no_progress() {
    let corpus = PathBuf::from(
        std::env::var_os("RUMI_CORPUS")
            .expect("RUMI_CORPUS names the fetched tier's nist directory"),
    );
    let models: Vec<Model> = ["nist_ctc_04_asme1_ap203", "nist_stc_10_asme1_ap242-e2"]
        .iter()
        .map(|m| corpus.join(format!("{m}.stp")))
        .inspect(|p| assert!(p.is_file(), "{}: fetch the tier first", p.display()))
        .map(Model::Step)
        .collect();
    let options = Options {
        cpu: Duration::from_secs(3600),
        jobs: 1,
        ..Options::default()
    };
    // The runs, under cargo's target tmp dir; a fixed name, emptied first.
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-limits");
    let _ = std::fs::remove_dir_all(&runs);
    let entries = score(
        &models,
        &options,
        env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
        &runs,
    );
    let _ = std::fs::remove_dir_all(&runs);

    assert_eq!(entries.len(), 2, "one entry per part");
    for e in &entries {
        println!("{}", e.line());
        assert_eq!(
            e.outcome,
            Outcome::Refused("mesh-tet".into()),
            "{}: {}",
            e.model,
            e.detail
        );
        assert!(
            e.detail.starts_with("mesh-tet: no progress: ") && e.detail.contains("(tag brep:0)"),
            "{}: {}",
            e.model,
            e.detail
        );
    }
}
