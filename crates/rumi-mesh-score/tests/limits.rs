//! Rows steiner-node (CR #3166) and coplanar-crossing (CR #3185): the fetched tier's parts that ended at the named
//! limit of boundary recovery, a segment crossed by an in-plane edge that edge removal cannot remove.
//!
//! oracle: spec E4-07, step 6.1's crossing split and the Errors and degenerate table's row for that limit (CR #3185,
//! decided by the user 2026-12-12: "Land fix, narrow limit"; it replaces CR #3166's "Name the limit, fix later"):
//! stc_10 ap242-e2's crossings (the plane x = 141.5) split at the crossing and its segments recover; ctc_04 ap203's
//! y = 0 crossing splits, and its y = 2 crossing, in a near-flat tet from a one-ulp mismatch of the surface mesh, stays
//! the named limit, `NoProgress` on `brep:380`. Row facet-recovery (CR #3210, decided by the user 2026-12-13, "Not
//! refused at 6.2 (Recommended)", recorded by ADR-0077): step 6.2 no longer refuses stc_10 (it refused `brep:231` as one facet before); what comes after
//! it, E4-08's restore, is the next row's, so stc_10 may end over the cap or refused later.

use std::path::PathBuf;
use std::time::Duration;

use rumi_mesh_score::{Model, Options, Outcome, score};

/// Given the fetched tier (`RUMI_CORPUS`, ADR-0034) and the two parts the limit named; when each is scored at a
/// twentieth of its diagonal with CPU time enough to reach the tet stage; then ctc_04 ap203 is refused by the tet
/// stage with `NoProgress` on `brep:380` (the named limit), and stc_10 ap242-e2 is not refused by step 6.2.
#[test]
#[ignore = "#3210: facet recovery's CR and ADR-0077 (after #3185's crossing split); the fetched tier runs by hand for good (ADR-0034): from the repo root, RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-mesh-score --test limits -- --ignored, about 65 CPU min (stc_10 runs to its 3600 s cap)"]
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
    for e in &entries {
        println!("{}", e.line());
    }
    // ap203's refusal: the detail's start and its tag.
    let ap203 = &entries[0];
    assert_eq!(
        ap203.outcome,
        Outcome::Refused("mesh-tet".into()),
        "{}: {}",
        ap203.model,
        ap203.detail
    );
    assert!(
        ap203.detail.starts_with("mesh-tet: no progress: ")
            && ap203.detail.contains("(tag brep:380)"),
        "{}: {}",
        ap203.model,
        ap203.detail
    );
    // stc_10: no step 6.2 refusal (CR #3210).
    let stc_10 = &entries[1];
    assert!(
        !(matches!(stc_10.outcome, Outcome::Refused(_))
            && stc_10.detail.ends_with("cannot be recovered as one facet")),
        "{}: {}",
        stc_10.model,
        stc_10.detail
    );
}
