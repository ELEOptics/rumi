// oracle: property the topology of a closed band (two rims that turn opposite ways, no seam edge); reference OCCT `<stem>.oracle.json` (ADR-0004), the count rule of plan #2664 (`edges + turns = OCCT's edges - degenerate`)
//! Plan #2664 M1 acceptance tests (O1 and O2 for cylinders), skipped until #2678 makes `read` give a full-turn
//! cylinder face no seam edge. M2 adds the other analytic faces (`analytic_faces_read_with_no_seam_edge`).
//!
//! Run them with `cargo test -p rumi-step --test seam_free -- --ignored --nocapture`.

use std::path::PathBuf;

use rumi_brep::{Brep, FaceId, TrimKind, query};
use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_nurbs::Analytic;
use rumi_validate::{BrepChecks, Validate};

mod common;
use common::Record;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

/// The files of `dir` with extension `ext`, sorted.
fn files(dir: PathBuf, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .collect();
    v.sort();
    v
}

/// `fixtures/step/*.step` (not `defects/`) and the committed NIST tier `fixtures/step/nist/*.stp`.
fn all_files() -> Vec<PathBuf> {
    let mut v = files(fixtures(), "step");
    v.extend(files(fixtures().join("nist"), "stp"));
    v
}

/// Every file read as `fixtures.rs` reads it: the Cooke at `IMPORT_COOKE`, the rest at `IMPORT_BOOLEAN`.
fn read_file(path: &std::path::Path) -> (String, rumi_step::StepModel) {
    let stem = path.file_stem().unwrap().to_string_lossy().to_string();
    let import = if stem.starts_with("Cooke") {
        IMPORT_COOKE
    } else {
        IMPORT_BOOLEAN
    };
    let bytes = std::fs::read(path).unwrap();
    let model =
        rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"));
    (stem, model)
}

fn faces(b: &Brep) -> Vec<FaceId> {
    b.solid_ids()
        .flat_map(|s| b.solid(s).shells.clone())
        .flat_map(|sh| b.shell(sh).faces.clone())
        .collect()
}

fn is_cylinder(b: &Brep, f: FaceId) -> bool {
    matches!(
        b.surface(b.face(f).surface).analytic(),
        Some(Analytic::Cylinder { .. })
    )
}

/// O1 (cylinders): no trim of a cylinder face is a `Seam`; the loops of each that turn are none, or two that turn
/// by `+1` and `-1` in `u` and by none in `v` (a rim at each end of a band); each `Brep` passes the full check.
/// The files hold at least one such band, so the test cannot pass by finding none.
///
/// oracle: property the topology of a closed band; reference the file's own bounds (every file read through the
/// full check)
#[test]
fn cylinders_read_with_no_seam_edge() {
    let mut bands = 0;
    for path in all_files() {
        let (stem, model) = read_file(&path);
        for (k, s) in model.solids.iter().enumerate() {
            let b = &s.brep;
            let report = b.validate();
            assert!(report.is_pass(), "{stem} {k}: {report}");
            for f in faces(b).into_iter().filter(|&f| is_cylinder(b, f)) {
                let face = b.face(f);
                let seams = face
                    .loops
                    .iter()
                    .flat_map(|&l| b.loop_(l).trims.iter())
                    .filter(|&&t| b.trim(t).kind == TrimKind::Seam)
                    .count();
                assert_eq!(
                    seams, 0,
                    "{stem} {k}: a cylinder face has {seams} seam trims"
                );
                let mut turning = Vec::new();
                for &l in &face.loops {
                    let t = query::turns(b, l).unwrap_or_else(|e| panic!("{stem} {k}: {e}"));
                    assert_eq!(t[1], 0, "{stem} {k}: a cylinder loop turns in v");
                    if t[0] != 0 {
                        turning.push(t[0]);
                    }
                }
                turning.sort_unstable();
                assert!(
                    turning.is_empty() || turning == [-1, 1],
                    "{stem} {k}: turning loops {turning:?}, want none or one each way"
                );
                bands += usize::from(!turning.is_empty());
            }
        }
    }
    println!("{bands} full-turn cylinder faces read with no seam edge");
    assert!(bands > 0, "no file holds a full-turn cylinder face");
}

/// O2 (cylinders): in every file with an OCCT record, the solids' `(faces, edges + turns)` equal OCCT's
/// `(faces, edges - degenerate)`, Cooke solid 3's (instance 298) known +1 excepted, and no cylinder face keeps a
/// seam trim, so `turns` carries the seam pieces `edges` no longer holds. `cut_hole`'s solids join the glob when
/// #2679 adds the file, with the count spec E3-06 fixes for two seam pieces on one closed direction.
///
/// oracle: reference OCCT through Gmsh (`<stem>.oracle.json`, ADR-0004)
#[test]
fn counts_follow_the_rule() {
    for path in all_files() {
        let (stem, model) = read_file(&path);
        let text = std::fs::read_to_string(path.with_extension("oracle.json")).unwrap();
        let record: Record = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let summary = model.summary().unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_eq!(summary.solids.len(), record.volumes.len(), "{stem}");
        let mut free: Vec<(usize, usize)> = record
            .volumes
            .iter()
            .map(|v| (v.faces, v.edges - v.degenerate_edges))
            .collect();
        for (k, s) in summary.solids.iter().enumerate() {
            let b = &model.solids[k].brep;
            for f in faces(b).into_iter().filter(|&f| is_cylinder(b, f)) {
                assert!(
                    b.face(f)
                        .loops
                        .iter()
                        .flat_map(|&l| b.loop_(l).trims.iter())
                        .all(|&t| b.trim(t).kind != TrimKind::Seam),
                    "{stem} {k}: a cylinder face keeps a seam trim"
                );
            }
            let healed = usize::from(model.solids[k].instance == 298);
            let got = (s.faces, s.edges + s.turns + healed);
            let Some(at) = free.iter().position(|&v| v == got) else {
                panic!("{stem}: solid {k} {s:?} matches none of {free:?}");
            };
            free.remove(at);
        }
        assert!(free.is_empty(), "{stem}: unmatched {free:?}");
    }
}

/// O1 (the other analytic faces): no trim of a cone, sphere or torus face is a `Seam`, and each `Brep` passes the
/// full check. Its loops that turn are none, or two that turn opposite ways in one direction. The files hold a face of each of
/// the three kinds, so the test cannot pass by finding none.
///
/// oracle: property the topology of a closed band; reference the file's own bounds (every file read through the
/// full check)
#[test]
#[ignore = "#2691: M2's acceptance test, skipped until #2684 to #2687 make `read` give these faces no seam edge"]
fn analytic_faces_read_with_no_seam_edge() {
    let (mut cones, mut spheres, mut tori) = (0, 0, 0);
    for path in all_files() {
        let (stem, model) = read_file(&path);
        for (k, s) in model.solids.iter().enumerate() {
            let b = &s.brep;
            let report = b.validate();
            assert!(report.is_pass(), "{stem} {k}: {report}");
            for f in faces(b) {
                let face = b.face(f);
                match b.surface(face.surface).analytic() {
                    Some(Analytic::Cone { .. }) => cones += 1,
                    Some(Analytic::Sphere { .. }) => spheres += 1,
                    Some(Analytic::Torus { .. }) => tori += 1,
                    _ => continue,
                }
                let seams = face
                    .loops
                    .iter()
                    .flat_map(|&l| b.loop_(l).trims.iter())
                    .filter(|&&t| b.trim(t).kind == TrimKind::Seam)
                    .count();
                assert_eq!(
                    seams, 0,
                    "{stem} {k}: an analytic face has {seams} seam trims"
                );
                // The loops that turn: none, or two that turn opposite ways in one direction.
                let mut turning = Vec::new();
                for &l in &face.loops {
                    let t = query::turns(b, l).unwrap_or_else(|e| panic!("{stem} {k}: {e}"));
                    if t != [0, 0] {
                        turning.push(t);
                    }
                }
                if !turning.is_empty() {
                    let ([a, c], [d, e]) = (turning[0], *turning.get(1).unwrap_or(&[9, 9]));
                    assert!(
                        turning.len() == 2
                            && (a + d, c + e) == (0, 0)
                            && ((a == 0) != (c == 0))
                            && a.abs() + c.abs() == 1,
                        "{stem} {k}: turning loops {turning:?}, want none or two opposite in one direction"
                    );
                }
            }
        }
    }
    println!("{cones} cone, {spheres} sphere, {tori} torus faces read with no seam edge");
    assert!(
        cones > 0 && spheres > 0 && tori > 0,
        "a kind of face is in no file"
    );
}
