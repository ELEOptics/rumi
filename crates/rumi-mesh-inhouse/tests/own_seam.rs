//! #3560 (plan #3559, O2): the in-house mesher meshes a loft and a swept pipe that OpenCASCADE wrote, each a closed
//! B-spline face with its own seam.
//!
//! oracle: closed-form the loft `1960 pi / 3` and the pipe `40 pi (sqrt 2 + asinh 1)` mm^3
//! (`fixtures/step/closed/closed.py`); property every mesh check passes

mod tolerances;

use std::f64::consts::{PI, SQRT_2};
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

/// Given `closed/<stem>.step`; when it is meshed in-house at 3 mm, linear; then every mesh check passes and the
/// volume is within `CHORD_FACTOR * MESH_CHORD * curved_area` of `volume`.
fn meshes_to(stem: &str, volume: f64, curved_area: f64) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/closed")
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
fn an_off_axis_loft_meshes_to_its_volume() {
    // pi (R + r) times the longest ruling, sqrt(10^2 + 8^2): a bound on the curved face's area.
    let curved = PI * (10.0 + 6.0) * 164.0_f64.sqrt();
    meshes_to("loft", 1960.0 * PI / 3.0, curved);
}

#[test]
fn a_swept_pipe_meshes_to_its_volume() {
    let length = 10.0 * (SQRT_2 + 1.0_f64.asinh());
    // Pappus: the tube's perimeter times the spine's length.
    meshes_to("pipe", 4.0 * PI * length, 2.0 * PI * 2.0 * length);
}
