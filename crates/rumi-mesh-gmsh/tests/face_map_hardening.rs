//! Plan #336 M2, O3 to O5: a hand-typed face-map point names its face, two volumes whose names end alike
//! are an error, and a run directory with no `mesh.msh` names the file.
//!
//! oracle: closed-form the two-slab geometry (`fixtures/README.md`: the glass top face is z = 50 mm;
//! 0.01 mm is beyond the typed-point tolerance) for O3; spec #93 (a silent merge gives both solids one
//! material) for O4; spec #119 (an error names the file it could not read) for O5.

use std::path::{Path, PathBuf};

use rumi_core::Length;
use rumi_core::tolerance::COINCIDENT;
use rumi_mesh_gmsh::{Error, mesh_step, open_mesh};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

/// A fresh directory for one test under `CARGO_TARGET_TMPDIR`, which `cargo clean` removes.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("face-map-hardening-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A copy of `two_slab.step` in `dir` with `faces` as the face map beside it.
fn two_slab_with_map(dir: &Path, faces: &str) -> PathBuf {
    let step = dir.join("two_slab.step");
    std::fs::copy(fixture("two_slab.step"), &step).unwrap();
    std::fs::write(dir.join("two_slab.faces.json"), faces).unwrap();
    step
}

#[test]
fn typed_point_names_the_top_face() {
    let dir = scratch("typed");
    let step = two_slab_with_map(
        &dir,
        r#"{"glass:top": [5, 5, 50.0001], "metal:bottom": [5, 5, 0]}"#,
    );
    let (run, mesh) = mesh_step(&step, Length::new(5.0), &dir.join("runs"))
        .unwrap_or_else(|e| panic!("50.0001 should name glass:top: {e}"));
    let tags: Vec<&str> = mesh.boundary.keys().map(String::as_str).collect();
    // The M2 Demo reads this line: the names as `names.json` holds them.
    println!("names.json names: {tags:?}");
    assert!(tags.contains(&"glass:top"), "tags: {tags:?}");
    let tol = COINCIDENT.length().value();
    for tri in &mesh.boundary["glass:top"] {
        for &n in tri {
            let z = mesh.nodes[n].z.value();
            assert!((z - 50.0).abs() <= tol, "glass:top node at z = {z}");
        }
    }

    // The point 0.01 mm off the face is beyond the tolerance.
    let far = scratch("typed-far");
    let step = two_slab_with_map(&far, r#"{"glass:top": [5, 5, 50.01]}"#);
    let e = match mesh_step(&step, Length::new(5.0), &far.join("runs")) {
        Ok(_) => panic!("50.01 named a face"),
        Err(e) => e.to_string(),
    };
    assert!(e.contains("glass:top") && e.contains("0 surfaces"), "{e}");

    // Re-opening the run keeps the names.
    let opened = open_mesh(&run.dir).unwrap_or_else(|e| panic!("{e}"));
    assert!(opened.boundary.contains_key("glass:top"));
    assert!(opened.boundary.contains_key("metal:bottom"));
}

#[test]
fn regions_ending_alike_are_an_error_naming_both() {
    let dir = scratch("alike");
    let step = fixture("two_slab.step");
    let (run, _) = mesh_step(&step, Length::new(5.0), &dir.join("runs")).unwrap();
    // Rename the two volumes the way Onshape's per-export instance ids can.
    let names_path = run.dir.join("names.json");
    let mut names: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(&names_path).unwrap()).unwrap();
    let raw = ["Shapes/a/1/lens", "Shapes/b/2/lens"];
    let mut next = raw.iter();
    for n in names.iter_mut().filter(|n| n["dim"] == 3) {
        n["name"] = serde_json::Value::from(*next.next().unwrap());
    }
    assert!(next.next().is_none(), "two_slab has two volumes");
    std::fs::write(&names_path, serde_json::to_vec(&names).unwrap()).unwrap();

    let e = match open_mesh(&run.dir) {
        Ok(_) => panic!("open_mesh merged two solids into one region"),
        Err(e) => e.to_string(),
    };
    for name in raw {
        assert!(e.contains(name), "error does not name {name:?}: {e}");
    }
}

#[test]
fn open_mesh_names_the_missing_file() {
    let dir = scratch("empty");
    let e = match open_mesh(&dir) {
        Ok(_) => panic!("open_mesh read an empty directory"),
        Err(e) => e,
    };
    assert!(matches!(e, Error::Io(_)), "{e}");
    let text = e.to_string();
    assert!(text.contains("mesh.msh"), "{text}");
    assert!(text.contains(&dir.display().to_string()), "{text}");
    let e = match open_mesh(&dir) {
        Ok(_) => panic!("open_mesh read an empty directory"),
        Err(e) => e.to_string(),
    };
    println!("{e}");
    assert!(e.contains("mesh.msh"), "{e}");
    assert!(e.contains(&dir.display().to_string()), "{e}");
}
