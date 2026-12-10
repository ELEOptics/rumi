//! R13 (roadmap rows `export-fields` and `loads-by-face`): a disc in diametral compression, its stress read
//! back from the export. The disc of `fixtures/disc/` (diameter D = 100 mm, thickness t = 10 mm, two flats
//! w = 6 mm wide on the diameter x = 0), Tet10 at 5 mm on the Gmsh path, at a uniform temperature: the
//! pressure p on `disc:top` is the load P = p w t, `disc:bottom` is held in y, and two rim vertices hold x
//! and z and carry nothing.
//!
//! oracle: closed-form a disc compressed by two opposite point loads P on its diameter, plane stress
//! (Timoshenko and Goodier, *Theory of Elasticity*, 3rd ed., art. 41, stresses in a circular disk; Frocht,
//! *Photoelasticity*): with the loads at (0, ±R), r1² = x² + (R − y)² and r2² = x² + (R + y)²,
//! σ_x = −(2P / (π t)) (x² (R − y) / r1⁴ + x² (R + y) / r2⁴ − 1 / D) and
//! σ_y = −(2P / (π t)) ((R − y)³ / r1⁴ + (R + y)³ / r2⁴ − 1 / D), so at the centre σ_x = 2P / (π D t),
//! σ_y = −6P / (π D t) and σ_x − σ_y = 8P / (π D t), the difference a photoelastic fringe count reads.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mesh::FullExport;
use rumi_structural::{
    Axis, ElasticMaterial, ExportDetail, FacePlane, Mount, Pressure, StaticInput, StaticOptions,
    run_static,
};
use rumi_thermal::{ElementOrder, MeshSpec};

use common::{read_json, upstream_of};

/// The disc, in mm (`fixtures/disc/disc.py`).
const D_MM: f64 = 100.0;
const T_MM: f64 = 10.0;
const W_MM: f64 = 6.0;
/// The pressure on the top flat, in Pa: P = p w t = 600 N.
const P_PA: f64 = 1.0e7;
const T_REF: f64 = 293.15;

/// σ_x − σ_y of the disc under the point loads `load` N at the point (`x_mm`, `y_mm`), in Pa. SI inside.
fn stress_difference_pa(load: f64, x_mm: f64, y_mm: f64) -> f64 {
    let (r, t, x, y) = (D_MM / 2.0 * 1e-3, T_MM * 1e-3, x_mm * 1e-3, y_mm * 1e-3);
    let term = |d: f64| d * (d * d - x * x) / (x * x + d * d).powi(2);
    2.0 * load / (PI * t) * (term(r - y) + term(r + y))
}

#[test]
fn disc_in_diametral_compression_has_the_centre_stress_difference() {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("disc_compression");
    let _ = std::fs::remove_dir_all(&runs_root);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/disc/disc.step");
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Quadratic,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let t = Temperature::new(T_REF);
    let thermal = rumi_thermal::run_steady_meshed(
        &step,
        &spec,
        &[(plane(0.0), t), (plane(T_MM), t)],
        &[],
        &BTreeMap::from([("disc".to_string(), Conductivity::new(1.38))]),
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    // Fused-silica-like, as the mirror's.
    let materials = BTreeMap::from([(
        "disc".to_string(),
        ElasticMaterial {
            e: Stress::new(73e9),
            nu: Ratio::new(0.17),
            alpha: Cte::new(0.55e-6),
        },
    )]);
    let zero = Some(Length::new(0.0));
    let rim_vertex = |x: f64, u| Mount::Point {
        at: Point3 {
            x: Length::new(x),
            y: Length::new(0.0),
            z: Length::new(0.0),
        },
        u,
    };
    // The lower flat in y; x at one rim vertex and z at both hold the three motions y leaves free (along
    // x, along z, about y) and carry nothing: the load has no such resultant.
    let mounts = [
        Mount::Face {
            name: "disc:bottom".to_string(),
            u: [None, zero, None],
        },
        rim_vertex(D_MM / 2.0, [zero, None, zero]),
        rim_vertex(-D_MM / 2.0, [None, None, zero]),
    ];
    let input = StaticInput {
        t_ref: t,
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &[],
        mounts: &mounts,
        nodal_stress: false,
    };
    let pressure = [Pressure {
        face: "disc:top".to_string(),
        p: Stress::new(P_PA),
    }];
    let options = StaticOptions {
        export: ExportDetail::Stress,
        pressure: &pressure,
        gravity: None,
        ..Default::default()
    };
    let run = run_static(&thermal, &input, &options, &runs_root).expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());
    let export: FullExport =
        serde_json::from_value(read_json(&dir.join("export.json"))).expect("export.json");

    // The held flat carries the load back along +y; nothing else carries anything.
    let load = P_PA * (W_MM * 1e-3) * (T_MM * 1e-3);
    assert_eq!(export.reactions.len(), 3, "one per mount");
    println!(
        "the lower flat carries {:.9} N along y; p w t = {load} N",
        export.reactions[0].force_n[1]
    );
    for (k, r) in export.reactions.iter().enumerate() {
        for (c, force) in r.force_n.iter().enumerate() {
            let want = if (k, c) == (0, 1) { load } else { 0.0 };
            assert!(
                (force - want).abs() <= tolerances::DISC_LOAD_REL * load,
                "mount {k} component {c} carries {force} N, want {want} N"
            );
        }
    }

    // σ_xx − σ_yy on the two flat faces near the axis, node by node against the field.
    let centre = 8.0 * load / (PI * (D_MM * 1e-3) * (T_MM * 1e-3));
    let (mut worst, mut count, mut sum) = (0.0_f64, 0, 0.0);
    let (mut nearest_r, mut nearest) = (f64::INFINITY, f64::NAN);
    for name in ["disc:front", "disc:back"] {
        let face = &export.faces[name];
        assert_eq!(face.region.as_deref(), Some("disc"));
        let sigma = face.sigma_pa.as_ref().expect("sigma_Pa");
        assert_eq!(sigma.len(), face.nodes.len());
        for (xyz, s) in face.xyz_mm.iter().zip(sigma) {
            let r = xyz[0].hypot(xyz[1]);
            if r > 10.0 {
                continue;
            }
            let got = s[0] - s[1];
            worst = worst.max((got - stress_difference_pa(load, xyz[0], xyz[1])).abs());
            count += 1;
            sum += got;
            if r < nearest_r {
                (nearest_r, nearest) = (r, got);
            }
        }
    }
    assert!(count >= 10, "{count} nodes within 10 mm of the axis");
    println!(
        "{count} nodes of the two faces within 10 mm of the axis; 8P/(πDt) = {centre:.6e} Pa; largest \
         |σ_xx − σ_yy − the field| {worst:.3e} Pa ({:.3e} of the centre value)",
        worst / centre
    );
    println!(
        "the node nearest the axis (r = {nearest_r:.3} mm) exports {nearest:.6e} Pa, {:.4} of \
         8P/(πDt); the mean over the {count} nodes is {:.4} of it",
        nearest / centre,
        sum / count as f64 / centre
    );
    assert!(
        worst <= tolerances::DISC_STRESS_REL * centre,
        "largest error {worst} Pa of σ_xx − σ_yy near the axis, tolerance {} of 8P/(πDt) = {centre} Pa",
        tolerances::DISC_STRESS_REL
    );
}
