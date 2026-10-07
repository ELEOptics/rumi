//! O1 of plan #252: every mesh `open_mesh` returns has positively oriented tets and outward boundary
//! triangles; a wrongly wound one is refused, named.
//!
//! oracle: property CONVENTIONS.md Meshes: signed volume > 0 for every tet, surface triangles wound with the
//! outward normal, decided by `rumi_predicates::orient3d` (ADR-0007). The run directory below is
//! hand-written to the Gmsh reference manual, "MSH file format version 4.1" (ASCII).

use std::path::PathBuf;

use rumi_core::Length;
use rumi_mesh_gmsh::{mesh_step, open_mesh};
use rumi_validate::{Check, Validate};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

#[test]
#[ignore = "#256: M1 acceptance"]
fn fixtures_pass_orientation() {
    let root = std::env::temp_dir().join(format!("rumi-validated-{}", std::process::id()));
    // two_slab.step meshes with its two_slab.faces.json beside it.
    for step in ["bar.step", "sphere.step", "two_slab.step"] {
        let (_, mesh) = mesh_step(&fixture(step), Length::new(5.0), &root)
            .unwrap_or_else(|e| panic!("{step}: {e}"));
        let report = mesh.validate();
        assert!(
            report.ran().contains(&Check::Orientation),
            "{step}: orientation did not run: {report}"
        );
        assert!(
            report.violations().is_empty(),
            "{step}: violations: {report}"
        );
    }
}

/// One unit tet (nodes 1-4 at the origin and the unit points on x, y, z; `1 2 3 4` is positive) and its
/// four faces, each its own surface entity. Surfaces 2-4 are wound outward; surface 1, the z = 0 face, is
/// wound `1 2 3`, whose normal is +z: into the tet.
const INWARD_MSH: &str = "$MeshFormat
4.1 0 8
$EndMeshFormat
$Entities
0 0 4 1
1 0 0 0 1 1 0 0 0
2 0 0 0 1 0 1 0 0
3 0 0 0 0 1 1 0 0
4 0 0 0 1 1 1 0 0
1 0 0 0 1 1 1 0 4 1 2 3 4
$EndEntities
$Nodes
1 4 1 4
3 1 0 4
1
2
3
4
0 0 0
1 0 0
0 1 0
0 0 1
$EndNodes
$Elements
5 5 1 5
2 1 2 1
1 1 2 3
2 2 2 1
2 1 2 4
2 3 2 1
3 1 4 3
2 4 2 1
4 2 3 4
3 1 4 1
5 1 2 3 4
$EndElements
";

#[test]
#[ignore = "#256: M1 acceptance"]
fn open_mesh_refuses_an_inward_triangle() {
    let dir = std::env::temp_dir().join(format!("rumi-validated-inward-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mesh.msh"), INWARD_MSH).unwrap();
    std::fs::write(dir.join("names.json"), "[]").unwrap();

    let e = match open_mesh(&dir) {
        Ok(_) => panic!("open_mesh accepted a mesh with an inward triangle"),
        Err(e) => e,
    };
    // `Error::InvalidMesh` comes with #255; its Debug form names the variant.
    assert!(
        format!("{e:?}").starts_with("InvalidMesh"),
        "not InvalidMesh: {e:?}"
    );
    let shown = e.to_string();
    assert!(
        shown.contains(r#"orientation: face "gmsh:1" triangle 0 is wound inward"#),
        "message: {shown}"
    );
}
