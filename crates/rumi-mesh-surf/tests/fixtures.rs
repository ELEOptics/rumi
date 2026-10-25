//! Plan #1077 O2: `bar.step` meshes watertight, one tag per B-rep face, with its exact area and volume.
//!
//! oracle: closed-form `fixtures/step/bar.geo`: a 10 x 10 x 100 mm box, area 4200 mm², volume 10000 mm³

use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, MASS_OCCT_REL};
use rumi_core::units::Point3;
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::{BrepChecks, Check, Validate};

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[test]
#[ignore = "#1088: the mesher is not implemented yet"]
fn bar_is_watertight_and_exact() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let model = rumi_step::read(&std::fs::read(path).unwrap(), IMPORT_BOOLEAN, BrepChecks).unwrap();
    let brep = &model.solids[0].brep;
    let solid = brep.solid_ids().next().unwrap();
    let params = Params::default();
    let m = mesh(brep, solid, &params).unwrap();

    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    assert_eq!(report.ran(), Check::SURFACE);
    assert_eq!(m.boundary.len(), 6);
    assert_eq!(m.boundary.len(), brep.faces().len());

    let (mut area, mut volume) = (0.0, 0.0);
    for tri in m.boundary.values().flatten() {
        let [a, b, c] = tri.map(|i| xyz(m.nodes[i]));
        area += 0.5 * dot(cross(sub(b, a), sub(c, a)), cross(sub(b, a), sub(c, a))).sqrt();
        volume += dot(a, cross(b, c)) / 6.0;
    }
    let rel = MASS_OCCT_REL.ratio().value();
    assert!((area - 4200.0).abs() <= rel * 4200.0, "area {area}");
    assert!((volume - 10000.0).abs() <= rel * 10000.0, "volume {volume}");
}
