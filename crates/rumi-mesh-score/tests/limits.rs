//! Rows steiner-node (CR #3166) and coplanar-crossing (CR #3185): the fetched tier's parts that ended at the named
//! limit of boundary recovery, a segment crossed by an in-plane edge that edge removal cannot remove.
//!
//! oracle: spec E4-07, step 6.1's crossing split and the Errors and degenerate table's row for that limit (CR #3185,
//! decided by the user 2026-12-12: "Land fix, narrow limit"; it replaces CR #3166's "Name the limit, fix later"):
//! stc_10 ap242-e2's crossings (the plane x = 141.5) split at the crossing, its segments recover, and step 6.2 refuses
//! `brep:231` as one facet (row facet-recovery's ground); ctc_04 ap203's y = 0 crossing splits, and its y = 2 crossing,
//! in a near-flat tet from a one-ulp mismatch of the surface mesh, stays the named limit, `NoProgress` on `brep:380`.

use std::path::PathBuf;
use std::time::Duration;

use rumi_mesh_score::{Model, Options, Outcome, score};

/// Given the fetched tier (`RUMI_CORPUS`, ADR-0034) and the two parts the limit named; when each is scored at a
/// twentieth of its diagonal with CPU time enough to reach the tet stage; then each is refused by the tet stage, not
/// meshed, crashed or killed over budget: ctc_04 ap203 with `NoProgress` on `brep:380` (the named limit), stc_10
/// ap242-e2 in step 6.2 on `brep:231`.
#[test]
#[ignore = "#3185: the crossing split's CR; the fetched tier runs by hand for good (ADR-0034): from the repo root, RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-mesh-score --test limits -- --ignored, about 15 CPU min"]
fn the_coplanar_crossing_parts_are_refused_where_the_crossing_split_leaves_them() {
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
    // Each part's refusal: the detail's start and its tag.
    let want = [
        ("mesh-tet: no progress: ", "(tag brep:380)"),
        (
            "mesh-tet: patch with least triangle ",
            "(tag brep:231) cannot be recovered as one facet",
        ),
    ];
    for (e, (start, tag)) in entries.iter().zip(want) {
        println!("{}", e.line());
        assert_eq!(
            e.outcome,
            Outcome::Refused("mesh-tet".into()),
            "{}: {}",
            e.model,
            e.detail
        );
        assert!(
            e.detail.starts_with(start) && e.detail.contains(tag),
            "{}: {}",
            e.model,
            e.detail
        );
    }
}
