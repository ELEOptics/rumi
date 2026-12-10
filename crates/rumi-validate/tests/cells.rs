//! Spec E4-13 (row AW): the hex and wedge checkers, `Check::CellJacobian` and `Check::CellFaces`, run by
//! `validate_cells` on a mesh's Hex8 and Wedge6 cells (ADR-0058).
//!
//! oracle: closed-form a unit cube and a unit right wedge in ADR-0058's winding have a positive Jacobian at
//! every corner and a closed skin of their own faces; swapping a cell's two ends, flattening a corner, leaving a
//! face off the boundary or tagging an interior face each breaks exactly one stated invariant.

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_validate::{Check, Site, validate_cells};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// The unit cube as one Hex8 in VTK_HEXAHEDRON order (face 0-1-2-3 counter-clockwise seen from 4-5-6-7), its six
/// faces as outward quads tagged `bottom`, `top` and `side0` to `side3`.
fn cube() -> VolumeMesh {
    let nodes = vec![
        p(0.0, 0.0, 0.0),
        p(1.0, 0.0, 0.0),
        p(1.0, 1.0, 0.0),
        p(0.0, 1.0, 0.0),
        p(0.0, 0.0, 1.0),
        p(1.0, 0.0, 1.0),
        p(1.0, 1.0, 1.0),
        p(0.0, 1.0, 1.0),
    ];
    VolumeMesh {
        nodes,
        hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7]],
        regions: vec!["cube".to_string()],
        boundary_quads: BTreeMap::from([
            ("bottom".to_string(), vec![[0, 3, 2, 1]]),
            ("top".to_string(), vec![[4, 5, 6, 7]]),
            ("side0".to_string(), vec![[0, 1, 5, 4]]),
            ("side1".to_string(), vec![[1, 2, 6, 5]]),
            ("side2".to_string(), vec![[2, 3, 7, 6]]),
            ("side3".to_string(), vec![[3, 0, 4, 7]]),
        ]),
        ..VolumeMesh::default()
    }
}

/// The right wedge over the triangle (0,0), (1,0), (0,1), z from 0 to 1, as one Wedge6 (triangle 0-1-2
/// counter-clockwise seen from 3-4-5): its two triangles in `boundary`, its three quads in `boundary_quads`.
fn wedge() -> VolumeMesh {
    let nodes = vec![
        p(0.0, 0.0, 0.0),
        p(1.0, 0.0, 0.0),
        p(0.0, 1.0, 0.0),
        p(0.0, 0.0, 1.0),
        p(1.0, 0.0, 1.0),
        p(0.0, 1.0, 1.0),
    ];
    VolumeMesh {
        nodes,
        wedges: vec![[0, 1, 2, 3, 4, 5]],
        regions: vec!["wedge".to_string()],
        boundary: BTreeMap::from([("ends".to_string(), vec![[0, 2, 1], [3, 4, 5]])]),
        boundary_quads: BTreeMap::from([(
            "sides".to_string(),
            vec![[0, 1, 4, 3], [1, 2, 5, 4], [2, 0, 3, 5]],
        )]),
        ..VolumeMesh::default()
    }
}

fn checks_with_violations(mesh: &VolumeMesh) -> Vec<(Check, Site)> {
    validate_cells(mesh)
        .violations()
        .iter()
        .map(|v| (v.check, v.site.clone()))
        .collect()
}

/// Given a unit cube hex and a unit wedge in ADR-0058's winding with their skins tagged; when `validate_cells`
/// runs; then both checks ran, in order, and found nothing.
#[test]
fn a_cube_and_a_wedge_pass() {
    for mesh in [cube(), wedge()] {
        let report = validate_cells(&mesh);
        assert_eq!(report.ran(), [Check::CellJacobian, Check::CellFaces]);
        assert!(report.is_pass(), "{report}");
    }
}

/// Given the cube with its two ends swapped (a negative volume) or one top corner pushed onto the bottom plane
/// (a zero Jacobian there); when `validate_cells` runs; then `CellJacobian` names cell 0, and only it.
#[test]
fn an_inverted_or_flat_cell_fails_the_jacobian() {
    let mut inverted = cube();
    inverted.hexes = vec![[4, 5, 6, 7, 0, 1, 2, 3]];
    let mut flat = cube();
    flat.nodes[6] = p(1.0, 1.0, 0.0);
    let mut wedge_inverted = wedge();
    wedge_inverted.wedges = vec![[0, 2, 1, 3, 5, 4]];
    for mesh in [inverted, flat, wedge_inverted] {
        let found = checks_with_violations(&mesh);
        assert!(
            found.contains(&(Check::CellJacobian, Site::Cell(0))),
            "{found:?}"
        );
        assert!(
            found.iter().all(|(c, _)| *c == Check::CellJacobian),
            "{found:?}"
        );
    }
}

/// Given the cube with its `top` quad left off the boundary; when `validate_cells` runs; then `CellFaces` fails:
/// a face of one cell is on no tag.
#[test]
fn an_untagged_skin_face_fails_cell_faces() {
    let mut open = cube();
    open.boundary_quads.remove("top");
    let found = checks_with_violations(&open);
    assert!(
        !found.is_empty() && found.iter().all(|(c, _)| *c == Check::CellFaces),
        "{found:?}"
    );
}

/// Given two cubes stacked along z sharing the face 4-5-6-7, and that shared face also tagged; when
/// `validate_cells` runs; then `CellFaces` fails on it; untagged, the pair passes.
#[test]
fn a_tagged_interior_face_fails_cell_faces() {
    let mut two = cube();
    for k in 0..4 {
        let q = two.nodes[4 + k];
        two.nodes.push(p(q.x.value(), q.y.value(), 2.0));
    }
    two.hexes.push([4, 5, 6, 7, 8, 9, 10, 11]);
    two.regions.push("cube".to_string());
    two.boundary_quads
        .insert("top".to_string(), vec![[8, 9, 10, 11]]);
    two.boundary_quads
        .get_mut("side0")
        .unwrap()
        .push([4, 5, 9, 8]);
    two.boundary_quads
        .get_mut("side1")
        .unwrap()
        .push([5, 6, 10, 9]);
    two.boundary_quads
        .get_mut("side2")
        .unwrap()
        .push([6, 7, 11, 10]);
    two.boundary_quads
        .get_mut("side3")
        .unwrap()
        .push([7, 4, 8, 11]);
    let report = validate_cells(&two);
    assert!(report.is_pass(), "{report}");

    two.boundary_quads
        .insert("between".to_string(), vec![[4, 5, 6, 7]]);
    let found = checks_with_violations(&two);
    assert!(
        !found.is_empty() && found.iter().all(|(c, _)| *c == Check::CellFaces),
        "{found:?}"
    );
}

/// Given a mesh with no hex and no wedge; when `validate_cells` runs; then no check ran and it is not a pass.
#[test]
fn no_cells_run_no_check() {
    let report = validate_cells(&VolumeMesh::default());
    assert!(report.ran().is_empty());
    assert!(!report.is_pass());
}

/// Given the cube with its `bottom` quad wound inward, or the wedge with one end triangle wound inward; when
/// `validate_cells` runs; then `CellFaces` fails (CONVENTIONS.md: boundary faces are wound with the outward normal).
#[test]
fn an_inward_face_fails_cell_faces() {
    let mut cube_in = cube();
    cube_in
        .boundary_quads
        .insert("bottom".to_string(), vec![[0, 1, 2, 3]]);
    let mut wedge_in = wedge();
    wedge_in
        .boundary
        .insert("ends".to_string(), vec![[0, 1, 2], [3, 4, 5]]);
    for mesh in [cube_in, wedge_in] {
        let found = checks_with_violations(&mesh);
        assert!(
            !found.is_empty() && found.iter().all(|(c, _)| *c == Check::CellFaces),
            "{found:?}"
        );
    }
}

/// Given the cube's hex listed twice, its skin untagged; when `validate_cells` runs; then `CellFaces` fails on the
/// repeated cell (every face is then in two cells, so no skin check would see it).
#[test]
fn a_repeated_cell_fails_cell_faces() {
    let mut twice = cube();
    twice.hexes.push(twice.hexes[0]);
    twice.regions.push("cube".to_string());
    twice.boundary_quads.clear();
    let found = checks_with_violations(&twice);
    assert!(
        found.contains(&(Check::CellFaces, Site::Cell(1))),
        "{found:?}"
    );
}
