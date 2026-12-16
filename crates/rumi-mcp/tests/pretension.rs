//! R10 (roadmap row AV, plan #3304): a bolt's pretension through `structural_static`: a tension `F` on a cut
//! through a solid, the cut named by its two regions (`pretension: [{"between": [a, b], "force_n": F}]`).
//! These tests are written ignored (#3305) and call the entry as the request will name it; they run at the
//! unskip (#3311), when the joint's fixture (#3309) and the field (#3308) exist.
//!
//! oracle: closed-form the pretensioned bar (ADR-0079: `g = -F L / (E A)`, uniform `F / A`, each end's reaction
//! `F`) and the shank's mean section stress `F / A`; property a pretension is self-equilibrated (the supports
//! carry nothing); spec `split_interface`'s refusals and ADR-0079's fixed-slave rule

use std::path::{Path, PathBuf};

use rumi_core::Length;
use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, MPC_ROUND_OFF_REL, PRETENSION_SHANK_REL};
use rumi_mcp::call;
use rumi_mesh::split_interface;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
use serde_json::{Value, json};

/// The pretension, in N.
const FORCE_N: f64 = 1000.0;
/// The bar's Young's modulus (Pa), Poisson's ratio, length (mm) and section area (mm^2): `two_slab.step`'s
/// 10 x 10 x 50 mm.
const BAR_E_PA: f64 = 200e9;
const BAR_NU: f64 = 0.3;
const BAR_LENGTH_MM: f64 = 50.0;
const BAR_AREA_MM2: f64 = 100.0;
/// The z of the cut between `metal` and `glass`, in mm.
const BAR_CUT_Z_MM: f64 = 30.0;

/// The joint's STEP (#3309, `bolted_joint.py`): the plane of the cut between `bolt_head` and `bolt_nut`, the
/// face the thermal run holds, the mesh size and the three plate corners the mounts hold.
const JOINT_CUT_Z_MM: f64 = 5.0;
/// The z of the plates' interface, in mm.
const JOINT_PLATE_INTERFACE_Z_MM: f64 = 10.0;
const JOINT_SIZE_MM: f64 = 3.0;
const JOINT_HELD_FACE: &str = "plate_bottom:bottom";
const JOINT_CORNERS_MM: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [0.0, 40.0, 0.0]];

fn runs(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A scratch copy of `two_slab.step` with its face map and one more name, `glass:side`: the glass's `x = 0` face,
/// which touches the cut along an edge.
fn bar_step(name: &str) -> PathBuf {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-step"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    std::fs::copy(fixtures.join("two_slab.step"), dir.join("two_slab.step")).expect("copy step");
    let mut faces: Value =
        serde_json::from_slice(&std::fs::read(fixtures.join("two_slab.faces.json")).expect("map"))
            .expect("face map");
    faces["glass:side"] = json!([0.0, 5.0, 40.0]);
    std::fs::write(dir.join("two_slab.faces.json"), faces.to_string()).expect("write map");
    dir.join("two_slab.step")
}

fn joint_step() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bolt/bolted_joint.step")
}

/// A `thermal_steady` run holding every node at 300 K, on `step`; its run id.
fn thermal_at_t_ref(step: &Path, size_mm: f64, held: Value, root: &Path) -> String {
    let regions: Vec<&str> = if step.ends_with("two_slab.step") {
        vec!["metal", "glass"]
    } else {
        vec!["plate_top", "plate_bottom", "bolt_head", "bolt_nut"]
    };
    let k: serde_json::Map<String, Value> = regions
        .iter()
        .map(|r| (r.to_string(), json!(10.0)))
        .collect();
    let mut request = json!({
        "mesh": {"step_path": step, "size_mm": size_mm, "order": "quadratic"},
        "fixed": [],
        "conductivity_w_per_m_k": k,
    });
    request
        .as_object_mut()
        .expect("request")
        .extend(held.as_object().expect("held").clone());
    call("thermal_steady", &request.to_string(), root)
        .expect("thermal call")
        .run_id
}

fn bar_thermal(step: &Path, root: &Path) -> String {
    let held = json!({"fixed": [
        {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
        {"axis": "z", "at_mm": 50.0, "t_k": 300.0}
    ]});
    thermal_at_t_ref(step, 5.0, held, root)
}

/// The bar's `structural_static` request: the same steel-like material in both regions, z = 0 and z = 50 held
/// axially, lateral 3-2-1 on z = 0, `export: regions`, and `pretension`.
fn bar_request(thermal: &str, pretension: Value) -> Value {
    let steel = json!({"e_pa": BAR_E_PA, "nu": BAR_NU, "alpha_per_k": 1.2e-5});
    json!({
        "thermal_run_id": thermal,
        "t_ref_k": 300.0,
        "materials": {"metal": steel, "glass": steel},
        "rollers": [
            {"axis": "z", "at_mm": 0.0, "fix": "z"},
            {"axis": "z", "at_mm": 50.0, "fix": "z"}
        ],
        "mounts": [
            {"at_mm": [0.0, 0.0, 0.0], "u_mm": [0.0, 0.0, null]},
            {"at_mm": [10.0, 0.0, 0.0], "u_mm": [null, 0.0, null]}
        ],
        "export": "regions",
        "pretension": pretension,
    })
}

fn read(root: &Path, run: &str, file: &str) -> Value {
    let path = root.join(run).join(file);
    serde_json::from_slice(
        &std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn f(v: &Value) -> f64 {
    v.as_f64().expect("a number")
}

/// Given the bar (`two_slab.step`, both regions steel, held at `t_ref`, z = 0 and z = 50 held axially, lateral
/// 3-2-1 on z = 0) and a pretension of 1000 N across `metal`/`glass`; when `structural_static` runs; then
/// `pretension.json`'s `g_mm` is `-F L / (E A)` = -2.5e-3 mm, every node's stress is `F / A` along z and 0 in the
/// other five components, the displacement is the closed-form field, and the z = 0 and z = 50 rollers carry
/// `-F` and `+F`, each within `MPC_ROUND_OFF_REL`.
/// oracle: closed-form the pretensioned bar (ADR-0079, Decision; #3059: 7.1e-15)
#[test]
#[ignore = "#3305: the `pretension` request field arrives with #3308 and is unskipped by #3311"]
fn pretensioned_bar_matches_the_closed_form() {
    let root = runs("pretensioned_bar_matches_the_closed_form");
    let step = bar_step("pretensioned_bar_matches_the_closed_form");
    let thermal = bar_thermal(&step, &root);
    let request = bar_request(
        &thermal,
        json!([{"between": ["metal", "glass"], "force_n": FORCE_N}]),
    );
    let out = call("structural_static", &request.to_string(), &root).expect("structural call");
    let tol = MPC_ROUND_OFF_REL.ratio().value();

    let eps = FORCE_N / (BAR_E_PA * 1e-6 * BAR_AREA_MM2); // E in N/mm^2
    let g_mm = -FORCE_N * BAR_LENGTH_MM / (BAR_E_PA * 1e-6 * BAR_AREA_MM2);
    let sections = read(&root, &out.run_id, "pretension.json");
    assert_eq!(sections.as_array().expect("an array").len(), 1);
    assert!(
        (f(&sections[0]["g_mm"]) - g_mm).abs() <= tol * g_mm.abs(),
        "{sections}"
    );

    let export = read(&root, &out.run_id, "export.json");
    let sigma_zz = FORCE_N / (BAR_AREA_MM2 * 1e-6); // Pa
    for (region, z_shift) in [("metal", 0.0), ("glass", BAR_LENGTH_MM)] {
        let r = &export["regions"][region];
        let xyz = r["xyz_mm"].as_array().expect("xyz_mm");
        let u = r["u_mm"].as_array().expect("u_mm");
        let sigma = r["sigma_Pa"].as_array().expect("sigma_Pa");
        assert!(!xyz.is_empty() && xyz.len() == u.len() && u.len() == sigma.len());
        for ((x, u), s) in xyz.iter().zip(u).zip(sigma) {
            let expected = [
                -BAR_NU * eps * f(&x[0]),
                -BAR_NU * eps * f(&x[1]),
                eps * (f(&x[2]) - z_shift),
            ];
            for c in 0..3 {
                assert!(
                    (f(&u[c]) - expected[c]).abs() <= tol * eps * BAR_LENGTH_MM,
                    "{region} u[{c}] at {x}: {} against {}",
                    u[c],
                    expected[c]
                );
            }
            for c in 0..6 {
                let want = if c == 2 { sigma_zz } else { 0.0 };
                assert!(
                    (f(&s[c]) - want).abs() <= tol * sigma_zz,
                    "{region} sigma[{c}] at {x}: {s}"
                );
            }
        }
    }
    let reactions = export["reactions"].as_array().expect("reactions");
    let roller_z = |i: u64| {
        let r = reactions
            .iter()
            .find(|r| r["kind"] == "roller" && r["index"] == i)
            .expect("roller");
        f(&r["force_N"][2])
    };
    assert!(
        (roller_z(0) + FORCE_N).abs() <= tol * FORCE_N,
        "z = 0 roller {}",
        roller_z(0)
    );
    assert!(
        (roller_z(1) - FORCE_N).abs() <= tol * FORCE_N,
        "z = 50 roller {}",
        roller_z(1)
    );
}

/// Given the joint (`fixtures/step/bolt/bolted_joint.step`, plates and bolt, held 3-2-1 at three plate corners)
/// and a pretension of 1000 N across `bolt_head`/`bolt_nut`; when `structural_static` runs (`export: regions`);
/// then `g_mm` < 0, the mean stress normal to the cut (each cut triangle's mean of its three corners' `sigma_Pa`
/// in `bolt_head`, weighted by the triangle's area) is printed against `F / A`, A the cut's mesh area from
/// `pretension.json`, and every mount's force is 0 within `MPC_ROUND_OFF_REL * F`. The bound line on the mean
/// comes with `PRETENSION_SHANK_REL` (#3310).
/// oracle: closed-form section stress `F / A` (equilibrium of the cut); property self-equilibrium
#[test]
#[ignore = "#3305: needs the joint fixture (#3309), the `pretension` field (#3308) and the bound (#3310); unskipped by #3311"]
fn joint_shank_carries_f_over_a() {
    let root = runs("joint_shank_carries_f_over_a");
    let held = json!({"fixed_faces": [{"face": JOINT_HELD_FACE, "t_k": 300.0}]});
    let thermal = thermal_at_t_ref(&joint_step(), JOINT_SIZE_MM, held, &root);
    let steel = json!({"e_pa": 200e9, "nu": 0.3, "alpha_per_k": 1.2e-5});
    let aluminium = json!({"e_pa": 70e9, "nu": 0.33, "alpha_per_k": 2.3e-5});
    let request = json!({
        "thermal_run_id": thermal,
        "t_ref_k": 300.0,
        "materials": {
            "plate_top": aluminium, "plate_bottom": aluminium, "bolt_head": steel, "bolt_nut": steel
        },
        "rollers": [],
        "mounts": [
            {"at_mm": JOINT_CORNERS_MM[0], "u_mm": [0.0, 0.0, 0.0]},
            {"at_mm": JOINT_CORNERS_MM[1], "u_mm": [null, 0.0, 0.0]},
            {"at_mm": JOINT_CORNERS_MM[2], "u_mm": [null, null, 0.0]}
        ],
        "export": "regions",
        "pretension": [{"between": ["bolt_head", "bolt_nut"], "force_n": FORCE_N}]
    });
    let out = call("structural_static", &request.to_string(), &root).expect("structural call");
    let section = read(&root, &out.run_id, "pretension.json")[0].clone();
    assert!(f(&section["g_mm"]) < 0.0, "{section}");
    let area = f(&section["area_mm2"]);
    let n: Vec<f64> = section["normal"]
        .as_array()
        .expect("normal")
        .iter()
        .map(f)
        .collect();

    let export = read(&root, &out.run_id, "export.json");
    let head = &export["regions"]["bolt_head"];
    let nodes: Vec<u64> = head["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .map(|v| v.as_u64().expect("id"))
        .collect();
    let at = |id: u64| {
        nodes
            .iter()
            .position(|&n| n == id)
            .expect("a node of the region")
    };
    let on_cut = |p: &Value| (f(&p[2]) - JOINT_CUT_Z_MM).abs() <= COINCIDENT.length().value();
    // sigma_nn = n . sigma . n, sigma in Voigt [xx, yy, zz, xy, yz, zx].
    let sigma_nn = |s: &Value| {
        let v = |i: usize| f(&s[i]);
        n[0] * n[0] * v(0)
            + n[1] * n[1] * v(1)
            + n[2] * n[2] * v(2)
            + 2.0 * (n[0] * n[1] * v(3) + n[1] * n[2] * v(4) + n[2] * n[0] * v(5))
    };
    let (mut weighted, mut total) = (0.0, 0.0);
    for cell in head["cells"]["tet10"].as_array().expect("tet10 cells") {
        let corners: Vec<usize> = cell.as_array().expect("cell")[..4]
            .iter()
            .map(|v| at(v.as_u64().expect("id")))
            .collect();
        for skip in 0..4 {
            let tri: Vec<usize> = (0..4).filter(|&k| k != skip).map(|k| corners[k]).collect();
            let xyz: Vec<&Value> = tri.iter().map(|&k| &head["xyz_mm"][k]).collect();
            if !xyz.iter().all(|p| on_cut(p)) {
                continue;
            }
            let d = |a: &Value, b: &Value| [0, 1, 2].map(|c| f(&b[c]) - f(&a[c]));
            let (e1, e2) = (d(xyz[0], xyz[1]), d(xyz[0], xyz[2]));
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let a = 0.5 * cross.iter().map(|c| c * c).sum::<f64>().sqrt();
            let mean = tri
                .iter()
                .map(|&k| sigma_nn(&head["sigma_Pa"][k]))
                .sum::<f64>()
                / 3.0;
            weighted += a * mean;
            total += a;
        }
    }
    assert!(total > 0.0, "no cut triangle found in bolt_head");
    let shank_pa = weighted / total;
    let want_pa = FORCE_N / (area * 1e-6);
    let miss = (shank_pa - want_pa).abs() / want_pa;
    println!("shank stress {shank_pa} Pa against F/A {want_pa} Pa: miss {miss}");
    assert!(
        miss <= PRETENSION_SHANK_REL.ratio().value(),
        "shank stress {shank_pa} Pa against F/A {want_pa} Pa: miss {miss}"
    );

    let tol = MPC_ROUND_OFF_REL.ratio().value() * FORCE_N;
    for r in export["reactions"]
        .as_array()
        .expect("reactions")
        .iter()
        .filter(|r| r["kind"] == "mount")
    {
        for c in 0..3 {
            assert!(
                f(&r["force_N"][c]).abs() <= tol,
                "mount {}: {}",
                r["index"],
                r["force_N"]
            );
        }
    }
}

/// `structural_static` on `thermal` with `pretension`; its `invalid_request` detail.
fn refused(request: &Value, root: &Path) -> String {
    let e = call("structural_static", &request.to_string(), root).expect_err("a refusal");
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
    e.detail
}

/// Given the joint, when the pretension names two regions that share no face (`bolt_nut`, `plate_top`), the same
/// region twice, or a region the mesh lacks; a pair a bond also names; a `force_n` that is not positive; and,
/// given the bar, a `Face` mount on a glass face that touches the cut; then `structural_static` fails
/// `invalid_request` naming `pretension[0]` and what is wrong (the regions, `share no face`, `bonds[0]`, the
/// mount), a bad force before anything is read.
/// oracle: spec `split_interface`'s refusals (`rumi-mesh/src/interface.rs`) and ADR-0079's fixed-slave rule
#[test]
#[ignore = "#3305: needs the joint fixture (#3309) and the `pretension` field (#3307, #3308); unskipped by #3311"]
fn a_cut_that_does_not_split_is_refused() {
    let root = runs("a_cut_that_does_not_split_is_refused");
    let held = json!({"fixed_faces": [{"face": JOINT_HELD_FACE, "t_k": 300.0}]});
    let thermal = thermal_at_t_ref(&joint_step(), JOINT_SIZE_MM, held, &root);
    let steel = json!({"e_pa": 200e9, "nu": 0.3, "alpha_per_k": 1.2e-5});
    let joint = |pretension: Value| {
        json!({
            "thermal_run_id": thermal,
            "t_ref_k": 300.0,
            "materials": {
                "plate_top": steel, "plate_bottom": steel, "bolt_head": steel, "bolt_nut": steel
            },
            "rollers": [],
            "mounts": [
                {"at_mm": JOINT_CORNERS_MM[0], "u_mm": [0.0, 0.0, 0.0]},
                {"at_mm": JOINT_CORNERS_MM[1], "u_mm": [null, 0.0, 0.0]},
                {"at_mm": JOINT_CORNERS_MM[2], "u_mm": [null, null, 0.0]}
            ],
            "pretension": pretension
        })
    };
    let pair = |a: &str, b: &str| json!([{"between": [a, b], "force_n": FORCE_N}]);

    let detail = refused(&joint(pair("bolt_nut", "plate_top")), &root);
    for part in ["pretension[0]", "bolt_nut", "plate_top", "share no face"] {
        assert!(detail.contains(part), "{part} missing from: {detail}");
    }
    let detail = refused(&joint(pair("bolt_head", "bolt_head")), &root);
    assert!(
        detail.contains("pretension[0]") && detail.contains("bolt_head"),
        "{detail}"
    );
    let detail = refused(&joint(pair("bolt_head", "no_such_region")), &root);
    assert!(
        detail.contains("pretension[0]") && detail.contains("no_such_region"),
        "{detail}"
    );

    let mut bonded = joint(pair("bolt_head", "bolt_nut"));
    bonded["bonds"] = json!([{
        "between": ["bolt_head", "bolt_nut"],
        "k_n_pa_per_m": 2e12, "k_s_pa_per_m": 5e11, "thickness_mm": 0.1, "alpha_per_k": 2e-4
    }]);
    let detail = refused(&bonded, &root);
    assert!(
        detail.contains("pretension[0]") && detail.contains("bonds[0]"),
        "{detail}"
    );

    // A force that is not positive and finite is refused before any run or file is looked for.
    for force in [0.0, -1000.0] {
        let mut request = joint(json!([{"between": ["bolt_head", "bolt_nut"], "force_n": force}]));
        request["thermal_run_id"] = json!("no-such-run");
        let detail = refused(&request, &root);
        assert!(
            detail.contains("pretension[0]") && detail.contains("force_n"),
            "{detail}"
        );
    }

    // The bar: a mount holding the glass side's face fixes the cut's copies.
    let step = bar_step("a_cut_that_does_not_split_is_refused");
    let bar = bar_thermal(&step, &root);
    let mut request = bar_request(
        &bar,
        json!([{"between": ["metal", "glass"], "force_n": FORCE_N}]),
    );
    request["mounts"] = json!([{"face": "glass:side", "u_mm": [0.0, null, null]}]);
    let detail = refused(&request, &root);
    assert!(
        detail.contains("pretension[0]") && detail.contains("glass:side"),
        "{detail}"
    );
    let _ = BAR_CUT_Z_MM;
}

/// Given the scripted joint (`bolted_joint.step`) meshed by Gmsh as Tet10; when `bolt_head` and `bolt_nut` are
/// split; then the mesh has the regions `plate_top`, `plate_bottom`, `bolt_head` and `bolt_nut`, the split
/// succeeds, and every node of every shared triangle lies on the cut plane within `COINCIDENT`.
/// oracle: property the cut is the plane `z = JOINT_CUT_Z_MM`
#[test]
fn bolted_joint_meshes_with_its_cut() {
    let root = runs("bolted_joint_meshes_with_its_cut");
    let spec = MeshSpec {
        size: Length::new(JOINT_SIZE_MM),
        order: ElementOrder::Quadratic,
        boolean_tolerance: IMPORT_BOOLEAN.length(),
    };
    let (_, mesh) = mesh_step_spec(&joint_step(), &spec, &root).expect("the joint meshes");
    let regions: std::collections::BTreeSet<&str> =
        mesh.regions.iter().map(String::as_str).collect();
    assert_eq!(
        regions.into_iter().collect::<Vec<_>>(),
        ["bolt_head", "bolt_nut", "plate_bottom", "plate_top"]
    );
    let (_, interface) = split_interface(&mesh, "bolt_head", "bolt_nut").expect("the cut splits");
    assert!(!interface.a_side.is_empty());
    // The head is the side above the cut, the nut the side below.
    let tol = COINCIDENT.length().value();
    for (tet, region) in mesh.tets.iter().zip(&mesh.regions) {
        let z = mesh.nodes[tet[0]].z.value();
        match region.as_str() {
            "bolt_head" => assert!(z >= JOINT_CUT_Z_MM - tol, "head tet at z = {z}"),
            "bolt_nut" => assert!(z <= JOINT_CUT_Z_MM + tol, "nut tet at z = {z}"),
            "plate_top" => assert!(
                z >= JOINT_PLATE_INTERFACE_Z_MM - tol,
                "top plate tet at z = {z}"
            ),
            "plate_bottom" => assert!(
                z <= JOINT_PLATE_INTERFACE_Z_MM + tol,
                "bottom plate tet at z = {z}"
            ),
            other => panic!("{other}"),
        }
    }
    for tri in interface.a_side.iter().chain(&interface.a_mids).flatten() {
        let z = mesh.nodes[*tri].z.value();
        assert!(
            (z - JOINT_CUT_Z_MM).abs() <= COINCIDENT.length().value(),
            "node {tri} at z = {z}"
        );
    }
}

/// Given a request whose `pretension` has a `force_n` of 0, then -1000, on a thermal run that does not exist; when
/// `structural_static` runs; then it fails `invalid_request` with the detail `pretension[0]: force_n must be
/// positive and finite`, before the run is looked up.
/// oracle: spec the plan's #3308 invocation (`"force_n": 0` prints that error)
#[test]
fn force_must_be_positive() {
    let root = runs("force_must_be_positive");
    for force in [0.0, -FORCE_N] {
        let request = bar_request(
            "no-such-run",
            json!([{"between": ["metal", "glass"], "force_n": force}]),
        );
        assert_eq!(
            refused(&request, &root),
            "pretension[0]: force_n must be positive and finite"
        );
    }
}
