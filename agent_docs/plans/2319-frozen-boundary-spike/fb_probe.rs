//! Plan #2319 scratch probe, run only in the `git archive` copy `run.sh` makes (never built by the workspace).
//!
//! `surfaces_print` (item #2321): per input (`hex`, `barrel`, `lens1`, `cooke1`), Gmsh's surface (read from
//! `$T/rumi-fb-gmsh/<input>.msh` through `read_msh`, every boundary triangle oriented outward from its one tet by
//! `orient3d`, the nodes compacted to the surface's, one shell, genus by Euler's formula) beside `rumi-mesh-surf`'s
//! surface of the same solid as `refines_at_one_mm` reads it (the hex prism: `refinement.rs`'s 20 triangles). Each row
//! checks `Check::SURFACE` and runs `recover`; prints nodes, triangles, smallest triangle angle, shortest and longest
//! boundary edge, `recover`'s flips and Steiner points, the triangles that differ from the input's per tag, the nodes
//! moved, the smallest angle after `recover` and the input-derived exception's node count (a copy of `refine.rs`'s
//! `input_exception`, which is private); Gmsh's row also Gmsh's node count on the solid, the cap (4 times it) and the
//! minimum dihedral of Gmsh's own volume mesh.
//!
//! oracle: reference Gmsh 4.15.2 via the subprocess (surface, node counts, volume mesh); property `rumi-validate`
//! `Check::SURFACE`; fixture spec E4-08 Facts (8672, 1963, 1332 nodes)

mod surface;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rumi_core::Length;
use rumi_core::Point3;
use rumi_core::tolerance::{MESH_ANGLE, PLANAR_SNAP};
use rumi_mesh::{SurfaceMesh, VolumeMesh, read_msh};
use rumi_mesh_tet::{Recovered, recover};
use rumi_predicates::{Orientation, orient3d};
use rumi_validate::{Check, Validate};

use surface::rename_opt;

type V3 = [f64; 3];

fn pt(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn xyz(p: &Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// The prism of `refinement.rs` (copied): height 10 mm over a six-corner counterclockwise `outline`, faces `top`,
/// `bottom` and `side`, 20 triangles.
fn prism(outline: &[(f64, f64); 6]) -> SurfaceMesh {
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

fn hex_prism() -> SurfaceMesh {
    prism(&[
        (10.0, 0.0),
        (5.0, 8.75),
        (-5.0, 8.75),
        (-10.0, 0.0),
        (-5.0, -8.75),
        (5.0, -8.75),
    ])
}

fn gmsh_dir() -> String {
    let t = std::env::var("T")
        .or_else(|_| std::env::var("TMPDIR"))
        .unwrap_or_else(|_| "/tmp".into());
    format!("{}/rumi-fb-gmsh", t.trim_end_matches('/'))
}

/// Gmsh's boundary as a `SurfaceMesh` (one shell, genus by Euler's formula), the nodes compacted to the surface's in
/// ascending order of the volume mesh's, every triangle wound outward by `orient3d` against its one tet; and Gmsh's
/// own volume mesh. Panics on a triangle with no tet or two.
fn gmsh_surface(input: &str) -> (SurfaceMesh, VolumeMesh) {
    let path = format!("{}/{input}.msh", gmsh_dir());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let vm = read_msh(&text).unwrap_or_else(|e| panic!("{input}: {e}"));
    // Each sorted triple to the opposite corners of the tets that have it.
    let mut opposite: HashMap<[usize; 3], Vec<usize>> = HashMap::new();
    for t in &vm.tets {
        for k in 0..4 {
            let mut f: Vec<usize> = (0..4).filter(|&j| j != k).map(|j| t[j]).collect();
            f.sort_unstable();
            opposite.entry([f[0], f[1], f[2]]).or_default().push(t[k]);
        }
    }
    let mut used = BTreeSet::new();
    for tris in vm.boundary.values() {
        for t in tris {
            used.extend(t);
        }
    }
    let index: HashMap<usize, usize> = used.iter().enumerate().map(|(i, &v)| (v, i)).collect();
    let nodes: Vec<Point3> = used.iter().map(|&v| vm.nodes[v]).collect();
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for (tag, tris) in &vm.boundary {
        for &[a, b, c] in tris {
            let mut key = [a, b, c];
            key.sort_unstable();
            let d = match opposite.get(&key).map(Vec::as_slice) {
                Some(&[d]) => d,
                other => panic!("{input}: triangle {key:?} has tets {other:?}, not one"),
            };
            // Outward: the tet's fourth corner lies on the negative side of (a, b, c).
            let tri = match orient3d(vm.nodes[a], vm.nodes[b], vm.nodes[c], vm.nodes[d]) {
                Orientation::Negative => [a, b, c],
                Orientation::Positive => [a, c, b],
                Orientation::Zero => panic!("{input}: triangle {key:?} is coplanar with its tet"),
            };
            boundary
                .entry(tag.clone())
                .or_default()
                .push(tri.map(|v| index[&v]));
        }
    }
    let tags: Vec<String> = boundary.keys().cloned().collect();
    let mut s = SurfaceMesh {
        nodes,
        boundary,
        shells: vec![tags],
        genus: vec![0],
    };
    let (components, chi) = components_and_euler(&s);
    assert_eq!(components, 1, "{input}: {components} shells, not one");
    assert_eq!(chi % 2, 0, "{input}: odd Euler characteristic {chi}");
    s.genus = vec![u32::try_from(1 - chi / 2).expect("genus")];
    (s, vm)
}

/// The connected components of the triangles (through shared nodes) and V - E + F.
fn components_and_euler(s: &SurfaceMesh) -> (usize, i64) {
    let mut parent: Vec<usize> = (0..s.nodes.len()).collect();
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    let mut edges = HashSet::new();
    let mut faces = 0_i64;
    for t in s.boundary.values().flatten() {
        faces += 1;
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            edges.insert([t[i].min(t[j]), t[i].max(t[j])]);
            let (a, b) = (find(&mut parent, t[i]), find(&mut parent, t[j]));
            parent[a] = b;
        }
    }
    let roots: HashSet<usize> = (0..s.nodes.len()).map(|v| find(&mut parent, v)).collect();
    (roots.len(), s.nodes.len() as i64 - edges.len() as i64 + faces)
}

/// The smallest triangle angle (degrees) and the shortest and longest edge over `boundary`.
fn shape(nodes: &[Point3], boundary: &BTreeMap<String, Vec<[usize; 3]>>) -> (f64, f64, f64) {
    let (mut angle, mut lo, mut hi) = (f64::INFINITY, f64::INFINITY, 0.0_f64);
    for t in boundary.values().flatten() {
        let p = t.map(|v| xyz(&nodes[v]));
        for k in 0..3 {
            let (a, b, c) = (p[k], p[(k + 1) % 3], p[(k + 2) % 3]);
            let (u, w) = (sub(b, a), sub(c, a));
            let cos = (dot(u, w) / (norm(u) * norm(w))).clamp(-1.0, 1.0);
            angle = angle.min(cos.acos().to_degrees());
            lo = lo.min(norm(u));
            hi = hi.max(norm(u));
        }
    }
    (angle, lo, hi)
}

/// Whether the vectors `u` and `w` form an angle below 90 degrees (copied from `refine.rs`).
fn acute(u: V3, w: V3) -> bool {
    dot(u, w) > PLANAR_SNAP.length().value() * norm(u).max(norm(w))
}

/// The nodes of the input-derived exception (spec E4-08): a copy of `refine.rs`'s `input_exception`, nodes only.
fn exception_nodes(r: &Recovered) -> usize {
    let p: Vec<V3> = r.mesh.nodes.iter().map(xyz).collect();
    let mut at_edge: BTreeMap<[usize; 2], Vec<(usize, [usize; 3])>> = BTreeMap::new();
    for (i, patch) in r.patches.iter().enumerate() {
        for &t in &patch.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                at_edge
                    .entry([a.min(b), a.max(b)])
                    .or_default()
                    .push((i, t));
            }
        }
    }
    let mut nodes = HashSet::new();
    let mut leaving: BTreeMap<usize, Vec<V3>> = BTreeMap::new();
    for (e, inc) in &at_edge {
        let outline = inc
            .iter()
            .any(|&(i, _)| inc.iter().filter(|&&(j, _)| j == i).count() == 1);
        if !outline {
            continue;
        }
        let [pa, pb] = e.map(|v| p[v]);
        let normal = |t: [usize; 3]| cross(sub(p[t[1]], p[t[0]]), sub(p[t[2]], p[t[0]]));
        let feature = inc.len() != 2 || r.patches[inc[0].0].tag != r.patches[inc[1].0].tag || {
            let (n1, n2) = (normal(inc[0].1), normal(inc[1].1));
            (dot(n1, n2) / (norm(n1) * norm(n2))).clamp(-1., 1.).acos() > MESH_ANGLE.radians()
        };
        if !feature {
            continue;
        }
        leaving.entry(e[0]).or_default().push(sub(pb, pa));
        leaving.entry(e[1]).or_default().push(sub(pa, pb));
        if inc.len() == 2 {
            let ax = sub(pb, pa);
            let inward = |t: [usize; 3]| {
                let c = t.iter().copied().find(|v| !e.contains(v)).expect("a third vertex");
                let d = sub(p[c], pa);
                let k = dot(d, ax) / dot(ax, ax);
                [0, 1, 2].map(|i| d[i] - ax[i] * k)
            };
            if acute(inward(inc[0].1), inward(inc[1].1)) {
                nodes.extend(*e);
            }
        }
    }
    for (v, vs) in leaving {
        if vs
            .iter()
            .enumerate()
            .any(|(i, &u)| vs[i + 1..].iter().any(|&w| acute(u, w)))
        {
            nodes.insert(v);
        }
    }
    nodes.len()
}

/// One row: the surface `s`, its checks and `recover`'s changes. `Err` is what failed (printed, then asserted last).
fn row(label: &str, s: &SurfaceMesh, protected: &[&str]) -> Result<String, String> {
    let triangles: usize = s.boundary.values().map(Vec::len).sum();
    let (angle, lo, hi) = shape(&s.nodes, &s.boundary);
    let report = s.validate();
    if !report.is_pass() {
        return Err(format!("{label}: Check::SURFACE fails: {report}"));
    }
    for check in Check::SURFACE {
        if !report.ran().contains(&check) {
            return Err(format!("{label}: {check} did not run"));
        }
    }
    let r = recover(s, protected).map_err(|e| format!("{label}: recover refuses: {e}"))?;
    let key = |tag: &String, t: &[usize; 3]| {
        let mut k = *t;
        k.sort_unstable();
        (tag.clone(), k)
    };
    let after: HashSet<(String, [usize; 3])> = r
        .mesh
        .boundary
        .iter()
        .flat_map(|(tag, ts)| ts.iter().map(move |t| key(tag, t)))
        .collect();
    let differs = s
        .boundary
        .iter()
        .flat_map(|(tag, ts)| ts.iter().map(move |t| key(tag, t)))
        .filter(|k| !after.contains(k))
        .count();
    let moved = s
        .nodes
        .iter()
        .zip(&r.mesh.nodes)
        .filter(|(a, b)| xyz(a) != xyz(b))
        .count();
    let (angle_after, _, _) = shape(&r.mesh.nodes, &r.mesh.boundary);
    Ok(format!(
        "{label}: nodes {}, triangles {triangles}, min angle {angle:.1}\u{b0}, edges {lo:.2} to {hi:.2} mm, recover flips {} steiner {}, differs {differs} triangles, moved {moved} nodes, min angle after {angle_after:.1}\u{b0}, exception nodes {}",
        s.nodes.len(),
        r.flips.len(),
        r.steiner.len(),
        exception_nodes(&r),
    ))
}

fn protected(s: &SurfaceMesh) -> Vec<&str> {
    s.boundary
        .keys()
        .map(String::as_str)
        .filter(|t| t.starts_with("opt:"))
        .collect()
}

/// Spec E4-08 Facts: Gmsh 4.15.2's node count on the solid alone at 1 mm.
const FACTS: [(&str, usize); 3] = [("barrel", 8672), ("lens1", 1963), ("cooke1", 1332)];

// oracle: reference Gmsh 4.15.2 via the subprocess; property `rumi-validate` `Check::SURFACE`; fixture spec E4-08 Facts
#[test]
fn surfaces_print() {
    let (triplet_model, mut triplet) = surface::read("triplet");
    rename_opt("triplet", &triplet_model, &mut triplet);
    let cooke_stem = "Cooke Triplet Barrel Demo";
    let (cooke_model, mut cooke) = surface::read(cooke_stem);
    rename_opt(cooke_stem, &cooke_model, &mut cooke);
    let mut surf = vec![
        ("hex", hex_prism()),
        ("barrel", triplet.remove(0)),
        ("lens1", triplet.remove(0)),
        ("cooke1", cooke.remove(0)),
    ];
    assert_eq!(surf[0].1.boundary.values().map(Vec::len).sum::<usize>(), 20);
    let mut failures = Vec::new();
    for (input, rs) in surf.drain(..) {
        let (gs, vm) = gmsh_surface(input);
        let solid_nodes = vm.nodes.len();
        if let Some(&(_, want)) = FACTS.iter().find(|(n, _)| *n == input) {
            assert_eq!(solid_nodes, want, "{input}: Gmsh's node count (spec E4-08 Facts)");
        }
        let dihedral = vm
            .validate()
            .min_dihedral()
            .map_or("n/a".to_string(), |d| format!("{:.1}\u{b0}", d.radians().to_degrees()));
        match row(&format!("{input} / gmsh"), &gs, &[]) {
            Ok(line) => println!(
                "{line}; Gmsh solid nodes {solid_nodes}, cap {}, min dihedral {dihedral}",
                4 * solid_nodes
            ),
            Err(e) => {
                println!("{e}");
                failures.push(e);
            }
        }
        let p = protected(&rs);
        match row(&format!("{input} / rumi-mesh-surf"), &rs, &p) {
            Ok(line) => println!("{line}"),
            Err(e) => {
                println!("{e}");
                failures.push(e);
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
