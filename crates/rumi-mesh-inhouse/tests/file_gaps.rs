//! A gap in the file over the chord is warned of, never refused (spec E4-09, ADR-0093): on stderr before the mesh, in the run,
//! again when the run is reused, and in the error when the mesh fails.

use std::path::{Path, PathBuf};
use std::process::Command;

use rumi_core::Length;
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_mesh_inhouse::{Spec, mesh_step, run_warnings};

/// `beyond_far.step` in a directory of its own, its edge's inner control points at `z` in place of 10.02, so the edge is
/// `0.75 (z - 10)` mm off the top face and the front one at its middle; and the runs root beside it.
fn cube(name: &str, z: &str) -> (PathBuf, PathBuf) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/beyond_far.step");
    let text = std::fs::read_to_string(fixture).unwrap();
    assert_eq!(text.matches("10.02").count(), 2);
    let step = dir.join("part.step");
    std::fs::write(&step, text.replace("10.02", z)).unwrap();
    (step, dir.join("runs"))
}

fn spec() -> Spec {
    Spec {
        max_edge: Length::new(2.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    }
}

/// The lines the test `test` of this file warns with on stderr, run in a process and a directory of its own.
fn warned(test: &str) -> Vec<String> {
    let out = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env("RUMI_TEST_FILE_GAPS_DIR", format!("{test}-child"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter_map(|l| l.strip_prefix("warning: ").map(String::from))
        .collect()
}

fn dir_of(test: &str) -> String {
    std::env::var("RUMI_TEST_FILE_GAPS_DIR").unwrap_or(test.into())
}

/// What is said of the 0.015 mm gap of `beyond_far.step` on each of the edge's two faces, at the 0.01 mm chord.
fn texts() -> [String; 2] {
    [0, 2].map(|face| {
        format!(
            "face {face}: edge 0 lies up to 0.015 mm off the face in the file, more than the 0.010 mm chord. Beside that \
             edge the mesh may be off the face by up to 0.025 mm."
        )
    })
}

/// Given a cube whose file puts an edge 0.015 mm off its two faces; when it is meshed into a run, twice; then it meshes, the
/// run's `file_gaps.json` and `run_warnings` name both, and the reused run gives the same.
/// oracle: closed-form a cubic with both inner control points raised by `d` rises `0.75 d` at its middle (`fixtures/step/beyond.py`);
/// property the run's record (spec E4-09, Run)
#[test]
fn a_run_keeps_its_file_gaps() {
    let (step, root) = cube(&dir_of("a_run_keeps_its_file_gaps"), "10.02");
    let (made, mesh) = mesh_step(&step, &spec(), &root).unwrap();
    assert!(!made.hit);
    let note = std::fs::read(made.dir.join("file_gaps.json")).unwrap();
    let note: serde_json::Value = serde_json::from_slice(&note).unwrap();
    assert_eq!(note, serde_json::json!({"warnings": texts()}));
    assert!(made.manifest.outputs.contains_key("file_gaps.json"));
    assert_eq!(run_warnings(&made.dir).unwrap(), texts());

    let (again, same) = mesh_step(&step, &spec(), &root).unwrap();
    assert!(again.hit);
    assert_eq!(same, mesh);
    assert_eq!(run_warnings(&again.dir).unwrap(), texts());
}

/// Given the run of the test above, made and reused; then stderr has both warnings, twice.
/// oracle: property a caller of a reused run is told what the first was
#[test]
fn a_file_gap_is_warned_of_when_made_and_when_reused() {
    assert_eq!(
        warned("a_run_keeps_its_file_gaps"),
        [texts(), texts()].concat()
    );
}

/// Given the cube without a gap over the chord (`beyond.step`'s height, 0.0075 mm off); when it is meshed; then its run has no
/// `file_gaps.json` and nothing to warn of.
/// oracle: property the note is of a gap over the chord only (ADR-0093)
#[test]
fn a_run_without_a_gap_over_the_chord_has_no_note() {
    let (step, root) = cube("a_run_without_a_gap_over_the_chord_has_no_note", "10.01");
    let (run, _) = mesh_step(&step, &spec(), &root).unwrap();
    assert!(!run.dir.join("file_gaps.json").exists());
    assert_eq!(run_warnings(&run.dir).unwrap(), [""; 0]);
}

/// Given the cube with that edge 3 mm off, as a file read wrongly can be; when it is meshed at 2 mm and fails; then the error names
/// the gap as a possible cause, and no run is left.
/// oracle: closed-form `0.75 * 4` = 3 mm; property the user's "Warn clearly everywhere" (CR #3432, 2026-12-23)
#[test]
fn a_mesh_that_fails_names_the_file_gap() {
    let (step, root) = cube(&dir_of("a_mesh_that_fails_names_the_file_gap"), "14.0");
    let error = mesh_step(&step, &spec(), &root).unwrap_err().to_string();
    let blame = "; the file has a gap of 3.0 mm at face 0, edge 0, which may be the cause";
    assert!(error.ends_with(blame), "{error}");
}

/// Given the failed mesh of the test above; then stderr says of each gap that it is larger than the elements and that the file may
/// have been read wrongly.
/// oracle: property as above; a 3 mm gap is over the 2 mm size
#[test]
fn a_gap_larger_than_the_elements_says_the_file_may_be_read_wrongly() {
    let said = warned("a_mesh_that_fails_names_the_file_gap");
    assert_eq!(said.len(), 2, "{said:?}");
    for text in said {
        assert!(text.contains("edge 0 lies up to 3.0 mm off the face"));
        assert!(text.ends_with(
            " This gap is larger than the elements (2.0 mm). The file may have been read wrongly: check the part's shape \
             before you use any result."
        ));
    }
}
