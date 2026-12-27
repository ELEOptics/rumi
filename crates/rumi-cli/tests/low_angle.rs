//! The `mesh` tool's warning of a mesh under R6's bar (spec E8-01): the angle, how many elements, the place and what to do.

use std::path::{Path, PathBuf};

use rumi_core::tolerance::R6_MIN_DIHEDRAL;
use rumi_mcp::call;

/// Given a 360 x 360 mm sheet 0.3 mm thick, meshed at 30 mm by each mesher, twice; when `mesh` returns; then the
/// result has a warning with the mesh's worst angle, the count of tets under 15 degrees, their region and a point inside the
/// worst tet, and what the caller can do; the reused run's result has the same.
/// oracle: closed-form a tet on a surface triangle of inradius r across a wall of thickness t has a dihedral of at most
/// atan(t / r), here under 5 degrees; property `rumi_validate::inspect` of the run's own mesh gives the angle, the count and the tet
#[test]
fn a_mesh_under_the_bar_is_warned_of_with_its_angle_and_place() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a_mesh_under_the_bar");
    let _ = std::fs::remove_dir_all(&runs);
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/thin/sheet.step");
    let mesh = |mesher: &str| {
        let request = serde_json::json!({"step_path": step, "size_mm": 30.0, "order": "linear", "mesher": mesher});
        call("mesh", &request.to_string(), &runs)
            .unwrap_or_else(|e| panic!("{mesher}: {e:?}"))
            .result
    };
    for mesher in ["inhouse", "gmsh"] {
        let result = mesh(mesher);
        let dir = runs.join(result["run_id"].as_str().expect("an id"));
        let made = match mesher {
            "gmsh" => rumi_mesh_gmsh::read_run(&dir).expect("the run"),
            _ => rumi_mesh_inhouse::read_run(&dir).expect("the run"),
        };
        let inspection = rumi_validate::inspect(&made);
        let low =
            |q: &&rumi_validate::TetQuality| q.min_dihedral.radians() < R6_MIN_DIHEDRAL.radians();
        let count = inspection.tets().iter().filter(low).count();
        let worst = (inspection.tets().iter())
            .map(|q| q.min_dihedral.radians().to_degrees())
            .fold(f64::INFINITY, f64::min);
        assert!(
            worst < 5.0,
            "{mesher}: the fixture is no flat mesh: {worst}"
        );
        let warnings = result["warnings"].as_array().expect("a list");
        let text = (warnings.iter().filter_map(|w| w.as_str()))
            .find(|w| w.contains("worst angle"))
            .unwrap_or_else(|| panic!("{mesher}: {warnings:?}"));
        let angle = format!("{:.2} degrees", (worst * 100.0).floor() / 100.0);
        assert!(text.contains(&angle), "{mesher}: {angle}: {text}");
        let of = format!("{count} of {} elements", made.tets.len());
        assert!(text.contains(&of), "{mesher}: {of}: {text}");
        assert!(text.contains(&format!("{:?}", made.regions[0])), "{text}");
        assert!(text.contains("size_mm"), "{mesher}: {text}");
        // The place is the centre of a tet of that angle, as written.
        let centre = |t: usize| {
            let c = made.tets[t].map(|v| made.nodes[v]);
            let mean = |f: fn(&rumi_core::Point3) -> f64| c.iter().map(f).sum::<f64>() / 4.0;
            let (x, y, z) = (
                mean(|p| p.x.value()),
                mean(|p| p.y.value()),
                mean(|p| p.z.value()),
            );
            format!("({x:.3}, {y:.3}, {z:.3}) mm")
        };
        assert!(
            (inspection.tets().iter())
                .filter(|q| q.min_dihedral.radians().to_degrees() == worst)
                .any(|q| text.contains(&centre(q.tet))),
            "{mesher}: {text}"
        );
    }
    for mesher in ["inhouse", "gmsh"] {
        let again = mesh(mesher);
        assert_eq!(again["hit"], true, "{mesher}");
        let text = again["warnings"].to_string();
        assert!(text.contains("worst angle"), "{mesher}: {text}");
    }
}
