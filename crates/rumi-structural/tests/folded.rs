//! ADR-0099: a structural run on a Tet10 mesh with a folded element is refused before it solves, as an invalid mesh
//! whose text names the element and what works instead, and only when the run reads the element where it is folded.
//!
//! oracle: closed-form the unit right tet whose mid-edge node of corners 0 and 1 is moved by `a` towards corner 2 has
//! `det J = 1 - 4 a L1` (`rumi-validate/tests/folded.rs`): from a = 0.25 the stress at the nodes cannot be read, from
//! a = 0.346 the mass matrix, from a = 0.427 the stiffness.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use rumi_core::{
    BodyForce, Conductivity, Cte, Density, Error, HeatGeneration, Length, Point3, Ratio, Stress,
    Temperature,
};
use rumi_jobs::{Run, RunId};
use rumi_mesh::VolumeMesh;
use rumi_structural::{
    Axis, ElasticMaterial, ExportDetail, FacePlane, ModalInput, StaticInput, StaticOptions,
    run_modal_on_mesh, run_static,
};

/// The unit right tet, in mm, with the mid-edge node of corners 0 and 1 moved by `a` towards corner 2: that edge stays
/// in the plane z = 0, and the face x = 0 stays as it was.
fn one_tet(a: f64) -> VolumeMesh {
    let nodes = [
        [0., 0., 0.],
        [1., 0., 0.],
        [0., 1., 0.],
        [0., 0., 1.],
        [0.5, a, 0.],
        [0.5, 0.5, 0.],
        [0., 0.5, 0.],
        [0., 0., 0.5],
        [0.5, 0., 0.5],
        [0., 0.5, 0.5],
    ]
    .map(|[x, y, z]| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    });
    let faces = [
        ("x0", [0, 3, 2], [7, 9, 6]),
        ("y0", [0, 1, 3], [4, 8, 7]),
        ("z0", [0, 2, 1], [6, 5, 4]),
        ("slant", [1, 2, 3], [5, 9, 8]),
    ];
    VolumeMesh {
        nodes: nodes.to_vec(),
        tets: vec![[0, 1, 2, 3]],
        tet_mids: vec![[4, 5, 6, 7, 8, 9]],
        regions: vec!["glass".to_string()],
        boundary: faces.map(|(tag, t, _)| (tag.into(), vec![t])).into(),
        boundary_mids: faces.map(|(tag, _, m)| (tag.into(), vec![m])).into(),
        ..VolumeMesh::default()
    }
}

/// The plane x = 0, whose face is held in every run here.
const HELD: FacePlane = FacePlane {
    axis: Axis::X,
    at: Length::new(0.0),
};
const CLAMP: [(FacePlane, Axis); 3] = [(HELD, Axis::X), (HELD, Axis::Y), (HELD, Axis::Z)];

/// A thermal run on `one_tet(a)` at a uniform 300 K, under a fresh root: the root, the run, its mesh run and the mesh.
fn thermal(name: &str, a: f64) -> (PathBuf, RunId, RunId, VolumeMesh) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("folded_{name}_{a}"));
    let _ = std::fs::remove_dir_all(&root);
    let mesh = one_tet(a);
    let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"one tet")], &[]).unwrap();
    let run = rumi_thermal::run_steady_on_mesh(
        &mesh,
        &mesh_run.id,
        &[(HELD, Temperature::new(300.0))],
        &[],
        &BTreeMap::from([("glass".to_string(), Conductivity::new(1.0))]),
        HeatGeneration::default(),
        &root,
    )
    .expect("a temperature is solved on the corners, which no fold touches");
    (root, run, mesh_run.id, mesh)
}

fn materials() -> BTreeMap<String, ElasticMaterial> {
    let material = ElasticMaterial {
        e: Stress::new(70e9),
        nu: Ratio::new(0.3),
        alpha: Cte::new(23e-6),
    };
    BTreeMap::from([("glass".to_string(), material)])
}

/// The names of what `root` holds: its runs, and anything a failed run left.
fn entries(root: &Path) -> BTreeSet<OsString> {
    std::fs::read_dir(root)
        .expect("runs root")
        .map(|d| d.expect("entry").file_name())
        .collect()
}

/// What to try on a mesh of either mesher: the in-house one makes no mesh folded for a displacement, but does not look
/// at the points that only a frequency or the stress at the nodes reads.
const EITHER_MESHER: &str = "a smaller size or, for a Gmsh mesh, the in-house mesher";

/// The text of an error that is an invalid mesh naming the one folded element.
fn invalid_mesh(result: Result<RunId, Error>) -> String {
    match result.expect_err("a folded element") {
        Error::Failed {
            what: "invalid mesh",
            detail,
        } => {
            assert!(detail.contains("folded"), "{detail}");
            assert!(detail.contains("tet 0, at (0.500, "), "{detail}");
            detail
        }
        other => panic!("{other:?}"),
    }
}

/// Given one element folded at a node alone (a = 0.3); when it is solved with each export; then `faces` solves, and
/// `stress` and `regions`, which hold the stress at the nodes, are refused with no run left, by a text that names the
/// element and says that `faces` works. Given it bent further, so the stiffness reads the fold (a = 0.45); then
/// `faces` is refused too, and no text offers it.
#[test]
fn a_static_run_is_refused_where_its_export_reads_a_fold() {
    let materials = materials();
    let input = StaticInput {
        t_ref: Temperature::new(290.0),
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &CLAMP,
        mounts: &[],
        nodal_stress: true,
    };
    for (a, refused) in [
        (0.3, vec![ExportDetail::Stress, ExportDetail::Regions]),
        (
            0.45,
            vec![
                ExportDetail::Faces,
                ExportDetail::Stress,
                ExportDetail::Regions,
            ],
        ),
    ] {
        let (root, thermal, _, mesh) = thermal("static", a);
        let before = entries(&root);
        let run = |export| {
            let options = StaticOptions {
                mesh: Some(&mesh),
                export,
                ..Default::default()
            };
            run_static(&thermal, &input, &options, &root)
        };
        for &export in &refused {
            let text = invalid_mesh(run(export));
            let faces_work = !refused.contains(&ExportDetail::Faces);
            assert_eq!(text.contains("export `faces`"), faces_work, "{text}");
            assert_eq!(text.contains("stress at the nodes"), faces_work, "{text}");
            assert_eq!(text.contains("No displacement"), !faces_work, "{text}");
            // An in-house mesh can come here too, and is not told to use the in-house mesher.
            assert_eq!(text.contains(EITHER_MESHER), faces_work, "{text}");
        }
        assert_eq!(entries(&root), before, "a refused run leaves nothing");
        if !refused.contains(&ExportDetail::Faces) {
            run(ExportDetail::Faces).expect("a displacement on a mesh folded at a node");
        }
    }
}

/// Given one element folded where the mass matrix reads it but the stiffness does not (a = 0.4); when its frequencies
/// are asked for; then the run is refused with no run left, by a text that names the element. Given it folded at a node
/// alone (a = 0.3); then they are found.
#[test]
fn a_modal_run_is_refused_where_the_mass_matrix_reads_a_fold() {
    let materials = materials();
    let density = BTreeMap::from([("glass".to_string(), Density::new(2700.0))]);
    let input = ModalInput {
        materials: &materials,
        density: &density,
        rollers: &CLAMP,
        mounts: &[],
        modes: 1,
        base_shake: None,
    };
    let (root, _, mesh_run, mesh) = thermal("modal", 0.4);
    let before = entries(&root);
    let text = invalid_mesh(run_modal_on_mesh(&mesh, &mesh_run, &input, &root));
    assert!(text.contains("No frequencies"), "{text}");
    assert!(text.contains(EITHER_MESHER), "{text}");
    assert_eq!(entries(&root), before, "a refused run leaves nothing");

    let (root, _, mesh_run, mesh) = thermal("modal", 0.3);
    run_modal_on_mesh(&mesh, &mesh_run, &input, &root).expect("frequencies");
}

/// [`one_tet`], and beside it, unless `tets_only`, a unit cube as one hex with its face x = 0 in [`HELD`].
fn one_tet_beside_a_hex(a: f64, tets_only: bool) -> VolumeMesh {
    let mut mesh = one_tet(a);
    if tets_only {
        return mesh;
    }
    let first = mesh.nodes.len();
    for z in [0.0, 1.0] {
        for (x, y) in [(0.0, 2.0), (1.0, 2.0), (1.0, 3.0), (0.0, 3.0)] {
            mesh.nodes.push(Point3 {
                x: Length::new(x),
                y: Length::new(y),
                z: Length::new(z),
            });
        }
    }
    mesh.hexes.push([0, 1, 2, 3, 4, 5, 6, 7].map(|n| first + n));
    mesh.regions.push("glass".to_string());
    mesh
}

/// Given a folded element alone, then beside a hex, folded at a node (a = 0.3) and where the stiffness reads it
/// (a = 0.45); when each is solved; then the tet mesh's text advises what it did, and the mixed mesh's only a smaller
/// size, with `export faces` where that works: the in-house mesher and linear elements both refuse a mixed mesh.
/// oracle: property `mesh` with `hex_solids` refuses `mesher: inhouse` and `order: linear`
#[test]
fn a_refusal_on_a_mixed_mesh_advises_no_mesher_and_no_order() {
    let materials = materials();
    let input = StaticInput {
        t_ref: Temperature::new(290.0),
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &CLAMP,
        mounts: &[],
        nodal_stress: true,
    };
    let cases = [
        (
            0.3,
            false,
            ". The stress at the nodes, which the exports `stress` and `regions` hold, cannot be read on this mesh: \
             export `faces`, or use a smaller size. If an older rumi made the mesh with Gmsh, start again from the mesh \
             step: such a mesh is now repaired",
        ),
        (
            0.45,
            false,
            ". No displacement can be solved on this mesh: use a smaller size",
        ),
        (
            0.3,
            true,
            ". The stress at the nodes, which the exports `stress` and `regions` hold, cannot be read on this mesh: \
             export `faces`, or use a smaller size or, for a Gmsh mesh, the in-house mesher. If an older rumi made the \
             mesh with Gmsh, start again from the mesh step: such a mesh is now repaired",
        ),
        (
            0.45,
            true,
            ". No displacement can be solved on this mesh: use the in-house mesher, a smaller size, or linear elements",
        ),
    ];
    for (a, tets_only, advice) in cases {
        let name = if tets_only { "tet" } else { "mixed" };
        let root =
            PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("folded_{name}_{a}_hex"));
        let _ = std::fs::remove_dir_all(&root);
        let mesh = one_tet_beside_a_hex(a, tets_only);
        let mesh_run =
            Run::create(&root, "gmsh", "test", &[("mesh", name.as_bytes())], &[]).unwrap();
        let thermal = rumi_thermal::run_steady_on_mesh(
            &mesh,
            &mesh_run.id,
            &[(HELD, Temperature::new(300.0))],
            &[],
            &BTreeMap::from([("glass".to_string(), Conductivity::new(1.0))]),
            HeatGeneration::default(),
            &root,
        )
        .expect("a temperature is solved on the corners");
        let options = StaticOptions {
            mesh: Some(&mesh),
            export: ExportDetail::Stress,
            ..Default::default()
        };
        let text = invalid_mesh(run_static(&thermal, &input, &options, &root));
        assert!(text.ends_with(advice), "{text:?} does not end {advice:?}");
    }
}
