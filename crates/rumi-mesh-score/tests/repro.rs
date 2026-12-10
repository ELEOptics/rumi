//! Row AZ (roadmap R11, E4-12): each shrunk repro in `fixtures/repro/` fails as its source did. A repro is three
//! files: `<name>.stp`, the STEP file shrinkray cut from `source` (`tools/shrink/`); `<name>.txt`, the surface of its
//! solid `solid` that the in-house tet mesher fails on, in the dump format of `fixtures/repro/`; and
//! `<name>.repro.json` (`source`, `size_mm`, `solid`, `kind`, `detail`).
//!
//! oracle: property R11: each committed repro fails with its source's error kind in a fresh process, from its file
//! alone, and is smaller than its source.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rumi_core::Length;
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_mesh_score::{Model, Options, Outcome, score, to_dump};
use rumi_validate::BrepChecks;
use serde_json::Value;

/// Digits removed: a repro's numbers (counts, ids) may differ from its source's, its words may not.
fn words(text: &str) -> String {
    text.chars().filter(|c| !c.is_ascii_digit()).collect()
}

fn len(p: &Path) -> u64 {
    std::fs::metadata(p)
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        .len()
}

/// The repro records of `fixtures/repro/`, sorted; at least one.
fn records(root: &Path) -> Vec<PathBuf> {
    let mut records: Vec<PathBuf> = std::fs::read_dir(root.join("fixtures/repro"))
        .expect("fixtures/repro")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.to_string_lossy().ends_with(".repro.json"))
        .collect();
    records.sort();
    assert!(!records.is_empty(), "no repro record in fixtures/repro");
    records
}

/// A record's file beside it with another ending.
fn beside(record: &Path, ending: &str) -> PathBuf {
    PathBuf::from(record.to_string_lossy().replace(".repro.json", ending))
}

/// Given each committed repro and its record; when its surface dump alone is meshed at its source's size in a
/// child process; then it is refused with the recorded kind, and its detail holds the recorded words.
#[test]
fn every_repro_fails_as_its_source_did() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for record in records(&root) {
        let r: Value = serde_json::from_str(&std::fs::read_to_string(&record).expect("a record"))
            .expect("JSON");
        let field = |k: &str| {
            r[k].as_str()
                .unwrap_or_else(|| panic!("{}: no {k}", record.display()))
                .to_string()
        };
        let dump = beside(&record, ".txt");
        let options = Options {
            size: Some(Length::new(r["size_mm"].as_f64().expect("size_mm"))),
            cpu: Duration::from_secs(300),
            ..Options::default()
        };
        let entry = score(
            &[Model::Dump(dump.clone())],
            &options,
            env!("CARGO_BIN_EXE_rumi-mesh-score").as_ref(),
            // Alone, so nothing is written under it.
            &PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-score-repro"),
        )
        .remove(0);
        println!("{}", entry.line());
        assert_eq!(
            entry.outcome,
            Outcome::parse(&field("kind")).expect("a kind"),
            "{}: {}",
            dump.display(),
            entry.detail
        );
        assert!(
            words(&entry.detail).contains(&words(&field("detail"))),
            "{}: {:?} lacks {:?}",
            dump.display(),
            entry.detail,
            field("detail")
        );
    }
}

/// Given each committed repro and its record; when its STEP file is read and its solids' surfaces made at its size
/// (`rumi_mesh_inhouse::solid_surfaces`); then its file is smaller than its source's, and solid `solid`'s surface is
/// its dump, byte for byte.
#[test]
fn every_repro_is_its_steps_surface_and_smaller_than_its_source() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for record in records(&root) {
        let r: Value = serde_json::from_str(&std::fs::read_to_string(&record).expect("a record"))
            .expect("JSON");
        let stp = beside(&record, ".stp");
        let source = root.join(r["source"].as_str().expect("source"));
        assert!(
            len(&stp) < len(&source),
            "{} is not smaller than {}",
            stp.display(),
            source.display()
        );
        let bytes = std::fs::read(&stp).expect("the repro's STEP file");
        let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("it reads");
        let spec = rumi_mesh_inhouse::Spec {
            max_edge: Length::new(r["size_mm"].as_f64().expect("size_mm")),
            import_tolerance: IMPORT_BOOLEAN.length(),
        };
        let surfaces = rumi_mesh_inhouse::solid_surfaces(&model, &spec).expect("its surfaces");
        let solid = usize::try_from(r["solid"].as_u64().expect("solid")).expect("an index");
        let dump = std::fs::read_to_string(beside(&record, ".txt")).expect("the repro's dump");
        assert!(
            to_dump(&surfaces[solid]) == dump,
            "{}: solid {solid}'s surface is not its dump",
            stp.display()
        );
    }
}
