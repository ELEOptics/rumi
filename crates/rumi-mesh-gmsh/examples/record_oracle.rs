//! `cargo run -p rumi-mesh-gmsh --example record_oracle -- <dir>`: records `step_import`'s oracle beside
//! every `.stp`/`.step` in `<dir>` (protocol `agent_docs/oracles/gmsh.md`, "step_import").

use rumi_mesh_gmsh::{Recorded, record_oracle};

fn main() {
    let Some(dir) = std::env::args_os().nth(1) else {
        eprintln!("usage: record_oracle <dir>");
        std::process::exit(2);
    };
    let dir = std::path::PathBuf::from(dir);
    let mut steps: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("stp" | "step")))
        .collect();
    steps.sort();
    let mut failed = false;
    for step in steps {
        let stem = step
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match record_oracle(&step, &dir) {
            Ok(Recorded::Recorded) => println!("{stem}: recorded"),
            Ok(Recorded::OcctRefused(e)) => println!("{stem}: occt refused: {e}"),
            Err(e) => {
                eprintln!("{stem}: {e}");
                failed = true;
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
