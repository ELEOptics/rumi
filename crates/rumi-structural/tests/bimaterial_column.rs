//! O2 (plan #60): linear thermo-elasticity with a material per part. The O1 fixture (`metal` under
//! `glass`, bonded on z = 30 mm) at a uniform 320 K against t_ref = 300 K, on rollers at the base and on
//! all four sides, expands along z only, each part at its own α.
//!
//! oracle: closed-form laterally constrained bimaterial column with ν = 0: u_x = u_y = 0 and
//! u_z = α_m·ΔT·z below the interface, α_m·ΔT·L_m + α_g·ΔT·(z − L_m) above it. With ν = 0, σ_zz
//! depends on ε_zz alone, so σ_zz = 0 gives ε_zz = αΔT in each part; the side rollers carry the uniform
//! σ_xx = σ_yy = −EαΔT per part, and the interface (normal z) carries no traction, so the 1D solution
//! satisfies the 3D equations exactly; it is piecewise linear with the interface a mesh face, so Tet4
//! reproduces it to round-off.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, Error, HeatGeneration, Length, Ratio, Stress, Temperature,
};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, run_static};

use common::{read_json, upstream_of};

#[test]
fn bimaterial_column() {
    // metal 10 x 10 x 30 mm under glass 10 x 10 x 20 mm, touching on z = 30 mm (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bimaterial_column");
    let (t_ref, t) = (300.0, 320.0);
    let dt = t - t_ref;
    let (l_m, l_g, side) = (30.0, 20.0, 10.0);
    // E in Pa, α in 1/K; ν = 0 for the exact 1D solution.
    let (e_m, alpha_m) = (70e9, 23e-6);
    let (e_g, alpha_g) = (80e9, 7e-6);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };

    // Uniform 320 K: both ends at the same temperature.
    let hot = Temperature::new(t);
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(1.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, l_m + l_g), hot)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    // Rollers on the base (u_z) and on all four sides (u_x, u_y): lateral expansion is held.
    let rollers = [
        (plane(Axis::Z, 0.0), Axis::Z),
        (plane(Axis::X, 0.0), Axis::X),
        (plane(Axis::X, side), Axis::X),
        (plane(Axis::Y, 0.0), Axis::Y),
        (plane(Axis::Y, side), Axis::Y),
    ];
    let materials: BTreeMap<String, ElasticMaterial> = [
        (
            "metal".to_string(),
            ElasticMaterial {
                e: Stress::new(e_m),
                nu: Ratio::new(0.0),
                alpha: Cte::new(alpha_m),
            },
        ),
        (
            "glass".to_string(),
            ElasticMaterial {
                e: Stress::new(e_g),
                nu: Ratio::new(0.0),
                alpha: Cte::new(alpha_g),
            },
        ),
    ]
    .into();

    // A region with no material, and a material for no region, are each an error naming it.
    let material_error =
        |materials: &BTreeMap<String, ElasticMaterial>, name: &str| match run_static(
            &thermal,
            Temperature::new(t_ref),
            materials,
            [BodyForce::default(); 3],
            &rollers,
            &runs_root,
        ) {
            Err(Error::Failed { what, detail }) => {
                assert_eq!(what, "material", "{detail}");
                assert!(detail.contains(name), "want {name} in {detail}");
                detail
            }
            other => {
                panic!("want Error::Failed {{ what: \"material\" }} naming {name}, got {other:?}")
            }
        };
    let mut no_glass = materials.clone();
    no_glass.remove("glass");
    material_error(&no_glass, "glass");
    let mut typo = materials.clone();
    typo.insert("glas".to_string(), materials["glass"]);
    let detail = material_error(&typo, "glas");
    // `glas` is in `glass`: the detail must name the unused key, not the region.
    assert!(!detail.contains("glass"), "{detail}");

    let run = run_static(
        &thermal,
        Temperature::new(t_ref),
        &materials,
        [BodyForce::default(); 3],
        &rollers,
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    assert!(
        dir.join("result.vtk").is_file(),
        "result.vtk in {}",
        dir.display()
    );

    // Every node: u = (0, 0, u_z(z)), u_z piecewise linear with its kink at the interface.
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let mut max_err: f64 = 0.0;
    for n in nodes {
        let z = n["xyz_mm"][2].as_f64().expect("xyz_mm");
        let u_z = if z <= l_m {
            alpha_m * dt * z
        } else {
            alpha_m * dt * l_m + alpha_g * dt * (z - l_m)
        };
        for (i, want) in [0.0, 0.0, u_z].into_iter().enumerate() {
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            max_err = max_err.max((u - want).abs());
            assert!(
                (u - want).abs() <= tolerances::DISPLACEMENT_MM,
                "node {} at z = {z} mm, component {i}: u = {u} mm, want {want} mm",
                n["id"]
            );
        }
    }
    println!("max nodal error: {max_err:e} mm");

    // Provenance: structural -> thermal -> mesh.
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(manifest["tool"], "rumi-structural");
    let thermal_id = upstream_of(&manifest);
    assert_eq!(thermal_id, thermal.as_str());
    let thermal_m = read_json(&runs_root.join(thermal_id).join("manifest.json"));
    assert_eq!(thermal_m["tool"], "rumi-thermal");
    let mesh_m = read_json(
        &runs_root
            .join(upstream_of(&thermal_m))
            .join("manifest.json"),
    );
    assert_eq!(mesh_m["tool"], "gmsh");
}
