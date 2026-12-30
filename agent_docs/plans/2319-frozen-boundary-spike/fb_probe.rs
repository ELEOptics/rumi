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
//! `frozen` (item #2322): one input (`$FB_INPUT`) from Gmsh's surface through `recover` and `refine_frozen` (the patched
//! copy's second entry), under a watcher thread that records the node count at 450 s and at 900 s of the call and then
//! prints the record so far and exits the process. The record (one line, also written to
//! `$T/rumi-fb-out/<input>-frozen.txt`) follows the plan file's O2: end state, nodes beside Gmsh's and the cap,
//! `restore`'s flips, the triangles of the driver's boundary that differ from Gmsh's, the exception by cause and place,
//! the worst radius-edge ratio inside it (Crelle's formula), `rumi-validate`'s verdict, the minimum dihedral beside
//! Gmsh's, the longest boundary edge, the boundary check and `meets go`. A failed boundary check fails the test (a
//! defect of the patch, never a result).
//!
//! Item #2336 (rule 7): after `refine_frozen`, `improve_frozen` (the patch's interior-only pass) runs under the same
//! watcher, and the record describes the improved mesh. It adds, before and after improvement: the minimum dihedral
//! outside the exception and the exception's own, the tets under 15 degrees outside it, both split into tets with all
//! four vertices on the boundary and tets with an interior vertex (the Gmsh paper's split), Gmsh's radius-ratio quality
//! gamma (min and mean, Geuzaine and Remacle 2009 section 4.1), the size conformance against the constant size field
//! (the efficiency index tau and the share of edges within 1/sqrt 2 < l < sqrt 2), and `constrained_delaunay`; and the
//! operations by kind. Go (the user, 2026-11-21): ended `Ok` under the cap, exception at most 5%, `validate` with every
//! `Check::ALL`, the boundary unchanged, and every tet outside the exception with all dihedrals at least 15 degrees.
//!
//! oracle: reference Gmsh 4.15.2 via the subprocess (surface, node counts, volume mesh); property `rumi-validate`
//! `Check::SURFACE`, `Check::ALL`, `constrained_delaunay`; closed-form Crelle's formula (radius-edge); property the
//! boundary equals the one the driver received; fixture spec E4-08 Facts (8672, 1963, 1332 nodes)

mod surface;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rumi_core::{Length, Ratio};
use rumi_core::Point3;
use rumi_core::tolerance::{MESH_ANGLE, PLANAR_SNAP};
use rumi_mesh::vtk::write_vtk_cells;
use rumi_mesh::{SurfaceMesh, VolumeMesh, read_msh};
use rumi_mesh_tet::{DEFAULT_RADIUS_EDGE, NODES, PATCH_AREAS, Recovered, improve_frozen, recover, refine, refine_frozen};
use rumi_predicates::{Orientation, orient3d};
use rumi_validate::{Check, Dihedral, Validate, constrained_delaunay};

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

/// `$T/<sub>` (`run.sh` exports `T`), else `$TMPDIR/<sub>`, else `/tmp/<sub>`.
fn scratch_dir(sub: &str) -> String {
    let t = std::env::var("T")
        .or_else(|_| std::env::var("TMPDIR"))
        .unwrap_or_else(|_| "/tmp".into());
    format!("{}/{sub}", t.trim_end_matches('/'))
}

fn gmsh_dir() -> String {
    scratch_dir("rumi-fb-gmsh")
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
        let gmsh_min = dihedral(vm.validate().min_dihedral());
        match row(&format!("{input} / gmsh"), &gs, &[]) {
            Ok(line) => println!(
                "{line}; Gmsh solid nodes {solid_nodes}, cap {}, min dihedral {gmsh_min}",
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

/// Gmsh's `Mesh.MeshSizeMax` per input, which is also `refine`'s `max_edge` (the plan's Inputs table).
const SIZES: [(&str, f64); 4] = [("hex", 5.0), ("barrel", 1.0), ("lens1", 1.0), ("cooke1", 1.0)];

fn out_dir() -> String {
    scratch_dir("rumi-fb-out")
}

fn machine() -> String {
    std::process::Command::new("uname")
        .arg("-n")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "unknown".into())
}

/// Print `line` and write it to `$T/rumi-fb-out/<input>-<driver>.txt` (`frozen` or `split`).
fn emit_as(input: &str, driver: &str, line: &str) {
    println!("{line}");
    let dir = out_dir();
    std::fs::create_dir_all(&dir).expect("out dir");
    std::fs::write(format!("{dir}/{input}-{driver}.txt"), format!("{line}\n")).expect("record file");
}

fn emit(input: &str, line: &str) {
    emit_as(input, "frozen", line);
}

/// The circumradius over the shortest edge of the tet `q`, by Crelle's formula (as `refinement.rs` has it): it shares
/// no code with `refine`.
fn radius_edge(q: [V3; 4]) -> f64 {
    let d = |i: usize, j: usize| norm(sub(q[i], q[j]));
    let (a, b, c) = (d(0, 1) * d(2, 3), d(0, 2) * d(1, 3), d(0, 3) * d(1, 2));
    let det = dot(sub(q[1], q[0]), cross(sub(q[2], q[0]), sub(q[3], q[0])));
    let volume = det.abs() / 6.0;
    let radius = ((a + b + c) * (a + b - c) * (a - b + c) * (-a + b + c)).sqrt() / (24.0 * volume);
    let shortest = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
        .iter()
        .map(|&(i, j)| d(i, j))
        .fold(f64::INFINITY, f64::min);
    radius / shortest
}

/// The smallest dihedral (degrees) of the tet `i` of `mesh`, from its face normals.
fn tet_dihedral(mesh: &VolumeMesh, i: usize) -> f64 {
    let p = mesh.tets[i].map(|v| xyz(&mesh.nodes[v]));
    // Outward normal of the face opposite corner k.
    let n: Vec<V3> = (0..4)
        .map(|k| {
            let f: Vec<V3> = (0..4).filter(|&j| j != k).map(|j| p[j]).collect();
            let mut v = cross(sub(f[1], f[0]), sub(f[2], f[0]));
            if dot(v, sub(p[k], f[0])) > 0.0 {
                v = [-v[0], -v[1], -v[2]];
            }
            let l = norm(v);
            [v[0] / l, v[1] / l, v[2] / l]
        })
        .collect();
    let mut best = f64::INFINITY;
    for a in 0..4 {
        for b in a + 1..4 {
            let d = (std::f64::consts::PI - dot(n[a], n[b]).clamp(-1.0, 1.0).acos()).to_degrees();
            best = best.min(d);
        }
    }
    best
}

/// Gmsh's radius-ratio quality of a tet (Geuzaine and Remacle 2009, section 4.1): 6 sqrt 6 V over the sum of the face
/// areas times the longest edge; 1 for the regular tet, 0 for a sliver.
fn gamma(q: [V3; 4]) -> f64 {
    let volume = dot(sub(q[1], q[0]), cross(sub(q[2], q[0]), sub(q[3], q[0]))).abs() / 6.0;
    let area = |a: usize, b: usize, c: usize| 0.5 * norm(cross(sub(q[b], q[a]), sub(q[c], q[a])));
    let faces = area(1, 2, 3) + area(0, 2, 3) + area(0, 1, 3) + area(0, 1, 2);
    let longest = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
        .iter()
        .map(|&(i, j)| norm(sub(q[i], q[j])))
        .fold(0.0, f64::max);
    6.0 * 6.0_f64.sqrt() * volume / (faces * longest)
}

/// The minimum dihedral and the count under 15 degrees of one class of tets.
#[derive(Default)]
struct Part {
    n: usize,
    min: Option<f64>,
    under: usize,
}

impl Part {
    fn add(&mut self, d: f64) {
        self.n += 1;
        self.min = Some(self.min.map_or(d, |m| m.min(d)));
        if d < 15.0 {
            self.under += 1;
        }
    }

    fn text(&self) -> String {
        format!(
            "{} tets: min {}, {} under 15\u{b0}",
            self.n,
            dihedral_text(self.min),
            self.under
        )
    }
}

/// The quality of one mesh, outside and inside the exception, by the measures of the issue.
struct Quality {
    all_boundary: Part,
    interior: Part,
    exception_min: Option<f64>,
    gamma_min: f64,
    gamma_mean: f64,
    tau: f64,
    near: f64,
    cd: bool,
}

impl Quality {
    fn outside_min(&self) -> Option<f64> {
        match (self.all_boundary.min, self.interior.min) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn outside_under(&self) -> usize {
        self.all_boundary.under + self.interior.under
    }

    fn text(&self) -> String {
        format!(
            "min dihedral outside the exception {} (exception's own {}), {} tets under 15\u{b0} outside it (all four vertices on the boundary: {}; with an interior vertex: {}), gamma min {:.3} mean {:.3}, tau {:.3}, edges with 1/sqrt2 < l < sqrt2 {:.1}%, CD {}",
            dihedral_text(self.outside_min()),
            dihedral_text(self.exception_min),
            self.outside_under(),
            self.all_boundary.text(),
            self.interior.text(),
            self.gamma_min,
            self.gamma_mean,
            self.tau,
            100.0 * self.near,
            if self.cd { "pass" } else { "FAIL" },
        )
    }
}

/// `mesh`'s quality, the tets of `exception` apart; `size` is the constant size field (`max_edge`).
fn quality(mesh: &VolumeMesh, exception: &HashSet<usize>, size: f64) -> Quality {
    let bnodes: HashSet<usize> = mesh.boundary.values().flatten().flatten().copied().collect();
    let mut q = Quality {
        all_boundary: Part::default(),
        interior: Part::default(),
        exception_min: None,
        gamma_min: f64::INFINITY,
        gamma_mean: 0.0,
        tau: 0.0,
        near: 0.0,
        cd: constrained_delaunay(mesh).is_pass(),
    };
    let mut edges: BTreeSet<[usize; 2]> = BTreeSet::new();
    for (i, t) in mesh.tets.iter().enumerate() {
        let d = tet_dihedral(mesh, i);
        if exception.contains(&i) {
            q.exception_min = Some(q.exception_min.map_or(d, |m| m.min(d)));
        } else if t.iter().all(|v| bnodes.contains(v)) {
            q.all_boundary.add(d);
        } else {
            q.interior.add(d);
        }
        let g = gamma(t.map(|v| xyz(&mesh.nodes[v])));
        q.gamma_min = q.gamma_min.min(g);
        q.gamma_mean += g / mesh.tets.len() as f64;
        for a in 0..4 {
            for b in a + 1..4 {
                edges.insert([t[a].min(t[b]), t[a].max(t[b])]);
            }
        }
    }
    // Size conformance (section 4.1, eq. 2): l_e is the edge over the size field; delta = l - 1 below 1, 1/l - 1 above.
    let (mut sum, mut near) = (0.0, 0_usize);
    for &[a, b] in &edges {
        let l = norm(sub(xyz(&mesh.nodes[a]), xyz(&mesh.nodes[b]))) / size;
        sum += if l < 1.0 { l - 1.0 } else { 1.0 / l - 1.0 };
        if l > 1.0 / 2.0_f64.sqrt() && l < 2.0_f64.sqrt() {
            near += 1;
        }
    }
    q.tau = (sum / edges.len() as f64).exp();
    q.near = near as f64 / edges.len() as f64;
    q
}

fn sorted_tris(ts: &[[usize; 3]]) -> BTreeSet<[usize; 3]> {
    ts.iter()
        .map(|t| {
            let mut k = *t;
            k.sort_unstable();
            k
        })
        .collect()
}

/// A minimum dihedral in degrees as `12.3°` (or `n/a`).
fn dihedral_text(d: Option<f64>) -> String {
    d.map_or("n/a".to_string(), |d| format!("{d:.1}\u{b0}"))
}

/// A report's minimum dihedral as `12.3°` (or `n/a`).
fn dihedral(d: Option<Dihedral>) -> String {
    d.map_or("n/a".to_string(), |d| format!("{:.1}\u{b0}", d.radians().to_degrees()))
}

/// The watcher thread of one run: records the node count at 450 s and at 900 s of the call (`t0`) and at 900 s prints
/// the record so far (`killed ... (slow|hung)`, then `extra()`, then `does not meet go`) and exits the process. Returns
/// the counts and the flag the caller sets to `true` once the driver has returned. The watcher holds the flag's lock from
/// its check of it to its exit, so a run that returns at 900 s cannot be written up as killed.
#[allow(clippy::type_complexity)]
fn watch(
    input: &str,
    driver: &'static str,
    host: &str,
    gmsh_nodes: usize,
    cap: usize,
    t0: Instant,
    extra: fn() -> String,
) -> (Arc<Mutex<[Option<usize>; 2]>>, Arc<Mutex<bool>>) {
    let seen: Arc<Mutex<[Option<usize>; 2]>> = Arc::new(Mutex::new([None, None]));
    let done = Arc::new(Mutex::new(false));
    let (seen2, done2, input, host) = (seen.clone(), done.clone(), input.to_string(), host.to_string());
    std::thread::spawn(move || {
        for (k, at) in [450_u64, 900].into_iter().enumerate() {
            if let Some(rest) = Duration::from_secs(at).checked_sub(t0.elapsed()) {
                std::thread::sleep(rest);
            }
            let finished = done2.lock().expect("done");
            if *finished {
                return;
            }
            seen2.lock().expect("seen")[k] = Some(NODES.load(Ordering::Relaxed));
            if k == 0 {
                continue;
            }
            let [a, b] = *seen2.lock().expect("seen");
            let (a, b) = (a.unwrap_or(0), b.unwrap_or(0));
            let kind = if b > a { "slow" } else { "hung" };
            let gp = format!("Gmsh {gmsh_nodes}, {:.2}x, cap {cap}", b as f64 / gmsh_nodes as f64);
            let extra = extra();
            emit_as(
                &input,
                driver,
                &format!("{input} / {driver}: {host}, killed at 900 s ({kind}), nodes {b} (450 s {a}, 900 s {b}; {gp}){extra}; does not meet go"),
            );
            std::process::exit(0); // still holding `finished`
        }
    });
    (seen, done)
}

// oracle: reference Gmsh 4.15.2 via the subprocess; property `rumi-validate` `Check::ALL`, `constrained_delaunay`;
// closed-form Crelle's formula; property the boundary equals the one the driver received
#[test]
fn frozen() {
    let input = std::env::var("FB_INPUT").expect("FB_INPUT: hex, barrel, lens1 or cooke1");
    let size = SIZES.iter().find(|(n, _)| *n == input).expect("a known input").1;
    let (gs, vm) = gmsh_surface(&input);
    let gmsh_nodes = vm.nodes.len();
    let cap = 4 * gmsh_nodes;
    let host = machine();
    let gmsh_part = |n: usize| format!("Gmsh {gmsh_nodes}, {:.2}x, cap {cap}", n as f64 / gmsh_nodes as f64);
    let recovered = match recover(&gs, &[]) {
        Ok(r) => r,
        Err(e) => {
            emit(&input, &format!("{input} / frozen: {host}, recover refuses: {e}; does not meet go"));
            return;
        }
    };

    let t0 = Instant::now();
    let (seen, done) = watch(&input, "frozen", &host, gmsh_nodes, cap, t0, String::new);
    // Rule 7 (item #2336) runs inside the same 900 s: the watcher covers the refinement and the improvement.
    let result = refine_frozen(&recovered, DEFAULT_RADIUS_EDGE, Some(Length::new(size)), cap).map(|fz| {
        let t1 = Instant::now();
        let before = quality(&fz.refined.mesh, &fz.refined.exception.iter().copied().collect(), size);
        let imp = improve_frozen(&fz, cap);
        (fz, before, imp, t1.elapsed().as_secs_f64())
    });
    let secs = t0.elapsed().as_secs_f64();
    *done.lock().expect("done") = true;
    let [n450, n900] = *seen.lock().expect("seen");
    let at = |n: Option<usize>| n.map_or("-".to_string(), |n| n.to_string());

    let (fz, before, imp, improve_secs) = match result {
        Ok(r) => r,
        Err(e) => {
            let dbg = format!("{e:?}");
            let name = dbg.split([' ', '{', '(']).next().unwrap_or("error");
            let n = NODES.load(Ordering::Relaxed);
            emit(
                &input,
                &format!(
                    "{input} / frozen: {host}, {secs:.1} s, {name} ({e}), nodes {n} last published (450 s {}, 900 s {}; {}); does not meet go",
                    at(n450),
                    at(n900),
                    gmsh_part(n)
                ),
            );
            return;
        }
    };
    let mesh = &imp.refined.mesh;
    let exception = &imp.refined.exception;
    let nodes = mesh.nodes.len();
    // Boundary check: the result's triangles equal the driver's, tag by tag, and no Steiner point; the boundary nodes
    // are where the driver left them, and the faces that have one tet are the boundary's triangles, no other.
    let mut tet_faces: HashMap<[usize; 3], usize> = HashMap::new();
    for t in &mesh.tets {
        for k in 0..4 {
            let f: Vec<usize> = (0..4).filter(|&j| j != k).map(|j| t[j]).collect();
            let mut f = [f[0], f[1], f[2]];
            f.sort_unstable();
            *tet_faces.entry(f).or_default() += 1;
        }
    }
    let one_tet: BTreeSet<[usize; 3]> = tet_faces.iter().filter(|&(_, &n)| n == 1).map(|(f, _)| *f).collect();
    let driver_nodes = &fz.refined.mesh.nodes;
    let boundary_kept = fz.refined.steiner.is_empty()
        && imp.refined.steiner.is_empty()
        && mesh.boundary == fz.refined.mesh.boundary
        && one_tet == sorted_tris(&mesh.boundary.values().flatten().copied().collect::<Vec<_>>())
        && mesh.boundary.values().flatten().flatten().all(|&v| xyz(&mesh.nodes[v]) == xyz(&driver_nodes[v]));
    let same_boundary = boundary_kept
        && fz.received.keys().eq(mesh.boundary.keys())
        && fz
            .received
            .iter()
            .all(|(tag, ts)| sorted_tris(ts) == sorted_tris(&mesh.boundary[tag]) && ts.len() == mesh.boundary[tag].len());
    // Gmsh's triangles that the driver's boundary lacks, tag by tag.
    let differs: usize = gs
        .boundary
        .iter()
        .map(|(tag, ts)| {
            let have = fz.received.get(tag).map(|r| sorted_tris(r)).unwrap_or_default();
            sorted_tris(ts).difference(&have).count()
        })
        .sum();
    let (angle, _, _) = shape(&mesh.nodes, &fz.received);
    let (_, _, longest) = shape(&mesh.nodes, &mesh.boundary);

    // The exception by cause and by place.
    let bound = DEFAULT_RADIUS_EDGE.value().value();
    let bfaces = sorted_tris(&mesh.boundary.values().flatten().copied().collect::<Vec<_>>());
    let bnodes: HashSet<usize> = bfaces.iter().flatten().copied().collect();
    let bedges: HashSet<[usize; 2]> = bfaces
        .iter()
        .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[0], t[2]]])
        .collect();
    let (mut rad, mut size_only, mut fine) = (0, 0, 0);
    let (mut face, mut node, mut neither) = (0, 0, 0);
    let mut worst = 0.0_f64;
    for &i in exception {
        let t = mesh.tets[i];
        let rho = radius_edge(t.map(|v| xyz(&mesh.nodes[v])));
        worst = worst.max(rho);
        let interior_long = (0..4)
            .flat_map(|a| (a + 1..4).map(move |b| (a, b)))
            .filter(|&(a, b)| !bedges.contains(&[t[a].min(t[b]), t[a].max(t[b])]))
            .any(|(a, b)| norm(sub(xyz(&mesh.nodes[t[a]]), xyz(&mesh.nodes[t[b]]))) > size);
        if rho > bound {
            rad += 1;
        } else if interior_long {
            size_only += 1;
        } else {
            fine += 1;
        }
        let has_face = (0..4).any(|k| {
            let mut f: Vec<usize> = (0..4).filter(|&j| j != k).map(|j| t[j]).collect();
            f.sort_unstable();
            bfaces.contains(&[f[0], f[1], f[2]])
        });
        if has_face {
            face += 1;
        } else if t.iter().any(|v| bnodes.contains(v)) {
            node += 1;
        } else {
            neither += 1;
        }
    }
    // Rule v2 records size, it does not threshold it: interior edges (no edge of a boundary triangle) over `max_edge` and
    // over the longest boundary edge.
    let mut interior: BTreeSet<[usize; 2]> = BTreeSet::new();
    for t in &mesh.tets {
        for a in 0..4 {
            for b in a + 1..4 {
                let e = [t[a].min(t[b]), t[a].max(t[b])];
                if !bedges.contains(&e) {
                    interior.insert(e);
                }
            }
        }
    }
    let mut lens: Vec<f64> = interior
        .iter()
        .map(|&[a, b]| norm(sub(xyz(&mesh.nodes[a]), xyz(&mesh.nodes[b]))))
        .collect();
    lens.sort_by(f64::total_cmp);
    let stats = |over: f64| match lens.len() {
        0 => "n/a".to_string(),
        n => format!(
            "max {:.2}x, median {:.2}x, p95 {:.2}x",
            lens[n - 1] / over,
            lens[n / 2] / over,
            lens[((n - 1) as f64 * 0.95).ceil() as usize] / over
        ),
    };
    let size_part = format!(
        "interior edges over max_edge {size} mm: {}; over longest boundary edge {longest:.2} mm: {}",
        stats(size),
        stats(longest)
    );
    let refused: HashSet<[usize; 4]> = fz.refused.iter().copied().collect();
    let coincident: HashSet<[usize; 4]> = fz.coincident.iter().copied().collect();
    let key = |t: [usize; 4]| {
        let mut k = t;
        k.sort_unstable();
        k
    };
    let n_coincident = exception.iter().filter(|&&i| coincident.contains(&key(mesh.tets[i]))).count();
    let n_refused = exception.iter().filter(|&&i| refused.contains(&key(mesh.tets[i]))).count() - n_coincident;
    let n_input = exception.len() - n_refused - n_coincident;
    let tets = mesh.tets.len();
    let exc = exception.len();
    let share = 100.0 * exc as f64 / tets as f64;
    let rounds = imp.ops.rounds;
    let capped = if imp.ops.capped { ", node cap reached" } else { "" };
    let fine_part = if fine > 0 { format!(", {fine} not bad") } else { String::new() };

    let report = mesh.validate();
    let validate = report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c));
    let after = quality(mesh, &exception.iter().copied().collect(), size);
    let gmsh_min = dihedral(vm.validate().min_dihedral());
    let own = dihedral(report.min_dihedral());
    // Go (the user, 2026-11-21): the end state is `Ok` (here), the exception at most 5%, `validate` with every
    // `Check::ALL`, the boundary unchanged, and every tet outside the exception with all dihedrals at least 15 degrees.
    // `constrained_delaunay` is recorded (before and after improvement), not required.
    let dihedral_ok = after.outside_min().is_some_and(|d| d >= 15.0);
    let meets = same_boundary && share <= 5.0 && validate && dihedral_ok;
    let verdict = if meets {
        "meets go".to_string()
    } else {
        let mut why = Vec::new();
        if !(share <= 5.0) {
            why.push(format!("exception {share:.2}% > 5%"));
        }
        if !validate {
            why.push("validate FAIL".to_string());
        }
        if !dihedral_ok {
            why.push(format!(
                "min dihedral outside the exception {} < 15\u{b0}",
                dihedral_text(after.outside_min())
            ));
        }
        if !same_boundary {
            why.push("boundary differs".to_string());
        }
        format!("does not meet go: {}", why.join(", "))
    };
    let line = format!(
        "{input} / frozen: {host}, {secs:.1} s, Ok, nodes {nodes} (450 s {}, 900 s {}; {}), restore flips {}, boundary differs {differs} triangles, min angle {angle:.1}\u{b0}, exception {exc} of {tets} tets ({share:.1}%: {rad} radius-edge, {size_only} size only{fine_part}; {face} boundary face, {node} boundary node, {neither} neither), worst rho {worst:.1}, exception by driver ({n_input} input-derived, {n_refused} refused, {n_coincident} coincident), interior points inserted {} (refinement) + {} (improvement), {size_part}, validate {}, min dihedral {own} (Gmsh {gmsh_min}), longest boundary edge {longest:.1} mm, boundary = driver's: {}; before improvement: {}; after improvement ({improve_secs:.1} s, {rounds} rounds{capped}): {}; operations: smoothed {} vertices, {} 2-3 flips, {} edge removals (3 tets {}, 4 {}, 5 {}, 6 {}, 7 {}), {} points inserted; {}",
        at(n450),
        at(n900),
        gmsh_part(nodes),
        fz.restore_flips,
        fz.inserted,
        imp.ops.inserted,
        if validate { "pass" } else { "FAIL" },
        if same_boundary { "yes" } else { "NO" },
        before.text(),
        after.text(),
        imp.ops.smooth,
        imp.ops.flip23,
        imp.ops.removal.iter().sum::<usize>(),
        imp.ops.removal[0],
        imp.ops.removal[1],
        imp.ops.removal[2],
        imp.ops.removal[3],
        imp.ops.removal[4],
        imp.ops.inserted,
        verdict,
    );
    emit(&input, &line);
    let in_exception: HashSet<usize> = exception.iter().copied().collect();
    let flags: Vec<Ratio> = (0..tets)
        .map(|i| Ratio::new(if in_exception.contains(&i) { 1.0 } else { 0.0 }))
        .collect();
    std::fs::write(format!("{}/{input}-frozen.vtk", out_dir()), write_vtk_cells(mesh, &[("exception", &flags)])).expect("vtk");
    assert!(same_boundary, "{input}: the boundary is not the driver's (a defect of the patch)");
}

/// The smallest dihedral (degrees) over the tets of `mesh` that are not in `skip`; `None` when there are none.
fn min_dihedral_outside(mesh: &VolumeMesh, skip: &HashSet<usize>) -> Option<f64> {
    (0..mesh.tets.len())
        .filter(|i| !skip.contains(i))
        .map(|i| tet_dihedral(mesh, i))
        .reduce(f64::min)
}

/// Per tag, the patch area (mm^2) of `boundary` over `nodes`.
fn areas(nodes: &[Point3], boundary: &BTreeMap<String, Vec<[usize; 3]>>) -> BTreeMap<String, f64> {
    boundary
        .iter()
        .map(|(tag, ts)| {
            let a = ts
                .iter()
                .map(|t| {
                    let p = t.map(|v| xyz(&nodes[v]));
                    0.5 * norm(cross(sub(p[1], p[0]), sub(p[2], p[0])))
                })
                .sum();
            (tag.clone(), a)
        })
        .collect()
}

/// The input's areas, set by `split` before the call, for the watcher's kill record.
static INPUT_AREAS: Mutex<Vec<(String, f64)>> = Mutex::new(Vec::new());

/// `, patch area gmsh:3 1.043x, others 1.000x` from `now` (tag, area) against the input's: tags off by more than 1e-6
/// by name, the rest by their range.
fn area_part(now: &[(String, f64)]) -> String {
    if now.is_empty() {
        return ", patch area -".to_string();
    }
    let input = INPUT_AREAS.lock().expect("input areas");
    let (mut off, mut lo, mut hi) = (Vec::new(), f64::INFINITY, f64::NEG_INFINITY);
    for (tag, a) in now {
        let r = a / input.iter().find(|(t, _)| t == tag).map_or(f64::NAN, |(_, a0)| *a0);
        if (r - 1.0).abs() > 1e-6 || r.is_nan() {
            off.push(format!("{tag} {r:.3}x"));
        } else {
            lo = lo.min(r);
            hi = hi.max(r);
        }
    }
    let others = if lo > hi { String::new() } else if hi - lo < 5e-4 { format!("others {lo:.3}x") } else { format!("others {lo:.3}x to {hi:.3}x") };
    let mut parts = off;
    if !others.is_empty() {
        parts.push(others);
    }
    format!(", patch area {}", parts.join(", "))
}

fn published_areas() -> String {
    area_part(&PATCH_AREAS.lock().expect("areas").clone())
}

// oracle: reference Gmsh 4.15.2 via the subprocess; property `rumi-validate` `Check::ALL`, `constrained_delaunay`;
// property each tag's patch area equals its input's (`boundary_refines`' rule). Records only: never asserts an outcome.
#[test]
fn split() {
    let input = std::env::var("FB_INPUT").expect("FB_INPUT: hex, barrel, lens1 or cooke1");
    let size = SIZES.iter().find(|(n, _)| *n == input).expect("a known input").1;
    let (gs, vm) = gmsh_surface(&input);
    let gmsh_nodes = vm.nodes.len();
    let cap = 4 * gmsh_nodes;
    let host = machine();
    let emit = |line: &str| emit_as(&input, "split", line);
    let recovered = match recover(&gs, &[]) {
        Ok(r) => r,
        Err(e) => {
            emit(&format!("{input} / split: {host}, recover refuses: {e}; does not meet go"));
            return;
        }
    };
    *INPUT_AREAS.lock().expect("input areas") = areas(&gs.nodes, &gs.boundary).into_iter().collect();

    let t0 = Instant::now();
    let (seen, done) = watch(&input, "split", &host, gmsh_nodes, cap, t0, published_areas);
    let result = refine(&recovered, DEFAULT_RADIUS_EDGE, Some(Length::new(size)), cap);
    let secs = t0.elapsed().as_secs_f64();
    *done.lock().expect("done") = true;
    let [n450, n900] = *seen.lock().expect("seen");
    let at = |n: Option<usize>| n.map_or("-".to_string(), |n| n.to_string());
    let (a450, a900) = (at(n450), at(n900));

    let r = match result {
        Ok(r) => r,
        Err(e) => {
            let dbg = format!("{e:?}");
            let name = dbg.split([' ', '{', '(']).next().unwrap_or("error");
            let n = NODES.load(Ordering::Relaxed);
            emit(&format!(
                "{input} / split: {host}, {secs:.1} s, {name} ({e}), nodes {n} last published (nodes at 450 s {a450}, at 900 s {a900}; Gmsh {gmsh_nodes}, cap {cap}){} last published; does not meet go",
                published_areas()
            ));
            return;
        }
    };
    let mesh = &r.mesh;
    let end_areas: Vec<(String, f64)> = areas(&mesh.nodes, &mesh.boundary).into_iter().collect();
    let tets = mesh.tets.len();
    let exc = r.exception.len();
    let share = 100.0 * exc as f64 / tets as f64;
    let report = mesh.validate();
    let validate = report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c));
    let cd = constrained_delaunay(mesh).is_pass();
    let skip: HashSet<usize> = r.exception.iter().copied().collect();
    let outside = min_dihedral_outside(mesh, &skip);
    let dihedral_ok = outside.is_some_and(|d| d >= 15.0);
    let outside_text = outside.map_or("n/a".to_string(), |d| format!("{d:.1}\u{b0}"));
    // Go (the user, 2026-11-21): Ok under the cap, exception at most 5%, `validate` with every `Check::ALL`, and every tet
    // outside the exception with all dihedrals at least 15 degrees. `constrained_delaunay` is recorded, not required.
    let meets = share <= 5.0 && validate && dihedral_ok;
    let mut why = Vec::new();
    if !(share <= 5.0) {
        why.push(format!("exception {share:.2}% > 5%"));
    }
    if !validate {
        why.push("validate FAIL".to_string());
    }
    if !dihedral_ok {
        why.push(format!("min dihedral outside the exception {outside_text} < 15\u{b0}"));
    }
    let verdict = if meets { "meets go".to_string() } else { format!("does not meet go: {}", why.join(", ")) };
    emit(&format!(
        "{input} / split: {host}, {secs:.1} s, Ok, nodes {} (nodes at 450 s {a450}, at 900 s {a900}; Gmsh {gmsh_nodes}, {:.2}x, cap {cap}), steiner {}, exception {exc} of {tets} tets ({share:.1}%){}, validate {}, CD {}, min dihedral {} (Gmsh {}), min dihedral outside the exception {outside_text}; {verdict}",
        mesh.nodes.len(),
        mesh.nodes.len() as f64 / gmsh_nodes as f64,
        r.steiner.len(),
        area_part(&end_areas),
        if validate { "pass" } else { "FAIL" },
        if cd { "pass" } else { "FAIL" },
        dihedral(report.min_dihedral()),
        dihedral(vm.validate().min_dihedral()),
    ));
}
