//! ADR-0071: the in-house mesher sizes the interior, not only the surface. Before it, the slab of `fixtures/heat_load`
//! meshed at 0.1 mm had interior edges up to 6.7 times `h` and a median of 1.45 times it.
//!
//! oracle: property ADR-0071 (the size share, the band h / sqrt 2 to sqrt 2 h in which doc 14 counts an edge at size);
//! reference Gmsh 4.15.2 (`rumi-mesh-gmsh`, `Mesh.MeshSizeMax` = h) on the same STEP at the same size; user R6 as
//! written (every tet above 15 degrees); property `rumi-validate` checkers

use std::collections::BTreeSet;
use std::f64::consts::SQRT_2;
use std::path::PathBuf;

use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_core::units::Length;
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::mesh_step as gmsh_mesh_step;
use rumi_mesh_inhouse::{Spec, mesh_solids};
use rumi_validate::{BrepChecks, Check, Validate};

/// R6's bar: the smallest dihedral of every tet, in degrees, must be above this.
const R6_MIN_DIHEDRAL_DEG: f64 = 15.0;

/// Every edge of `m`'s tets once, as its length over `h`, and whether it is an edge of a boundary triangle.
fn edges_over_h(m: &VolumeMesh, h: f64) -> Vec<(f64, bool)> {
    let on_surface: BTreeSet<[usize; 2]> = m
        .boundary
        .values()
        .flatten()
        .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
        .map(|[a, b]| [a.min(b), a.max(b)])
        .collect();
    let mut seen: BTreeSet<[usize; 2]> = BTreeSet::new();
    for t in &m.tets {
        for i in 0..4 {
            for j in i + 1..4 {
                seen.insert([t[i].min(t[j]), t[i].max(t[j])]);
            }
        }
    }
    seen.into_iter()
        .map(|[a, b]| {
            let (p, q) = (m.nodes[a], m.nodes[b]);
            let d = [
                p.x.value() - q.x.value(),
                p.y.value() - q.y.value(),
                p.z.value() - q.z.value(),
            ];
            (
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / h,
                on_surface.contains(&[a, b]),
            )
        })
        .collect()
}

/// The share of `edges` (lengths over `h`) within h / sqrt 2 to sqrt 2 h.
fn size_share(edges: &[f64]) -> f64 {
    let at_size = edges
        .iter()
        .filter(|&&l| (1.0 / SQRT_2..=SQRT_2).contains(&l))
        .count();
    at_size as f64 / edges.len() as f64
}

/// Given the slab of `fixtures/heat_load` (1 x 1 x 2 mm); when it is meshed in-house at 0.1 mm and by Gmsh at the same
/// size; then the in-house mesh passes every check with every tet above R6's 15 degrees, its median interior edge
/// (an edge of no boundary triangle) is within h / sqrt 2 to sqrt 2 h, and more of its edges are at size (in that band)
/// than of Gmsh's.
#[test]
fn the_slabs_interior_is_meshed_at_size() {
    let h = 0.1;
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/heat_load/slab.step");
    let bytes = std::fs::read(&step).unwrap_or_else(|e| panic!("{}: {e}", step.display()));
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("the slab reads");
    let spec = Spec {
        max_edge: Length::new(h),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let m = mesh_solids(&model, &spec).expect("the slab meshes in-house");

    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }
    let min = report
        .min_dihedral()
        .expect("a dihedral range")
        .radians()
        .to_degrees();
    assert!(min > R6_MIN_DIHEDRAL_DEG, "minimum dihedral {min} degrees");

    let edges = edges_over_h(&m, h);
    let mut interior: Vec<f64> = edges.iter().filter(|e| !e.1).map(|e| e.0).collect();
    interior.sort_by(f64::total_cmp);
    let median = interior[interior.len() / 2];
    assert!(
        (1.0 / SQRT_2..=SQRT_2).contains(&median),
        "the median interior edge is {median} h"
    );

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("interior_size");
    let _ = std::fs::remove_dir_all(&root);
    let (_, gm) = gmsh_mesh_step(&step, Length::new(h), &root).expect("Gmsh's slab mesh");
    let all =
        |m: &VolumeMesh| -> Vec<f64> { edges_over_h(m, h).into_iter().map(|e| e.0).collect() };
    let (ours, gmsh) = (size_share(&all(&m)), size_share(&all(&gm)));
    assert!(
        ours > gmsh,
        "edges at size: in-house {ours:.3}, Gmsh {gmsh:.3}"
    );
    println!(
        "slab at {h} mm: in-house {} nodes, {} tets, min dihedral {min:.1} deg, interior edges median {median:.2} h, longest {:.2} h, at size {ours:.3}; Gmsh {} nodes, at size {gmsh:.3}",
        m.nodes.len(),
        m.tets.len(),
        interior.last().copied().unwrap_or(f64::NAN),
        gm.nodes.len()
    );
}
