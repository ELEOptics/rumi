//! Plan #2794 M1 (#2803): a repeated `mesh_step` reuses the complete run.

use std::path::{Path, PathBuf};

use rumi_core::Length;
use rumi_mesh_gmsh::mesh_step;

/// Plan #2794 M1 (#2803): the same STEP and size twice is one run: the second is a hit, and its mesh equals the first.
///
/// oracle: spec E2-04 (a complete run of this build is reused, not rebuilt)
#[test]
fn mesh_step_twice_is_a_hit() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-step-hit-runs");
    let _ = std::fs::remove_dir_all(&root);
    let (first, mesh1) = mesh_step(&step, Length::new(5.0), &root).unwrap();
    assert!(!first.hit);
    let (second, mesh2) = mesh_step(&step, Length::new(5.0), &root).unwrap();
    assert!(second.hit);
    assert_eq!(second.id, first.id);
    assert_eq!(mesh2.nodes, mesh1.nodes);
}
