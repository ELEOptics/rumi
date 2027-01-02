//! R12 (roadmap row `mirror-under-load`): the flat solid mirror of `fixtures/mirror/` (radius a = 100 mm,
//! thickness h = 10 mm, diameter-to-thickness ratio 20; optical face `opt:0` on z = 0, back on z = h), Tet10
//! on the Gmsh path at 5 mm (two elements through the thickness; the edge case also at 10 mm, for the
//! halving record), through the product API chained
//! mesh → thermal → structural. Fused-silica-like constants by value: E = 73 GPa, ν = 0.17,
//! α = 0.55e-6 /K, ρ = 2200 kg/m³.
//!
//! oracle: closed-form a simply supported circular plate under its own weight q = ρ|g|h, with the shear
//! term (Timoshenko and Woinowsky-Krieger 1959, *Theory of Plates and Shells*, 2nd ed.: art. 16 for the
//! bending deflection w_b(r) = q (a² − r²) ((5 + ν)/(1 + ν) a² − r²) / (64 D), D = E h³ / (12 (1 − ν²));
//! art. 20 for the shear deflection, the shear strain at the middle surface (3/2) Q / (G h) with
//! Q = q r / 2, which integrates to w_s(r) = 3 q (a² − r²) / (8 G h)); closed-form a free plate with a
//! linear temperature T_ref + g z is stress-free with u = α g (x z, y z, (z² − x² − y²)/2) plus a rigid
//! motion, a spherical bow of curvature α g = α ΔT / h (Boley and Weiner 1960, *Theory of Thermal Stresses*,
//! art. 9.2: a temperature linear in the coordinates gives no stress in a free body; the field is checked
//! by differentiating: every strain is α g z and every shear strain is zero).
//!
//! The support line of the edge case is the rim cylinder r = a held in z (the four `mirror:rim<k>` faces):
//! the plate's w = 0 at r = a with the edge free to rotate, since a rotation about the rim's tangent moves
//! rim nodes radially. Three `Point` mounts on rim vertices remove the in-plane rigid motions and carry no
//! load (the loads have no in-plane resultant).

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, Mount, StaticInput, run_static};
use rumi_thermal::{ElementOrder, MeshSpec};
use serde_json::Value;

use common::{read_json, upstream_of};

/// The mirror, in mm (`fixtures/mirror/mirror.py`).
const A_MM: f64 = 100.0;
const H_MM: f64 = 10.0;
/// E (Pa), ν, α (1/K), ρ|g| (N/m³).
const E: f64 = 73e9;
const NU: f64 = 0.17;
const ALPHA: f64 = 0.55e-6;
const RHO_G: f64 = 2200.0 * 9.81;
const T_REF: f64 = 293.15;

/// Runs the mirror at `size_mm` (Tet10) with the front at `t_front` and the back at `t_back` (K), the body
/// force (0, 0, `body_z`) N/m³ and `mounts`; returns the structural run's directory.
fn run_mirror(
    size_mm: f64,
    (t_front, t_back): (f64, f64),
    body_z: f64,
    mounts: &[Mount],
    runs_root: &Path,
) -> PathBuf {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mirror/mirror.step");
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };
    let spec = MeshSpec {
        size: Length::new(size_mm),
        order: ElementOrder::Quadratic,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let thermal = rumi_thermal::run_steady_meshed(
        &step,
        &spec,
        &[
            (plane(0.0), Temperature::new(t_front)),
            (plane(H_MM), Temperature::new(t_back)),
        ],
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
    let run = run_static(
        &thermal,
        &StaticInput {
            t_ref: Temperature::new(T_REF),
            materials: &materials,
            body_force: [
                BodyForce::new(0.0),
                BodyForce::new(0.0),
                BodyForce::new(body_z),
            ],
            rollers: &[],
            mounts,
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    // Provenance: the structural run's one upstream is the thermal run (ADR-0010).
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());
    dir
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

/// `(r, u_z)` in mm at every node of `opt:0`, from the run's `export.json`.
fn optical_face(dir: &Path) -> Vec<(f64, f64)> {
    let export = read_json(&dir.join("export.json"));
    let face = &export["faces"]["opt:0"];
    let xyz = face["xyz_mm"].as_array().expect("opt:0 xyz_mm");
    let u = face["u_mm"].as_array().expect("opt:0 u_mm");
    assert_eq!(xyz.len(), u.len());
    assert!(!xyz.is_empty(), "opt:0 has nodes");
    let f = |v: &Value| v.as_f64().expect("number");
    xyz.iter()
        .zip(u)
        .map(|(p, u)| {
            assert_eq!(f(&p[2]), 0.0, "opt:0 lies on z = 0");
            (f(&p[0]).hypot(f(&p[1])), f(&u[2]))
        })
        .collect()
}

/// The largest |u_z − want(r)| over the face and the u_z of the node nearest the axis, in mm.
fn against(face: &[(f64, f64)], want: impl Fn(f64) -> f64) -> (f64, f64) {
    let worst = face
        .iter()
        .map(|&(r, uz)| (uz - want(r)).abs())
        .fold(0.0, f64::max);
    let centre = face
        .iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a node");
    println!("node nearest the axis: r = {:.4} mm", centre.0);
    (worst, centre.1)
}

/// The plate closed form's deflection at `r_mm`, in mm, positive along the load: bending (art. 16) plus
/// shear (art. 20). SI inside.
fn plate_sag_mm(r_mm: f64) -> f64 {
    let (a, h, r) = (A_MM * 1e-3, H_MM * 1e-3, r_mm * 1e-3);
    let q = RHO_G * h;
    let d = E * h.powi(3) / (12.0 * (1.0 - NU * NU));
    let g = E / (2.0 * (1.0 + NU));
    let bending = q * (a * a - r * r) * ((5.0 + NU) / (1.0 + NU) * a * a - r * r) / (64.0 * d);
    let shear = 3.0 * q * (a * a - r * r) / (8.0 * g * h);
    (bending + shear) * 1e3
}

/// The mesh sizes of the edge case, in mm: the stated mesh (5 mm, two Tet10 through the thickness) and the
/// one twice as coarse, then any `RUMI_MIRROR_SIZES` adds (comma-separated, by hand: with 2.5 mm the file's
/// two tests take a bit over a minute and about 4 GB on a 16 GB Mac; the gate does not run it, since the size
/// adds over a minute and 4 GB to every gate).
fn edge_sizes() -> Vec<f64> {
    let mut sizes = vec![10.0, 5.0];
    if let Ok(more) = std::env::var("RUMI_MIRROR_SIZES") {
        sizes.extend(more.split(',').map(|s| {
            s.trim()
                .parse::<f64>()
                .expect("RUMI_MIRROR_SIZES: mm, comma-separated")
        }));
    }
    sizes
}

/// The halving record (also in `fixtures/mirror/README.md`, Measured; 2026-12-07, Gmsh 4.15.2, with
/// `RUMI_MIRROR_SIZES=2.5`): the largest |u_z − w(r)| over `opt:0`, as a fraction of the centre sag, is
/// 4.72e-3 at 10 mm (13,023 nodes), 3.67e-3 at 5 mm (39,916 nodes) and 3.49e-3 at 2.5 mm (161,205 nodes):
/// it changes by 1.0e-3 and then 1.8e-4 of the sag under the two halvings, and settles 0.35% under the closed
/// form, whose shear factor 3/2 is the larger of the two in use (`MIRROR_SAG_REL`). The row's kill criterion
/// is 2%.
#[test]
fn mirror_on_its_edge_sags_as_a_plate() {
    // The rim held in z; three rim vertices hold x, y and the rotation about z.
    let mut mounts: Vec<Mount> = (0..4)
        .map(|k| Mount::Face {
            name: format!("mirror:rim{k}"),
            u: [None, None, Some(Length::new(0.0))],
        })
        .collect();
    mounts.push(rim_point(A_MM, 0.0, [false, true, false]));
    mounts.push(rim_point(-A_MM, 0.0, [false, true, false]));
    mounts.push(rim_point(0.0, A_MM, [true, false, false]));
    let sag = plate_sag_mm(0.0);
    for size in edge_sizes() {
        let runs_root =
            PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("mirror_edge_{size}"));
        let _ = std::fs::remove_dir_all(&runs_root);
        // Uniform T_ref: no thermal strain. Gravity along −Z.
        let dir = run_mirror(size, (T_REF, T_REF), -RHO_G, &mounts, &runs_root);
        let face = optical_face(&dir);
        let (worst, centre) = against(&face, |r| -plate_sag_mm(r));
        println!(
            "{size} mm: {} nodes on opt:0; u_z nearest the axis {centre:.6e} mm, closed-form centre \
             {:.6e} mm; largest |u_z - w(r)| {worst:.3e} mm ({:.3e} of the sag)",
            face.len(),
            -sag,
            worst / sag
        );
        assert!(
            worst <= tolerances::MIRROR_SAG_REL * sag,
            "{size} mm: largest |u_z − w(r)| {worst} mm over opt:0, tolerance {} of the centre sag {sag} mm",
            tolerances::MIRROR_SAG_REL
        );
    }
}

#[test]
fn free_mirror_with_a_gradient_bows_without_stress() {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mirror_gradient");
    let _ = std::fs::remove_dir_all(&runs_root);
    // 3-2-1 on three rim vertices of the front: z at each, y at (±a, 0), x at (0, a).
    let mounts = [
        rim_point(A_MM, 0.0, [false, true, true]),
        rim_point(-A_MM, 0.0, [false, true, true]),
        rim_point(0.0, A_MM, [true, false, true]),
    ];
    // The front at T_ref and the back 1 K warmer: T − T_ref = g z, g = ΔT / h.
    let dt = 1.0;
    let dir = run_mirror(5.0, (T_REF, T_REF + dt), 0.0, &mounts, &runs_root);
    // u_z on z = 0 is α g (a² − r²) / 2 once the rim sits at zero: the centre moves toward the warm back.
    let curvature_per_mm = ALPHA * dt / H_MM;
    let bow = curvature_per_mm * A_MM * A_MM / 2.0;
    let face = optical_face(&dir);
    let (worst, centre) = against(&face, |r| curvature_per_mm * (A_MM * A_MM - r * r) / 2.0);
    println!(
        "{} nodes on opt:0; centre u_z {centre:.6e} mm, closed form {bow:.6e} mm; \
         largest |u_z - bow(r)| {worst:.3e} mm ({:.3e} of the bow)",
        face.len(),
        worst / bow
    );
    assert!(
        worst <= tolerances::MIRROR_BOW_REL * bow,
        "largest |u_z − α g (a² − r²)/2| {worst} mm over opt:0, tolerance {} of the bow {bow} mm",
        tolerances::MIRROR_BOW_REL
    );

    // Every tet: no stress, against the stress a fully held plate would carry, E·α·ΔT.
    let scale = E * ALPHA * dt;
    let stress = read_json(&dir.join("stress.json"));
    let tets = stress.as_array().expect("stress.json is an array");
    assert!(!tets.is_empty());
    let worst_sigma = tets
        .iter()
        .flat_map(|t| (0..6).map(move |i| t["sigma_Pa"][i].as_f64().expect("sigma_Pa").abs()))
        .fold(0.0, f64::max);
    println!("largest |sigma| {worst_sigma:.3e} Pa (E alpha dT = {scale:.3e} Pa)");
    assert!(
        worst_sigma <= tolerances::MIRROR_BOW_STRESS_REL * scale,
        "largest |σ| {worst_sigma} Pa, tolerance {} of E α ΔT = {scale} Pa",
        tolerances::MIRROR_BOW_STRESS_REL
    );
}
