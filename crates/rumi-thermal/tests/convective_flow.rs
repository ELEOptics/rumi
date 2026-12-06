//! O1 (plan #186, #175): a convective tag's reported flow is its convective flow, also where it shares an
//! edge with a fixed tag.
//!
//! oracle: closed-form the Robin flux of a temperature linear on each triangle, ∫ h (T∞ − T) dA =
//! h·A·(T∞ − T̄), T̄ the mean of the triangle's three nodal temperatures (exact: the consistent Robin terms
//! integrate a linear T exactly; Zienkiewicz, Taylor and Zhu, *The Finite Element Method: Its Basis and
//! Fundamentals*, 7th ed., ch. 3); property energy balance with q = 0: the fixed tag's flow is the
//! convective tag's negative.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{Conductivity, HeatGeneration, HeatTransferCoeff, Length, Temperature};
use rumi_thermal::{Axis, Convection, FacePlane, run_steady_with_convection};

use common::read_json;

#[test]
fn convective_flow_excludes_fixed_flow() {
    // A temp copy of two_slab.step whose face map also names the metal's x = 0 face, which shares its
    // z = 0 edge with the fixed metal:bottom.
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("convective_flow");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("temp dir");
    let step = tmp.join("two_slab.step");
    std::fs::copy(fixtures.join("two_slab.step"), &step).expect("copy two_slab.step");
    std::fs::write(
        tmp.join("two_slab.faces.json"),
        r#"{"glass:top": [5, 5, 50], "metal:bottom": [5, 5, 0], "metal:x0": [0, 5, 15]}"#,
    )
    .expect("write two_slab.faces.json");
    let runs_root = tmp.join("runs");

    // h in W/(m²·K), T in K.
    let (h, t_inf, t0) = (100.0, 350.0, 300.0);
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(167.0)),
        ("glass".to_string(), Conductivity::new(1.1)),
    ]
    .into();
    let fixed = [(
        FacePlane {
            axis: Axis::Z,
            at: Length::new(0.0),
        },
        Temperature::new(t0),
    )];
    let run = run_steady_with_convection(
        &step,
        Length::new(5.0),
        &fixed,
        &[Convection {
            face: "metal:x0".to_string(),
            h: HeatTransferCoeff::new(h),
            ambient: Temperature::new(t_inf),
        }],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", dir.display());

    // metal:x0's triangles, from the mesh run upstream of the thermal run.
    let manifest = read_json(&dir.join("manifest.json"));
    let mesh_run = manifest["upstream"][0].as_str().expect("one upstream run");
    let mesh = rumi_mesh_gmsh::open_mesh(&runs_root.join(mesh_run)).expect("mesh run");
    let triangles = &mesh.boundary["metal:x0"];

    // Σ h·A·(T∞ − T̄) over the triangles, A in m² from nodal.json's coordinates in mm.
    let nodal = read_json(&dir.join("nodal.json"));
    let nodal = nodal.as_array().expect("nodal.json is an array");
    let xyz_m = |n: usize| -> [f64; 3] {
        let c = |i: usize| Length::new(nodal[n]["xyz_mm"][i].as_f64().expect("xyz_mm")).m();
        [c(0), c(1), c(2)]
    };
    let t_k = |n: usize| nodal[n]["T_K"].as_f64().expect("T_K");
    let want: f64 = triangles
        .iter()
        .map(|&[a, b, c]| {
            let (pa, pb, pc) = (xyz_m(a), xyz_m(b), xyz_m(c));
            let u = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
            let v = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let area = 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let t_mean = (t_k(a) + t_k(b) + t_k(c)) / 3.0;
            h * area * (t_inf - t_mean)
        })
        .sum();

    let reactions = read_json(&dir.join("reactions.json"));
    let flow = |tag: &str| {
        reactions[tag]
            .as_f64()
            .unwrap_or_else(|| panic!("{tag} in reactions.json: {reactions}"))
    };
    let (conv, base) = (flow("metal:x0"), flow("metal:bottom"));
    println!("metal:x0 flow {conv:.6e} W (want {want:.6e} W), metal:bottom flow {base:.6e} W");
    assert!(
        (conv - want).abs() <= tolerances::HEAT_FLOW_REL * want.abs(),
        "metal:x0 flow {conv} W, want Σ h·A·(T∞ − T̄) = {want} W"
    );
    assert!(
        (base + conv).abs() <= tolerances::HEAT_FLOW_REL * want.abs(),
        "metal:bottom flow {base} W, want −{conv} W"
    );
}
