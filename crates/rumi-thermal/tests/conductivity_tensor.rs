//! Roadmap row `materials-2` (R14, ADR-0065): a conductivity tensor per region through the steady run.
//!
//! oracle: closed-form series conduction through a composite wall (Incropera, *Fundamentals of Heat and
//! Mass Transfer*, ch. 3) with an anisotropic part: with a principal axis of the tensor along the wall's
//! normal z, `K_zx = K_zy = 0`, so the flux of a field T(z) is along z, the insulated sides are
//! satisfied and the part conducts with `K_zz` alone, whatever the other two principal values are
//! (Carslaw and Jaeger, *Conduction of Heat in Solids*, §1.17–1.20: `q = −K ∇T`). T is linear in each
//! part, the interface sits at T_i = (T₀·k_m/L_m + T₁·k_g/L_g)/(k_m/L_m + k_g/L_g), and the heat flow
//! is (T₁ − T₀)·A/(L_m/k_m + L_g/k_g), with k_m the tensor's `K_zz`. Exact for Tet4 and Tet10: the
//! solution is piecewise linear and the interface is a mesh face. Property ADR-0010: a run id is the
//! hash of its inputs, and the tensors are an input only when given.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{Conductivity, Error, HeatGeneration, Length, Ratio, Temperature};
use rumi_thermal::{
    Axis, ConductivityTensor, ElementOrder, ExportDetail, FacePlane, MaterialFrame, MeshSpec,
    RunId, SteadyLoads, run_steady_meshed, run_steady_meshed_exporting, run_steady_meshed_general,
};
use serde_json::Value;

use common::read_json;

const T0: f64 = 300.0;
const T1: f64 = 320.0;
/// metal 10 × 10 × 30 mm under glass 10 × 10 × 20 mm, touching on z = 30 mm (`fixtures/README.md`).
const L_METAL: f64 = 30.0;
const L_GLASS: f64 = 20.0;
/// The section, 10 mm × 10 mm, in m².
const AREA_M2: f64 = 1e-4;
/// The anisotropic part's principal conductivities along its material axes 1, 2, 3, in W/(m·K).
const K_PRINCIPAL: [f64; 3] = [40.0, 15.0, 4.0];
/// The isotropic part's, in W/(m·K).
const K_GLASS: f64 = 1.0;

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn step() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step")
}

fn spec(order: ElementOrder) -> MeshSpec {
    MeshSpec {
        size: Length::new(5.0),
        order,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    }
}

fn ends() -> [(FacePlane, Temperature); 2] {
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    [
        (plane(0.0), Temperature::new(T0)),
        (plane(L_METAL + L_GLASS), Temperature::new(T1)),
    ]
}

fn loads<'a>(
    fixed: &'a [(FacePlane, Temperature)],
    k: &'a BTreeMap<String, Conductivity>,
) -> SteadyLoads<'a> {
    SteadyLoads {
        fixed,
        fixed_faces: &[],
        convection: &[],
        flux: &[],
        power: &[],
        k,
        q: HeatGeneration::default(),
        source: None,
    }
}

fn isotropic(regions: &[(&str, f64)]) -> BTreeMap<String, Conductivity> {
    regions
        .iter()
        .map(|&(region, k)| (region.to_string(), Conductivity::new(k)))
        .collect()
}

fn tensor(frame: MaterialFrame) -> ConductivityTensor {
    ConductivityTensor::principal(K_PRINCIPAL.map(Conductivity::new), frame)
}

/// Checks a run against the series wall whose metal conducts with `k_metal` along z: every node's
/// temperature and the two end reactions.
fn assert_wall(what: &str, dir: &Path, k_metal: f64) {
    let (l_m, l_g) = (Length::new(L_METAL).m(), Length::new(L_GLASS).m());
    let (g_m, g_g) = (k_metal / l_m, K_GLASS / l_g);
    let t_i = (T0 * g_m + T1 * g_g) / (g_m + g_g);
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let mut dt = 0.0_f64;
    for n in nodes {
        let z = n["xyz_mm"][2].as_f64().expect("z");
        let want = if z <= L_METAL {
            T0 + (t_i - T0) * z / L_METAL
        } else {
            t_i + (T1 - t_i) * (z - L_METAL) / L_GLASS
        };
        dt = dt.max((n["T_K"].as_f64().expect("T_K") - want).abs());
    }
    let reactions = read_json(&dir.join("reactions.json"));
    let want_q = (T1 - T0) * AREA_M2 / (l_m / k_metal + l_g / K_GLASS);
    let q0 = reactions["metal:bottom"].as_f64().expect("metal:bottom");
    let q1 = reactions["glass:top"].as_f64().expect("glass:top");
    println!(
        "{what}: {} nodes, K_zz = {k_metal} W/(m·K), interface {t_i:.6} K, max |T − closed form| = {dt:.2e} \
         K, heat flow {q1:.9} W in and {q0:.9} W out against {want_q:.9} W",
        nodes.len()
    );
    assert!(
        dt <= tolerances::SERIES_WALL_TEMPERATURE_K,
        "{what}: T off by {dt} K"
    );
    for q in [-q0, q1] {
        assert!(
            (q - want_q).abs() <= tolerances::SERIES_WALL_HEAT_FLOW_REL * want_q,
            "{what}: end reactions {q0} W and {q1} W, want ∓{want_q} W"
        );
    }
}

/// The wall with the metal as a tensor of principal values 40, 15, 4 W/(m·K) and the glass isotropic,
/// given the old way (a region is isotropic unless it has a tensor): in the part's axes the metal
/// conducts along z with its third value, 4; with its axes in the cyclic order z, x, y (its axis 1
/// along the part's z) with its first, 40; and with its frame turned 30 degrees about z (still a
/// principal axis) with 4 again, though `K_xy` is then not zero.
#[test]
fn series_wall_conducts_with_the_tensors_value_along_the_normal() {
    let runs_root = fresh("conductivity_tensor_wall");
    let fixed = ends();
    let k = isotropic(&[("glass", K_GLASS)]);
    let unit = |a: usize| std::array::from_fn(|i| Ratio::new(if i == a { 1.0 } else { 0.0 }));
    let (s, c) = (std::f64::consts::PI / 6.0).sin_cos();
    let cases = [
        (
            "Tet4, the part's axes",
            ElementOrder::Linear,
            MaterialFrame::PART,
            K_PRINCIPAL[2],
        ),
        (
            "Tet4, material axis 1 along z",
            ElementOrder::Linear,
            MaterialFrame {
                x: unit(2),
                y: unit(0),
                z: unit(1),
            },
            K_PRINCIPAL[0],
        ),
        (
            "Tet10, material axis 1 along z",
            ElementOrder::Quadratic,
            MaterialFrame {
                x: unit(2),
                y: unit(0),
                z: unit(1),
            },
            K_PRINCIPAL[0],
        ),
        (
            "Tet4, frame turned 30 degrees about z",
            ElementOrder::Linear,
            MaterialFrame {
                x: [c, s, 0.0].map(Ratio::new),
                y: [-s, c, 0.0].map(Ratio::new),
                z: unit(2),
            },
            K_PRINCIPAL[2],
        ),
    ];
    for (what, order, frame, k_zz) in cases {
        let tensors: BTreeMap<String, ConductivityTensor> =
            [("metal".to_string(), tensor(frame))].into();
        let run = run_steady_meshed_general(
            &step(),
            &spec(order),
            &loads(&fixed, &k),
            ExportDetail::Faces,
            &tensors,
            &runs_root,
        )
        .expect("thermal run");
        assert_wall(what, &runs_root.join(run.as_str()), k_zz);
    }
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

/// No tensor is the run as before: `run_steady_meshed_general` with an empty map gives
/// `run_steady_meshed`'s run id (and `run_steady_meshed_exporting`'s at another export detail), the
/// same inputs in its manifest and the same bytes in every file it writes (the run is built twice, the
/// first one removed in between, so both are written, not reused). A tensor is an input: another run,
/// the same map the same run again, and the frame is part of it.
#[test]
fn no_conductivity_tensor_is_the_run_as_before() {
    let runs_root = fresh("conductivity_tensor_ids");
    let fixed = ends();
    let both = isotropic(&[("metal", K_PRINCIPAL[2]), ("glass", K_GLASS)]);
    let (step, spec) = (step(), spec(ElementOrder::Linear));
    let empty = BTreeMap::new();
    for export in [ExportDetail::Faces, ExportDetail::Regions] {
        let by_general = run_steady_meshed_general(
            &step,
            &spec,
            &loads(&fixed, &both),
            export,
            &empty,
            &runs_root,
        )
        .expect("thermal run");
        let dir = runs_root.join(by_general.as_str());
        let (written, inputs) = (files(&dir), inputs_of(&runs_root, &by_general));
        std::fs::remove_dir_all(&dir).expect("remove the run");
        let before = if export == ExportDetail::Faces {
            run_steady_meshed(
                &step,
                &spec,
                &fixed,
                &[],
                &both,
                HeatGeneration::default(),
                &runs_root,
            )
        } else {
            run_steady_meshed_exporting(&step, &spec, &loads(&fixed, &both), export, &runs_root)
        }
        .expect("thermal run");
        assert_eq!(by_general, before, "the run id");
        assert_eq!(
            inputs,
            inputs_of(&runs_root, &before),
            "the manifest's inputs"
        );
        assert!(inputs.get("conductivity_tensor").is_none());
        let again = files(&dir);
        assert_eq!(
            written.keys().collect::<Vec<_>>(),
            again.keys().collect::<Vec<_>>()
        );
        assert!(
            written.len() >= 5,
            "nodal, fields, export, reactions, vtk: {:?}",
            written.keys()
        );
        for (name, bytes) in &written {
            assert!(bytes == &again[name], "{name} differs");
        }
    }

    // Given, the tensor is an input, even when it is the same solid as the isotropic region it replaces.
    let plain = run_steady_meshed(
        &step,
        &spec,
        &fixed,
        &[],
        &both,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let glass = isotropic(&[("glass", K_GLASS)]);
    let general = |tensor: ConductivityTensor| {
        let tensors: BTreeMap<String, ConductivityTensor> = [("metal".to_string(), tensor)].into();
        run_steady_meshed_general(
            &step,
            &spec,
            &loads(&fixed, &glass),
            ExportDetail::Faces,
            &tensors,
            &runs_root,
        )
        .expect("thermal run")
    };
    let same_solid = ConductivityTensor::isotropic(Conductivity::new(K_PRINCIPAL[2]));
    let as_tensor = general(same_solid);
    assert_ne!(as_tensor, plain);
    assert!(inputs_of(&runs_root, &as_tensor)["conductivity_tensor"].is_string());
    assert_eq!(general(same_solid), as_tensor);
    let unit = |a: usize| std::array::from_fn(|i| Ratio::new(if i == a { 1.0 } else { 0.0 }));
    let turned = MaterialFrame {
        x: unit(2),
        y: unit(0),
        z: unit(1),
    };
    let (a, b) = (
        general(tensor(MaterialFrame::PART)),
        general(tensor(turned)),
    );
    assert_ne!(a, as_tensor);
    assert_ne!(a, b, "the frame is part of the input");

    // The isotropic region solved as a tensor agrees with the isotropic run to round-off (not to the
    // bit: it is another run).
    let t = |run: &RunId| -> Vec<f64> {
        read_json(&runs_root.join(run.as_str()).join("nodal.json"))
            .as_array()
            .expect("nodal.json")
            .iter()
            .map(|n| n["T_K"].as_f64().expect("T_K"))
            .collect()
    };
    let dt = t(&plain)
        .iter()
        .zip(t(&as_tensor))
        .fold(0.0_f64, |m, (x, y)| m.max((x - y).abs()));
    println!("isotropic region as a tensor through the run: max |ΔT| = {dt:.2e} K");
    assert!(
        dt <= tolerances::SERIES_WALL_TEMPERATURE_K,
        "T differs by {dt} K"
    );
}

/// What the run refuses, each before a run directory exists: a region in both maps, a region in
/// neither, a tensor for no region, and a tensor that is not one (not symmetric, not positive
/// definite, a frame that is not orthonormal).
#[test]
fn bad_conductivity_tensors_are_refused_before_the_run_starts() {
    let runs_root = fresh("conductivity_tensor_refusals");
    let fixed = ends();
    let (step, spec) = (step(), spec(ElementOrder::Linear));
    let glass = isotropic(&[("glass", K_GLASS)]);
    let both = isotropic(&[("metal", 4.0), ("glass", K_GLASS)]);
    let none = BTreeMap::new();
    let good = tensor(MaterialFrame::PART);
    // The mesh run is made first, so the count below is of the thermal runs alone.
    run_steady_meshed_general(
        &step,
        &spec,
        &loads(&fixed, &glass),
        ExportDetail::Faces,
        &[("metal".to_string(), good)].into(),
        &runs_root,
    )
    .expect("thermal run");
    let runs = || std::fs::read_dir(&runs_root).expect("runs root").count();
    let before = runs();
    let refused_as =
        |what: &str, k: &BTreeMap<String, Conductivity>, tensors: &[(&str, ConductivityTensor)]| {
            let tensors: BTreeMap<String, ConductivityTensor> = tensors
                .iter()
                .map(|&(region, t)| (region.to_string(), t))
                .collect();
            match run_steady_meshed_general(
                &step,
                &spec,
                &loads(&fixed, k),
                ExportDetail::Faces,
                &tensors,
                &runs_root,
            ) {
                Err(Error::Failed { what: got, detail }) if got == what => detail,
                other => panic!("want Error::Failed {{ what: {what:?} }}, got {other:?}"),
            }
        };
    // A tensor's own faults are the request's (`conductivity tensor`); a region with no value, or a value
    // for no region, is `material`, as it is without tensors.
    let (own, unmatched) = ("conductivity tensor", "material");
    let detail = refused_as(own, &both, &[("metal", good)]);
    assert!(
        detail.contains("both") && detail.contains("metal"),
        "{detail}"
    );
    let detail = refused_as(unmatched, &none, &[("metal", good)]);
    assert!(
        detail.contains("regions with no") && detail.contains("glass"),
        "{detail}"
    );
    let detail = refused_as(unmatched, &glass, &[("metal", good), ("metl", good)]);
    assert!(
        detail.contains("for no region") && detail.contains("metl"),
        "{detail}"
    );

    let mut asymmetric = good;
    asymmetric.k[0][1] = Conductivity::new(1.0);
    let detail = refused_as(own, &glass, &[("metal", asymmetric)]);
    assert!(
        detail.contains("metal") && detail.contains("not symmetric"),
        "{detail}"
    );
    let indefinite =
        ConductivityTensor::principal([40.0, -15.0, 4.0].map(Conductivity::new), good.frame);
    let detail = refused_as(own, &glass, &[("metal", indefinite)]);
    assert!(
        detail.contains("metal") && detail.contains("positive definite"),
        "{detail}"
    );
    let mut skewed = good;
    skewed.frame.y = [0.1, 1.0, 0.0].map(Ratio::new);
    let detail = refused_as(own, &glass, &[("metal", skewed)]);
    assert!(
        detail.contains("metal") && detail.contains("orthonormal"),
        "{detail}"
    );
    assert_eq!(runs(), before, "no run directory was made");
}
