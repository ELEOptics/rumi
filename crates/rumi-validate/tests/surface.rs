//! O2 of plan #1077: `Validate for SurfaceMesh` runs `Check::SURFACE`.
//!
//! oracle: closed-form a tetrahedron has V - E + F = 4 - 6 + 4 = 2 and an octahedron 6 - 12 + 8 = 2; every
//! undirected edge of a closed, consistently wound surface is in two triangles of opposite direction; the
//! signed volume of the unit corner tet is 1/6 and of the octahedron with vertices at +-1 on the axes 4/3.

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_validate::{Check, Report, Validate};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn surface(nodes: Vec<Point3>, tris: Vec<[usize; 3]>) -> SurfaceMesh {
    SurfaceMesh {
        nodes,
        boundary: BTreeMap::from([("rumi:1".to_string(), tris)]),
        shells: vec![vec!["rumi:1".to_string()]],
        genus: vec![0],
    }
}

/// The unit corner tet, faces wound outward.
fn tetrahedron() -> SurfaceMesh {
    surface(
        vec![p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)],
        vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
    )
}

/// Nodes +x, -x, +y, -y, +z, -z (0..6); one triangle per octant, wound outward.
fn octahedron() -> SurfaceMesh {
    let nodes = vec![
        p(1., 0., 0.),
        p(-1., 0., 0.),
        p(0., 1., 0.),
        p(0., -1., 0.),
        p(0., 0., 1.),
        p(0., 0., -1.),
    ];
    let mut tris = Vec::new();
    for sx in [0, 1] {
        for sy in [0, 1] {
            for sz in [0, 1] {
                let (x, y, z) = (sx, 2 + sy, 4 + sz);
                // The normal of [x, y, z] points along sx * sy * sz (signs +1 for the + node).
                let positive = (sx + sy + sz) % 2 == 0;
                tris.push(if positive { [x, y, z] } else { [x, z, y] });
            }
        }
    }
    surface(nodes, tris)
}

fn found(report: &Report, check: Check) -> bool {
    report.violations().iter().any(|v| v.check == check)
}

#[test]
fn tetrahedron_and_octahedron_pass() {
    for (name, mesh) in [("tetrahedron", tetrahedron()), ("octahedron", octahedron())] {
        let report = mesh.validate();
        assert_eq!(report.ran(), Check::SURFACE, "{name}");
        assert!(report.is_pass(), "{name}: {report}");
    }
}

#[test]
fn one_flipped_triangle_fails_closed_manifold() {
    let mut mesh = octahedron();
    mesh.boundary.get_mut("rumi:1").unwrap()[0].swap(1, 2);
    let report = mesh.validate();
    assert!(found(&report, Check::ClosedManifold), "{report}");
}

#[test]
fn one_missing_triangle_fails_closed_manifold() {
    let mut mesh = octahedron();
    mesh.boundary.get_mut("rumi:1").unwrap().pop();
    let report = mesh.validate();
    assert!(found(&report, Check::ClosedManifold), "{report}");
}

#[test]
fn a_duplicated_node_fails_coincident() {
    let mut mesh = tetrahedron();
    mesh.nodes.push(p(0., 0., 0.));
    mesh.boundary.get_mut("rumi:1").unwrap()[0][0] = 4;
    let report = mesh.validate();
    assert!(found(&report, Check::SurfaceCoincident), "{report}");
    assert!(
        report
            .violations()
            .iter()
            .any(|v| v.to_string().contains("node 4") && v.to_string().contains("node 0")),
        "{report}"
    );
}

#[test]
fn an_inside_out_shell_fails_orientation_only() {
    let mut mesh = octahedron();
    for t in mesh.boundary.get_mut("rumi:1").unwrap() {
        t.swap(1, 2);
    }
    let report = mesh.validate();
    assert!(found(&report, Check::SurfaceOrientation), "{report}");
    assert!(!found(&report, Check::ClosedManifold), "{report}");
    assert!(!found(&report, Check::SurfaceEuler), "{report}");
}

#[test]
fn two_disjoint_tetrahedra_pass_per_shell_euler() {
    // Two shells, each V - E + F = 2: the per-shell count passes where a whole-mesh count (4) would not.
    let mut mesh = tetrahedron();
    mesh.nodes
        .extend([p(5., 0., 0.), p(6., 0., 0.), p(5., 1., 0.), p(5., 0., 1.)]);
    mesh.boundary.insert(
        "rumi:2".to_string(),
        vec![[4, 6, 5], [4, 5, 7], [4, 7, 6], [5, 6, 7]],
    );
    mesh.shells.push(vec!["rumi:2".to_string()]);
    let report = mesh.validate();
    assert!(report.is_pass(), "{report}");
}

#[test]
fn an_empty_surface_ran_no_check() {
    // An empty mesh ran no check and is not a pass.
    let report = SurfaceMesh::default().validate();
    assert!(report.ran().is_empty());
    assert!(!report.is_pass());
}

/// A closed triangulated torus: an `n` by `m` grid of nodes on a ring around a ring, two triangles per cell.
/// V - E + F = n*m - 3*n*m + 2*n*m = 0.
fn torus(n: usize, m: usize) -> SurfaceMesh {
    let mut nodes = Vec::new();
    for i in 0..n {
        for j in 0..m {
            let (u, v) = (
                std::f64::consts::TAU * i as f64 / n as f64,
                std::f64::consts::TAU * j as f64 / m as f64,
            );
            let r = 3. + v.cos();
            nodes.push(p(r * u.cos(), r * u.sin(), v.sin()));
        }
    }
    let id = |i: usize, j: usize| (i % n) * m + j % m;
    let mut tris = Vec::new();
    for i in 0..n {
        for j in 0..m {
            let (a, b, c, d) = (id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
            tris.push([a, b, c]);
            tris.push([a, c, d]);
        }
    }
    let mut mesh = surface(nodes, tris);
    mesh.genus = vec![1];
    mesh
}

#[test]
fn a_torus_passes_euler_with_genus_one_and_fails_with_genus_zero() {
    let mut mesh = torus(6, 5);
    let report = mesh.validate();
    assert!(!found(&report, Check::SurfaceEuler), "{report}");
    assert!(report.ran().contains(&Check::SurfaceEuler), "{report}");
    mesh.genus = vec![0];
    let report = mesh.validate();
    assert!(found(&report, Check::SurfaceEuler), "{report}");
}

#[test]
fn a_tetrahedron_declared_genus_one_fails_euler() {
    let mut mesh = tetrahedron();
    mesh.genus = vec![1];
    let report = mesh.validate();
    assert!(found(&report, Check::SurfaceEuler), "{report}");
}
