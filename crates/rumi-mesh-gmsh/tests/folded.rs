//! ADR-0099 and ADR-0100: a Tet10 mesh that Gmsh makes with a folded element is repaired at the mesh step, and the run warns
//! of the nodes that moved. A mesh that is not repaired, as in a run from before the repair, is refused, naming the element,
//! when no displacement can be solved on it, and warned of when only frequencies or the stress at the nodes cannot.
//!
//! oracle: closed-form the unit right tet whose mid-edge node of corners 0 and 1 is moved by `a` towards corner 2 has
//! `det J = 1 - 4 a L1` (`rumi-validate/tests/folded.rs`): it is folded for a displacement from a = 0.427, for
//! frequencies from a = 0.346, for the stress at the nodes from a = 0.25. property `fixtures/step/triplet.step` at
//! 3.9 mm, `cut_hole.step` at 5 mm and `boss.step` at 2.7 mm fold, as counted by a separate numpy evaluation of `det J` on
//! the nodes Gmsh gives (ADR-0099, Context)

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, TET10_REPAIRED};
use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::{
    ElementOrder, Error, MeshSpec, mesh_step_spec, mesh_warnings, open_mesh, read_run, run_warnings,
};
use rumi_validate::{SolveFor, folded};

/// A directory of this test's own under `target/tmp`, removed first.
fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rumi-folded-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn step(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

fn spec(size: f64, order: ElementOrder) -> MeshSpec {
    MeshSpec {
        size: Length::new(size),
        order,
        boolean_tolerance: IMPORT_BOOLEAN.length(),
    }
}

/// A run directory as `mesh.py` leaves it, whose mesh is the unit right tet with the mid-edge node of corners 0 and 1
/// moved by `a` towards corner 2: that edge is on faces `gmsh:1` (z = 0) and `gmsh:2` (y = 0).
fn one_tet_run(name: &str, a: f64) -> PathBuf {
    let dir = fresh(name);
    std::fs::create_dir_all(&dir).unwrap();
    // MSH 4.1 numbers nodes from 1 and lists a Tet10's edge 2-3 before 1-3.
    let msh = format!(
        "$MeshFormat\n4.1 0 8\n$EndMeshFormat\n\
         $Nodes\n1 10 1 10\n3 1 0 10\n1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n\
         0 0 0\n1 0 0\n0 1 0\n0 0 1\n0.5 {a} 0\n0.5 0.5 0\n0 0.5 0\n0 0 0.5\n0.5 0 0.5\n0 0.5 0.5\n$EndNodes\n\
         $Elements\n5 5 1 5\n\
         2 1 9 1\n1 1 3 2 7 6 5\n2 2 9 1\n2 1 2 4 5 9 8\n2 3 9 1\n3 1 4 3 8 10 7\n2 4 9 1\n4 2 3 4 6 10 9\n\
         3 1 11 1\n5 1 2 3 4 5 6 7 8 10 9\n$EndElements\n"
    );
    std::fs::write(dir.join("mesh.msh"), msh).unwrap();
    std::fs::write(dir.join("names.json"), "[]").unwrap();
    dir
}

/// Given run directories whose one element is bent more and more; when each is opened; then the one no displacement can
/// be solved on is refused, with a text that says which element, where, and what to do instead, and the others open and
/// are warned of by what they cannot give: frequencies and the stress at the nodes, or that stress alone.
#[test]
fn an_opened_mesh_is_refused_or_warned_of_by_what_can_be_solved_on_it() {
    let e = open_mesh(&one_tet_run("refused", 0.45)).expect_err("a folded element");
    match &e {
        Error::Folded(folded) => assert_eq!(folded.tets(), [0]),
        other => panic!("{other:?}"),
    }
    let text = e.to_string();
    assert!(text.starts_with("invalid mesh: 1 of 1 "), "{text}");
    for part in [
        "tet 0, at (0.500, 0.450, 0.000) mm on faces \"gmsh:1\" and \"gmsh:2\"",
        "in-house mesher",
        "smaller",
        "linear",
    ] {
        assert!(text.contains(part), "{text:?} lacks {part:?}");
    }

    for (name, a, frequencies) in [("mass", 0.4, true), ("nodes", 0.3, false)] {
        let mesh = open_mesh(&one_tet_run(name, a)).expect("a displacement can be solved on it");
        let warnings = mesh_warnings(&mesh);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        let text = &warnings[0];
        for part in ["1 of 1 ", "tet 0, at (0.500, ", "stress at the nodes"] {
            assert!(text.contains(part), "{text:?} lacks {part:?}");
        }
        assert_eq!(text.contains("frequencies"), frequencies, "{text}");
    }

    let straight = open_mesh(&one_tet_run("straight", 0.0)).expect("a straight tet");
    assert_eq!(mesh_warnings(&straight), [""; 0]);
}

/// Given two elements, the first folded only where the mass matrix reads it (the mid-edge nodes of two edges moved by
/// 0.4 towards their common corner: `det J = (1 - 1.6 L0) (1 - 1.6 (L0 - L1 - L2))`, `rumi-validate/tests/folded.rs`)
/// and the second only at a node; when the mesh is warned of; then one text counts both and names the first.
#[test]
fn the_warning_counts_the_elements_of_either_kind() {
    let mut mesh = open_mesh(&one_tet_run("pulled", 0.0)).unwrap();
    let mids = mesh.tet_mids[0];
    mesh.nodes[mids[0]].x = Length::new(0.1);
    mesh.nodes[mids[2]].y = Length::new(0.1);
    let alone = mesh_warnings(&mesh);
    assert_eq!(alone.len(), 1, "{alone:?}");
    assert!(alone[0].contains("not frequencies"), "{alone:?}");
    assert!(!alone[0].contains("stress at the nodes"), "{alone:?}");

    let other = open_mesh(&one_tet_run("node", 0.3)).unwrap();
    let first = mesh.nodes.len();
    mesh.nodes.extend(&other.nodes);
    mesh.tets.push(other.tets[0].map(|n| first + n));
    mesh.tet_mids.push(other.tet_mids[0].map(|n| first + n));
    mesh.regions.extend(other.regions);
    let both = mesh_warnings(&mesh);
    assert_eq!(both.len(), 1, "{both:?}");
    for part in [
        "2 of 2 ",
        "the first is tet 0, at (0.100, ",
        "neither frequencies nor the stress at the nodes",
    ] {
        assert!(both[0].contains(part), "{both:?} lacks {part:?}");
    }
}

type V3 = [f64; 3];

/// The corner pair of each mid-edge node of a tet (`CONVENTIONS.md`, Meshes).
const EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];

fn xyz(p: &Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn middle(a: V3, b: V3) -> V3 {
    [0, 1, 2].map(|c| (a[c] + b[c]) / 2.0)
}

fn distance(a: V3, b: V3) -> f64 {
    let d = [0, 1, 2].map(|c| a[c] - b[c]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// The mid-edge node of each edge, by the edge's corners. Every tet and boundary triangle on an edge has the same one.
fn mid_nodes(mesh: &VolumeMesh) -> BTreeMap<[usize; 2], usize> {
    let mut nodes = BTreeMap::new();
    let mut add = |mut edge: [usize; 2], mid: usize| {
        edge.sort_unstable();
        assert_eq!(*nodes.entry(edge).or_insert(mid), mid, "edge {edge:?}");
    };
    for (tet, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        for ([a, b], &mid) in EDGES.into_iter().zip(mids) {
            add([tet[a], tet[b]], mid);
        }
    }
    for (tag, tris) in &mesh.boundary {
        for (tri, mids) in tris.iter().zip(&mesh.boundary_mids[tag]) {
            for (k, &mid) in mids.iter().enumerate() {
                add([tri[k], tri[(k + 1) % 3]], mid);
            }
        }
    }
    nodes
}

/// The least `det J` over that of the straight element, over the 84 points of a grid in each element of `mesh`. The
/// columns of `J` are differences of positions, exact on an element of degree two but for rounding.
fn least_det(mesh: &VolumeMesh) -> f64 {
    let grid: Vec<V3> = (0..=6)
        .flat_map(|i| (0..=6 - i).flat_map(move |j| (0..=6 - i - j).map(move |k| [i, j, k])))
        .map(|at| at.map(|n| f64::from(n) / 6.0))
        .collect();
    assert_eq!(grid.len(), 84);
    let det = |m: [V3; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let mut least = f64::INFINITY;
    for (tet, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        let x: Vec<V3> = (tet.iter().chain(mids))
            .map(|&n| xyz(&mesh.nodes[n]))
            .collect();
        let position = |r: V3| {
            let l = [1.0 - r[0] - r[1] - r[2], r[0], r[1], r[2]];
            let mut p = [0.0; 3];
            for (i, xi) in x.iter().enumerate() {
                let n = match i {
                    0..=3 => l[i] * (2.0 * l[i] - 1.0),
                    _ => 4.0 * l[EDGES[i - 4][0]] * l[EDGES[i - 4][1]],
                };
                p = [0, 1, 2].map(|c| p[c] + n * xi[c]);
            }
            p
        };
        let edge = |k: usize| [0, 1, 2].map(|c| x[k][c] - x[0][c]);
        let flat = det([edge(1), edge(2), edge(3)]);
        for &r in &grid {
            let column = |k: usize| {
                let (mut up, mut down) = (r, r);
                up[k] += 0.5;
                down[k] -= 0.5;
                let (up, down) = (position(up), position(down));
                [0, 1, 2].map(|c| up[c] - down[c])
            };
            least = least.min(det([column(0), column(1), column(2)]) / flat);
        }
    }
    least
}

/// The first solve that finds a folded element in `mesh`.
fn folded_for(mesh: &VolumeMesh) -> Option<SolveFor> {
    [
        SolveFor::Displacement,
        SolveFor::Frequency,
        SolveFor::NodalStress,
    ]
    .into_iter()
    .find(|&solve_for| folded(mesh, solve_for).is_some())
}

/// A copy of the run directory `run` as a rumi from before the repair left it: only what `mesh.py` wrote.
fn before_the_repair(run: &Path) -> PathBuf {
    let dir = run.parent().unwrap().join("before");
    std::fs::create_dir_all(&dir).unwrap();
    for file in ["mesh.msh", "names.json"] {
        std::fs::copy(run.join(file), dir.join(file)).unwrap();
    }
    dir
}

/// True when every node of the face `tag` lies in the plane of its first triangle.
fn is_flat(mesh: &VolumeMesh, tag: &str) -> bool {
    let tris = &mesh.boundary[tag];
    let [a, b, c] = tris[0].map(|n| xyz(&mesh.nodes[n]));
    let (u, v) = (
        [0, 1, 2].map(|k| b[k] - a[k]),
        [0, 1, 2].map(|k| c[k] - a[k]),
    );
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = distance(normal, [0.0; 3]);
    (tris.iter().chain(&mesh.boundary_mids[tag]).flatten()).all(|&n| {
        let p = xyz(&mesh.nodes[n]);
        let off: f64 = (0..3).map(|k| (p[k] - a[k]) * normal[k] / length).sum();
        off.abs() <= COINCIDENT.length().value()
    })
}

/// The texts about folded elements among what the run in `run_dir` warns of, which may hold others.
fn told_of_folds(run_dir: &Path) -> Vec<String> {
    let mut texts = run_warnings(run_dir).unwrap();
    texts.retain(|text| text.contains("folded"));
    texts
}

/// Meshes `part` at `size` in quadratic into `root`, twice, and holds the mesh and the warning against what Gmsh wrote,
/// which is first folded for `solve_for`.
fn is_repaired(part: &Path, size: f64, solve_for: SolveFor, root: &Path) {
    let spec = spec(size, ElementOrder::Quadratic);
    let (run, mesh) = mesh_step_spec(part, &spec, root).unwrap();
    let made = read_run(&before_the_repair(&run.dir)).unwrap();
    assert_eq!(folded_for(&made), Some(solve_for));
    assert_eq!(folded_for(&mesh), None);
    let least = least_det(&mesh);
    assert!(least >= TET10_REPAIRED.value(), "{least}");

    // The same elements, regions and faces, on the same corners.
    assert!(mesh.tets == made.tets && mesh.regions == made.regions);
    assert!(mesh.boundary == made.boundary);
    for &n in mesh.tets.iter().flatten() {
        assert_eq!(mesh.nodes[n], made.nodes[n], "corner {n}");
    }
    // Each mid-edge node that moved went half the way to its edge's midpoint, once or more often.
    let (mids, were) = (mid_nodes(&mesh), mid_nodes(&made));
    let mut moves: BTreeMap<[usize; 2], f64> = BTreeMap::new();
    for (&edge, &mid) in &mids {
        let (from, to) = (xyz(&made.nodes[were[&edge]]), xyz(&mesh.nodes[mid]));
        if from == to {
            continue;
        }
        let [a, b] = edge.map(|n| xyz(&mesh.nodes[n]));
        let mut at = from;
        let halved = (0..20).any(|_| {
            at = middle(middle(a, b), at);
            distance(at, to) <= COINCIDENT.length().value()
        });
        assert!(halved, "edge {edge:?}: from {from:?} to {to:?}");
        moves.insert(edge, distance(from, to));
    }

    // The run says how many nodes moved, how far, and off which faces: a node that moves on a flat face stays on it.
    let warnings = told_of_folds(&run.dir);
    let [text] = &warnings[..] else {
        panic!("one text about folded elements: {warnings:?}");
    };
    let count = format!(" moved {} nodes ", moves.len());
    assert!(text.contains(&count), "{text:?} lacks {count:?}");
    let farthest = moves.values().copied().fold(0.0, f64::max);
    let told = text.split_once("by up to ").expect("how far").1;
    let told: f64 = told.split(' ').next().unwrap().parse().unwrap();
    assert_eq!(format!("{told:.1e}"), format!("{farthest:.1e}"), "{text}");
    let (flat, faces): (BTreeSet<&String>, BTreeSet<&String>) = (mesh.boundary.iter())
        .filter(|(_, tris)| {
            tris.iter().any(|t| {
                (0..3).any(|k| {
                    let mut edge = [t[k], t[(k + 1) % 3]];
                    edge.sort_unstable();
                    moves.contains_key(&edge)
                })
            })
        })
        .map(|(tag, _)| tag)
        .partition(|tag| is_flat(&made, tag));
    let is_named = |tag: &&&String| text.contains(&format!("{tag:?} ("));
    let named: Vec<&&String> = faces.iter().filter(is_named).collect();
    assert_eq!(named.len(), faces.len().min(10), "{text}");
    assert_eq!(flat.iter().find(is_named), None, "{text}");
    let more = format!("and {} more", faces.len() - named.len());
    assert_eq!(text.contains(&more), faces.len() > 10, "{text}");
    for tag in faces.iter().filter(|tag| !tag.starts_with("gmsh:")) {
        assert!(named.contains(&tag), "{text:?} lacks {tag}");
    }

    // It keeps the limit it was repaired to, by which it is read again.
    let note = std::fs::read(run.dir.join("mesh_notes.json")).unwrap();
    let note: serde_json::Value = serde_json::from_slice(&note).unwrap();
    assert_eq!(note["repaired_to"], TET10_REPAIRED.value());
    let (again, same) = mesh_step_spec(part, &spec, root).unwrap();
    assert!(!run.hit && again.hit && same == mesh);
    assert_eq!(told_of_folds(&again.dir), warnings);
}

/// Given three bonded lenses (`triplet.step`) at 3.9 mm, where Gmsh folds elements beside the small curved faces, one of
/// them with a node that two edges share; when it is meshed in quadratic; then it is repaired. In linear there is no fold to
/// warn of.
#[test]
fn a_part_gmsh_folds_is_repaired_at_the_mesh_step() {
    let root = fresh("triplet");
    let part = step("triplet.step");
    is_repaired(&part, 3.9, SolveFor::Displacement, &root);
    let (run, mesh) = mesh_step_spec(&part, &spec(3.9, ElementOrder::Linear), &root).unwrap();
    assert!(mesh == read_run(&before_the_repair(&run.dir)).unwrap());
    assert_eq!(told_of_folds(&run.dir), [""; 0]);
    assert_eq!(mesh_warnings(&mesh), [""; 0]);
}

/// Given `boss.step` at 2.7 mm, where Gmsh folds elements only where frequencies and the stress at the nodes read them;
/// when it is meshed in quadratic; then it is repaired as well.
#[test]
fn a_part_folded_at_a_node_is_repaired_too() {
    let part = step("boss.step");
    is_repaired(&part, 2.7, SolveFor::Frequency, &fresh("boss"));
}

/// Given a hole that cuts the edge of a block (`cut_hole.step`) at 5 mm, with few elements around it; when it is meshed in
/// quadratic; then it is repaired. From 6 mm up Gmsh refuses the part on Linux, in either order.
#[test]
fn a_part_with_a_coarse_hole_is_repaired_at_the_mesh_step() {
    let part = step("cut_hole.step");
    is_repaired(&part, 5.0, SolveFor::Displacement, &fresh("cut-hole"));
}

/// Given a curved part that Gmsh does not fold (`ring.step` at 5.7 mm); when it is meshed in quadratic; then the mesh is
/// what Gmsh wrote, bit for bit, and the run says nothing of a fold.
#[test]
fn a_part_without_a_fold_is_left_as_gmsh_made_it() {
    let root = fresh("ring");
    let spec = spec(5.7, ElementOrder::Quadratic);
    let (run, mesh) = mesh_step_spec(&step("ring.step"), &spec, &root).unwrap();
    assert!(mesh == read_run(&before_the_repair(&run.dir)).unwrap());
    assert_eq!(told_of_folds(&run.dir), [""; 0]);
}

/// Given `wedge.step` at 1.4 mm, where Gmsh fills the wedge that is cut out of the part, and folds elements there; when it
/// is meshed in quadratic; then it is refused by the checks: the repair does not make it a mesh that solves (ADR-0100). No
/// run is left.
#[test]
fn a_mesh_that_fails_a_check_is_not_repaired() {
    let root = fresh("wedge");
    let spec = spec(1.4, ElementOrder::Quadratic);
    let part = step("review-2298/wedge.step");
    let e = mesh_step_spec(&part, &spec, &root).expect_err("not the part");
    assert!(matches!(e, Error::InvalidMesh(_)), "{e:?}");
    let left: Vec<_> = std::fs::read_dir(&root).into_iter().flatten().collect();
    assert!(left.is_empty(), "a refused mesh leaves no run: {left:?}");
}

/// Given two runs from before the repair, folded for a displacement (`cut_hole.step` at 5 mm) and only for the other solves
/// (`boss.step` at 2.7 mm); when each is opened; then the first is refused as it was, and the second is the mesh that was
/// solved on, not a repaired one without a word.
#[test]
fn a_run_from_before_the_repair_keeps_its_mesh() {
    let root = fresh("before");
    let old = |part: &str, size: f64| {
        let spec = spec(size, ElementOrder::Quadratic);
        let (run, mesh) = mesh_step_spec(&step(part), &spec, &root).unwrap();
        (before_the_repair(&run.dir), mesh)
    };
    let (dir, _) = old("cut_hole.step", 5.0);
    let e = open_mesh(&dir).expect_err("a folded element");
    assert!(matches!(e, Error::Folded(_)), "{e:?}");
    let (dir, repaired) = old("boss.step", 2.7);
    let mesh = open_mesh(&dir).expect("a displacement can be solved on it");
    assert!(mesh != repaired);
    assert_eq!(run_warnings(&dir).unwrap(), [""; 0]);
    assert_eq!(mesh_warnings(&mesh).len(), 1);
}

/// Given a run whose element Gmsh bent by 0.3, so that its `det J` is down to `1 - 4 a = -0.2` of the straight element's;
/// when its file says that the mesh was repaired to 0.1 of that, or to 0.5, or not at all; then the mesh is read with the bend
/// halved once, to 0.4, or twice, to 0.7, or as Gmsh made it, whatever a new mesh is repaired to now.
#[test]
fn a_mesh_is_repaired_again_to_the_limit_its_run_kept() {
    for (name, note, bend) in [
        (
            "tenth",
            r#"{"warnings": ["text"], "repaired_to": 0.1}"#,
            0.15,
        ),
        (
            "half",
            r#"{"warnings": ["text"], "repaired_to": 0.5}"#,
            0.075,
        ),
        ("not", r#"{"warnings": ["text"]}"#, 0.3),
    ] {
        let dir = one_tet_run(name, 0.3);
        std::fs::write(dir.join("mesh_notes.json"), note).unwrap();
        let mesh = open_mesh(&dir).expect("a displacement can be solved on it");
        let bent = mesh.nodes[mesh.tet_mids[0][0]];
        assert_eq!(xyz(&bent), [0.5, bend, 0.0], "{name}");
        assert_eq!(run_warnings(&dir).unwrap(), ["text"], "{name}");
    }
}

/// The lines about folded elements that the test `test` of this file warns with on stderr, run in a process of its own.
fn warned(test: &str) -> Vec<String> {
    let out = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env("RUMI_TEST_FOLDED_DIR", format!("{test}-child"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter_map(|l| l.strip_prefix("warning: ").map(String::from))
        .filter(|l| l.contains("folded"))
        .collect()
}

/// Given `boss.step` at 2.7 mm, where Gmsh folds elements only where frequencies and the stress at the nodes read them;
/// when it is meshed into a run, twice; then it meshes, and is warned of.
#[test]
fn a_part_folded_at_a_node_is_meshed() {
    let test = "a_part_folded_at_a_node_is_meshed";
    let root = fresh(&std::env::var("RUMI_TEST_FOLDED_DIR").unwrap_or(test.into()));
    let spec = spec(2.7, ElementOrder::Quadratic);
    let (made, _) = mesh_step_spec(&step("boss.step"), &spec, &root).unwrap();
    assert!(!made.hit);
    let warnings = told_of_folds(&made.dir);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let (again, _) = mesh_step_spec(&step("boss.step"), &spec, &root).unwrap();
    assert!(again.hit);
    assert_eq!(told_of_folds(&again.dir), warnings);
}

/// Given the test above in a process of its own; when its stderr is read; then the warning is there twice: when the
/// mesh is made, and when the run is reused (ADR-0093's rule for a mesh that has something to warn of).
#[test]
fn the_warning_is_on_stderr_when_the_mesh_is_made_and_reused() {
    let lines = warned("a_part_folded_at_a_node_is_meshed");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], lines[1]);
    assert!(lines[0].contains("nodes by up to"), "{lines:?}");
}

/// Given a mesh folded only at a node, alone and beside a hex; when each is warned of; then the tet mesh's text advises
/// what it did, and the mixed mesh's only a smaller size: a mixed mesh is refused by the in-house mesher.
/// oracle: property `mesh` with `hex_solids` refuses `mesher: inhouse`
#[test]
fn a_warning_on_a_mixed_mesh_advises_no_mesher() {
    let mut mesh = open_mesh(&one_tet_run("warned-mixed", 0.3)).unwrap();
    let tets = mesh_warnings(&mesh);
    let end = "Where that is needed, use a smaller size or, for a Gmsh mesh, the in-house mesher. If an older rumi made \
               the mesh with Gmsh, start again from the mesh step: such a mesh is now repaired";
    assert!(tets[0].ends_with(end), "{tets:?}");

    mesh.hexes.push([0; 8]);
    let mixed = mesh_warnings(&mesh);
    let end = "Where that is needed, use a smaller size. If an older rumi made the mesh with Gmsh, start again from the \
               mesh step: such a mesh is now repaired";
    assert_eq!(mixed.len(), 1, "{mixed:?}");
    assert!(mixed[0].ends_with(end), "{mixed:?}");
}
