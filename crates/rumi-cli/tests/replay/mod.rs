//! What a fresh run of a committed request is held to (ADR-0103), shared by `mirror_fixture.rs`,
//! `export_fixture.rs` and `disc_fixture.rs`. The recordings in `fixtures/` were made on macOS. Gmsh's OpenCASCADE and
//! the C library round differently elsewhere, so Linux gets another mesh of the same part: other nodes inside the
//! faces, in another number.
//!
//! oracle: fixture the recorded exports of `fixtures/mirror/`, `fixtures/bar/` and `fixtures/disc/`, at the points
//! that both meshes have
#![allow(dead_code)] // each test program uses a part

use std::collections::BTreeMap;

use serde_json::Value;

use crate::tolerances::{REMESH_U_REL, SAME_POINT_MM};

/// Whether this platform gives the recordings' meshes node for node, so a fresh run is compared with them
/// value for value. Everywhere, the closed forms hold and the two runs
/// agree at the points that both meshes have.
pub const RECORDED_MESHES: bool = cfg!(target_os = "macos");

/// A point that both meshes have, with its displacement in each, in mm.
struct Common {
    at: [f64; 3],
    fresh: [f64; 3],
    kept: [f64; 3],
}

/// `key`'s rows of `face`, three numbers each.
fn points(face: &Value, key: &str) -> Vec<[f64; 3]> {
    let rows = face[key].as_array().unwrap_or_else(|| panic!("{key}"));
    rows.iter()
        .map(|row| [0, 1, 2].map(|c| row[c].as_f64().expect("a number")))
        .collect()
}

/// The face nodes of `kept` that `fresh`, an export of the same request on another mesh, has a node at. Asserts that
/// the two name the same faces, and that each face has such a node: the part's vertices are nodes of every mesh of it.
fn common_nodes(label: &str, fresh: &Value, kept: &Value) -> Vec<Common> {
    let faces = |v: &Value| -> BTreeMap<String, Value> {
        let faces = v["faces"].as_object().expect("faces");
        faces.iter().map(|(k, f)| (k.clone(), f.clone())).collect()
    };
    let (a, b) = (faces(fresh), faces(kept));
    assert_eq!(
        a.keys().collect::<Vec<_>>(),
        b.keys().collect::<Vec<_>>(),
        "{label}: face names"
    );
    let (mut common, mut total) = (Vec::new(), 0);
    for (name, kept_face) in &b {
        let fresh_face = &a[name];
        let (xyz, u) = (points(fresh_face, "xyz_mm"), points(fresh_face, "u_mm"));
        assert_eq!(xyz.len(), u.len(), "{label} {name}");
        let before = common.len();
        let kept_xyz = points(kept_face, "xyz_mm");
        total += kept_xyz.len();
        for (at, kept) in kept_xyz.into_iter().zip(points(kept_face, "u_mm")) {
            let near = |q: &[f64; 3]| (0..3).all(|c| (at[c] - q[c]).abs() <= SAME_POINT_MM);
            if let Some(i) = xyz.iter().position(near) {
                let fresh = u[i];
                common.push(Common { at, fresh, kept });
            }
        }
        assert!(common.len() > before, "{label} {name}: no node in common");
    }
    println!(
        "{label}: {} of the recording's {total} face nodes are in the fresh mesh",
        common.len()
    );
    common
}

/// Asserts that `worst`, the largest difference of a quantity, is within `REMESH_U_REL` of its `largest` value.
fn close(label: &str, what: &str, worst: f64, largest: f64) {
    println!(
        "{label}: {what} differs by at most {worst:.3e} mm, {:.3e} of the largest {largest:.3e} mm",
        worst / largest
    );
    assert!(largest > 0.0, "{label}: the recording has no {what}");
    assert!(
        worst <= REMESH_U_REL * largest,
        "{label}: {what} differs by {worst} mm from the recording (largest {largest} mm)"
    );
}

/// Asserts that two exports of one request on two meshes move alike: where both have a node, each displacement
/// component is the same within `REMESH_U_REL` of the largest.
pub fn same_displacement_where_meshes_meet(label: &str, fresh: &Value, kept: &Value) {
    let (mut worst, mut largest) = (0.0_f64, 0.0_f64);
    for p in common_nodes(label, fresh, kept) {
        for c in 0..3 {
            worst = worst.max((p.fresh[c] - p.kept[c]).abs());
            largest = largest.max(p.kept[c].abs());
        }
    }
    close(label, "u", worst, largest);
}

/// Asserts that two exports of one request on two meshes deform alike: the change of the distance between any two
/// points that both have is the same within `REMESH_U_REL` of the largest. For a part whose mounts hardly hold it
/// against turning, so that a small turn, which deforms nothing, is the mesh's.
pub fn same_stretch_where_meshes_meet(label: &str, fresh: &Value, kept: &Value) {
    let common = common_nodes(label, fresh, kept);
    let (mut worst, mut largest) = (0.0_f64, 0.0_f64);
    for (i, p) in common.iter().enumerate() {
        for q in &common[..i] {
            let d = [0, 1, 2].map(|c| p.at[c] - q.at[c]);
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if length <= SAME_POINT_MM {
                continue; // one node of two faces
            }
            let stretch = |u: &[f64; 3], v: &[f64; 3]| -> f64 {
                (0..3).map(|c| (u[c] - v[c]) * d[c]).sum::<f64>() / length
            };
            let want = stretch(&p.kept, &q.kept);
            worst = worst.max((stretch(&p.fresh, &q.fresh) - want).abs());
            largest = largest.max(want.abs());
        }
    }
    close(label, "stretch", worst, largest);
}
