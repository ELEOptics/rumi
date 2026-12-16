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

/// #3318: a nearly flat tet's dihedrals are near 0 and 180 degrees, not all 180. Given nist ftc_09's tet 42889 as
/// the in-house mesher made it at 3.79 mm: four nodes of a 0.036 x 0.57 mm rectangle (y = 0.7112 and 1.28016 mm,
/// two (x, z) pairs), coplanar to an ulp but not exactly, so `orient3d` is not zero and the orientation check keeps
/// it; when the mesh is validated and inspected; then its four rectangle sides fold their two faces onto each other
/// (the 0-10 degree bin) and its two diagonals open theirs flat (the 170-180 degree bin), so its minimum dihedral is
/// under R6's bar, in the report and in the tet's own quality.
///
/// oracle: closed form. A tet's dihedral at an edge is the interior angle between its two faces there (E4-09's
/// R6, "every minimum dihedral above 15 degrees"); for four coplanar corners of a convex quadrilateral the two
/// triangles on a side of it lie on the same side of that edge (angle 0) and the two on a diagonal on opposite
/// sides (angle 180). The bins are 10 degrees wide (`DIHEDRAL_BINS`), so no tolerance is needed.
#[test]
fn a_flat_tet_has_dihedrals_near_0_and_180() {
    let flat = mesh_of([
        [85.51180425914444, 1.2801600000000017, -107.70646197316678],
        [85.47532384288341, 0.7112000000000012, -107.42647764684034],
        [85.47532384288341, 1.2801599999999986, -107.42647764684035],
        [85.51180425914444, 0.7112000000000012, -107.70646197316677],
    ]);
    let report = flat.validate();
    let hist = report.dihedral_histogram();
    println!("{report}\n{hist:?}");
    assert_eq!(hist[0], 4, "the four sides: {hist:?}");
    assert_eq!(hist[17], 2, "the two diagonals: {hist:?}");
    assert!(
        report.min_dihedral().unwrap().radians() < rumi_core::tolerance::R6_MIN_DIHEDRAL.radians(),
        "{hist:?}"
    );
    let inspection = rumi_validate::inspect(&flat);
    let tet = inspection.tets()[0];
    assert!(
        tet.min_dihedral.radians() < rumi_core::tolerance::R6_MIN_DIHEDRAL.radians(),
        "{tet:?}"
    );
}

/// #3318: the closed-form flat tet. Given the unit square's corners in order around it, (0,0,0), (1,0,0), (1,1,0),
/// (0,1,0), taken as a tet; when its dihedrals are measured; then the four sides' are exactly 0 and the two
/// diagonals' exactly 180 degrees: so the rule does not rest on one part's tet. The orientation check refuses this tet
/// (`orient3d` is exactly zero); the measure is asked of it all the same.
///
/// oracle: closed form. The faces' normals are exactly (0, 0, +1) or (0, 0, -1), so each angle is the `acos` of exactly
/// 1 or -1: 0 at a side, where both faces lie on one side of the edge, and pi at a diagonal, where they lie on opposite
/// sides.
#[test]
fn the_unit_square_as_a_tet_has_dihedrals_0_and_180() {
    let square = mesh_of([[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]]);
    let report = square.validate();
    let hist = report.dihedral_histogram();
    println!("{report}\n{hist:?}");
    assert_eq!(hist[0], 4, "the four sides: {hist:?}");
    assert_eq!(hist[17], 2, "the two diagonals: {hist:?}");
    assert_eq!(report.min_dihedral().unwrap().radians(), 0.0);
    assert_eq!(
        report.max_dihedral().unwrap().radians(),
        std::f64::consts::PI
    );
}
