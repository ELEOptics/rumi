//! Plan #472 M1: `mesh_step_spec` with `Quadratic` gives a Tet10 mesh whose mid-edge nodes Gmsh placed:
//! at the midpoint of a straight edge, and on the CAD surface for a curved face.
//!
//! oracle: property a straight edge's mid node is its midpoint (`bar.step`, planar faces only)
//! oracle: closed-form `fixtures/step/sphere.py`: every boundary node of the R = 10 mm sphere at the origin
//! has |x| = R

use std::path::PathBuf;

use rumi_core::Length;
use rumi_core::tolerance::COINCIDENT;
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};

/// `sphere.py`: the sphere's radius, mm.
const RADIUS: f64 = 10.0;

fn quadratic(name: &str, size: f64) -> VolumeMesh {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name);
    let root =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rumi-quadratic-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    let spec = MeshSpec {
        size: Length::new(size),
        order: ElementOrder::Quadratic,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    mesh_step_spec(&step, &spec, &root)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
        .1
}

fn xyz(mesh: &VolumeMesh, n: usize) -> [f64; 3] {
    let p = &mesh.nodes[n];
    [p.x.value(), p.y.value(), p.z.value()]
}

#[test]
fn bar_mids_at_edge_midpoints() {
    let mesh = quadratic("bar.step", 5.0);
    assert!(!mesh.tets.is_empty());
    assert_eq!(mesh.tet_mids.len(), mesh.tets.len());
    // VTK_QUADRATIC_TETRA edge order (rumi-mesh `tet_mids`).
    const EDGES: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];
    for (tet, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        for (&(i, j), &m) in EDGES.iter().zip(mids) {
            let (a, b, c) = (xyz(&mesh, tet[i]), xyz(&mesh, tet[j]), xyz(&mesh, m));
            for k in 0..3 {
                assert!(
                    (c[k] - 0.5 * (a[k] + b[k])).abs() <= COINCIDENT.length().value(),
                    "mid node {m} of edge {i}-{j} is not at the midpoint"
                );
            }
        }
    }
}

#[test]
fn sphere_boundary_mids_on_sphere() {
    let mesh = quadratic("sphere.step", 4.0);
    assert!(!mesh.boundary_mids.is_empty());
    let mut checked = 0;
    for (tag, mids) in &mesh.boundary_mids {
        assert_eq!(mids.len(), mesh.boundary[tag].len(), "{tag}");
        for &m in mids.iter().flatten() {
            let p = xyz(&mesh, m);
            let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            assert!(
                (r - RADIUS).abs() <= COINCIDENT.length().value(),
                "{tag}: mid node {m} has |x| = {r}, want {RADIUS}"
            );
            checked += 1;
        }
    }
    assert!(checked > 0);
}
