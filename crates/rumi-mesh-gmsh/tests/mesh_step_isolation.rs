//! Plan #965 M1 (#967): `mesh_step` ignores the user's Gmsh option files.
//!
//! oracle: closed-form `fixtures/step/bar.geo`: the 10 x 10 x 100 mm box at the origin, whatever
//! option file sits in `$HOME` (a `Geometry.OCCScaling = 2;` file would double it)

use std::path::{Path, PathBuf};

use rumi_core::Length;
use rumi_core::tolerance::ORACLE_BBOX;
use rumi_mesh_gmsh::mesh_step;

#[test]
#[ignore = "#967: red until #866 makes mesh.py ignore the option files"]
fn user_option_files_do_not_change_the_mesh() {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-step-isolation-home");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    for name in [".gmshrc", ".gmsh-options"] {
        std::fs::write(home.join(name), "Geometry.OCCScaling = 2;\n").unwrap();
    }
    // SAFETY: this binary holds this one test, so no other thread reads or writes the environment.
    unsafe { std::env::set_var("HOME", &home) };

    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rumi-mesh-step-isolation-runs");
    let _ = std::fs::remove_dir_all(&root);
    let (_, mesh) = mesh_step(&step, Length::new(5.0), &root).unwrap();

    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in &mesh.nodes {
        for (k, c) in [p.x.value(), p.y.value(), p.z.value()]
            .into_iter()
            .enumerate()
        {
            lo[k] = lo[k].min(c);
            hi[k] = hi[k].max(c);
        }
    }
    let tol = ORACLE_BBOX.length().value();
    let got = [hi[0], hi[1], hi[2], lo[0], lo[1], lo[2]];
    for (g, want) in got.iter().zip([10.0, 10.0, 100.0, 0.0, 0.0, 0.0]) {
        assert!((g - want).abs() <= tol, "node extents {got:?}");
    }
}
