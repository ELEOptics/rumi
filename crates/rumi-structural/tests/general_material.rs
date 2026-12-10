//! Roadmap row `materials-2` (R14, ADR-0065): general materials per region through the structural run.
//!
//! oracle: closed-form a laterally held two-part column at a uniform temperature. With u_x = u_y = 0 on
//! the four sides and σ_zz = 0 (the top is free), each part's lateral stresses solve
//! `S_xx σ_xx + S_xy σ_yy = −ε_th,x`, `S_xy σ_xx + S_yy σ_yy = −ε_th,y` with S its compliance in the
//! part's axes, and its axial strain is `ε_zz = S_zx σ_xx + S_zy σ_yy + ε_th,z`; for the isotropic part
//! that is `ε_th (1 + ν)/(1 − ν)` with `σ_xx = σ_yy = −E ε_th/(1 − ν)`. An orthotropic part whose axes
//! are the part's (in any order) has no shear coupling, so the 1D field satisfies the 3D equations and
//! is piecewise linear with the interface a mesh face: exact for Tet4 and Tet10. ε_th is α ΔT per axis,
//! or the area under the expansion table. And closed-form free expansion per material axis in a frame
//! turned 30 degrees (`u = H x`, `rumi-fem/tests/general_material.rs`). Property ADR-0010: a run id is the
//! hash of its inputs, and the general materials are an input only when given.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{
    BodyForce, Conductivity, Cte, Error, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mesh::FullExport;
use rumi_structural::{
    Axis, ElasticMaterial, EngineeringConstants, Expansion, ExpansionCurve, ExportDetail,
    FacePlane, GeneralMaterial, MaterialFrame, Mount, RunId, StaticInput, StaticOptions,
    run_static,
};
use rumi_thermal::{ElementOrder, MeshSpec};
use serde_json::Value;

use common::{read_json, upstream_of};

const T_REF: f64 = 300.0;
const T_HOT: f64 = 320.0;
const DT: f64 = T_HOT - T_REF;
/// metal 10 × 10 × 30 mm under glass 10 × 10 × 20 mm, touching on z = 30 mm (`fixtures/README.md`).
const L_METAL: f64 = 30.0;
const HEIGHT: f64 = 50.0;
const SIDE: f64 = 10.0;

/// The orthotropic part: moduli in Pa along its material axes 1, 2, 3, and its expansion in 1/K.
const E: [f64; 3] = [130e9, 10e9, 8e9];
const NU12: f64 = 0.28;
const NU13: f64 = 0.30;
const NU23: f64 = 0.40;
const ALPHA: [f64; 3] = [-0.5e-6, 28e-6, 35e-6];

/// The isotropic part.
const E_GLASS: f64 = 80e9;
const NU_GLASS: f64 = 0.2;
const ALPHA_GLASS: f64 = 7e-6;
/// The glass's expansion table, K against 1/K: 7e-6 at 300 K and 8.5e-6 at 320 K, so the area from
/// 300 K to 320 K is 10 × (7 + 8)/2 + 10 × (8 + 8.5)/2 = 157.5, in 1e-6.
const GLASS_TABLE: [(f64, f64); 3] = [(290.0, 6e-6), (310.0, 8e-6), (330.0, 9e-6)];
const GLASS_TABLE_STRAIN: f64 = 157.5e-6;

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn plane(axis: Axis, at: f64) -> FacePlane {
    FacePlane {
        axis,
        at: Length::new(at),
    }
}

/// The column at a uniform `T_HOT`: both ends held at it.
fn thermal(order: ElementOrder, runs_root: &Path) -> RunId {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let hot = Temperature::new(T_HOT);
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(1.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    rumi_thermal::run_steady_meshed(
        &step,
        &MeshSpec {
            size: Length::new(5.0),
            order,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        },
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, HEIGHT), hot)],
        &[],
        &k,
        HeatGeneration::default(),
        runs_root,
    )
    .expect("thermal run")
}

/// Rollers on the base (u_z) and on all four sides (u_x, u_y).
fn rollers() -> [(FacePlane, Axis); 5] {
    [
        (plane(Axis::Z, 0.0), Axis::Z),
        (plane(Axis::X, 0.0), Axis::X),
        (plane(Axis::X, SIDE), Axis::X),
        (plane(Axis::Y, 0.0), Axis::Y),
        (plane(Axis::Y, SIDE), Axis::Y),
    ]
}

fn glass() -> ElasticMaterial {
    ElasticMaterial {
        e: Stress::new(E_GLASS),
        nu: Ratio::new(NU_GLASS),
        alpha: Cte::new(ALPHA_GLASS),
    }
}

/// The frame whose x, y, z axes are the part's axes `along[0]`, `along[1]`, `along[2]` (0 = x, 1 = y,
/// 2 = z): a cyclic order is right-handed.
fn frame_along(along: [usize; 3]) -> MaterialFrame {
    let unit = |a: usize| std::array::from_fn(|i| Ratio::new(if i == a { 1.0 } else { 0.0 }));
    MaterialFrame {
        x: unit(along[0]),
        y: unit(along[1]),
        z: unit(along[2]),
    }
}

fn orthotropic(frame: MaterialFrame) -> GeneralMaterial {
    GeneralMaterial {
        stiffness: EngineeringConstants {
            e: E.map(Stress::new),
            nu12: Ratio::new(NU12),
            nu13: Ratio::new(NU13),
            nu23: Ratio::new(NU23),
            g12: Stress::new(5e9),
            g23: Stress::new(3.5e9),
            g31: Stress::new(4.5e9),
        }
        .stiffness()
        .expect("physical constants"),
        expansion: Expansion::principal(ALPHA.map(Cte::new)),
        frame,
    }
}

/// The compliance entry `S_ab` of the orthotropic part along its material axes `a`, `b` (0, 1, 2).
fn compliance(a: usize, b: usize) -> f64 {
    let (a, b) = (a.min(b), a.max(b));
    match (a, b) {
        (0, 0) => 1.0 / E[0],
        (1, 1) => 1.0 / E[1],
        (2, 2) => 1.0 / E[2],
        (0, 1) => -NU12 / E[0],
        (0, 2) => -NU13 / E[0],
        (1, 2) => -NU23 / E[1],
        _ => unreachable!(),
    }
}

/// The laterally held column's `(ε_zz, σ_xx, σ_yy)` for a part whose compliance along the part's x, y, z
/// is `s(i, j)` and whose thermal strain along them is `eps_th`: the 2 × 2 solve of the header.
fn held(s: impl Fn(usize, usize) -> f64, eps_th: [f64; 3]) -> (f64, f64, f64) {
    let det = s(0, 0) * s(1, 1) - s(0, 1) * s(0, 1);
    let sxx = (-eps_th[0] * s(1, 1) + eps_th[1] * s(0, 1)) / det;
    let syy = (-eps_th[1] * s(0, 0) + eps_th[0] * s(0, 1)) / det;
    (s(2, 0) * sxx + s(2, 1) * syy + eps_th[2], sxx, syy)
}

fn isotropic_held(eps_th: f64) -> (f64, f64, f64) {
    let lateral = -E_GLASS * eps_th / (1.0 - NU_GLASS);
    (
        eps_th * (1.0 + NU_GLASS) / (1.0 - NU_GLASS),
        lateral,
        lateral,
    )
}

/// Checks a column run against each part's `(ε_zz, σ_xx, σ_yy)`: every node's u, every tet's stress and,
/// from the export, the stress on the two end faces, in the part's frame.
fn assert_column(what: &str, dir: &Path, metal: (f64, f64, f64), glass: (f64, f64, f64)) {
    let nodal = read_json(&dir.join("nodal.json"));
    let mut du = 0.0_f64;
    for n in nodal.as_array().expect("nodal.json") {
        let z = n["xyz_mm"][2].as_f64().expect("z");
        let want_z = if z <= L_METAL {
            metal.0 * z
        } else {
            metal.0 * L_METAL + glass.0 * (z - L_METAL)
        };
        for (c, want) in [0.0, 0.0, want_z].into_iter().enumerate() {
            du = du.max((n["u_mm"][c].as_f64().expect("u") - want).abs());
        }
    }
    let scale = glass.1.abs().max(metal.1.abs()).max(metal.2.abs());
    let want_of = |region: &str| {
        let (_, sxx, syy) = if region == "metal" { metal } else { glass };
        [sxx, syy, 0.0, 0.0, 0.0, 0.0]
    };
    let stress = read_json(&dir.join("stress.json"));
    let mut ds = 0.0_f64;
    for t in stress.as_array().expect("stress.json") {
        let want = want_of(t["region"].as_str().expect("region"));
        for (k, w) in want.iter().enumerate() {
            ds = ds.max((t["sigma_Pa"][k].as_f64().expect("sigma") - w).abs());
        }
    }
    let text = std::fs::read_to_string(dir.join("export.json")).expect("export.json");
    let export: FullExport = serde_json::from_str(&text).expect("export.json");
    assert_eq!(export.frame, "step");
    let mut de = 0.0_f64;
    for (tag, region) in [("metal:bottom", "metal"), ("glass:top", "glass")] {
        let face = &export.faces[tag];
        assert_eq!(face.region.as_deref(), Some(region));
        let want = want_of(region);
        for sigma in face.sigma_pa.as_ref().expect("sigma_Pa on the face") {
            for (s, w) in sigma.iter().zip(want) {
                de = de.max((s - w).abs());
            }
        }
    }
    println!(
        "{what}: ε_zz metal {:.6e}, glass {:.6e}; σ_xx, σ_yy metal ({:.6e}, {:.6e}) Pa, glass {:.6e} Pa; max \
         |u − closed form| = {du:.2e} mm, element stress off by {:.2e} and exported face stress by {:.2e} of \
         the largest",
        metal.0,
        glass.0,
        metal.1,
        metal.2,
        glass.1,
        ds / scale,
        de / scale
    );
    assert!(
        du <= tolerances::DISPLACEMENT_MM,
        "{what}: u off by {du} mm"
    );
    assert!(
        ds <= tolerances::STRESS_REL * scale,
        "{what}: element stress off by {ds} Pa"
    );
    assert!(
        de <= tolerances::STRESS_REL * scale,
        "{what}: exported stress off by {de} Pa"
    );
}

/// The column with an orthotropic `metal` in the part's axes and an isotropic `glass` given the old way
/// (a region is isotropic unless it has a general material), Tet4; then with the metal's axis 1 along
/// the column (its axes in the cyclic order z, x, y) and the glass given as an isotropic stiffness with
/// an expansion table, Tet10.
#[test]
fn held_column_with_an_orthotropic_part_and_an_expansion_table() {
    let runs_root = fresh("general_material_column");
    let rollers = rollers();
    let options = StaticOptions {
        export: ExportDetail::Stress,
        ..StaticOptions::default()
    };

    // Material axes are the part's: x, y, z read the material's 1, 2, 3.
    let thermal4 = thermal(ElementOrder::Linear, &runs_root);
    let isotropic: BTreeMap<String, ElasticMaterial> = [("glass".to_string(), glass())].into();
    let general: BTreeMap<String, GeneralMaterial> =
        [("metal".to_string(), orthotropic(MaterialFrame::PART))].into();
    let input = StaticInput {
        t_ref: Temperature::new(T_REF),
        materials: &isotropic,
        body_force: [BodyForce::default(); 3],
        rollers: &rollers,
        mounts: &[],
        nodal_stress: false,
    };
    let run = run_static(
        &thermal4,
        &input,
        &rumi_structural::StaticOptions {
            general: Some(&general),
            ..options
        },
        &runs_root,
    )
    .expect("structural run");
    assert_column(
        "Tet4, metal along the part's axes, glass isotropic",
        &runs_root.join(run.as_str()),
        held(compliance, ALPHA.map(|a| a * DT)),
        isotropic_held(ALPHA_GLASS * DT),
    );

    // The material's axis 1 along the part's z, 2 along x, 3 along y: the part's x, y, z read the
    // material's 2, 3, 1.
    let thermal10 = thermal(ElementOrder::Quadratic, &runs_root);
    let table: Vec<(Temperature, Cte)> = GLASS_TABLE
        .iter()
        .map(|&(t, a)| (Temperature::new(t), Cte::new(a)))
        .collect();
    let general: BTreeMap<String, GeneralMaterial> = [
        ("metal".to_string(), orthotropic(frame_along([2, 0, 1]))),
        (
            "glass".to_string(),
            GeneralMaterial::isotropic_with(
                Stress::new(E_GLASS),
                Ratio::new(NU_GLASS),
                Expansion::Curve(ExpansionCurve::isotropic(&table)),
            ),
        ),
    ]
    .into();
    let none = BTreeMap::new();
    let input = StaticInput {
        materials: &none,
        ..input
    };
    let run = run_static(
        &thermal10,
        &input,
        &rumi_structural::StaticOptions {
            general: Some(&general),
            ..options
        },
        &runs_root,
    )
    .expect("structural run");
    let reads = [1, 2, 0];
    assert_column(
        "Tet10, metal's axis 1 along the column, glass with an expansion table",
        &runs_root.join(run.as_str()),
        held(
            |i, j| compliance(reads[i], reads[j]),
            reads.map(|a| ALPHA[a] * DT),
        ),
        isotropic_held(GLASS_TABLE_STRAIN),
    );
}

/// The whole column of the orthotropic solid in a frame turned 30 degrees about z, free on a 3-2-1
/// mount (u = 0 at the origin, u_y = u_z = 0 at (10, 0, 0), u_z = 0 at (0, 10, 0)): the strain is
/// `R diag(α ΔT) Rᵀ`, there is no stress, and `u = H x` with
/// `H = [[ε_xx, 2 ε_xy, 2 ε_xz], [0, ε_yy, 2 ε_yz], [0, 0, ε_zz]]`. A turn about z leaves ε_xz = ε_yz = 0:
/// `ε_xx = c² a₁ + s² a₂`, `ε_yy = s² a₁ + c² a₂`, `ε_xy = s c (a₁ − a₂)`, `ε_zz = a₃`, with a = α ΔT.
#[test]
fn free_expansion_in_a_frame_turned_30_degrees() {
    let runs_root = fresh("general_material_turned");
    let thermal = thermal(ElementOrder::Linear, &runs_root);
    let (s, c) = (std::f64::consts::PI / 6.0).sin_cos();
    let frame = MaterialFrame {
        x: [c, s, 0.0].map(Ratio::new),
        y: [-s, c, 0.0].map(Ratio::new),
        z: [0.0, 0.0, 1.0].map(Ratio::new),
    };
    let material = orthotropic(frame);
    let general: BTreeMap<String, GeneralMaterial> = [
        ("metal".to_string(), material.clone()),
        ("glass".to_string(), material),
    ]
    .into();
    let point = |x: f64, y: f64| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(0.0),
    };
    let zero = Some(Length::new(0.0));
    let mounts = [
        Mount::Point {
            at: point(0.0, 0.0),
            u: [zero, zero, zero],
        },
        Mount::Point {
            at: point(SIDE, 0.0),
            u: [None, zero, zero],
        },
        Mount::Point {
            at: point(0.0, SIDE),
            u: [None, None, zero],
        },
    ];
    let none = BTreeMap::new();
    let input = StaticInput {
        t_ref: Temperature::new(T_REF),
        materials: &none,
        body_force: [BodyForce::default(); 3],
        rollers: &[],
        mounts: &mounts,
        nodal_stress: false,
    };
    let run = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions {
            general: Some(&general),
            ..StaticOptions::default()
        },
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    let a = ALPHA.map(|a| a * DT);
    let (exx, eyy, exy, ezz) = (
        c * c * a[0] + s * s * a[1],
        s * s * a[0] + c * c * a[1],
        s * c * (a[0] - a[1]),
        a[2],
    );
    let nodal = read_json(&dir.join("nodal.json"));
    let mut du = 0.0_f64;
    for n in nodal.as_array().expect("nodal.json") {
        let p: Vec<f64> = (0..3)
            .map(|i| n["xyz_mm"][i].as_f64().expect("xyz"))
            .collect();
        let want = [exx * p[0] + 2.0 * exy * p[1], eyy * p[1], ezz * p[2]];
        for (i, w) in want.iter().enumerate() {
            du = du.max((n["u_mm"][i].as_f64().expect("u") - w).abs());
        }
    }
    let stress = read_json(&dir.join("stress.json"));
    let ds = stress
        .as_array()
        .expect("stress.json")
        .iter()
        .flat_map(|t| (0..6).map(move |k| t["sigma_Pa"][k].as_f64().expect("sigma").abs()))
        .fold(0.0_f64, f64::max);
    let scale = E[0] * a[2];
    println!(
        "free column, frame turned 30 degrees about z: strains ε_xx {exx:.6e}, ε_yy {eyy:.6e}, ε_xy \
         {exy:.6e}, ε_zz {ezz:.6e}; max |u − Hx| = {du:.2e} mm, max |σ| = {:.2e} of E₁α₃ΔT",
        ds / scale
    );
    assert!(du <= tolerances::DISPLACEMENT_MM, "u off by {du} mm");
    assert!(ds <= tolerances::STRESS_REL * scale, "stress {ds} Pa");
}

/// Every file of a run but its manifest, by name.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .expect("run directory")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.file_name().is_some_and(|n| n != "manifest.json"))
        .map(|path| {
            let name = path
                .file_name()
                .expect("name")
                .to_string_lossy()
                .into_owned();
            (name, std::fs::read(&path).expect("file"))
        })
        .collect()
}

fn inputs_of(runs_root: &Path, run: &RunId) -> Value {
    read_json(&runs_root.join(run.as_str()).join("manifest.json"))["inputs"].clone()
}

/// No general material is the run as before: `run_static_general` with an empty map gives
/// `run_static_with`'s run id, the same inputs in its manifest and the same bytes in every file it
/// writes (the run is built twice, the first one removed in between, so both are written, not reused).
/// A general material is an input: another run, and the same map the same run again.
#[test]
fn no_general_material_is_the_run_as_before() {
    let runs_root = fresh("general_material_ids");
    let thermal = thermal(ElementOrder::Linear, &runs_root);
    let rollers = rollers();
    let both: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), glass()),
        ("glass".to_string(), glass()),
    ]
    .into();
    let input = StaticInput {
        t_ref: Temperature::new(T_REF),
        materials: &both,
        body_force: [BodyForce::default(); 3],
        rollers: &rollers,
        mounts: &[],
        nodal_stress: true,
    };
    let empty = BTreeMap::new();
    for options in [
        StaticOptions::default(),
        StaticOptions {
            export: ExportDetail::Regions,
            ..StaticOptions::default()
        },
    ] {
        let by_general = run_static(
            &thermal,
            &input,
            &rumi_structural::StaticOptions {
                general: Some(&empty),
                ..options
            },
            &runs_root,
        )
        .expect("structural run");
        let dir = runs_root.join(by_general.as_str());
        let (written, inputs) = (files(&dir), inputs_of(&runs_root, &by_general));
        std::fs::remove_dir_all(&dir).expect("remove the run");
        let before = if options.export == ExportDetail::Faces {
            run_static(
                &thermal,
                &input,
                &rumi_structural::StaticOptions::default(),
                &runs_root,
            )
        } else {
            run_static(&thermal, &input, &options, &runs_root)
        }
        .expect("structural run");
        assert_eq!(by_general, before, "the run id");
        assert_eq!(
            inputs,
            inputs_of(&runs_root, &before),
            "the manifest's inputs"
        );
        assert!(inputs.get("general_material").is_none());
        let again = files(&dir);
        assert_eq!(
            written.keys().collect::<Vec<_>>(),
            again.keys().collect::<Vec<_>>()
        );
        assert!(
            written.len() >= 6,
            "nodal, fields, stress, stress_nodal, export, vtk: {:?}",
            written.keys()
        );
        for (name, bytes) in &written {
            assert!(bytes == &again[name], "{name} differs");
        }
    }

    // Given, the general material is an input, and a region moved from one map to the other is not the
    // same run even when the material is the same solid.
    let only_glass: BTreeMap<String, ElasticMaterial> = [("glass".to_string(), glass())].into();
    let metal_as_general: BTreeMap<String, GeneralMaterial> =
        [("metal".to_string(), GeneralMaterial::isotropic(glass()))].into();
    let input = StaticInput {
        materials: &only_glass,
        ..input
    };
    let options = StaticOptions::default();
    let plain = run_static(
        &thermal,
        &StaticInput {
            materials: &both,
            ..input
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let general = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions {
            general: Some(&metal_as_general),
            ..options
        },
        &runs_root,
    )
    .expect("structural run");
    assert_ne!(general, plain);
    assert!(inputs_of(&runs_root, &general)["general_material"].is_string());
    let manifest = read_json(&runs_root.join(general.as_str()).join("manifest.json"));
    assert_eq!(
        upstream_of(&manifest),
        thermal.as_str(),
        "upstream is the thermal run"
    );
    let again = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions {
            general: Some(&metal_as_general),
            ..options
        },
        &runs_root,
    )
    .expect("structural run");
    assert_eq!(again, general);
    let other: BTreeMap<String, GeneralMaterial> =
        [("metal".to_string(), orthotropic(MaterialFrame::PART))].into();
    let turned: BTreeMap<String, GeneralMaterial> =
        [("metal".to_string(), orthotropic(frame_along([2, 0, 1])))].into();
    let a = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions {
            general: Some(&other),
            ..options
        },
        &runs_root,
    )
    .expect("run");
    let b = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions {
            general: Some(&turned),
            ..options
        },
        &runs_root,
    )
    .expect("run");
    assert_ne!(a, general);
    assert_ne!(a, b, "the frame is part of the input");

    // The isotropic region solved through the general functions agrees with the isotropic run to
    // round-off (not to the bit: it is another run).
    let u = |run: &RunId| -> Vec<f64> {
        read_json(&runs_root.join(run.as_str()).join("nodal.json"))
            .as_array()
            .expect("nodal.json")
            .iter()
            .flat_map(|n| (0..3).map(move |c| n["u_mm"][c].as_f64().expect("u")))
            .collect()
    };
    let (u_plain, u_general) = (u(&plain), u(&general));
    let du = u_plain
        .iter()
        .zip(&u_general)
        .fold(0.0_f64, |m, (x, y)| m.max((x - y).abs()));
    println!("isotropic region as a general material through the run: max |Δu| = {du:.2e} mm");
    assert!(du <= tolerances::DISPLACEMENT_MM, "u differs by {du} mm");
}

/// What the run refuses, each before a run directory exists: a region in both maps, a region in
/// neither, a general material for no region, a material that is not one, a table that does not hold
/// the stress-free temperature. A nodal temperature outside the table fails the solve naming it, and
/// leaves no run behind.
#[test]
fn bad_general_materials_are_refused_before_the_run_starts() {
    let runs_root = fresh("general_material_refusals");
    let thermal = thermal(ElementOrder::Linear, &runs_root);
    let rollers = rollers();
    let only_glass: BTreeMap<String, ElasticMaterial> = [("glass".to_string(), glass())].into();
    let both: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), glass()),
        ("glass".to_string(), glass()),
    ]
    .into();
    let input = StaticInput {
        t_ref: Temperature::new(T_REF),
        materials: &only_glass,
        body_force: [BodyForce::default(); 3],
        rollers: &rollers,
        mounts: &[],
        nodal_stress: false,
    };
    let good = orthotropic(MaterialFrame::PART);
    let runs = || std::fs::read_dir(&runs_root).expect("runs root").count();
    let before = runs();
    let refused = |what: &str, input: &StaticInput, general: &[(&str, GeneralMaterial)]| {
        let general: BTreeMap<String, GeneralMaterial> = general
            .iter()
            .map(|(region, m)| (region.to_string(), m.clone()))
            .collect();
        match run_static(
            &thermal,
            input,
            &rumi_structural::StaticOptions {
                general: Some(&general),
                ..StaticOptions::default()
            },
            &runs_root,
        ) {
            Err(Error::Failed { what: got, detail }) if got == what => detail,
            other => panic!("want Error::Failed {{ what: {what:?} }}, got {other:?}"),
        }
    };
    let with_both = StaticInput {
        materials: &both,
        ..input
    };
    let detail = refused("general material", &with_both, &[("metal", good.clone())]);
    assert!(
        detail.contains("both") && detail.contains("metal"),
        "{detail}"
    );
    let none = BTreeMap::new();
    let with_none = StaticInput {
        materials: &none,
        ..input
    };
    let detail = refused("material", &with_none, &[("metal", good.clone())]);
    assert!(
        detail.contains("regions with no") && detail.contains("glass"),
        "{detail}"
    );
    let detail = refused(
        "material",
        &input,
        &[("metal", good.clone()), ("metl", good.clone())],
    );
    assert!(
        detail.contains("for no region") && detail.contains("metl"),
        "{detail}"
    );

    let mut asymmetric = good.clone();
    asymmetric.stiffness[0][1] = Stress::new(1.0);
    let detail = refused("general material", &input, &[("metal", asymmetric)]);
    assert!(
        detail.contains("metal") && detail.contains("symmetric"),
        "{detail}"
    );
    let mut skewed = good.clone();
    skewed.frame.y = [0.1, 1.0, 0.0].map(Ratio::new);
    let detail = refused("general material", &input, &[("metal", skewed)]);
    assert!(
        detail.contains("metal") && detail.contains("orthonormal"),
        "{detail}"
    );
    let table = |points: &[(f64, f64)]| {
        let points: Vec<(Temperature, Cte)> = points
            .iter()
            .map(|&(t, a)| (Temperature::new(t), Cte::new(a)))
            .collect();
        GeneralMaterial {
            expansion: Expansion::Curve(ExpansionCurve::isotropic(&points)),
            ..good.clone()
        }
    };
    let falling = table(&[(290.0, 1e-6), (280.0, 2e-6), (330.0, 2e-6)]);
    let detail = refused("general material", &input, &[("metal", falling)]);
    assert!(detail.contains("strictly increasing"), "{detail}");
    // The table starts above the stress-free 300 K.
    let short = table(&[(310.0, 1e-6), (330.0, 2e-6)]);
    let detail = refused("general material", &input, &[("metal", short)]);
    assert!(detail.contains("300") && detail.contains("310"), "{detail}");
    assert_eq!(runs(), before, "no run directory was made");

    // The table ends below the nodes' 320 K (the thermal solve's 320 K, to round-off): known only once
    // the thermal run's temperatures are read.
    let cool = table(&[(290.0, 1e-6), (315.0, 2e-6)]);
    let detail = refused("elastic solve", &input, &[("metal", cool)]);
    assert!(detail.contains("outside the expansion table"), "{detail}");
    assert!(
        detail.contains("290 K to 315 K") && detail.contains("of node"),
        "{detail}"
    );
    assert_eq!(runs(), before, "the failed run was removed");
}
