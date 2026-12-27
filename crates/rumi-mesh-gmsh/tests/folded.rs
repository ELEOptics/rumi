//! ADR-0099: a Tet10 mesh with a folded element is refused at the mesh step, naming the element, when no displacement
//! can be solved on it, and meshed with a warning when only frequencies or the stress at the nodes cannot.
//!
//! oracle: closed-form the unit right tet whose mid-edge node of corners 0 and 1 is moved by `a` towards corner 2 has
//! `det J = 1 - 4 a L1` (`rumi-validate/tests/folded.rs`): it is folded for a displacement from a = 0.427, for
//! frequencies from a = 0.346, for the stress at the nodes from a = 0.25. property `fixtures/step/triplet.step` at
//! 3.9 mm and `boss.step` at 2.7 mm fold, as counted by a separate numpy evaluation of `det J` on the nodes Gmsh gives
//! (ADR-0099, Context)

use std::path::{Path, PathBuf};
use std::process::Command;

use rumi_core::Length;
use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_mesh_gmsh::{ElementOrder, Error, MeshSpec, mesh_step_spec, mesh_warnings, open_mesh};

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

/// Given three bonded lenses (`triplet.step`) at 3.9 mm, where Gmsh folds elements beside the small curved faces; when
/// it is meshed in quadratic; then it is refused, no run is left, and in linear it meshes.
#[test]
fn a_part_gmsh_folds_is_refused_at_the_mesh_step() {
    let root = fresh("triplet");
    let part = step("triplet.step");
    let e = mesh_step_spec(&part, &spec(3.9, ElementOrder::Quadratic), &root)
        .expect_err("a folded element");
    assert!(matches!(e, Error::Folded(_)), "{e:?}");
    let left: Vec<_> = std::fs::read_dir(&root).into_iter().flatten().collect();
    assert!(left.is_empty(), "a refused mesh leaves no run: {left:?}");
    let (_, mesh) = mesh_step_spec(&part, &spec(3.9, ElementOrder::Linear), &root).unwrap();
    assert_eq!(mesh_warnings(&mesh), [""; 0]);
}

/// The lines the test `test` of this file warns with on stderr, run in a process of its own.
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
        .collect()
}

/// Given `boss.step` at 2.7 mm, where Gmsh folds elements only where frequencies and the stress at the nodes read them;
/// when it is meshed into a run, twice; then it meshes, and is warned of.
#[test]
fn a_part_folded_at_a_node_is_meshed() {
    let test = "a_part_folded_at_a_node_is_meshed";
    let root = fresh(&std::env::var("RUMI_TEST_FOLDED_DIR").unwrap_or(test.into()));
    let spec = spec(2.7, ElementOrder::Quadratic);
    let (made, mesh) = mesh_step_spec(&step("boss.step"), &spec, &root).unwrap();
    assert!(!made.hit);
    let warnings = mesh_warnings(&mesh);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let (again, same) = mesh_step_spec(&step("boss.step"), &spec, &root).unwrap();
    assert!(again.hit);
    assert_eq!(mesh_warnings(&same), warnings);
}

/// Given the test above in a process of its own; when its stderr is read; then the warning is there twice: when the
/// mesh is made, and when the run is reused (ADR-0093's rule for a mesh that has something to warn of).
#[test]
fn the_warning_is_on_stderr_when_the_mesh_is_made_and_reused() {
    let lines = warned("a_part_folded_at_a_node_is_meshed");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], lines[1]);
    assert!(lines[0].contains("stress at the nodes"), "{lines:?}");
}
