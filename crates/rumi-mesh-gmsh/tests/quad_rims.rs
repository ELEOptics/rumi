//! Plan #3571 M1 (#3583): the Cooke's barrel alone, with a quad grid on each lens's rim and one pyramid behind each
//! quad (ADR-0106, CR #3613).
//!
//! oracle: property `rumi-validate`'s checks (conformity names a face with its two cells on one side or with more than
//! two cells; watertightness holds the tagged faces to the skin)
//! oracle: closed-form a grid of `sectors` by `rows` has `sectors` times `rows` quads

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rumi_core::Length;
use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN};
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::{
    ElementOrder, Error, GmshSettings, MeshSpec, QuadRim, mesh_step, mesh_step_rims, open_mesh,
};
use rumi_validate::{Check, SolveFor, Validate, folded};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

fn fresh_root(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn spec(size: f64) -> MeshSpec {
    MeshSpec {
        size: Length::new(size),
        order: ElementOrder::Quadratic,
        boolean_tolerance: IMPORT_BOOLEAN.length(),
    }
}

fn rim(solid: &str, sectors: u32, rows: u32) -> QuadRim {
    QuadRim {
        solid: solid.into(),
        sectors,
        rows,
    }
}

fn cooke(name: &str, size: f64, rims: &[QuadRim]) -> Result<(rumi_jobs::Run, VolumeMesh), Error> {
    mesh_step_rims(
        &fixture("Cooke Triplet Barrel Demo.step"),
        &spec(size),
        &GmshSettings::default(),
        rims,
        &fresh_root(name),
    )
}

fn sorted<const N: usize>(mut face: [usize; N]) -> [usize; N] {
    face.sort_unstable();
    face
}

/// The barrel's mesh at `size` with the lenses' rim grids `[sectors, rows]`.
fn check_cooke(size: f64, lens1: [u32; 2], lens3: [u32; 2]) {
    let rims = [
        rim("Lens 1", lens1[0], lens1[1]),
        rim("Lens 3", lens3[0], lens3[1]),
    ];
    let (run, mesh) = cooke(&format!("rumi-quad-rims-{size}"), size, &rims)
        .unwrap_or_else(|e| panic!("{size} mm: {e}"));

    let report = mesh.validate();
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }
    assert!(report.violations().is_empty(), "violations: {report}");
    assert_eq!(folded(&mesh, SolveFor::Displacement), None);

    let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
    assert_eq!(regions, BTreeSet::from(["Barrel"]));

    // One grid per lens, of `sectors` times `rows` quads, and one pyramid on each quad.
    let tags: Vec<&str> = mesh.boundary_quads.keys().map(String::as_str).collect();
    assert_eq!(tags, ["Barrel:Lens 1", "Barrel:Lens 3"]);
    for (tag, [sectors, rows]) in tags.iter().zip([lens1, lens3]) {
        assert_eq!(
            mesh.boundary_quads[*tag].len(),
            (sectors * rows) as usize,
            "{tag}"
        );
    }
    let quads: BTreeSet<[usize; 4]> = mesh
        .boundary_quads
        .values()
        .flatten()
        .map(|&q| sorted(q))
        .collect();
    let bases: BTreeSet<[usize; 4]> = mesh
        .pyramids
        .iter()
        .map(|&[a, b, c, d, _]| sorted([a, b, c, d]))
        .collect();
    let want = (lens1[0] * lens1[1] + lens3[0] * lens3[1]) as usize;
    assert_eq!(
        (quads.len(), mesh.pyramids.len(), bases.len()),
        (want, want, want)
    );
    assert_eq!(quads, bases, "each rim quad is a pyramid's base");

    // No tag without a cell: every tagged triangle is a tet's face. No name of a lens's face is left.
    let faces: BTreeSet<[usize; 3]> = mesh
        .tets
        .iter()
        .flat_map(|&[a, b, c, d]| [[a, b, c], [a, b, d], [a, c, d], [b, c, d]].map(sorted))
        .collect();
    for (tag, tris) in &mesh.boundary {
        assert!(!tag.starts_with("opt:"), "{tag}");
        assert!(!tris.is_empty(), "{tag}");
        assert!(tris.iter().all(|&t| faces.contains(&sorted(t))), "{tag}");
    }

    // No unused node.
    let used: BTreeSet<usize> = mesh
        .tets
        .iter()
        .flatten()
        .chain(mesh.tet_mids.iter().flatten())
        .chain(mesh.pyramids.iter().flatten())
        .copied()
        .collect();
    assert_eq!(used.len(), mesh.nodes.len());

    // A tet's mid-edge node on an edge it shares with a pyramid stays at the middle after the repair.
    let edge = |a: usize, b: usize| sorted([a, b]);
    let linear: BTreeSet<[usize; 2]> = mesh
        .pyramids
        .iter()
        .flat_map(|&[a, b, c, d, t]| {
            [
                edge(a, b),
                edge(b, c),
                edge(c, d),
                edge(d, a),
                edge(a, t),
                edge(b, t),
                edge(c, t),
                edge(d, t),
            ]
        })
        .collect();
    const EDGES: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];
    let xyz = |n: usize| {
        let p = &mesh.nodes[n];
        [p.x.value(), p.y.value(), p.z.value()]
    };
    let mut shared = 0;
    for (tet, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        for (&(i, j), &mid) in EDGES.iter().zip(mids) {
            if linear.contains(&edge(tet[i], tet[j])) {
                let (a, b, m) = (xyz(tet[i]), xyz(tet[j]), xyz(mid));
                for k in 0..3 {
                    assert!(
                        (m[k] - 0.5 * (a[k] + b[k])).abs() <= COINCIDENT.length().value(),
                        "mid node {mid} is off the middle of its edge"
                    );
                }
                shared += 1;
            }
        }
    }
    assert!(shared > 0);

    // The run read again is the same mesh, with the quads' names.
    let read = open_mesh(&run.dir).unwrap_or_else(|e| panic!("{size} mm, read again: {e}"));
    assert_eq!(read, mesh);
}

#[test]
fn cooke_rims_at_1_mm() {
    check_cooke(1.0, [60, 2], [48, 2]);
}

#[test]
fn cooke_rims_at_half_a_mm() {
    check_cooke(0.5, [120, 4], [96, 4]);
}

#[test]
fn a_solid_with_two_neighbours_is_refused() {
    let err = cooke("rumi-quad-rims-barrel", 1.0, &[rim("Barrel", 60, 2)])
        .expect_err("the barrel touches both lenses");
    let Error::GmshFailed { stderr, .. } = &err else {
        panic!("{err}");
    };
    for part in [
        "quad_rims",
        "'Barrel'",
        "2 neighbours",
        "'Lens 1'",
        "'Lens 3'",
    ] {
        assert!(stderr.contains(part), "{stderr} lacks {part}");
    }
}

#[test]
fn a_run_without_quad_rims_is_the_plain_run() {
    let root = fresh_root("rumi-quad-rims-none");
    let step = fixture("bar.step");
    let (run, mesh) = mesh_step(&step, Length::new(5.0), &root).unwrap_or_else(|e| panic!("{e}"));
    let linear = MeshSpec {
        order: ElementOrder::Linear,
        ..spec(5.0)
    };
    let (none, same) = mesh_step_rims(&step, &linear, &GmshSettings::default(), &[], &root)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((&none.id, none.hit), (&run.id, true));
    assert_eq!(same, mesh);
    for input in ["mesh.py", "params.json"] {
        let text = std::fs::read_to_string(none.dir.join(input)).unwrap();
        assert!(!text.contains("quad_rims"), "{input} holds quad_rims");
    }
}

#[test]
fn a_grid_no_rim_can_have_is_refused() {
    let twice = [rim("Lens 1", 60, 2), rim("Lens 1", 60, 2)];
    for (rims, part) in [
        (&twice[..], "twice"),
        (&[rim("Lens 1", 2, 2)], "sectors"),
        (&[rim("Lens 1", 60, 0)], "rows"),
    ] {
        let err = cooke("rumi-quad-rims-setting", 1.0, rims).expect_err(part);
        assert!(matches!(err, Error::Setting { .. }), "{err}");
        assert!(err.to_string().contains(part), "{err}");
    }
    let err = cooke("rumi-quad-rims-odd", 1.0, &[rim("Lens 1", 61, 2)]).expect_err("odd");
    assert!(
        err.to_string()
            .contains("61 sectors do not divide over its 2 rim faces"),
        "{err}"
    );
    let err = cooke("rumi-quad-rims-unknown", 1.0, &[rim("Lens 9", 60, 2)]).expect_err("unknown");
    assert!(
        err.to_string()
            .contains("quad_rims: solid 'Lens 9' names 0 solids"),
        "{err}"
    );
}

#[test]
fn a_flat_contact_is_not_a_rim() {
    // Two slabs stacked: one shared face, four edges, none shared with a second face of the contact.
    let err = mesh_step_rims(
        &fixture("two_slab.step"),
        &spec(5.0),
        &GmshSettings::default(),
        &[rim("glass", 8, 2)],
        &fresh_root("rumi-quad-rims-flat"),
    )
    .expect_err("a flat contact");
    assert!(err.to_string().contains("not a band around a rim"), "{err}");
}
