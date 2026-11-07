//! Plan #1772 O2: `refine` of the bar's `recover`ed mesh stays under the cap, passes `Check::ALL` and
//! `Check::ConstrainedDelaunay`, has no tet above the bound and no edge over 10 mm, and its boundary refines
//! the input's (`surface::boundary_refines`). The cap is 4 times Gmsh 4.15.2's node count on the bar at mesh
//! size 10 mm (90 nodes, spec E4-08 Facts).
//!
//! oracle: property Cheng, Dey and Shewchuk 2012, ch. 8 (radius-edge bound above 2, encroachment) with
//! `rumi-validate`'s checkers; closed-form the bar's angles are all 90 degrees; fixture spec E4-08's Facts
//! (the cap only)
//!
//! Plan #1772 #1780: helper tests of `surface::boundary_refines`.
//! oracle: closed-form a 10 mm square in z = 0 split by hand at the midpoint of one edge

mod surface;

use rumi_core::units::{Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_tet::{Steiner, recover};

use surface::boundary_refines;

/// Gmsh 4.15.2's node count on the bar at 10 mm (90) times 4, spec E4-08 Facts.
const BAR_CAP: usize = 360;

fn bar() -> SurfaceMesh {
    let (_, mut surfaces) = surface::read("bar");
    assert_eq!(surfaces.len(), 1, "the bar is one solid");
    surfaces.remove(0)
}

#[test]
#[ignore = "#1785: `refine` lands there"]
fn bar_refines() {
    let s = bar();
    let r = recover(&s, &[]).expect("the bar recovers");
    assert!(r.mesh.nodes.len() <= BAR_CAP, "the input is over the cap");
    unimplemented!(
        "#1785: refine(&r, DEFAULT_RADIUS_EDGE, Some(10 mm), BAR_CAP), then Check::ALL, \
         Check::ConstrainedDelaunay, the bound, the edge length and boundary_refines"
    );
}

fn pt(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// A 10 mm square in z = 0, two triangles of tag `top`.
fn square() -> SurfaceMesh {
    SurfaceMesh {
        nodes: vec![
            pt(0.0, 0.0, 0.0),
            pt(10.0, 0.0, 0.0),
            pt(10.0, 10.0, 0.0),
            pt(0.0, 10.0, 0.0),
        ],
        boundary: [("top".to_string(), vec![[0, 1, 2], [0, 2, 3]])].into(),
        ..SurfaceMesh::default()
    }
}

/// The square with edge 0-1 split at (5, 0, `z`): node 4, triangles of `top`.
fn split_square(z: f64) -> (Vec<Point3>, surface::Boundary, Vec<Steiner>) {
    let mut nodes = square().nodes;
    let at = pt(5.0, 0.0, z);
    nodes.push(at);
    let boundary = [("top".to_string(), vec![[0, 4, 2], [4, 1, 2], [0, 2, 3]])].into();
    let steiner = vec![Steiner {
        at,
        tag: "top".to_string(),
    }];
    (nodes, boundary, steiner)
}

#[test]
fn the_bars_recovered_boundary_passes_with_no_steiner_point() {
    let s = bar();
    let r = recover(&s, &[]).expect("the bar recovers");
    assert!(r.steiner.is_empty());
    boundary_refines(&s, &r.mesh.nodes, &r.mesh.boundary, &r.steiner);
}

#[test]
fn a_hand_split_square_passes() {
    let (nodes, boundary, steiner) = split_square(0.0);
    boundary_refines(&square(), &nodes, &boundary, &steiner);
}

#[test]
#[should_panic(expected = "not on an input triangle")]
fn a_steiner_point_off_the_plane_fails() {
    let (nodes, boundary, steiner) = split_square(1.0);
    boundary_refines(&square(), &nodes, &boundary, &steiner);
}
