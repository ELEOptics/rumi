//! R14 (roadmap row `loads-by-face`): a heat source given as a field. The bar with both ends held and the
//! source q0·exp(−a z), given on a grid, has the slab's closed form (the absorbed power of a beam going
//! in at z = 0, Beer-Lambert; rumi sees only a field of W/m³).
//!
//! oracle: closed-form steady conduction in a slab with the source q0 e^{−a z} and both faces held, by
//! integrating k T″ = −q0 e^{−a z} twice:
//! T(z) = T0 + (T1 − T0) z / L + q0 / (k a²) · [(1 − e^{−a z}) − (z / L)(1 − e^{−a L})]
//! with T(0) = T0 and T(L) = T1 (the slab with heat generated at a rate depending on position, Carslaw
//! and Jaeger, *Conduction of Heat in Solids*, ch. 3). Check: T″ = −(q0 / k) e^{−a z}, and the bracket
//! is zero at z = 0 and at z = L.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{Conductivity, Error, HeatGeneration, Length, Point3, Temperature};
use rumi_thermal::{
    Axis, ElementOrder, ExportDetail, FacePlane, HeatField, MeshSpec, RunId, SteadyLoads,
    run_steady_meshed_exporting,
};

use common::read_json;

const T0: f64 = 300.0;
const T1: f64 = 310.0;
const LENGTH_MM: f64 = 100.0;
/// W/(m·K).
const K: f64 = 10.0;
/// W/m³, the source at z = 0.
const Q0: f64 = 1e5;
/// 1/m, the source's decay: a L = 3.
const A: f64 = 30.0;

/// The grid over the bar's box from the origin: 2 × 2 points across the 10 mm section and planes
/// `dz_mm` apart up to `top_mm`, with q0·exp(−a z) at each point, x fastest.
fn decaying(dz_mm: f64, top_mm: f64) -> HeatField {
    let planes = (top_mm / dz_mm).round() as usize + 1;
    let mut values = Vec::new();
    for plane in 0..planes {
        let z = Length::new(plane as f64 * dz_mm).m();
        values.extend([HeatGeneration::new(Q0 * (-A * z).exp()); 4]);
    }
    HeatField {
        origin: Point3 {
            x: Length::new(0.0),
            y: Length::new(0.0),
            z: Length::new(0.0),
        },
        spacing: [Length::new(10.0), Length::new(10.0), Length::new(dz_mm)],
        counts: [2, 2, planes],
        values,
    }
}

/// The bar at 5 mm Tet4, its ends at `T0` and `T1`, with `source`.
fn slab(source: &HeatField, runs_root: &Path) -> Result<RunId, Error> {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let fixed = [
        (plane(0.0), Temperature::new(T0)),
        (plane(LENGTH_MM), Temperature::new(T1)),
    ];
    let k = BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(K))]);
    let loads = SteadyLoads {
        fixed: &fixed,
        fixed_faces: &[],
        convection: &[],
        flux: &[],
        power: &[],
        k: &k,
        q: HeatGeneration::default(),
        source: Some(source),
    };
    run_steady_meshed_exporting(&step, &spec, &loads, ExportDetail::Faces, runs_root)
}

#[test]
fn slab_with_a_decaying_source_has_the_closed_form() {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("source_field");
    let _ = std::fs::remove_dir_all(&runs_root);
    let run = slab(&decaying(2.5, LENGTH_MM), &runs_root).expect("thermal run");
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", dir.display());

    // Relative L2 error over the nodes of the source's rise, T less the ends' linear profile, z and L in m.
    let length_m = Length::new(LENGTH_MM).m();
    let rise = |z: f64| {
        Q0 / (K * A * A) * ((1.0 - (-A * z).exp()) - (z / length_m) * (1.0 - (-A * length_m).exp()))
    };
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let (mut err2, mut ref2, mut peak) = (0.0, 0.0, 0.0_f64);
    for n in nodes {
        let z = Length::new(n["xyz_mm"][2].as_f64().expect("xyz_mm[2]")).m();
        let got = n["T_K"].as_f64().expect("T_K") - (T0 + (T1 - T0) * z / length_m);
        err2 += (got - rise(z)).powi(2);
        ref2 += rise(z).powi(2);
        peak = peak.max(got);
    }
    let rel = (err2 / ref2).sqrt();
    println!("relative L2 error of the source's rise: {rel:.3e} (peak rise {peak:.3} K)");
    assert!(
        rel <= tolerances::SLAB_SOURCE_PROFILE_REL,
        "relative L2 error {rel}, tolerance {}",
        tolerances::SLAB_SOURCE_PROFILE_REL
    );

    // The field is a run input: the manifest records it, and another field is another run.
    let manifest = read_json(&dir.join("manifest.json"));
    assert!(
        manifest["inputs"]["source"].is_string(),
        "source in the manifest's inputs: {}",
        manifest["inputs"]
    );
    let coarse = slab(&decaying(5.0, LENGTH_MM), &runs_root).expect("thermal run");
    assert_ne!(coarse, run);
}

#[test]
fn a_grid_short_of_the_part_is_an_error_naming_a_node() {
    // The grid stops at z = 50 mm: the bar's upper half has no source value, and the run says so rather
    // than take zero there.
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("source_field_short");
    let _ = std::fs::remove_dir_all(&runs_root);
    match slab(&decaying(2.5, 50.0), &runs_root) {
        Err(Error::Failed { what, detail }) => {
            assert_eq!(what, "heat source");
            assert!(detail.contains("node "), "{detail}");
            assert!(detail.contains("outside the source grid"), "{detail}");
        }
        other => panic!("want a heat source error, got {other:?}"),
    }
}
