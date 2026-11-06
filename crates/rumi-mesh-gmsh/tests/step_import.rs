//! Plan #834 M1: `step_import` summarises a STEP file through Gmsh's `occ` kernel (protocol
//! `agent_docs/oracles/gmsh.md`, "step_import").
//!
//! oracle: closed-form `fixtures/step/bar.geo`: a 10 x 10 x 100 mm box at the origin has 1 solid, 6 faces,
//! 12 edges, none degenerate, no free curves
//! oracle: metamorphic a re-run of each fixture reproduces its recorded `<stem>.oracle.json`
//! oracle: closed-form the same box has area 2 (100 + 1000 + 1000) = 4200 mm^2, volume 10000 mm^3, centroid (5, 5, 50)
//! oracle: metamorphic a re-run of each fixture reproduces its recorded `<stem>.mass.json`

use std::path::{Path, PathBuf};

use rumi_core::Length;
use rumi_core::tolerance::{NURBS_ORACLE, ORACLE_BBOX, ORACLE_BBOX_TESS};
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

fn rel_close(a: f64, b: f64) -> bool {
    (a - b).abs() <= NURBS_ORACLE.ratio().value() * b.abs().max(1.0)
}

#[test]
fn bar_mass_properties_match_its_geometry() {
    let s = run("bar_mass_properties_match_its_geometry", "bar");
    let m = s.volumes[0].mass.expect("mass of the bar");
    assert!(rel_close(m.area.value(), 4200.0), "area {}", m.area.value());
    assert!(
        rel_close(m.volume.value(), 10000.0),
        "volume {}",
        m.volume.value()
    );
    assert_bbox(
        &StepBbox {
            min: m.centroid,
            max: m.centroid,
        },
        [5.0, 5.0, 50.0],
        [5.0, 5.0, 50.0],
        "centroid",
    );
}

#[test]
fn recorded_masses_reproduce() {
    for stem in STEMS {
        let path = fixtures().join(format!("{stem}.mass.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let oracle =
            std::fs::read_to_string(fixtures().join(format!("{stem}.oracle.json"))).unwrap();
        let recorded = StepSummary::from_json(&oracle)
            .and_then(|s| s.with_masses_json(&text))
            .unwrap_or_else(|e| panic!("{stem}: {e}"));
        let got = run("recorded_masses_reproduce", stem);
        assert_eq!(got.volumes.len(), recorded.volumes.len(), "{stem}");
        for (g, r) in got.volumes.iter().zip(&recorded.volumes) {
            let (g, r) = (g.mass.expect("mass"), r.mass.expect("recorded mass"));
            assert!(rel_close(g.area.value(), r.area.value()), "{stem} area");
            assert!(
                rel_close(g.volume.value(), r.volume.value()),
                "{stem} volume"
            );
            let (gc, rc) = (g.centroid, r.centroid);
            assert_bbox(
                &StepBbox { min: gc, max: gc },
                [rc.x.value(), rc.y.value(), rc.z.value()],
                [rc.x.value(), rc.y.value(), rc.z.value()],
                &format!("{stem} centroid"),
            );
        }
    }
}

#[test]
fn step_mass_is_nameable_from_the_crate_root() {
    let _: Option<rumi_mesh_gmsh::StepMass> = None;
}

/// `gap` is not in `STEMS` (ADR-0011: editing it edits an existing test's input), so this re-runs it.
/// oracle: metamorphic a re-run of `gap.step` reproduces `gap.oracle.json` and `gap.mass.json`
#[test]
fn gap_recorded_summary_and_mass_reproduce() {
    let stem = "gap";
    let read = |ext: &str| {
        let path = fixtures().join(format!("{stem}.{ext}"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let recorded = StepSummary::from_json(&read("oracle.json"))
        .and_then(|s| s.with_masses_json(&read("mass.json")))
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
    let got = run("gap_recorded_summary_and_mass_reproduce", stem);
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
        let (gm, rm) = (g.mass.expect("mass"), r.mass.expect("recorded mass"));
        assert!(rel_close(gm.area.value(), rm.area.value()), "{stem} area");
        assert!(
            rel_close(gm.volume.value(), rm.volume.value()),
            "{stem} volume"
        );
        let (gc, rc) = (gm.centroid, rm.centroid);
        assert_bbox(
            &StepBbox { min: gc, max: gc },
            [rc.x.value(), rc.y.value(), rc.z.value()],
            [rc.x.value(), rc.y.value(), rc.z.value()],
            &format!("{stem} centroid"),
        );
    }
}

/// `boss` is not in `STEMS` either (ADR-0011), so this re-runs it: a plate and boss with a convex and a concave fillet.
/// oracle: metamorphic a re-run of `boss.step` reproduces `boss.oracle.json` and `boss.mass.json`
#[test]
fn boss_recorded_summary_and_mass_reproduce() {
    let stem = "boss";
    let read = |ext: &str| {
        let path = fixtures().join(format!("{stem}.{ext}"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let recorded = StepSummary::from_json(&read("oracle.json"))
        .and_then(|s| s.with_masses_json(&read("mass.json")))
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
    let got = run("boss_recorded_summary_and_mass_reproduce", stem);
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
        let (gm, rm) = (g.mass.expect("mass"), r.mass.expect("recorded mass"));
        assert!(rel_close(gm.area.value(), rm.area.value()), "{stem} area");
        assert!(
            rel_close(gm.volume.value(), rm.volume.value()),
            "{stem} volume"
        );
        let (gc, rc) = (gm.centroid, rm.centroid);
        assert_bbox(
            &StepBbox { min: gc, max: gc },
            [rc.x.value(), rc.y.value(), rc.z.value()],
            [rc.x.value(), rc.y.value(), rc.z.value()],
            &format!("{stem} centroid"),
        );
    }
}

/// `rational` is not in `STEMS` either (ADR-0011), so this re-runs it: a box cut by a weighted biquadratic patch.
/// oracle: metamorphic a re-run of `rational.step` reproduces `rational.oracle.json` and `rational.mass.json`
#[test]
fn rational_recorded_summary_and_mass_reproduce() {
    let stem = "rational";
    let read = |ext: &str| {
        let path = fixtures().join(format!("{stem}.{ext}"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let recorded = StepSummary::from_json(&read("oracle.json"))
        .and_then(|s| s.with_masses_json(&read("mass.json")))
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
    let got = run("rational_recorded_summary_and_mass_reproduce", stem);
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
        let (gm, rm) = (g.mass.expect("mass"), r.mass.expect("recorded mass"));
        assert!(rel_close(gm.area.value(), rm.area.value()), "{stem} area");
        assert!(
            rel_close(gm.volume.value(), rm.volume.value()),
            "{stem} volume"
        );
        let (gc, rc) = (gm.centroid, rm.centroid);
        assert_bbox(
            &StepBbox { min: gc, max: gc },
            [rc.x.value(), rc.y.value(), rc.z.value()],
            [rc.x.value(), rc.y.value(), rc.z.value()],
            &format!("{stem} centroid"),
        );
    }
}

/// CR #1697: OCCT's inserted wire-closing edge has no 3D curve; the oracle counts it as degenerate (CTC 5 rd: 21).
/// oracle: metamorphic a re-run of `nist/nist_ctc_05_asme1_rd.stp` reproduces its `.oracle.json` counts
#[test]
fn nist_ctc_05_recorded_counts_reproduce() {
    let stem = "nist_ctc_05_asme1_rd";
    let dir = fixtures().join("nist");
    let path = dir.join(format!("{stem}.oracle.json"));
    let recorded = StepSummary::from_json(
        &std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .unwrap_or_else(|e| panic!("{stem}: {e}"));
    let root = runs_root("nist_ctc_05_recorded_counts_reproduce", stem);
    let _ = std::fs::remove_dir_all(&root);
    let (_, got) = step_import(&dir.join(format!("{stem}.stp")), &root)
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
    assert_eq!(got.free_curves, recorded.free_curves, "{stem}");
    assert_eq!(got.volumes.len(), recorded.volumes.len(), "{stem}");
    for (g, r) in got.volumes.iter().zip(&recorded.volumes) {
        assert_eq!(
            (g.faces, g.edges, g.degenerate_edges),
            (r.faces, r.edges, r.degenerate_edges),
            "{stem} volume {}",
            g.tag
        );
    }
}

/// CR #1704: Gmsh's default tessellation sags 0.126 mm on CTC 5 rd's r = 11 in cylinders; the oracle's finer one reaches the true y extent.
/// oracle: closed-form r = 11 in = 279.4 mm, so the tessellation box's y max is 279.4 mm within `ORACLE_BBOX_TESS`
#[test]
fn nist_ctc_05_tessellation_bbox_reaches_the_arc() {
    let stem = "nist_ctc_05_asme1_rd";
    let root = runs_root("nist_ctc_05_tessellation_bbox_reaches_the_arc", stem);
    let _ = std::fs::remove_dir_all(&root);
    let (_, got) = step_import(&fixtures().join("nist").join(format!("{stem}.stp")), &root)
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
    for v in &got.volumes {
        let y = v.tessellation_bbox.max.y.value();
        assert!(
            (y - 279.4).abs() <= ORACLE_BBOX_TESS.length().value(),
            "{stem} volume {}: tessellation y max = {y}",
            v.tag
        );
    }
}
