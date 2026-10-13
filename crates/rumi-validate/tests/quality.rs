//! O3 of plan #252: the report gives the dihedral-angle histogram and the minimum and maximum dihedral.
//!
//! oracle: closed-form dihedral angles of the regular tetrahedron (arccos(1/3) = 70.5288 deg) and the
//! trirectangular corner tetrahedron (three 90 deg, three arccos(1/sqrt(3)) = 54.7356 deg); property: six
//! dihedrals per tet.

mod tolerances;

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_validate::Validate;
use tolerances::ANGLE_RAD;

fn mesh_of(points: [[f64; 3]; 4]) -> VolumeMesh {
    VolumeMesh {
        nodes: points
            .iter()
            .map(|p| Point3 {
                x: Length::new(p[0]),
                y: Length::new(p[1]),
                z: Length::new(p[2]),
            })
            .collect(),
        tets: vec![[0, 1, 2, 3]],
        regions: vec!["gmsh:1".to_string()],
        // The tet's four faces under one tag, each wound outward for a positive tet (ADR-0021).
        boundary: BTreeMap::from([(
            "gmsh:1".to_string(),
            vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        )]),
        ..Default::default()
    }
}

#[test]
fn dihedrals_of_regular_and_corner_tets() {
    // Regular: alternate corners of the cube [-1, 1]^3, ordered so that orient3d is Positive.
    let regular = mesh_of([[1., 1., 1.], [-1., -1., 1.], [-1., 1., -1.], [1., -1., -1.]]);
    let report = regular.validate();
    assert!(report.violations().is_empty(), "regular: {report}");
    let regular_angle = (1.0_f64 / 3.0).acos();
    let hist = report.dihedral_histogram();
    assert_eq!(
        hist.len(),
        rumi_validate::DIHEDRAL_BINS,
        "regular: {hist:?}"
    );
    assert_eq!(hist[7], 6, "70.5 deg is in the 70-80 bin: {hist:?}");
    let (min, max) = (
        report.min_dihedral().unwrap(),
        report.max_dihedral().unwrap(),
    );
    assert!(
        (min.radians() - regular_angle).abs() <= ANGLE_RAD,
        "min {min:?}"
    );
    assert!(
        (max.radians() - regular_angle).abs() <= ANGLE_RAD,
        "max {max:?}"
    );

    // Corner tet: three right dihedrals at the corner, three arccos(1/sqrt(3)) opposite.
    let corner = mesh_of([[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]);
    let report = corner.validate();
    assert!(report.violations().is_empty(), "corner: {report}");
    let hist = report.dihedral_histogram();
    assert_eq!(hist.iter().sum::<usize>(), 6, "corner: {hist:?}");
    assert_eq!(hist[5], 3, "54.7 deg is in the 50-60 bin: {hist:?}");
    let (min, max) = (
        report.min_dihedral().unwrap(),
        report.max_dihedral().unwrap(),
    );
    let min_expected = (1.0_f64 / 3.0_f64.sqrt()).acos();
    assert!(
        (min.radians() - min_expected).abs() <= ANGLE_RAD,
        "min {min:?}"
    );
    assert!(
        (max.radians() - std::f64::consts::FRAC_PI_2).abs() <= ANGLE_RAD,
        "max {max:?}"
    );
}
