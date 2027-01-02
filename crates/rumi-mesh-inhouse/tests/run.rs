//! Plan #2718 O1: an in-house mesh run reads back as `mesh_step` wrote it.
//!
//! oracle: metamorphic write then read is the identity (as `rumi-mesh-gmsh`'s `open_mesh_reads_a_run_with_its_names`)

use std::collections::BTreeSet;
use std::path::PathBuf;

use rumi_core::Length;
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_mesh_inhouse::{Spec, mesh_step, open_mesh};

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Given `two_slab.step` copied alone into a scratch dir (no `faces.json` or `heal.json` beside it) and `bar.step`,
/// each meshed in-house at 5 mm; when `open_mesh` reads the run directory; then `opened == mesh`, and for the two
/// slabs the regions are `metal` and `glass` and the tags are `brep:<k>:<i>`.
/// oracle: metamorphic write then read is the identity
#[test]
fn an_inhouse_run_reads_back_as_written() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let spec = Spec {
        max_edge: Length::new(5.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    for stem in ["two_slab", "bar"] {
        let dir = scratch(&format!("an_inhouse_run_reads_back_as_written-{stem}"));
        let step = dir.join(format!("{stem}.step"));
        std::fs::copy(fixtures.join(format!("{stem}.step")), &step).unwrap();
        let (run, mesh) =
            mesh_step(&step, &spec, &dir.join("runs")).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let opened = open_mesh(&run.dir).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert!(
            opened == mesh,
            "{stem}: open_mesh differs from mesh_step's mesh"
        );
        if stem == "two_slab" {
            let regions: BTreeSet<&str> = opened.regions.iter().map(String::as_str).collect();
            assert_eq!(regions, ["glass", "metal"].into(), "regions");
            assert!(
                opened.boundary.keys().all(|t| t.starts_with("brep:")),
                "{:?}",
                opened.boundary.keys()
            );
        }
    }
}

/// Given `bar.step` meshed in-house into a fresh root; when `mesh_step` runs again with the same arguments; then the
/// first run is a miss, the second a hit with the same id, and its mesh equals the first's.
/// oracle: spec E2-04 (a hit is the existing run, untouched)
#[test]
fn mesh_step_twice_is_a_hit() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let spec = Spec {
        max_edge: Length::new(5.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let dir = scratch("mesh_step_twice_is_a_hit");
    let step = dir.join("bar.step");
    std::fs::copy(fixtures.join("bar.step"), &step).unwrap();
    let root = dir.join("runs");
    let (first, mesh1) = mesh_step(&step, &spec, &root).unwrap();
    let (second, mesh2) = mesh_step(&step, &spec, &root).unwrap();
    assert!(!first.hit, "the first run is a miss");
    assert!(second.hit, "the second run is a hit");
    assert_eq!(first.id, second.id);
    assert!(mesh1 == mesh2, "the hit's mesh differs");
}
