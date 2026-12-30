//! #3526 (plan #3557, O1): the in-house mesher meshes a truncated cone and a countersunk plate that OpenCASCADE
//! wrote.
//!
//! oracle: closed-form the frustum `pi h (R^2 + R r + r^2) / 3` and the countersunk plate
//! `7200 - 36 pi - 316 pi / 3` mm^3 (`fixtures/step/cone/truncated.py`); property every mesh check passes

mod tolerances;

use std::f64::consts::PI;
use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, MESH_CHORD};
use rumi_core::units::Length;
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{Spec, mesh_solids};
use rumi_validate::{BrepChecks, Check, Validate};
use tolerances::axi::CHORD_FACTOR;

/// The volume of the tets of `m`, in mm^3 (each tet's absolute scalar triple product over six).
fn volume_mm3(m: &VolumeMesh) -> f64 {
    m.tets
        .iter()
        .map(|t| {
            let p = t.map(|i| {
                let n = m.nodes[i];
                [n.x.value(), n.y.value(), n.z.value()]
            });
            let d = |a: usize| [0, 1, 2].map(|k| p[a][k] - p[0][k]);
            let (a, b, c) = (d(1), d(2), d(3));
            let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]);
            det.abs() / 6.0
        })
        .sum()
}

/// Given `cone/<stem>.step`; when it is meshed in-house at 3 mm; then every mesh check passes and the volume is
/// within `CHORD_FACTOR * MESH_CHORD * curved_area` of `volume`.
fn meshes_to(stem: &str, volume: f64, curved_area: f64) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/cone")
        .join(format!("{stem}.step"));
    let bytes = std::fs::read(path).expect("the fixture");
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("the fixture reads");
    let spec = Spec {
        max_edge: Length::new(3.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let mesh = mesh_solids(&model, &spec).unwrap_or_else(|e| panic!("{stem}: {e}"));

    let report = mesh.validate();
    assert!(report.is_pass(), "{stem}: {report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{stem}: {check} did not run");
    }
    let got = volume_mm3(&mesh);
    let bound = CHORD_FACTOR * MESH_CHORD.length().value() * curved_area;
    assert!(
        (got - volume).abs() <= bound,
        "{stem}: volume {got}, closed form {volume}, bound {bound}"
    );
}

#[test]
fn a_truncated_cone_meshes_to_its_volume() {
    let volume = PI * 10.0 * (10.0 * 10.0 + 10.0 * 5.0 + 5.0 * 5.0) / 3.0;
    // The lateral face: pi (R + r) times the slant height.
    let curved = PI * (10.0 + 5.0) * f64::hypot(10.0 - 5.0, 10.0);
    meshes_to("frustum", volume, curved);
}

#[test]
fn a_countersunk_plate_meshes_to_its_volume() {
    let volume = 7200.0 - 36.0 * PI - 316.0 * PI / 3.0;
    // The hole's cylinder (radius 3, height 4) and the countersink (radius 3 to 7, height 4).
    let curved = 2.0 * PI * 3.0 * 4.0 + PI * (3.0 + 7.0) * f64::hypot(7.0 - 3.0, 4.0);
    meshes_to("countersunk", volume, curved);
}
