//! R14 (roadmap row `loads-by-face`): a window under pressure. The flat blank of `fixtures/mirror/`
//! (radius a = 100 mm, thickness h = 10 mm; `opt:0` on z = 0, the back on z = h), Tet10 at 5 mm on the
//! Gmsh path, held on its rim in z exactly as `mirror_under_load.rs`'s edge case, at a uniform
//! temperature and with no gravity, under a uniform pressure p on its whole back (`mirror:back` and the
//! three pads `mirror:pad0..2`, which are flush with it), pushing toward the optical face.
//!
//! oracle: closed-form a simply supported circular plate under a uniform load p (Roark's *Formulas for
//! Stress and Strain*, the flat circular plate, edge simply supported, uniform load over the whole plate;
//! Timoshenko and Woinowsky-Krieger 1959, *Theory of Plates and Shells*, 2nd ed., art. 16): the
//! deflection w_b(r) = p (a² − r²) ((5 + ν)/(1 + ν) a² − r²) / (64 D), D = E h³ / (12 (1 − ν²)), plus the
//! shear deflection of art. 20, w_s(r) = 3 p (a² − r²) / (8 G h); the moments
//! M_r = p (3 + ν)(a² − r²) / 16 and M_t = p ((3 + ν) a² − (1 + 3ν) r²) / 16, so the bending stress
//! 12 M ζ / h³ at the distance ζ from the middle surface is 3 (3 + ν) p a² / (8 h²) on the face at the
//! centre, tensile on the face away from the load.
//!
//! The deflection is held to `MIRROR_SAG_REL`, set for the same plate under its own weight: the formula
//! is the same with q = p, on the same mesh, rim support and face, so its three terms (the shear factor,
//! the face's distance from the middle surface, Tet10 at two elements) carry over. The one difference is
//! where the load enters: on the back, not through the volume, so σ_zz runs from −p at the back to 0 at
//! the front and squeezes the thickness by about p h / (2E), which over the centre sag
//! 0.80 p a⁴ / (E h³) is 0.6 (h/a)⁴ = 6e-5.
//!
//! The stress is read from the export (`sigma_Pa` on `opt:0`), which is not the stress on the face: a
//! node's value is the volume-weighted mean of the centroid stresses of its tets
//! (`rumi_fem::nodal_stress`), and under bending a centroid 1 to 4 mm inside a 10 mm plate carries less
//! than the face. The test therefore takes the same mean of the closed form at those centroids, from
//! the export's own cells, and prints how far the exported value is under the face's.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mesh::FullExport;
use rumi_structural::{
    Axis, ElasticMaterial, ExportDetail, FacePlane, Mount, Pressure, StaticInput, StaticOptions,
    run_static_opts,
};
use rumi_thermal::{ElementOrder, MeshSpec};

use common::{read_json, upstream_of};

/// The blank, in mm (`fixtures/mirror/mirror.py`).
const A_MM: f64 = 100.0;
const H_MM: f64 = 10.0;
/// E (Pa), ν, α (1/K).
const E: f64 = 73e9;
const NU: f64 = 0.17;
const ALPHA: f64 = 0.55e-6;
const T_REF: f64 = 293.15;
/// The pressure, in Pa: one atmosphere, a 0.11 mm sag and 11.9 MPa at the centre.
const P: f64 = 1.0e5;

/// The plate's deflection at `r_mm`, in mm, along the load: bending (art. 16) plus shear (art. 20). SI
/// inside.
fn plate_sag_mm(r_mm: f64) -> f64 {
    let (a, h, r) = (A_MM * 1e-3, H_MM * 1e-3, r_mm * 1e-3);
    let d = E * h.powi(3) / (12.0 * (1.0 - NU * NU));
    let g = E / (2.0 * (1.0 + NU));
    let bending = P * (a * a - r * r) * ((5.0 + NU) / (1.0 + NU) * a * a - r * r) / (64.0 * d);
    let shear = 3.0 * P * (a * a - r * r) / (8.0 * g * h);
    (bending + shear) * 1e3
}

/// The plate's in-plane mean stress (σ_r + σ_t)/2 at the point `r_mm` from the axis and `z_mm` from the
/// optical face, in Pa: 12 ζ / h³ times (M_r + M_t)/2, ζ = h/2 − z, tensile at the optical face.
fn plate_mean_stress_pa(r_mm: f64, z_mm: f64) -> f64 {
    let (a, h, r, z) = (A_MM * 1e-3, H_MM * 1e-3, r_mm * 1e-3, z_mm * 1e-3);
    let moment = P * ((3.0 + NU) * a * a - 2.0 * (1.0 + NU) * r * r) / 16.0;
    12.0 * (h / 2.0 - z) / h.powi(3) * moment
}

/// A `Point` mount on the rim vertex (`x`, `y`, 0) fixing the given components at zero.
fn rim_point(x: f64, y: f64, fix: [bool; 3]) -> Mount {
    Mount::Point {
        at: Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        },
        u: fix.map(|f| f.then_some(Length::new(0.0))),
    }
}

/// The blank at a uniform `T_REF`, held as the edge case (the rim in z, three rim vertices for x, y and
/// the rotation about z), with `pressure`; returns the structural run's directory.
fn window(pressure: &[Pressure], runs_root: &Path) -> PathBuf {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mirror/mirror.step");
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
        &[(plane(0.0), t), (plane(H_MM), t)],
        &[],
        &BTreeMap::from([("mirror".to_string(), Conductivity::new(1.38))]),
        HeatGeneration::default(),
        runs_root,
    )
    .expect("thermal run");
    let materials = BTreeMap::from([(
        "mirror".to_string(),
        ElasticMaterial {
            e: Stress::new(E),
            nu: Ratio::new(NU),
            alpha: Cte::new(ALPHA),
        },
    )]);
    let mut mounts: Vec<Mount> = (0..4)
        .map(|k| Mount::Face {
            name: format!("mirror:rim{k}"),
            u: [None, None, Some(Length::new(0.0))],
        })
        .collect();
    mounts.push(rim_point(A_MM, 0.0, [false, true, false]));
    mounts.push(rim_point(-A_MM, 0.0, [false, true, false]));
    mounts.push(rim_point(0.0, A_MM, [true, false, false]));
    let input = StaticInput {
        t_ref: t,
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &[],
        mounts: &mounts,
        nodal_stress: false,
    };
    let options = StaticOptions {
        export: ExportDetail::Regions,
        pressure,
        gravity: None,
    };
    let run = run_static_opts(&thermal, &input, &options, runs_root).expect("structural run");
    let dir = runs_root.join(run.as_str());
    // Provenance: the structural run's one upstream is the thermal run (ADR-0010).
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());
    dir
}

/// The pressure `p` on the whole back: the back face and the three pads.
fn on_the_back(p: f64) -> Vec<Pressure> {
    ["mirror:back", "mirror:pad0", "mirror:pad1", "mirror:pad2"]
        .iter()
        .map(|face| Pressure {
            face: face.to_string(),
            p: Stress::new(p),
        })
        .collect()
}

#[test]
fn window_under_pressure_bends_as_a_plate() {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("window_pressure");
    let _ = std::fs::remove_dir_all(&runs_root);
    let dir = window(&on_the_back(P), &runs_root);
    println!("structural run: {}", dir.display());
    let export: FullExport =
        serde_json::from_value(read_json(&dir.join("export.json"))).expect("export.json");

    // The deflection of the optical face: the back is pushed toward it, so u_z = −w(r).
    let face = &export.faces["opt:0"];
    let u = face.u_mm.as_ref().expect("opt:0 u_mm");
    assert!(!face.nodes.is_empty(), "opt:0 has nodes");
    let sag = plate_sag_mm(0.0);
    let mut worst: f64 = 0.0;
    for (xyz, u) in face.xyz_mm.iter().zip(u) {
        assert_eq!(xyz[2], 0.0, "opt:0 lies on z = 0");
        let r = xyz[0].hypot(xyz[1]);
        worst = worst.max((u[2] + plate_sag_mm(r)).abs());
    }
    println!(
        "{} nodes on opt:0; closed-form centre sag {sag:.6e} mm; largest |u_z + w(r)| {worst:.3e} mm \
         ({:.3e} of the sag)",
        face.nodes.len(),
        worst / sag
    );
    assert!(
        worst <= tolerances::MIRROR_SAG_REL * sag,
        "largest |u_z + w(r)| {worst} mm over opt:0, tolerance {} of the centre sag {sag} mm",
        tolerances::MIRROR_SAG_REL
    );

    // The stress on the optical face near the axis, against the plate's field averaged as the export
    // averages: per node, the volume-weighted mean over its tets of the field at each tet's centroid.
    let region = &export.regions["mirror"];
    let nodes = region.nodes.as_ref().expect("the region's nodes");
    let xyz = region.xyz_mm.as_ref().expect("the region's xyz_mm");
    let at: BTreeMap<u64, [f64; 3]> = nodes.iter().copied().zip(xyz.iter().copied()).collect();
    let cells = &region.cells.as_ref().expect("the region's cells")["tet10"];
    let mut mean: BTreeMap<u64, (f64, f64)> = BTreeMap::new();
    for cell in cells {
        let c: [[f64; 3]; 4] = std::array::from_fn(|i| at[&cell[i]]);
        let e: [[f64; 3]; 3] =
            std::array::from_fn(|i| std::array::from_fn(|k| c[i + 1][k] - c[0][k]));
        let volume = (e[0][0] * (e[1][1] * e[2][2] - e[1][2] * e[2][1])
            - e[0][1] * (e[1][0] * e[2][2] - e[1][2] * e[2][0])
            + e[0][2] * (e[1][0] * e[2][1] - e[1][1] * e[2][0]))
            .abs()
            / 6.0;
        let centroid: [f64; 3] = std::array::from_fn(|k| c.iter().map(|p| p[k]).sum::<f64>() / 4.0);
        let stress = plate_mean_stress_pa(centroid[0].hypot(centroid[1]), centroid[2]);
        for node in cell {
            let entry = mean.entry(*node).or_insert((0.0, 0.0));
            entry.0 += volume * stress;
            entry.1 += volume;
        }
    }
    let sigma = face.sigma_pa.as_ref().expect("opt:0 sigma_Pa");
    let centre = 3.0 * (3.0 + NU) * P * A_MM * A_MM / (8.0 * H_MM * H_MM);
    let (mut worst, mut count) = (0.0_f64, 0);
    let (mut nearest_r, mut nearest) = (f64::INFINITY, f64::NAN);
    for ((node, xyz), s) in face.nodes.iter().zip(&face.xyz_mm).zip(sigma) {
        let r = xyz[0].hypot(xyz[1]);
        if r > 20.0 {
            continue;
        }
        let got = 0.5 * (s[0] + s[1]);
        let (sum, volume) = mean[node];
        worst = worst.max((got - sum / volume).abs());
        count += 1;
        if r < nearest_r {
            (nearest_r, nearest) = (r, got);
        }
    }
    assert!(
        count >= 10,
        "{count} nodes of opt:0 within 20 mm of the axis"
    );
    println!(
        "{count} nodes of opt:0 within 20 mm of the axis; centre stress {centre:.4e} Pa; largest \
         |(σ_xx + σ_yy)/2 − the plate's mean| {worst:.3e} Pa ({:.3e} of the centre stress)",
        worst / centre
    );
    println!(
        "the node nearest the axis (r = {nearest_r:.3} mm) exports {nearest:.4e} Pa, {:.3} of the \
         face's {centre:.4e} Pa: the nodal stress is a mean of centroid stresses inside the plate",
        nearest / centre
    );
    assert!(
        worst <= tolerances::WINDOW_STRESS_REL * centre,
        "largest stress error {worst} Pa near the axis, tolerance {} of the centre stress {centre} Pa",
        tolerances::WINDOW_STRESS_REL
    );
    assert!(nearest > 0.0, "the face away from the load is in tension");

    // The rim carries the load: the four rim mounts' forces along z sum to p π a², pushing back along
    // +z. `MIRROR_WEIGHT_REL` carries over: the back's mesh area against π a² is the mesh volume's
    // deficit against the cylinder's, the same rim chords, and half as long at this 5 mm mesh.
    let load = P * PI * (A_MM * 1e-3).powi(2);
    assert_eq!(export.reactions.len(), 7, "four rim faces and three points");
    let held: f64 = export.reactions[..4].iter().map(|r| r.force_n[2]).sum();
    println!("the rim carries {held:.4} N along z; p π a² = {load:.4} N");
    assert!(
        (held - load).abs() <= tolerances::MIRROR_WEIGHT_REL * load,
        "the rim carries {held} N, want {load} N"
    );
    for r in &export.reactions[4..] {
        for c in r.force_n {
            assert!(
                c.abs() <= tolerances::MIRROR_WEIGHT_REL * load,
                "a point mount carries {c} N of a load with no in-plane resultant"
            );
        }
    }
}
