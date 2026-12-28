//! Spec E4-08 step 1's wall swap on a coarse tube (#3522): a wall triangle is swapped with one partner only, so the volume mesh's
//! boundary is the surface mesh's but for whole quads on their other diagonal, which is what E4-09's check accepts.

use rumi_core::units::Length;
use rumi_mesh_inhouse::{Order, mesh_parts_run, run_warnings};
use rumi_parts::{PartSpec, Ring, axis_frame};
use std::path::Path;

/// Given a tube of 38/40 mm and 100 mm, whose bore has all its nodes on the surface; when it is meshed at sizes from 15 to 40 mm; then each
/// size gives a mesh, and none is made only by giving up the thin-wall cap.
/// oracle: property spec E4-09, Outputs, `Frozen`: the boundary is the surface mesh's but for swapped quads, else the run is refused
#[test]
fn a_coarse_tube_meshes_at_every_size() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("tube-every-size");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("the runs root");
    let mm = Length::new;
    let tube = [PartSpec::Spacer(Ring {
        name: "tube".into(),
        frame: axis_frame(),
        inner_radius: mm(38.0),
        outer_radius: mm(40.0),
        length: mm(100.0),
    })];
    let mut failed = Vec::new();
    for size in [15.0, 18.0, 20.0, 21.0, 25.0, 30.0, 40.0] {
        match mesh_parts_run(&tube, mm(size), Order::Linear, &root) {
            Ok((run, _)) => failed.extend(
                (run_warnings(&run.dir).expect("the notes").into_iter())
                    .filter(|t| t.contains("without the thin-wall cap"))
                    .map(|t| format!("{size}: {t}")),
            ),
            Err(e) => failed.push(format!("{size}: {e}")),
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
