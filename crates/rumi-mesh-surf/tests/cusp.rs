// oracle: property spec E4-05 step 6 (b) and (corner-fan CR, scratch): a sized face's 0-degree corner (a cusp) piles no
// nodes at the corner; fixture `fixtures/step/cusp/cusp.step` (Gmsh 4.15.2, the box 20 x 10 x 5 mm less a radius-10
// cylinder tangent to its y = 0 wall, fixtures/README.md); property `Check::SURFACE` (debug builds, inside `mesh`)
//! A cusp: no triangle in a 0-degree corner can meet a sized face's angle floor, and before the corner-fan rule step 6
//! split the corner's boundary pieces down to `MESH_MIN_PIECE` trying (NIST ctc_04 ap203's needles).

use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, MESH_CHORD};
use rumi_core::units::{Angle, Length};
use rumi_mesh_surf::{Params, Sizing, mesh};
use rumi_validate::BrepChecks;

/// The surface nodes of `m` within `MESH_CHORD` of `p`.
fn near(m: &rumi_mesh::SurfaceMesh, p: [f64; 3]) -> usize {
    let r = MESH_CHORD.length().value();
    m.nodes
        .iter()
        .filter(|n| {
            let d = [n.x.value() - p[0], n.y.value() - p[1], n.z.value() - p[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() < r
        })
        .count()
}

/// Given the cusp solid, whose top and bottom faces have a 0-degree corner on the z-axis; when meshed sized at 5 mm with
/// a 20-degree floor; then each cusp is the only surface node within `MESH_CHORD` of itself.
#[test]
fn a_cusp_piles_no_nodes_at_its_corner() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/cusp/cusp.step");
    let bytes = std::fs::read(&path).expect("cusp.step");
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("cusp.step reads");
    let b = &model.solids[0].brep;
    let solid = b.solid_ids().next().expect("one solid");
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(5.0),
            min_angle: Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    let m = mesh(b, solid, &params).expect("the cusp solid meshes");
    for z in [0.0, 5.0] {
        assert_eq!(
            near(&m, [0.0, 0.0, z]),
            1,
            "the cusp at z = {z} alone within MESH_CHORD of it"
        );
    }
}
