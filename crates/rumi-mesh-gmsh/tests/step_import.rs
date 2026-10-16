//! Plan #834 M1: `step_import` summarises a STEP file through Gmsh's `occ` kernel (protocol
//! `agent_docs/oracles/gmsh.md`, "step_import").
//!
//! oracle: closed-form `fixtures/step/bar.geo`: a 10 x 10 x 100 mm box at the origin has 1 solid, 6 faces,
//! 12 edges, none degenerate, no free curves
//! oracle: metamorphic a re-run of each fixture reproduces its recorded `<stem>.oracle.json`

use std::path::{Path, PathBuf};

use rumi_core::Length;
use rumi_core::tolerance::ORACLE_BBOX;
use rumi_mesh_gmsh::{GMSH_VERSION, StepBbox, StepSummary, step_import};

const STEMS: [&str; 7] = [
    "bar",
    "sphere",
    "two_slab",
    "cutters",
    "overlap3",
    "triplet",
    "Cooke Triplet Barrel Demo",
];

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

/// The runs root of one test on one fixture; per test so parallel tests never delete each other's run.
fn runs_root(test: &str, stem: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rumi-step-import-{test}-{stem}"))
}

fn run(test: &str, stem: &str) -> StepSummary {
    let root = runs_root(test, stem);
    let _ = std::fs::remove_dir_all(&root);
    let (run, summary) = step_import(&fixtures().join(format!("{stem}.step")), &root)
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
    assert_eq!(run.manifest.tool, "gmsh-step-import");
    summary
}

fn close(a: Length, b: f64) -> bool {
    (a.value() - b).abs() <= ORACLE_BBOX.length().value()
}

fn assert_bbox(b: &StepBbox, min: [f64; 3], max: [f64; 3], what: &str) {
    let got_min = [b.min.x, b.min.y, b.min.z];
    let got_max = [b.max.x, b.max.y, b.max.z];
    for k in 0..3 {
        assert!(
            close(got_min[k], min[k]),
            "{what}: min[{k}] = {}",
            got_min[k].value()
        );
        assert!(
            close(got_max[k], max[k]),
            "{what}: max[{k}] = {}",
            got_max[k].value()
        );
    }
}

#[test]
fn each_test_has_its_own_runs_root() {
    assert_ne!(
        runs_root("bar_summary_matches_its_geometry", "bar"),
        runs_root("recorded_summaries_reproduce", "bar")
    );
}

#[test]
fn bar_summary_matches_its_geometry() {
    let s = run("bar_summary_matches_its_geometry", "bar");
    assert_eq!(s.gmsh_version, GMSH_VERSION);
    assert!(!s.occt_version.is_empty());
    assert_eq!(s.free_curves, 0);
    assert_eq!(s.volumes.len(), 1);
    let v = &s.volumes[0];
    assert_eq!((v.faces, v.edges, v.degenerate_edges), (6, 12, 0));
    assert_bbox(&v.bbox, [0.0; 3], [10.0, 10.0, 100.0], "bbox");
    assert_bbox(
        &v.tessellation_bbox,
        [0.0; 3],
        [10.0, 10.0, 100.0],
        "tessellation bbox",
    );
}

#[test]
fn recorded_summaries_reproduce() {
    for stem in STEMS {
        let path = fixtures().join(format!("{stem}.oracle.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let recorded = StepSummary::from_json(&text).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let got = run("recorded_summaries_reproduce", stem);
        assert_eq!(got.gmsh_version, recorded.gmsh_version, "{stem}");
        assert_eq!(got.occt_version, recorded.occt_version, "{stem}");
        assert_eq!(got.free_curves, recorded.free_curves, "{stem}");
        assert_eq!(got.volumes.len(), recorded.volumes.len(), "{stem}");
        for (g, r) in got.volumes.iter().zip(&recorded.volumes) {
            assert_eq!(g.tag, r.tag, "{stem}");
            assert_eq!(
                (g.faces, g.edges, g.degenerate_edges),
                (r.faces, r.edges, r.degenerate_edges),
                "{stem} volume {}",
                g.tag
            );
            for (gb, rb, what) in [
                (&g.bbox, &r.bbox, "bbox"),
                (
                    &g.tessellation_bbox,
                    &r.tessellation_bbox,
                    "tessellation bbox",
                ),
            ] {
                assert_bbox(
                    gb,
                    [rb.min.x.value(), rb.min.y.value(), rb.min.z.value()],
                    [rb.max.x.value(), rb.max.y.value(), rb.max.z.value()],
                    &format!("{stem} volume {} {what}", g.tag),
                );
            }
        }
    }
}
