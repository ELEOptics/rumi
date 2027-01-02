//! Plan #834 M1 (#863): `step_import` ignores the user's Gmsh option files.
//!
//! oracle: closed-form `fixtures/step/bar.geo`: the 10 x 10 x 100 mm box at the origin, whatever
//! option file sits in `$HOME` (a `Geometry.OCCScaling = 2;` file would double it)

use std::path::{Path, PathBuf};

use rumi_core::tolerance::ORACLE_BBOX;
use rumi_mesh_gmsh::step_import;

#[test]
fn user_option_files_do_not_change_the_summary() {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rumi-step-import-isolation-home");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    for name in [".gmshrc", ".gmsh-options"] {
        std::fs::write(home.join(name), "Geometry.OCCScaling = 2;\n").unwrap();
    }
    // SAFETY: this binary holds this one test, so no other thread reads or writes the environment.
    unsafe { std::env::set_var("HOME", &home) };

    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rumi-step-import-isolation-runs");
    let _ = std::fs::remove_dir_all(&root);
    let (_, s) = step_import(&step, &root).unwrap();

    let b = &s.volumes[0].bbox;
    let tol = ORACLE_BBOX.length().value();
    let got = [b.max.x, b.max.y, b.max.z, b.min.x, b.min.y, b.min.z].map(|l| l.value());
    for (g, want) in got.iter().zip([10.0, 10.0, 100.0, 0.0, 0.0, 0.0]) {
        assert!((g - want).abs() <= tol, "bbox {got:?}");
    }
}
