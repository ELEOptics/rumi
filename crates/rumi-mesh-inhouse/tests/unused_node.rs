//! A surface mesh may hold a node that no triangle uses. `mesh_surface` keeps it, as it keeps every node of the surface: only
//! nodes that the improvement pass took out go (spec E4-09, `improve`, step 4; ADR-0095). Found by the review of PR #3487.

use std::collections::BTreeMap;

use rumi_core::units::{Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_inhouse::mesh_surface;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    let [x, y, z] = [x, y, z].map(Length::new);
    Point3 { x, y, z }
}

/// The unit box, two triangles a face, and `extra` after its eight corners.
fn unit_box(extra: Option<Point3>) -> SurfaceMesh {
    let corners = (0..8).map(|i| p(f64::from(i >> 2), f64::from(i >> 1 & 1), f64::from(i & 1)));
    let boundary: BTreeMap<String, Vec<[usize; 3]>> = [
        ("-x", [[0, 1, 3], [0, 3, 2]]),
        ("+x", [[4, 6, 7], [4, 7, 5]]),
        ("-y", [[0, 4, 5], [0, 5, 1]]),
        ("+y", [[2, 3, 7], [2, 7, 6]]),
        ("-z", [[0, 2, 6], [0, 6, 4]]),
        ("+z", [[1, 5, 7], [1, 7, 3]]),
    ]
    .map(|(tag, tris)| (tag.to_string(), tris.to_vec()))
    .into();
    SurfaceMesh {
        nodes: corners.chain(extra).collect(),
        shells: vec![boundary.keys().cloned().collect()],
        boundary,
        genus: vec![0],
    }
}

/// Given the unit box with a ninth node that no triangle uses, outside it; when it is meshed; then the mesh is the plain box's, with
/// the ninth node kept in its place and used by no tet.
/// oracle: property spec E4-09 (Outputs: the mesh's first nodes are the surface's); the plain box's own mesh
#[test]
fn a_node_no_triangle_uses_is_kept() {
    let spare = p(3.0, 0.4, 0.3);
    for h in [0.4, 1.0, 5.0] {
        let plain = mesh_surface(&unit_box(None), Length::new(h)).expect("the box");
        let got = mesh_surface(&unit_box(Some(spare)), Length::new(h))
            .expect("the box with a spare node");
        assert_eq!(got.nodes[..8], plain.nodes[..8]);
        assert_eq!(got.nodes[8], spare);
        assert_eq!(got.nodes[9..], plain.nodes[8..], "h {h}");
        let moved = |v: usize| if v < 8 { v } else { v + 1 };
        let want: Vec<_> = plain.tets.iter().map(|t| t.map(moved)).collect();
        assert_eq!(got.tets, want, "h {h}");
        assert_eq!(got.boundary, plain.boundary);
    }
}
