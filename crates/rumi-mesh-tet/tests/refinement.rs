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

use std::collections::BTreeMap;

use rumi_core::units::{Length, Point3};
use rumi_mesh::{SurfaceMesh, write_vtk};
use rumi_mesh_tet::{DEFAULT_RADIUS_EDGE, Steiner, recover, refine};
use rumi_validate::{Check, Validate, constrained_delaunay};

use surface::boundary_refines;

/// Gmsh 4.15.2's node count on the bar at 10 mm (90) times 4, spec E4-08 Facts.
const BAR_CAP: usize = 360;

fn bar() -> SurfaceMesh {
    let (_, mut surfaces) = surface::read("bar");
    assert_eq!(surfaces.len(), 1, "the bar is one solid");
    surfaces.remove(0)
}

/// The circumradius over the shortest edge of the tet `p`, by Crelle's formula (the circumradius from the three
/// products of opposite edge lengths and the volume): it shares no code with `refine`.
fn radius_edge(p: [Point3; 4]) -> f64 {
    let at = |q: Point3| [q.x.value(), q.y.value(), q.z.value()];
    let q = p.map(at);
    let d = |i: usize, j: usize| {
        let v = [0, 1, 2].map(|k| q[i][k] - q[j][k]);
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    };
    let (a, b, c) = (d(0, 1) * d(2, 3), d(0, 2) * d(1, 3), d(0, 3) * d(1, 2));
    let u = [0, 1, 2].map(|k| q[1][k] - q[0][k]);
    let v = [0, 1, 2].map(|k| q[2][k] - q[0][k]);
    let w = [0, 1, 2].map(|k| q[3][k] - q[0][k]);
    let det = u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
        + u[2] * (v[0] * w[1] - v[1] * w[0]);
    let volume = det.abs() / 6.0;
    let radius = ((a + b + c) * (a + b - c) * (a - b + c) * (-a + b + c)).sqrt() / (24.0 * volume);
    let shortest = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
        .iter()
        .map(|&(i, j)| d(i, j))
        .fold(f64::INFINITY, f64::min);
    radius / shortest
}

fn longest_edge(nodes: &[Point3], t: &[usize; 4]) -> f64 {
    let at = |i: usize| {
        let q = nodes[i];
        [q.x.value(), q.y.value(), q.z.value()]
    };
    let mut longest = 0.0_f64;
    for (i, &a) in t.iter().enumerate() {
        for &b in &t[i + 1..] {
            let (p, q) = (at(a), at(b));
            let l = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
            longest = longest.max(l);
        }
    }
    longest
}

fn above(mesh: &rumi_mesh::VolumeMesh, bound: f64) -> usize {
    mesh.tets
        .iter()
        .filter(|t| radius_edge(t.map(|i| mesh.nodes[i])) > bound)
        .count()
}

#[test]
fn bar_refines() {
    let s = bar();
    let r = recover(&s, &[]).expect("the bar recovers");
    assert!(r.mesh.nodes.len() <= BAR_CAP, "the input is over the cap");
    let bound = DEFAULT_RADIUS_EDGE.value().value();
    let max_edge = 10.0;
    let before = (r.mesh.nodes.len(), above(&r.mesh, bound));
    let refined = refine(
        &r,
        DEFAULT_RADIUS_EDGE,
        Some(Length::new(max_edge)),
        BAR_CAP,
    )
    .expect("the bar refines under the cap");
    let m = &refined.mesh;
    assert!(m.nodes.len() <= BAR_CAP, "{} nodes", m.nodes.len());
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }
    let report = constrained_delaunay(m);
    assert!(report.is_pass(), "{report}");
    assert_eq!(above(m, bound), 0, "tets above the bound");
    let longest = m
        .tets
        .iter()
        .map(|t| longest_edge(&m.nodes, t))
        .fold(0.0_f64, f64::max);
    assert!(longest <= max_edge, "longest edge {longest} mm");
    boundary_refines(&s, &m.nodes, &m.boundary, &refined.steiner);
    assert!(refined.exception.is_empty(), "the bar has no acute angle");
    let mut per_tag: BTreeMap<&str, usize> = BTreeMap::new();
    for st in &refined.steiner {
        *per_tag.entry(st.tag.as_str()).or_default() += 1;
    }
    let tags: Vec<String> = per_tag.iter().map(|(t, k)| format!("{t}: {k}")).collect();
    println!(
        "bar: nodes {} -> {} (cap {BAR_CAP}), tets above {bound} {} -> 0, steiner {}, max edge {longest} mm",
        before.0,
        m.nodes.len(),
        before.1,
        tags.join(", ")
    );
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/refine");
    std::fs::create_dir_all(dir).expect("target/refine");
    std::fs::write(format!("{dir}/bar.vtk"), write_vtk(m, None, None)).expect("bar.vtk");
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

/// An L-shaped prism: a 20 x 20 mm L (arms 10 mm wide) extruded 10 mm in z. Its reflex edge is the concave dihedral
/// the walls of a non-convex solid make; faces are tagged `top`, `bottom` and `side`.
fn l_prism() -> SurfaceMesh {
    let outline = [
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 10.0),
        (10.0, 10.0),
        (10.0, 20.0),
        (0.0, 20.0),
    ];
    let n = outline.len();
    let mut nodes: Vec<Point3> = outline.iter().map(|&(x, y)| pt(x, y, 0.0)).collect();
    nodes.extend(outline.iter().map(|&(x, y)| pt(x, y, 10.0)));
    // The fan from corner 0 covers the L (corner 0 sees every other corner).
    let fan = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]];
    let top: Vec<[usize; 3]> = fan.iter().map(|t| t.map(|i| i + n)).collect();
    let bottom: Vec<[usize; 3]> = fan.iter().map(|&[a, b, c]| [a, c, b]).collect();
    let mut side = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        side.push([i, j, j + n]);
        side.push([i, j + n, i + n]);
    }
    SurfaceMesh {
        nodes,
        boundary: [
            ("top".to_string(), top),
            ("bottom".to_string(), bottom),
            ("side".to_string(), side),
        ]
        .into(),
        shells: vec![vec![
            "top".to_string(),
            "bottom".to_string(),
            "side".to_string(),
        ]],
        genus: vec![0],
    }
}

#[test]
fn l_prism_refines() {
    let s = l_prism();
    let r = recover(&s, &[]).expect("the L prism recovers");
    let bound = DEFAULT_RADIUS_EDGE.value().value();
    let max_edge = 6.0;
    let refined = refine(&r, DEFAULT_RADIUS_EDGE, Some(Length::new(max_edge)), 2000)
        .expect("the L prism refines");
    let m = &refined.mesh;
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }
    let report = constrained_delaunay(m);
    assert!(report.is_pass(), "{report}");
    assert_eq!(above(m, bound), 0, "tets above the bound");
    let longest = m
        .tets
        .iter()
        .map(|t| longest_edge(&m.nodes, t))
        .fold(0.0_f64, f64::max);
    assert!(longest <= max_edge, "longest edge {longest} mm");
    boundary_refines(&s, &m.nodes, &m.boundary, &refined.steiner);
}

/// A hexagonal prism, height 10 mm, whose vertices are dyadic: (+-10, 0) and (+-5, +-8.75), so every midpoint of a
/// side face's diagonal or a hexagon edge is exact in `f64` and lies on its face plane. Faces are tagged `top`,
/// `bottom` and `side`.
fn hex_prism() -> SurfaceMesh {
    let outline = [
        (10.0, 0.0),
        (5.0, 8.75),
        (-5.0, 8.75),
        (-10.0, 0.0),
        (-5.0, -8.75),
        (5.0, -8.75),
    ];
    let n = outline.len();
    let mut nodes: Vec<Point3> = outline.iter().map(|&(x, y)| pt(x, y, 0.0)).collect();
    nodes.extend(outline.iter().map(|&(x, y)| pt(x, y, 10.0)));
    let fan = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]];
    let top: Vec<[usize; 3]> = fan.iter().map(|t| t.map(|i| i + n)).collect();
    let bottom: Vec<[usize; 3]> = fan.iter().map(|&[a, b, c]| [a, c, b]).collect();
    let mut side = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        side.push([i, j, j + n]);
        side.push([i, j + n, i + n]);
    }
    SurfaceMesh {
        nodes,
        boundary: [
            ("top".to_string(), top),
            ("bottom".to_string(), bottom),
            ("side".to_string(), side),
        ]
        .into(),
        shells: vec![vec![
            "top".to_string(),
            "bottom".to_string(),
            "side".to_string(),
        ]],
        genus: vec![0],
    }
}

// oracle: property Cheng, Dey and Shewchuk 2012, ch. 8 with `rumi-validate`'s checkers; closed-form the side faces
// are rectangles, so each of their triangles is right at a corner and its circumcentre is the midpoint of its diagonal
#[test]
#[ignore = "#1878: ends in NodeCap at 2000 (blocked on-wall splits loop); waits for the restoring step and #1851"]
fn hex_prism_refines() {
    let s = hex_prism();
    let r = recover(&s, &[]).expect("the hex prism recovers");
    let refined = refine(&r, DEFAULT_RADIUS_EDGE, Some(Length::new(5.0)), 2000)
        .expect("the hex prism refines");
    let m = &refined.mesh;
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }
    let report = constrained_delaunay(m);
    assert!(report.is_pass(), "{report}");
    boundary_refines(&s, &m.nodes, &m.boundary, &refined.steiner);
}
