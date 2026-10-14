//! O3 of plan #572: `inspect` gives per-tet dihedrals and aspect ratio, the worst tets, the dihedral
//! histogram and the validate report.
//!
//! oracle: closed-form regular tet (six dihedrals arccos(1/3), aspect 1) and right-corner tet (three 90 deg,
//! three arccos(1/sqrt(3)), aspect sqrt(3) - 1 from V = 1/6, r_in = 1/(3 + sqrt 3), R = sqrt(3)/2); property: worst-first ordering by aspect ratio, ties by tet index.

mod tolerances;

use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_validate::inspect;
use tolerances::{ANGLE_RAD, ASPECT_REL};

fn pt(p: [f64; 3]) -> Point3 {
    Point3 {
        x: Length::new(p[0]),
        y: Length::new(p[1]),
        z: Length::new(p[2]),
    }
}

fn mesh_of(tets: &[[[f64; 3]; 4]]) -> VolumeMesh {
    VolumeMesh {
        nodes: tets.iter().flatten().copied().map(pt).collect(),
        tets: (0..tets.len())
            .map(|k| [4 * k, 4 * k + 1, 4 * k + 2, 4 * k + 3])
            .collect(),
        regions: vec!["gmsh:1".to_string(); tets.len()],
        ..Default::default()
    }
}

/// The corner tet with its apex at height `h`, shifted by `shift` along x so tets do not coincide.
fn flat(h: f64, shift: f64) -> [[f64; 3]; 4] {
    [
        [shift, 0., 0.],
        [shift + 1., 0., 0.],
        [shift, 1., 0.],
        [shift, 0., h],
    ]
}

#[test]
#[ignore = "#583: O3 is unskipped by the inspect tool item"]
fn known_tets() {
    // Regular: alternate corners of the cube [-1, 1]^3, ordered so that orient3d is Positive.
    let regular = mesh_of(&[[[1., 1., 1.], [-1., -1., 1.], [-1., 1., -1.], [1., -1., -1.]]]);
    let got = inspect(&regular);
    let angle = (1.0_f64 / 3.0).acos();
    let q = &got.tets()[0];
    assert_eq!(q.tet, 0);
    assert!(
        (q.min_dihedral.radians() - angle).abs() <= ANGLE_RAD,
        "{q:?}"
    );
    assert!(
        (q.max_dihedral.radians() - angle).abs() <= ANGLE_RAD,
        "{q:?}"
    );
    assert!((q.aspect_ratio.value() - 1.0).abs() <= ASPECT_REL, "{q:?}");
    assert_eq!(got.histogram()[7], 6, "{:?}", got.histogram());
    assert!(got.report().ran().len() > 1, "{}", got.report());

    // Right corner: three 90 deg, three arccos(1/sqrt(3)).
    let corner = mesh_of(&[[[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]]);
    let mut corner = corner;
    // The tet's four faces under one tag, each wound outward for a positive tet (ADR-0021).
    corner.boundary.insert(
        "gmsh:1".to_string(),
        vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
    );
    let got = inspect(&corner);
    let q = &got.tets()[0];
    let low = (1.0_f64 / 3.0_f64.sqrt()).acos();
    assert!((q.min_dihedral.radians() - low).abs() <= ANGLE_RAD, "{q:?}");
    assert!(
        (q.max_dihedral.radians() - std::f64::consts::FRAC_PI_2).abs() <= ANGLE_RAD,
        "{q:?}"
    );
    // Aspect: V = 1/6, sum A = (3 + sqrt 3)/2, r_in = 1/(3 + sqrt 3), R = sqrt 3 / 2, so 3 r_in / R = sqrt 3 - 1.
    assert!(
        (q.aspect_ratio.value() - (3.0_f64.sqrt() - 1.0)).abs() <= ASPECT_REL,
        "{q:?}"
    );
    assert_eq!(got.histogram()[9], 3);
    assert_eq!(got.histogram()[5], 3);
    assert!(got.report().violations().is_empty(), "{}", got.report());
    assert!(got.to_string().contains("tet 0"), "{got}");
}

#[test]
fn worst_first() {
    // Flatter tets have a lower aspect ratio. Twelve tets, tet k with height 0.01 (12 - k): worst is tet 11.
    let tets: Vec<_> = (0..12)
        .map(|k| flat(0.01 * (12 - k) as f64, 3.0 * k as f64))
        .collect();
    let got = inspect(&mesh_of(&tets));
    assert_eq!(got.tets().len(), 12);
    let order: Vec<usize> = got.worst().iter().map(|q| q.tet).collect();
    assert_eq!(order, (2..12).rev().collect::<Vec<_>>());

    // Identical tets tie: lower index first.
    let tied = inspect(&mesh_of(&[flat(0.5, 0.), flat(0.5, 3.), flat(0.5, 6.)]));
    let order: Vec<usize> = tied.worst().iter().map(|q| q.tet).collect();
    assert_eq!(order, [0, 1, 2]);
}

#[test]
fn index_failure_computes_no_tets() {
    let mut mesh = mesh_of(&[flat(1.0, 0.)]);
    mesh.tets = vec![[0, 1, 2, 9]];
    let got = inspect(&mesh);
    assert!(got.tets().is_empty());
    assert!(got.worst().is_empty());
    assert!(!got.report().is_pass());
}
