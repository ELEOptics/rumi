// oracle: closed-form the cone's lateral area pi r s (s the slant height sqrt(r^2 + h^2)) and its disc's pi r^2;
// fixture `fixtures/step/cone/apex_wide.step` (Gmsh 4.15.2 `addCone`, fixtures/README.md); property `Check::SURFACE`
// (debug builds, inside `mesh`)
//! Row pole-face: a cone's apex through E4-05 step 4's sized chart. The spec says a non-spherical pole "is not refused
//! ... but none has run"; this is the first. The 60-degree cone's outward normals tilt 30 degrees from its axis,
//! inside the chart's 45-degree limit, so its lateral face, whose apex is a singular trim, is triangulated in the chart.

use std::f64::consts::PI;
use std::path::PathBuf;

use rumi_brep::TrimKind;
use rumi_core::tolerance::{IMPORT_BOOLEAN, MESH_OCCT_REL, mesh_area_rel};
use rumi_core::units::{Angle, Length};
use rumi_mesh_surf::{Params, Sizing, mesh};
use rumi_validate::BrepChecks;

/// The area of `tris`, a face's triangles of `m`.
fn area(m: &rumi_mesh::SurfaceMesh, tris: &[[usize; 3]]) -> f64 {
    tris.iter()
        .map(|tri| {
            let [a, b, c] = tri.map(|i| {
                let p = m.nodes[i];
                [p.x.value(), p.y.value(), p.z.value()]
            });
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
        })
        .sum()
}

/// Given the 60-degree apex cone (radius 0 at the origin, 10 tan 60 degrees mm at z = 10 mm, closed by a disc); when
/// meshed sized at 2 mm; then it meshes, and each face's area matches its closed form within the chord's bound.
#[test]
fn a_cones_apex_meshes_in_the_sized_chart() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/cone/apex_wide.step");
    let bytes = std::fs::read(&path).expect("apex_wide.step");
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("apex_wide.step reads");
    assert_eq!(model.solids.len(), 1);
    let b = &model.solids[0].brep;
    let solid = b.solid_ids().next().expect("one solid");
    // The chart is chosen for a sized face whose ring holds a pole, which a `Singular` trim gives (spec E4-05 step 4):
    // without one this face would mesh in (u, v) and the test would not be about the chart.
    let singular = b
        .solid(solid)
        .shells
        .iter()
        .flat_map(|&sh| b.shell(sh).faces.clone())
        .flat_map(|f| b.face(f).loops.clone())
        .flat_map(|l| b.loop_(l).trims.clone())
        .filter(|&t| b.trim(t).kind == TrimKind::Singular)
        .count();
    assert_eq!(singular, 1, "one Singular trim, at the apex");
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(2.0),
            min_angle: Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    let m = mesh(b, solid, &params).expect("the cone meshes, its apex in the chart");
    let (h, r) = (10.0, 10.0 * 60f64.to_radians().tan());
    let mut want = [PI * r * r, PI * r * (r * r + h * h).sqrt()];
    want.sort_by(f64::total_cmp);
    let mut got: Vec<f64> = m.boundary.values().map(|t| area(&m, t)).collect();
    got.sort_by(f64::total_cmp);
    assert_eq!(got.len(), 2, "a lateral face and a disc");
    let rel = MESH_OCCT_REL
        .ratio()
        .value()
        .max(mesh_area_rel(Length::new(r)).ratio().value());
    for (g, w) in got.iter().zip(want) {
        assert!(
            (g - w).abs() <= rel * w,
            "area {g} vs closed form {w} (bound {rel})"
        );
    }
}
