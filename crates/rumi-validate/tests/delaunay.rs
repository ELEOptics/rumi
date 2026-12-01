//! E4-02: `constrained_delaunay` reports every face of two tets that is not a boundary face and is not locally
//! Delaunay.
//!
//! oracle: closed-form integer bipyramid worked by hand: triangle (2,0,0) (-1,2,0) (-1,-2,0) in z = 0 with
//! apexes (0,0,1) and (0,0,-1); the circumsphere of the upper tet has centre (-1/6, 0, -11/6) and contains the
//! lower apex, so the pair is not locally Delaunay and the three tets around the axis are. The Delaunay lemma
//! (Cheng, Dey and Shewchuk 2012, ch. 4) is the check's own oracle.

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};
use rumi_validate::{Check, Site, constrained_delaunay};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn bipyramid() -> Vec<Point3> {
    vec![
        p(2., 0., 0.),
        p(-1., 2., 0.),
        p(-1., -2., 0.),
        p(0., 0., 1.),
        p(0., 0., -1.),
    ]
}

fn mesh_of(tets: &[[usize; 4]], boundary: Vec<[usize; 3]>) -> VolumeMesh {
    let nodes = bipyramid();
    let tets: Vec<[usize; 4]> = tets
        .iter()
        .map(|&[a, b, c, d]| {
            if orient3d(nodes[a], nodes[b], nodes[c], nodes[d]) == Orientation::Negative {
                [a, b, d, c]
            } else {
                [a, b, c, d]
            }
        })
        .collect();
    VolumeMesh {
        regions: vec!["r".to_string(); tets.len()],
        boundary: BTreeMap::from([("w".to_string(), boundary)]),
        nodes,
        tets,
        ..Default::default()
    }
}

#[test]
fn a_non_locally_delaunay_pair_fails() {
    let report = constrained_delaunay(&mesh_of(&[[0, 1, 2, 3], [0, 1, 2, 4]], vec![]));
    assert_eq!(report.ran(), [Check::ConstrainedDelaunay]);
    assert!(!report.is_pass(), "{report}");
    let v = &report.violations()[0];
    assert_eq!(v.check, Check::ConstrainedDelaunay);
    assert_eq!(v.site, Site::Triangle([0, 1, 2]));
}

#[test]
fn the_flipped_triple_passes() {
    let m = mesh_of(&[[3, 4, 0, 1], [3, 4, 1, 2], [3, 4, 2, 0]], vec![]);
    let report = constrained_delaunay(&m);
    assert!(report.is_pass(), "{report}");
}

#[test]
fn the_pair_passes_when_the_shared_face_is_a_boundary_face() {
    let report = constrained_delaunay(&mesh_of(&[[0, 1, 2, 3], [0, 1, 2, 4]], vec![[0, 2, 1]]));
    assert!(report.is_pass(), "{report}");
}
