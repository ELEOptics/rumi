//! R14 (roadmap row `materials-2`, ADR-0065): the request fields `general_materials` of
//! `structural_static` and `conductivity_tensors` of `thermal_steady` reach the core calls: a request with
//! them is the run the core call gives, a request without them is the run it was, and a material that is
//! not one is `invalid_request` before any run or file is looked for.
//!
//! oracle: property same inputs give the same run id (ADR-0010 content hash), so a request and the core
//! call it stands for name one run; spec E8-01 for the request fields, the error kinds and their order
//! (`agent_docs/specs/E8-01-mcp-tools.md`, as amended by this row).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_mcp::call;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{
    Axis, ElasticMaterial, EngineeringConstants, Expansion, ExpansionCurve, ExportDetail,
    FacePlane, GeneralMaterial, MaterialFrame, RunId, StaticInput, StaticOptions, run_static,
};
use rumi_thermal::{ConductivityTensor, SteadyLoads, run_steady_meshed_general};
use serde_json::{Value, json};

/// `two_slab.step` (`fixtures/README.md`): `metal` 10 × 10 × 30 mm under `glass` 10 × 10 × 20 mm.
fn step() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step")
}

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

/// The material axes 1, 2, 3 along the part's z, x, y.
const FRAME: [[f64; 3]; 3] = [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

fn frame() -> MaterialFrame {
    MaterialFrame {
        x: FRAME[0].map(Ratio::new),
        y: FRAME[1].map(Ratio::new),
        z: FRAME[2].map(Ratio::new),
    }
}

/// The glass as a 6 × 6 stiffness, in Pa: isotropic with E = 80 GPa and ν = 0.2, so
/// λ = Eν/((1 + ν)(1 − 2ν)) and µ = E/(2(1 + ν)) (Timoshenko and Goodier, *Theory of Elasticity*, §6).
fn glass_stiffness() -> [[f64; 6]; 6] {
    let (e, nu) = (80e9, 0.2);
    let lambda = e * nu / ((1.0 + nu) * (1.0 - 2.0 * nu));
    let mu = e / (2.0 * (1.0 + nu));
    std::array::from_fn(|i| {
        std::array::from_fn(|j| match (i, j) {
            (i, j) if i == j && i < 3 => lambda + 2.0 * mu,
            (i, j) if i == j => mu,
            (i, j) if i < 3 && j < 3 => lambda,
            _ => 0.0,
        })
    })
}

/// The glass's expansion table, K against an isotropic coefficient in 1/K.
const TABLE: [(f64, f64); 3] = [(290.0, 6e-6), (310.0, 8e-6), (330.0, 9e-6)];

fn isotropic(a: f64) -> [[f64; 3]; 3] {
    [[a, 0.0, 0.0], [0.0, a, 0.0], [0.0, 0.0, a]]
}

/// A `thermal_steady` request on the column with the metal as a conductivity tensor.
fn thermal_request() -> Value {
    json!({
        "mesh": {"step_path": step(), "size_mm": 5.0, "order": "linear"},
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 50.0, "t_k": 320.0}
        ],
        "conductivity_w_per_m_k": {"glass": 1.0},
        "conductivity_tensors": {
            "metal": {
                "k_w_per_m_k": [[40.0, 0.0, 0.0], [0.0, 15.0, 0.0], [0.0, 0.0, 4.0]],
                "frame": FRAME
            }
        }
    })
}

fn spec() -> MeshSpec {
    MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    }
}

fn plane(axis: Axis, at: f64) -> FacePlane {
    FacePlane {
        axis,
        at: Length::new(at),
    }
}

/// The core call `thermal_request` stands for, with `tensors` for the metal or, with none, the metal
/// isotropic at 4 W/(m·K).
fn thermal_direct(runs: &Path, tensor: bool) -> RunId {
    let mut k = BTreeMap::from([("glass".to_string(), Conductivity::new(1.0))]);
    let mut tensors = BTreeMap::new();
    if tensor {
        tensors.insert(
            "metal".to_string(),
            ConductivityTensor::principal([40.0, 15.0, 4.0].map(Conductivity::new), frame()),
        );
    } else {
        k.insert("metal".to_string(), Conductivity::new(4.0));
    }
    run_steady_meshed_general(
        &step(),
        &spec(),
        &SteadyLoads {
            fixed: &[
                (plane(Axis::Z, 0.0), Temperature::new(300.0)),
                (plane(Axis::Z, 50.0), Temperature::new(320.0)),
            ],
            fixed_faces: &[],
            convection: &[],
            flux: &[],
            power: &[],
            k: &k,
            q: HeatGeneration::default(),
            source: None,
        },
        ExportDetail::Faces,
        &tensors,
        runs,
    )
    .expect("direct thermal")
}

/// A `structural_static` request on `thermal`: the metal by its nine engineering constants in a frame,
/// the glass by a 6 × 6 stiffness with an expansion table.
fn structural_request(thermal: &str) -> Value {
    let table: Vec<Value> = TABLE
        .iter()
        .map(|&(t, a)| json!({"t_k": t, "alpha_per_k": isotropic(a)}))
        .collect();
    json!({
        "thermal_run_id": thermal,
        "t_ref_k": 300.0,
        "materials": {},
        "general_materials": {
            "metal": {
                "engineering": {
                    "e_pa": [130e9, 10e9, 8e9],
                    "nu12": 0.28, "nu13": 0.30, "nu23": 0.40,
                    "g12_pa": 5e9, "g23_pa": 3.5e9, "g31_pa": 4.5e9
                },
                "expansion_per_k": [[-0.5e-6, 0.0, 0.0], [0.0, 28e-6, 0.0], [0.0, 0.0, 35e-6]],
                "frame": FRAME
            },
            "glass": {
                "stiffness_pa": glass_stiffness(),
                "expansion_table": table
            }
        },
        "rollers": [
            {"axis": "z", "at_mm": 0.0, "fix": "z"},
            {"axis": "x", "at_mm": 0.0, "fix": "x"},
            {"axis": "y", "at_mm": 0.0, "fix": "y"}
        ]
    })
}

/// The general materials `structural_request` stands for.
fn general() -> BTreeMap<String, GeneralMaterial> {
    let metal = GeneralMaterial {
        stiffness: EngineeringConstants {
            e: [130e9, 10e9, 8e9].map(Stress::new),
            nu12: Ratio::new(0.28),
            nu13: Ratio::new(0.30),
            nu23: Ratio::new(0.40),
            g12: Stress::new(5e9),
            g23: Stress::new(3.5e9),
            g31: Stress::new(4.5e9),
        }
        .stiffness()
        .expect("physical constants"),
        expansion: Expansion::principal([-0.5e-6, 28e-6, 35e-6].map(Cte::new)),
        frame: frame(),
    };
    let table: Vec<(Temperature, Cte)> = TABLE
        .iter()
        .map(|&(t, a)| (Temperature::new(t), Cte::new(a)))
        .collect();
    let glass = GeneralMaterial {
        stiffness: glass_stiffness().map(|row| row.map(Stress::new)),
        expansion: Expansion::Curve(ExpansionCurve::isotropic(&table)),
        frame: MaterialFrame::PART,
    };
    BTreeMap::from([("metal".to_string(), metal), ("glass".to_string(), glass)])
}

fn rollers() -> [(FacePlane, Axis); 3] {
    [
        (plane(Axis::Z, 0.0), Axis::Z),
        (plane(Axis::X, 0.0), Axis::X),
        (plane(Axis::Y, 0.0), Axis::Y),
    ]
}

fn manifest(runs: &Path, run_id: &str) -> Value {
    serde_json::from_slice(
        &std::fs::read(runs.join(run_id).join("manifest.json")).expect("manifest.json"),
    )
    .expect("manifest.json")
}

#[test]
fn requests_with_general_materials_give_the_core_runs() {
    let runs = fresh("requests_with_general_materials_give_the_core_runs");
    let thermal =
        call("thermal_steady", &thermal_request().to_string(), &runs).expect("thermal call");
    let direct = thermal_direct(&runs, true);
    assert_eq!(thermal.run_id, direct.as_str());
    assert!(manifest(&runs, &thermal.run_id)["inputs"]["conductivity_tensor"].is_string());

    let request = structural_request(&thermal.run_id);
    let out = call("structural_static", &request.to_string(), &runs).expect("structural call");
    let none = BTreeMap::new();
    let rollers = rollers();
    let input = StaticInput {
        t_ref: Temperature::new(300.0),
        materials: &none,
        body_force: [BodyForce::default(); 3],
        rollers: &rollers,
        mounts: &[],
        nodal_stress: false,
    };
    let core = run_static(
        &direct,
        &input,
        &rumi_structural::StaticOptions {
            general: Some(&general()),
            ..StaticOptions::default()
        },
        &runs,
    )
    .expect("direct structural");
    assert_eq!(out.run_id, core.as_str());
    assert!(manifest(&runs, &out.run_id)["inputs"]["general_material"].is_string());

    // One region general, the other isotropic the old way: a region is isotropic unless it is in
    // `general_materials`.
    let mut mixed = request.clone();
    mixed["general_materials"]
        .as_object_mut()
        .expect("general_materials")
        .remove("glass");
    mixed["materials"] = json!({"glass": {"e_pa": 80e9, "nu": 0.2, "alpha_per_k": 7e-6}});
    let out = call("structural_static", &mixed.to_string(), &runs).expect("structural call");
    let glass = BTreeMap::from([(
        "glass".to_string(),
        ElasticMaterial {
            e: Stress::new(80e9),
            nu: Ratio::new(0.2),
            alpha: Cte::new(7e-6),
        },
    )]);
    let mut metal = general();
    metal.remove("glass");
    let core = run_static(
        &direct,
        &StaticInput {
            materials: &glass,
            ..input
        },
        &rumi_structural::StaticOptions {
            general: Some(&metal),
            ..StaticOptions::default()
        },
        &runs,
    )
    .expect("direct structural");
    assert_eq!(out.run_id, core.as_str());

    // What the core refuses, by an existing kind: a region with no material at all.
    let mut missing = mixed.clone();
    missing["materials"] = json!({});
    let e = call("structural_static", &missing.to_string(), &runs).expect_err("no glass");
    assert_eq!(e.kind, "unknown_region", "{}", e.detail);
    assert!(e.detail.contains("glass"), "{}", e.detail);
    let mut missing = thermal_request();
    missing["conductivity_w_per_m_k"] = json!({});
    let e = call("thermal_steady", &missing.to_string(), &runs).expect_err("no glass");
    assert_eq!(e.kind, "unknown_region", "{}", e.detail);
    assert!(e.detail.contains("glass"), "{}", e.detail);
}

/// A request without the fields, or with them empty, names the run it named before this row: the run
/// of the core call that takes no general material.
#[test]
fn requests_without_general_materials_name_the_runs_they_did() {
    let runs = fresh("requests_without_general_materials_name_the_runs_they_did");
    let mut request = thermal_request();
    request
        .as_object_mut()
        .expect("request")
        .remove("conductivity_tensors");
    request["conductivity_w_per_m_k"] = json!({"metal": 4.0, "glass": 1.0});
    let plain = call("thermal_steady", &request.to_string(), &runs).expect("thermal call");
    assert_eq!(plain.run_id, thermal_direct(&runs, false).as_str());
    assert!(manifest(&runs, &plain.run_id)["inputs"]["conductivity_tensor"].is_null());
    request["conductivity_tensors"] = json!({});
    let empty = call("thermal_steady", &request.to_string(), &runs).expect("thermal call");
    assert_eq!(empty.run_id, plain.run_id);

    let request = json!({
        "thermal_run_id": plain.run_id,
        "t_ref_k": 300.0,
        "materials": {
            "metal": {"e_pa": 70e9, "nu": 0.33, "alpha_per_k": 2.3e-5},
            "glass": {"e_pa": 80e9, "nu": 0.2, "alpha_per_k": 7e-6}
        },
        "rollers": [
            {"axis": "z", "at_mm": 0.0, "fix": "z"},
            {"axis": "x", "at_mm": 0.0, "fix": "x"},
            {"axis": "y", "at_mm": 0.0, "fix": "y"}
        ]
    });
    let out = call("structural_static", &request.to_string(), &runs).expect("structural call");
    let material = |e: f64, nu: f64, alpha: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(nu),
        alpha: Cte::new(alpha),
    };
    let materials = BTreeMap::from([
        ("metal".to_string(), material(70e9, 0.33, 2.3e-5)),
        ("glass".to_string(), material(80e9, 0.2, 7e-6)),
    ]);
    let rollers = rollers();
    let thermal: RunId = serde_json::from_value(json!(plain.run_id)).expect("run id");
    let core = rumi_structural::run_static(
        &thermal,
        &StaticInput {
            t_ref: Temperature::new(300.0),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &rollers,
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs,
    )
    .expect("direct structural");
    assert_eq!(out.run_id, core.as_str());
    assert!(manifest(&runs, &out.run_id)["inputs"]["general_material"].is_null());
    let mut with_empty = request.clone();
    with_empty["general_materials"] = json!({});
    let empty = call("structural_static", &with_empty.to_string(), &runs).expect("structural call");
    assert_eq!(empty.run_id, out.run_id);
}

/// A material that is not one is `invalid_request` before the run and file lookups (spec E8-01,
/// "Ordering when several apply"): the thermal run named here does not exist and the STEP is missing,
/// and neither is reported. Each request is a good one with one value changed.
#[test]
fn bad_general_material_values_are_refused_before_the_lookups() {
    let runs = fresh("bad_general_material_values_are_refused_before_the_lookups");
    let good = structural_request(&"0".repeat(64));
    let e = call("structural_static", &good.to_string(), &runs).expect_err("no thermal run");
    assert_eq!(
        e.kind, "run_not_found",
        "the good request gets to the lookup: {}",
        e.detail
    );

    let mut asymmetric = glass_stiffness();
    asymmetric[0][1] *= 1.01;
    let falling: Vec<Value> = [(290.0, 6e-6), (280.0, 8e-6), (330.0, 9e-6)]
        .iter()
        .map(|&(t, a)| json!({"t_k": t, "alpha_per_k": isotropic(a)}))
        .collect();
    let above: Vec<Value> = [(310.0, 6e-6), (330.0, 9e-6)]
        .iter()
        .map(|&(t, a)| json!({"t_k": t, "alpha_per_k": isotropic(a)}))
        .collect();
    let mut indefinite = glass_stiffness();
    indefinite[3][3] = -1e9;
    let cases: Vec<(&str, &str, Value, &str)> = vec![
        (
            "an asymmetric stiffness",
            "/general_materials/glass/stiffness_pa",
            json!(asymmetric),
            "not symmetric",
        ),
        (
            "a stiffness that is not positive definite",
            "/general_materials/glass/stiffness_pa",
            json!(indefinite),
            "positive definite",
        ),
        (
            "a frame that is not orthonormal",
            "/general_materials/metal/frame",
            json!([[0.0, 0.0, 1.0], [1.0, 0.1, 0.0], [0.0, 1.0, 0.0]]),
            "orthonormal",
        ),
        (
            "a left-handed frame",
            "/general_materials/metal/frame",
            json!([[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]),
            "right-handed",
        ),
        (
            "a table that is not increasing",
            "/general_materials/glass/expansion_table",
            json!(falling),
            "strictly increasing",
        ),
        (
            "a table that does not hold t_ref_k",
            "/general_materials/glass/expansion_table",
            json!(above),
            "300",
        ),
        (
            "an asymmetric expansion",
            "/general_materials/metal/expansion_per_k",
            json!([[1e-6, 1e-7, 0.0], [0.0, 1e-6, 0.0], [0.0, 0.0, 1e-6]]),
            "not symmetric",
        ),
        (
            "engineering constants that are no solid",
            "/general_materials/metal/engineering/nu23",
            json!(5.0),
            "positive definite",
        ),
        (
            "a region in both maps",
            "/materials",
            json!({"glass": {"e_pa": 80e9, "nu": 0.2, "alpha_per_k": 7e-6}}),
            "both",
        ),
    ];
    for (what, pointer, value, names) in cases {
        let mut request = good.clone();
        *request.pointer_mut(pointer).expect(pointer) = value;
        let e = call("structural_static", &request.to_string(), &runs).expect_err(what);
        assert_eq!(e.kind, "invalid_request", "{what}: {}", e.detail);
        assert!(e.detail.contains(names), "{what}: {}", e.detail);
        let region = if pointer.contains("metal") {
            "metal"
        } else {
            "glass"
        };
        assert!(
            e.detail.contains(region),
            "{what} names the region: {}",
            e.detail
        );
    }
    // Exactly one stiffness and exactly one expansion.
    for (what, pointer, key, value) in [
        (
            "two stiffnesses",
            "/general_materials/metal",
            "stiffness_pa",
            json!(glass_stiffness()),
        ),
        (
            "two expansions",
            "/general_materials/glass",
            "expansion_per_k",
            json!(isotropic(7e-6)),
        ),
    ] {
        let mut request = good.clone();
        request.pointer_mut(pointer).expect(pointer)[key] = value;
        let e = call("structural_static", &request.to_string(), &runs).expect_err(what);
        assert_eq!(e.kind, "invalid_request", "{what}: {}", e.detail);
        assert!(e.detail.contains("exactly one"), "{what}: {}", e.detail);
    }
    for (what, pointer, key) in [
        ("no stiffness", "/general_materials/glass", "stiffness_pa"),
        (
            "no expansion",
            "/general_materials/glass",
            "expansion_table",
        ),
    ] {
        let mut request = good.clone();
        request
            .pointer_mut(pointer)
            .and_then(Value::as_object_mut)
            .expect(pointer)
            .remove(key);
        let e = call("structural_static", &request.to_string(), &runs).expect_err(what);
        assert_eq!(e.kind, "invalid_request", "{what}: {}", e.detail);
        assert!(e.detail.contains("exactly one"), "{what}: {}", e.detail);
    }
    // An unknown field of a new object is refused as every unknown field is.
    let mut request = good.clone();
    request["general_materials"]["glass"]["stiffness_gpa"] = json!(1.0);
    let e = call("structural_static", &request.to_string(), &runs).expect_err("unknown field");
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);

    // The thermal tool: the STEP does not exist, and the tensor is refused first.
    let mut good = thermal_request();
    good["mesh"]["step_path"] = json!(step().with_file_name("no_such_part.step"));
    let e = call("thermal_steady", &good.to_string(), &runs).expect_err("no STEP");
    assert_eq!(
        e.kind, "step_not_found",
        "the good request gets to the lookup: {}",
        e.detail
    );
    let cases: Vec<(&str, &str, Value, &str)> = vec![
        (
            "an asymmetric conductivity",
            "/conductivity_tensors/metal/k_w_per_m_k",
            json!([[40.0, 1.0, 0.0], [0.0, 15.0, 0.0], [0.0, 0.0, 4.0]]),
            "not symmetric",
        ),
        (
            "a conductivity that is not positive definite",
            "/conductivity_tensors/metal/k_w_per_m_k",
            json!([[40.0, 0.0, 0.0], [0.0, -15.0, 0.0], [0.0, 0.0, 4.0]]),
            "positive definite",
        ),
        (
            "a frame that is not orthonormal",
            "/conductivity_tensors/metal/frame",
            json!([[0.0, 0.0, 1.0], [1.0, 0.1, 0.0], [0.0, 1.0, 0.0]]),
            "orthonormal",
        ),
        (
            "a region in both maps",
            "/conductivity_w_per_m_k",
            json!({"metal": 4.0, "glass": 1.0}),
            "both",
        ),
    ];
    for (what, pointer, value, names) in cases {
        let mut request = good.clone();
        *request.pointer_mut(pointer).expect(pointer) = value;
        let e = call("thermal_steady", &request.to_string(), &runs).expect_err(what);
        assert_eq!(e.kind, "invalid_request", "{what}: {}", e.detail);
        assert!(
            e.detail.contains(names) && e.detail.contains("metal"),
            "{what}: {}",
            e.detail
        );
    }
    assert!(
        !runs.exists() || std::fs::read_dir(&runs).expect("runs").count() == 0,
        "no run is written"
    );
}
