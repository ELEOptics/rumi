//! Plan #3304, M2, O4 and O5: a bolt's pretension against CalculiX 2.23. O4 runs the bolted joint (Tet10, split
//! along the cut between `bolt_head` and `bolt_nut`) as rumi's `structural_static` does and as CalculiX's
//! `*EQUATION` cards with the gap `g` as a reference node loaded by the gap force. O5 runs a structured Hex8
//! bar, rumi through `solve_elastic_constrained` on the bar with its cut layer's nodes duplicated here, and
//! CalculiX on the undivided `C3D8` bar with `*PRE-TENSION SECTION` (the card is exact on hexes only,
//! ADR-0079).
//!
//! The tests are written skipped (#3312) and call today's entry points: `run_static_tied` for the joint,
//! `run_static` for the bar. Neither takes a gap or a section, so each returns no `g` and no opening; the two
//! helpers `ccx_gapped` and `ccx_section` are the only code the unskip (#3316) swaps for the new entries
//! (`run_static_gapped`, #3314, and the section entry, #3315). Every assertion is final.
//!
//! oracle: reference CalculiX 2.23 `*EQUATION` and `*PRE-TENSION SECTION` (ADR-0016, ADR-0079,
//! `agent_docs/oracles/calculix.md`); both agree with rumi to round-off and `.dat` print precision
//! (`XCHECK_U_REL`), the rows and the card being exact

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_ccx::{Axis, ElasticMaterial, FacePlane, Mount, StaticCase, run_static, run_static_tied};
use rumi_core::tolerance::{IMPORT_BOOLEAN, XCHECK_U_REL};
use rumi_core::{
    BodyForce, Conductivity, Cte, Force, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_fem::{Constraint, ElasticOptions, ExtraLoads, Loads};
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
use rumi_structural::{
    ExportDetail, Pretension, StaticInput, StaticOptions, run_static as rumi_run,
};
use serde_json::Value;

/// The pretension, in N.
const FORCE_N: f64 = 1000.0;
const T_REF: f64 = 300.0;

/// The joint's STEP (#3309, `bolted_joint.py`): the face the thermal run holds, the mesh size, and the three
/// plate corners the mounts hold (O2's, `crates/rumi-mcp/tests/pretension.rs`).
const JOINT_HELD_FACE: &str = "plate_bottom:bottom";
const JOINT_SIZE_MM: f64 = 3.0;
const JOINT_CORNERS_MM: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [0.0, 40.0, 0.0]];

/// O5's bar: 10 x 10 x 100 mm of 5 mm cubes, cut at z = 50 (layer `BAR_CUT_LAYER`).
const BAR_MM: [f64; 3] = [10.0, 10.0, 100.0];
const BAR_CELLS: [usize; 3] = [2, 2, 20];
const BAR_CUT_LAYER: usize = 10;

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// rumi's nodal displacements in mm by node id, from the run's `nodal.json`, `n` nodes.
fn rumi_u(run: &rumi_jobs::RunId, runs_root: &Path, n: usize) -> Vec<[f64; 3]> {
    let nodal = read_json(&runs_root.join(run.as_str()).join("nodal.json"));
    let mut u = vec![None; n];
    for node in nodal.as_array().expect("nodal.json is an array") {
        let id = node["id"].as_u64().expect("id") as usize;
        u[id] = Some([0, 1, 2].map(|i| node["u_mm"][i].as_f64().expect("u_mm")));
    }
    u.into_iter()
        .map(|u| u.expect("every node has u"))
        .collect()
}

/// ‖a − b‖₂ / ‖b‖₂ over the nodes `a` and `b` list.
fn rel_du(a: &[[f64; 3]], b: &[[f64; 3]]) -> f64 {
    assert_eq!(a.len(), b.len(), "node counts");
    let (mut diff, mut norm) = (0.0, 0.0);
    for (a, b) in a.iter().zip(b) {
        for i in 0..3 {
            diff += (a[i] - b[i]).powi(2);
            norm += b[i].powi(2);
        }
    }
    (diff / norm).sqrt()
}

fn mm(u: &[[Length; 3]]) -> Vec<[f64; 3]> {
    u.iter().map(|u| u.map(Length::value)).collect()
}

fn point(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn plane(at: f64) -> FacePlane {
    FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    }
}

/// CalculiX's run of the split `mesh` with `rows` as `*EQUATION` cards and each gap in `rows` a reference node
/// loaded by `gap_force`: the displacements in mm by node id and each `g` in mm.
///
/// Today's entry is `run_static_tied`, which refuses a row with a gap and returns no `g`; #3316 swaps this
/// body for `run_static_gapped` (#3314).
fn ccx_gapped(
    mesh: &VolumeMesh,
    case: &StaticCase,
    temperature: &[Temperature],
    rows: &[Constraint],
    _gap_force: &[Force],
    runs_root: &Path,
) -> (Vec<[Length; 3]>, Vec<Length>) {
    let ccx = run_static_tied(mesh, case, temperature, rows, &[], runs_root)
        .expect("ccx static run with the gap rows");
    (ccx.u, vec![])
}

/// CalculiX's run of the undivided hex `mesh` with `*PRE-TENSION SECTION` on the top faces of `cut_cells`
/// (`S2` of a Hex8 in VTK order), `normal` the section's normal and a tension `force` on its reference node:
/// the displacements in mm by node id and the opening of each section in mm, positive for tension (#3106).
///
/// Today's entry is `run_static`, which has no section and returns no opening; #3316 swaps this body for the
/// section entry (#3315).
fn ccx_section(
    mesh: &VolumeMesh,
    case: &StaticCase,
    temperature: &[Temperature],
    _cut_cells: &[usize],
    _normal: [Ratio; 3],
    _force: Force,
    runs_root: &Path,
) -> (Vec<[Length; 3]>, Vec<Length>) {
    let ccx = run_static(mesh, case, temperature, runs_root).expect("ccx static run");
    (ccx.u, vec![])
}

fn steel() -> ElasticMaterial {
    ElasticMaterial {
        e: Stress::new(200e9),
        nu: Ratio::new(0.3),
        alpha: Cte::new(1.2e-5),
    }
}

fn aluminium() -> ElasticMaterial {
    ElasticMaterial {
        e: Stress::new(70e9),
        nu: Ratio::new(0.33),
        alpha: Cte::new(2.3e-5),
    }
}

/// Given the joint (`bolted_joint.step`, Tet10 at 3 mm, steel bolt, aluminium plates, held 3-2-1 at three plate
/// corners) split along the cut between `bolt_head` and `bolt_nut`, O2's rows and gap force `-F`; when rumi
/// solves it (`structural_static`'s `run_static` with the pretension) and `rumi_ccx` runs the same split mesh
/// with the rows as `*EQUATION` cards and `g` a reference node loaded by the gap force; then the nodal
/// displacements differ by at most `XCHECK_U_REL` (relative L2) and CalculiX's `g` from rumi's by at most
/// `XCHECK_U_REL` relative.
#[test]
#[ignore = "#3312: run_static_gapped and the gap node do not exist until #3313 and #3314; unskipped by #3316"]
fn joint_matches_equation_rows() {
    // oracle: reference CalculiX 2.23 *EQUATION cards written from rumi's rows, `g` a reference node
    // (ADR-0079: the tet reference); the rows are exact, so the runs differ by round-off and print precision
    let runs_root = fresh("pretension_joint");
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/bolt/bolted_joint.step");
    let spec = MeshSpec {
        size: Length::new(JOINT_SIZE_MM),
        order: ElementOrder::Quadratic,
        boolean_tolerance: IMPORT_BOOLEAN.length(),
    };
    let (mesh_run, mesh) = mesh_step_spec(&step, &spec, &runs_root).expect("mesh the joint");

    // The thermal run holding every node at t_ref, the upstream of the static runs.
    let t_ref = Temperature::new(T_REF);
    let regions = ["plate_top", "plate_bottom", "bolt_head", "bolt_nut"];
    let k: BTreeMap<String, Conductivity> = regions
        .iter()
        .map(|r| (r.to_string(), Conductivity::new(10.0)))
        .collect();
    let held = [(JOINT_HELD_FACE.to_string(), t_ref)];
    let thermal = rumi_thermal::run_steady_on_mesh_exporting(
        &mesh,
        &mesh_run.id,
        &rumi_thermal::SteadyLoads {
            fixed: &[],
            fixed_faces: &held,
            convection: &[],
            flux: &[],
            power: &[],
            k: &k,
            q: HeatGeneration::default(),
            source: None,
        },
        ExportDetail::Faces,
        &runs_root,
    )
    .expect("thermal run");

    let materials: BTreeMap<String, ElasticMaterial> = BTreeMap::from([
        ("plate_top".to_string(), aluminium()),
        ("plate_bottom".to_string(), aluminium()),
        ("bolt_head".to_string(), steel()),
        ("bolt_nut".to_string(), steel()),
    ]);
    let zero = Some(Length::new(0.0));
    let [c0, c1, c2] = JOINT_CORNERS_MM;
    let mounts = vec![
        Mount::Point {
            at: point(c0[0], c0[1], c0[2]),
            u: [zero, zero, zero],
        },
        Mount::Point {
            at: point(c1[0], c1[1], c1[2]),
            u: [None, zero, zero],
        },
        Mount::Point {
            at: point(c2[0], c2[1], c2[2]),
            u: [None, None, zero],
        },
    ];
    let body_force = [BodyForce::default(); 3];

    // rumi's side: structural_static's run, the pretension across bolt_head/bolt_nut.
    let pretension = [Pretension {
        between: ["bolt_head".to_string(), "bolt_nut".to_string()],
        force: Force::new(FORCE_N),
    }];
    let run = rumi_run(
        &thermal,
        &StaticInput {
            t_ref,
            materials: &materials,
            body_force,
            rollers: &[],
            mounts: &mounts,
            nodal_stress: false,
        },
        &StaticOptions {
            mesh: Some(&mesh),
            pretension: &pretension,
            ..Default::default()
        },
        &runs_root,
    )
    .expect("rumi pretensioned run");
    let section = read_json(&runs_root.join(run.as_str()).join("pretension.json"));
    let g_rumi = section[0]["g_mm"].as_f64().expect("g_mm");

    // CalculiX's side: the same split, rows and gap force.
    let (split, interface) =
        rumi_mesh::split_interface(&mesh, "bolt_head", "bolt_nut").expect("the cut splits");
    let pairs: Vec<(usize, usize)> = interface
        .copied
        .iter()
        .enumerate()
        .map(|(i, &original)| (interface.first + i, original))
        .collect();
    let normal = rumi_fem::cut_normal(&split, &interface).expect("the cut's normal");
    let rows = rumi_fem::pretension_rows(&pairs, normal, 0);
    let n = split.nodes.len();
    let case = StaticCase {
        t_ref,
        materials,
        body_force,
        rollers: vec![],
        mounts,
    };
    let (u_ccx, g_ccx) = ccx_gapped(
        &split,
        &case,
        &vec![t_ref; n],
        &rows,
        &[Force::new(-FORCE_N)],
        &runs_root,
    );

    let tol = XCHECK_U_REL.ratio().value();
    assert_eq!(g_ccx.len(), 1, "one gap, one g");
    let du = rel_du(&mm(&u_ccx), &rumi_u(&run, &runs_root, n));
    let dg = (g_ccx[0].value() - g_rumi).abs() / g_rumi.abs();
    println!(
        "joint, {n} nodes ({} copies): g rumi {g_rumi:.9e} mm, CalculiX {:.9e} mm, relative |dg| {dg:.3e}; \
         relative L2 |du| {du:.3e} (tolerance {tol:e})",
        pairs.len(),
        g_ccx[0].value()
    );
    assert!(du <= tol, "relative L2 du {du} > {tol}");
    assert!(dg <= tol, "relative dg {dg} > {tol}");
}

fn node(cells: [usize; 3], i: usize, j: usize, k: usize) -> usize {
    (k * (cells[1] + 1) + j) * (cells[0] + 1) + i
}

/// The bar's Hex8 (VTK order, region `block`), cells numbered i fastest then j then k, the z = 0 and z = 100
/// faces as the outward quads `z0` and `z100` (what the rollers select).
fn bar_mesh() -> VolumeMesh {
    let cells = BAR_CELLS;
    let mut nodes = Vec::new();
    for k in 0..=cells[2] {
        for j in 0..=cells[1] {
            for i in 0..=cells[0] {
                let p = [i, j, k].map(|c| c as f64);
                let p = [0, 1, 2].map(|a| p[a] * BAR_MM[a] / cells[a] as f64);
                nodes.push(point(p[0], p[1], p[2]));
            }
        }
    }
    let (mut hexes, mut z0, mut z100) = (Vec::new(), Vec::new(), Vec::new());
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                let n = |a, b, c| node(cells, i + a, j + b, k + c);
                hexes.push([
                    n(0, 0, 0),
                    n(1, 0, 0),
                    n(1, 1, 0),
                    n(0, 1, 0),
                    n(0, 0, 1),
                    n(1, 0, 1),
                    n(1, 1, 1),
                    n(0, 1, 1),
                ]);
                if k == 0 {
                    z0.push([n(0, 0, 0), n(0, 1, 0), n(1, 1, 0), n(1, 0, 0)]);
                }
                if k + 1 == cells[2] {
                    z100.push([n(0, 0, 1), n(1, 0, 1), n(1, 1, 1), n(0, 1, 1)]);
                }
            }
        }
    }
    VolumeMesh {
        nodes,
        regions: vec!["block".into(); hexes.len()],
        hexes,
        boundary_quads: BTreeMap::from([("z0".to_string(), z0), ("z100".to_string(), z100)]),
        ..Default::default()
    }
}

/// `mesh` with the nodes of grid layer `layer` duplicated and every hex above the layer (k >= `layer`) pointed
/// at the copies: the split mesh and the `(copy, original)` pairs. The copies are appended after the nodes.
fn split_layer(mesh: &VolumeMesh, layer: usize) -> (VolumeMesh, Vec<(usize, usize)>) {
    let cells = BAR_CELLS;
    let per_layer = (cells[0] + 1) * (cells[1] + 1);
    let originals: Vec<usize> = (layer * per_layer..(layer + 1) * per_layer).collect();
    let pairs: Vec<(usize, usize)> = originals
        .iter()
        .enumerate()
        .map(|(i, &o)| (mesh.nodes.len() + i, o))
        .collect();
    let mut split = mesh.clone();
    for &(_, original) in &pairs {
        let p = mesh.nodes[original];
        split.nodes.push(p);
    }
    let per_cell_layer = cells[0] * cells[1];
    for (e, hex) in split.hexes.iter_mut().enumerate() {
        if e / per_cell_layer < layer {
            continue;
        }
        for v in hex.iter_mut() {
            if let Some(&(copy, _)) = pairs.iter().find(|&&(_, o)| o == *v) {
                *v = copy;
            }
        }
    }
    (split, pairs)
}

/// Given a structured Hex8 bar 10 x 10 x 100 mm of 5 mm cubes cut at z = 50, ends held axially and 3-2-1; when
/// rumi solves it (the cut layer's nodes duplicated here, `pretension_rows`, gap force `-F`,
/// `solve_elastic_constrained`) and CalculiX runs the undivided `C3D8` bar with `*PRE-TENSION SECTION` on the
/// cut's element faces and `*CLOAD` F on its reference node; then the displacements at every node off the cut
/// differ by at most `XCHECK_U_REL` (relative L2) and CalculiX's opening equals `-g` within `XCHECK_U_REL`
/// relative (the card reports tension as a positive opening, #3106).
#[test]
#[ignore = "#3312: the section card and its run entry do not exist until #3315; unskipped by #3316"]
fn pretension_section_card_on_a_hex_bar() {
    // oracle: reference CalculiX 2.23 *PRE-TENSION SECTION on C3D8 (R10's oracle; exact on hexes, ADR-0079),
    // against rumi's rows on the same mesh with the cut layer duplicated
    let runs_root = fresh("pretension_hex_bar");
    let mesh = bar_mesh();
    let t_ref = Temperature::new(T_REF);
    let material = ElasticMaterial {
        alpha: Cte::new(0.0),
        ..steel()
    };
    let case = StaticCase {
        t_ref,
        materials: BTreeMap::from([("block".to_string(), material)]),
        body_force: [BodyForce::default(); 3],
        rollers: vec![(plane(0.0), Axis::Z), (plane(BAR_MM[2]), Axis::Z)],
        mounts: vec![
            Mount::Point {
                at: point(0.0, 0.0, 0.0),
                u: [Some(Length::new(0.0)), Some(Length::new(0.0)), None],
            },
            Mount::Point {
                at: point(BAR_MM[0], 0.0, 0.0),
                u: [None, Some(Length::new(0.0)), None],
            },
        ],
    };
    let fixed = rumi_structural::constraints(&mesh, &case.rollers, &case.mounts)
        .expect("the ends and the 3-2-1");

    // rumi's side: the layer duplicated, rows u_copy = u_orig + n g, gap force -F.
    let (split, pairs) = split_layer(&mesh, BAR_CUT_LAYER);
    let normal = [Ratio::new(0.0), Ratio::new(0.0), Ratio::new(1.0)];
    let rows = rumi_fem::pretension_rows(&pairs, normal, 0);
    let n = split.nodes.len();
    let temperature = vec![t_ref; n];
    let body = vec![case.body_force; n];
    let loads = Loads {
        temperature: &temperature,
        t_ref,
        body_force: &body,
    };
    let cell_material =
        rumi_mesh::per_region(&split, &case.materials, "material").expect("per_region");
    let rumi = rumi_fem::solve_elastic_constrained(
        &split,
        &cell_material,
        &loads,
        &ExtraLoads::default(),
        &[],
        &fixed,
        &rows,
        &[Force::new(-FORCE_N)],
        &ElasticOptions::default(),
    )
    .expect("rumi constrained solve");
    let g_rumi = rumi.gap[0].value();

    // CalculiX's side: the undivided bar, the card on the cut's faces (the top faces of the cells under it).
    let per_cell_layer = BAR_CELLS[0] * BAR_CELLS[1];
    let cut_cells: Vec<usize> =
        ((BAR_CUT_LAYER - 1) * per_cell_layer..BAR_CUT_LAYER * per_cell_layer).collect();
    let (u_ccx, opening) = ccx_section(
        &mesh,
        &case,
        &vec![t_ref; mesh.nodes.len()],
        &cut_cells,
        normal,
        Force::new(FORCE_N),
        &runs_root,
    );

    let tol = XCHECK_U_REL.ratio().value();
    assert_eq!(opening.len(), 1, "one section, one opening");
    let per_layer = (BAR_CELLS[0] + 1) * (BAR_CELLS[1] + 1);
    let off_cut: Vec<usize> = (0..mesh.nodes.len())
        .filter(|&v| v / per_layer != BAR_CUT_LAYER)
        .collect();
    let pick = |u: &[[f64; 3]]| off_cut.iter().map(|&v| u[v]).collect::<Vec<_>>();
    let u_rumi: Vec<[f64; 3]> = mm(&rumi.u);
    let du = rel_du(&pick(&mm(&u_ccx)), &pick(&u_rumi));
    let d_open = (opening[0].value() + g_rumi).abs() / g_rumi.abs();
    println!(
        "hex bar, {} nodes off the cut: opening CalculiX {:.9e} mm, -g rumi {:.9e} mm, relative {d_open:.3e}; \
         relative L2 |du| {du:.3e} (tolerance {tol:e})",
        off_cut.len(),
        opening[0].value(),
        -g_rumi
    );
    assert!(du <= tol, "relative L2 du {du} > {tol}");
    assert!(d_open <= tol, "opening {opening:?} against -g {g_rumi}");
}
