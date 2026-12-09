//! ADR-0071, decision 5 (the user, 2026-12-09): an in-house run's tool version carries the mesher's revision, so the
//! same request does not reuse a run meshed before a change to the mesher.
//!
//! oracle: property ADR-0071 decision 5 and ADR-0010 (a run id hashes the tool, its version, the inputs and the
//! upstream ids): the in-house run's id is not the id its own inputs have under the crate version alone

use std::path::PathBuf;

use rumi_core::Length;
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_jobs::Run;
use rumi_mesh_inhouse::{Spec, mesh_step};

/// Given `bar.step` meshed in-house at 5 mm; when its run's inputs are hashed again under the tool `inhouse` with the
/// crate's version alone (what every in-house run used before the revision); then the run's version is the crate's
/// version and more, and its id is not that id, so a run meshed before the revision is not reused.
#[test]
fn an_inhouse_run_is_not_the_run_of_its_inputs_under_the_crate_version_alone() {
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inhouse_mesher_revision");
    let _ = std::fs::remove_dir_all(&scratch);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let spec = Spec {
        max_edge: Length::new(5.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let (run, _) = mesh_step(&step, &spec, &scratch.join("runs")).expect("bar meshes in-house");

    let crate_version = env!("CARGO_PKG_VERSION");
    assert!(
        run.manifest.version.starts_with(crate_version) && run.manifest.version != crate_version,
        "the in-house tool version is {:?}",
        run.manifest.version
    );

    let read = |name: &str| std::fs::read(run.dir.join(name)).expect("the run keeps its inputs");
    let (input, params) = (read("input.step"), read("params.json"));
    let before = Run::start(
        &scratch.join("before"),
        "inhouse",
        crate_version,
        &[("input.step", &input), ("params.json", &params)],
        &[],
    )
    .expect("the id under the crate version alone");
    assert_ne!(
        run.id, before.id,
        "the run of the crate version alone would be reused"
    );
}
