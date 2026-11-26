//! Plan #1772 O2: `refine` of the bar's `recover`ed mesh stays under the cap, passes `Check::ALL` and
//! `Check::ConstrainedDelaunay`, has no tet above the bound and no edge over 10 mm, and its boundary refines
//! the input's (`surface::boundary_refines`). The cap is 4 times Gmsh 4.15.2's node count on the bar at mesh
//! size 10 mm (90 nodes, spec E4-08 Facts).
//!
//! oracle: property Cheng, Dey and Shewchuk 2012, ch. 8 (radius-edge bound above 2, encroachment) with
//! `rumi-validate`'s checkers; closed-form the bar's angles are all 90 degrees; fixture spec E4-08's Facts
//! (the cap only)
//!
//! Plan #1772 O3: as O2 on each `triplet.step` and Cooke solid (every `opt:` tag renamed and protected, as plan #1310's
//! O3), at a maximum edge length of 1 mm and a cap of the larger of 4 times Gmsh 4.15.2's node count on that solid
//! alone and 2 times `recover`'s node count (spec E4-08 Facts). No tet is above the bound outside
//! `Refined.exception`. Prints per solid the nodes, tets above the bound, exception share, Steiner points per tag,
//! minimum dihedral and seconds, and writes `target/refine/<solid>.vtk`.
//!
//! oracle: property as O2; fixture spec E4-08's Facts (Gmsh 4.15.2 node counts, the cap only)
//!
//! Plan #1772 #1780: helper tests of `surface::boundary_refines`.
//! oracle: closed-form a 10 mm square in z = 0 split by hand at the midpoint of one edge

mod surface;

use std::collections::BTreeMap;
use std::time::Instant;

use rumi_core::units::{Length, Point3};
use rumi_mesh::{SurfaceMesh, write_vtk};
use rumi_mesh_tet::{DEFAULT_RADIUS_EDGE, Steiner, TetError, recover, refine};
use rumi_validate::{Check, Validate, constrained_delaunay};

use surface::{boundary_refines, rename_opt};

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
    prism(&outline)
}

/// The prism of height 10 mm over a six-corner counterclockwise `outline` that corner 0 sees entirely, faces tagged
/// `top`, `bottom` and `side`.
fn prism(outline: &[(f64, f64); 6]) -> SurfaceMesh {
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
    prism(&outline)
}

// oracle: property Cheng, Dey and Shewchuk 2012, ch. 8 with `rumi-validate`'s checkers; closed-form the side faces
// are rectangles, so each of their triangles is right at a corner and its circumcentre is the midpoint of its diagonal
#[test]
#[ignore = "#1878: ends in NodeCap 2001 after the restoring step (#1787) and #1851 (study #2220, CR #2229; E4-15)"]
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

// oracle: property Cheng, Dey and Shewchuk 2012, ch. 8 with `rumi-validate`'s checkers; the vertices are not dyadic
// (radius 10 mm at multiples of 60 degrees by `cos` and `sin`), so the split points are off their face planes by
// rounding, as on a lens
#[test]
#[ignore = "#1878: ends in InvalidSurface (bad interior tet [2, 8, 9, 13] left) after the restoring step (#1787) and #1851 (study #2104, #2220; CR #2229; E4-15)"]
fn sincos_hex_prism_refines() {
    let outline: [(f64, f64); 6] = std::array::from_fn(|k| {
        let a = k as f64 * std::f64::consts::FRAC_PI_3;
        (10.0 * a.cos(), 10.0 * a.sin())
    });
    let s = prism(&outline);
    let r = recover(&s, &[]).expect("the sin/cos hex prism recovers");
    let refined = refine(&r, DEFAULT_RADIUS_EDGE, Some(Length::new(5.0)), 2000)
        .expect("the sin/cos hex prism refines");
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

/// Per solid of `stem`, in the model's order: its name for the output, Gmsh 4.15.2's node count on it alone at
/// 1 mm (spec E4-08 Facts), and `recover`'s node count (plan #1772 Baseline), which checks the order.
type Solids = [(&'static str, usize, usize)];

const TRIPLET: &Solids = &[
    ("triplet_barrel", 8672, 1504),
    ("triplet_lens1", 1963, 4585),
    ("triplet_lens2", 544, 2321),
    ("triplet_lens3", 1130, 3640),
];

const COOKE: &Solids = &[
    ("cooke_lens1", 1332, 822),
    ("cooke_lens3", 968, 629),
    ("cooke_image_plane", 2948, 256),
    ("cooke_lens2", 4990, 383),
    ("cooke_barrel", 6623, 1326),
];

/// Refines each solid of `stem` at 1 mm and checks it as `bar_refines` does, with the exception left out of the
/// bound.
fn refines_at_one_mm(stem: &str, solids: &Solids) {
    let (model, mut surfaces) = surface::read(stem);
    rename_opt(stem, &model, &mut surfaces);
    assert_eq!(surfaces.len(), solids.len(), "{stem}: solid count");
    let bound = DEFAULT_RADIUS_EDGE.value().value();
    let max_edge = 1.0;
    for (s, &(name, gmsh, recovered)) in surfaces.iter().zip(solids) {
        let protected: Vec<&str> = s
            .boundary
            .keys()
            .map(String::as_str)
            .filter(|t| t.starts_with("opt:"))
            .collect();
        let r = recover(s, &protected).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(r.mesh.nodes.len(), recovered, "{name}: solid order");
        let cap = (4 * gmsh).max(2 * recovered);
        // The surface `recover` left (its flips and Steiner points applied): what `refine` refines.
        let input = SurfaceMesh {
            nodes: r.mesh.nodes.clone(),
            boundary: r.mesh.boundary.clone(),
            ..SurfaceMesh::default()
        };
        let before = above(&r.mesh, bound);
        let start = Instant::now();
        let refined = refine(&r, DEFAULT_RADIUS_EDGE, Some(Length::new(max_edge)), cap)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let seconds = start.elapsed().as_secs_f64();
        let m = &refined.mesh;
        assert!(m.nodes.len() <= cap, "{name}: {} nodes", m.nodes.len());
        let report = m.validate();
        assert!(report.is_pass(), "{name}: {report}");
        for check in Check::ALL {
            assert!(report.ran().contains(&check), "{name}: {check} did not run");
        }
        let cd = constrained_delaunay(m);
        assert!(cd.is_pass(), "{name}: {cd}");
        let covered: std::collections::BTreeSet<usize> =
            refined.exception.iter().copied().collect();
        let outside = |t: usize| !covered.contains(&t);
        let after = m
            .tets
            .iter()
            .enumerate()
            .filter(|&(i, t)| outside(i) && radius_edge(t.map(|v| m.nodes[v])) > bound)
            .count();
        assert_eq!(
            after, 0,
            "{name}: tets above the bound outside the exception"
        );
        let longest = m
            .tets
            .iter()
            .enumerate()
            .filter(|&(i, _)| outside(i))
            .map(|(_, t)| longest_edge(&m.nodes, t))
            .fold(0.0_f64, f64::max);
        assert!(longest <= max_edge, "{name}: longest edge {longest} mm");
        boundary_refines(&input, &m.nodes, &m.boundary, &refined.steiner);
        let mut per_tag: BTreeMap<&str, usize> = BTreeMap::new();
        for st in &refined.steiner {
            *per_tag.entry(st.tag.as_str()).or_default() += 1;
        }
        let tags: Vec<String> = per_tag.iter().map(|(t, k)| format!("{t}: {k}")).collect();
        let dihedral = report
            .min_dihedral()
            .map_or(f64::NAN, |d| d.radians().to_degrees());
        println!(
            "{name}: nodes {} (cap {cap}), tets above {bound} {before} -> {after}, exception {} ({:.1}%), steiner {}, min dihedral {dihedral:.1}\u{b0}, {seconds:.1} s",
            m.nodes.len(),
            covered.len(),
            100.0 * covered.len() as f64 / m.tets.len() as f64,
            tags.join(", ")
        );
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/refine");
        std::fs::create_dir_all(dir).expect("target/refine");
        std::fs::write(format!("{dir}/{name}.vtk"), write_vtk(m, None, None)).expect("vtk");
    }
}

// oracle: property Cheng, Dey and Shewchuk 2012, ch. 8 with `rumi-validate`'s checkers; fixture spec E4-08's Facts
// (Gmsh 4.15.2 node counts, the cap only)
#[test]
#[ignore = "#2233: kill row AB / R6 fired (CR #2229): Cooke Lens 1 ends in NodeCap and triplet_barrel runs past Gmsh's node count at 900 s"]
fn fixture_solids_refine() {
    refines_at_one_mm("triplet", TRIPLET);
    refines_at_one_mm("Cooke Triplet Barrel Demo", COOKE);
}

// oracle: property Cheng, Dey and Shewchuk 2012, ch. 4 (the Delaunay lemma) with `rumi-validate`'s
// `constrained_delaunay`; fixture Cooke Lens 1's `recover` leaves 6 interior faces that are not locally Delaunay
// (plan #1772 CR #1950; 9, then 12, before ADR-0046 and ADR-0048 changed the fixture mesh). Measured on each: all three
// corners are boundary nodes; one edge is a `brep:0` surface edge (two `brep:0` triangles), one an `opt:0` surface
// edge (two `opt:0` triangles), the third is interior. Each is a chord across the rim where the `brep:0` and `opt:0`
// patches meet, not a near-planar wall quad (their normals sit 10 to 80 degrees from the neighbours'). `refine`
// restores before it splits anything, so a cap at the input's node count stops it at the first split: it ends in
// `NodeCap` when the restoring step left no face (Cooke Lens 1's refinement itself is #2233's, in `fixture_solids_refine`), in `NotDelaunay`
// when it left some.
#[test]
fn cooke_lens_1_is_restored() {
    let stem = "Cooke Triplet Barrel Demo";
    let (model, mut surfaces) = surface::read(stem);
    rename_opt(stem, &model, &mut surfaces);
    let s = &surfaces[0];
    let protected: Vec<&str> = s
        .boundary
        .keys()
        .map(String::as_str)
        .filter(|t| t.starts_with("opt:"))
        .collect();
    let r = recover(s, &protected).expect("Cooke Lens 1 recovers");
    assert_eq!(r.mesh.nodes.len(), 822, "solid order");
    let faces = constrained_delaunay(&r.mesh).violations().len();
    assert_eq!(faces, 6, "the faces recover leaves");
    let result = refine(
        &r,
        DEFAULT_RADIUS_EDGE,
        Some(Length::new(1.0)),
        r.mesh.nodes.len(),
    );
    assert!(
        matches!(result, Err(TetError::NodeCap { .. })),
        "{:?}",
        result.map(|r| r.mesh.nodes.len())
    );
}
