//! A whole analysis through this crate alone, as a project that depends on nothing else of rumi writes it: a free mirror
//! warmer at the back than at the front (`examples/heated_mirror.rs`, smaller).
//!
//! oracle: closed-form a free disc whose temperature varies linearly through its thickness bows into a sphere:
//! measured from the rim, u_z(r) = α ΔT (a² − r²) / (2 h) (Boley and Weiner 1960, *Theory of Thermal Stresses*),
//! within `MIRROR_BOW_REL`, the bound `rumi-structural`'s `mirror_under_load.rs` derives for the same case.

#[path = "../../rumi-structural/tests/tolerances.rs"]
mod tolerances;

use std::collections::BTreeMap;
use std::path::Path;

use rumi_fea::mesh::{Axis, FacePlane, FieldExport};
use rumi_fea::mesh_inhouse::{Order, mesh_parts_run};
use rumi_fea::parts::{Disc, PartSpec, Profile, axis_frame};
use rumi_fea::structural::{ElasticMaterial, Mount, StaticInput, StaticOptions, run_static};
use rumi_fea::thermal::run_steady_on_mesh;
use rumi_fea::units::{BodyForce, HeatGeneration, Length, Point3, Temperature};

/// Given a free disc of fused silica 1 K warmer at the back; when it is meshed and solved through `rumi_fea`; then every
/// node of its front face moves along the axis as the closed form says.
#[test]
fn a_heated_mirror_bows_as_the_closed_form_says() {
    let runs = Path::new(env!("CARGO_TARGET_TMPDIR")).join("front");
    let _ = std::fs::remove_dir_all(&runs);
    let (a, h) = (30.0, 6.0);
    let (front, back) = (Temperature::new(293.15), Temperature::new(294.15));
    let silica = rumi_fea::materials::lookup("Corning 7980", front).expect("a known glass");
    let mirror = PartSpec::Disc(Disc {
        name: "mirror".into(),
        frame: axis_frame(),
        radius: Length::new(a),
        thickness: Length::new(h),
        front: Profile::Flat,
        front_tag: None,
        pads: vec![],
    });
    let (mesh_run, mesh) =
        mesh_parts_run(&[mirror], Length::new(6.0), Order::Quadratic, &runs).expect("a mesh");
    let plane = |z| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let thermal = run_steady_on_mesh(
        &mesh,
        &mesh_run.id,
        &[(plane(0.0), front), (plane(h), back)],
        &[],
        &BTreeMap::from([("mirror".into(), silica.k)]),
        HeatGeneration::new(0.0),
        &runs,
    )
    .expect("temperatures");
    let held = Some(Length::new(0.0));
    let point = |x: f64, y: f64, u| Mount::Point {
        at: Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        },
        u,
    };
    let run = run_static(
        &thermal,
        &StaticInput {
            t_ref: front,
            materials: &BTreeMap::from([(
                "mirror".into(),
                ElasticMaterial {
                    e: silica.e,
                    nu: silica.nu,
                    alpha: silica.alpha,
                },
            )]),
            body_force: [BodyForce::new(0.0); 3],
            rollers: &[],
            mounts: &[
                point(a, 0.0, [None, held, held]),
                point(-a, 0.0, [None, held, held]),
                point(0.0, a, [held, None, held]),
            ],
            nodal_stress: false,
        },
        &StaticOptions {
            mesh: Some(&mesh),
            ..StaticOptions::default()
        },
        &runs,
    )
    .expect("displacements");

    let export = std::fs::read(runs.join(run.as_str()).join("export.json")).expect("export.json");
    let export: FieldExport = serde_json::from_slice(&export).expect("the export's fields");
    let face = &export.faces["mirror:front"];
    let u = face.u_mm.as_ref().expect("a displacement per node");
    assert!(!u.is_empty(), "the front face has nodes");
    assert_eq!(u.len(), face.xyz_mm.len(), "one displacement for each node");
    let rise = back.value() - front.value();
    let exact = |r2: f64| silica.alpha.value() * rise * (a * a - r2) / (2.0 * h);
    let worst = face
        .xyz_mm
        .iter()
        .zip(u)
        .map(|(p, u)| (u[2] - exact(p[0] * p[0] + p[1] * p[1])).abs())
        .fold(0.0, f64::max);
    println!("worst error {worst:e} mm of a bow of {:e} mm", exact(0.0));
    assert!(
        worst <= tolerances::MIRROR_BOW_REL * exact(0.0),
        "worst error {worst:e} mm, bow {:e} mm",
        exact(0.0)
    );
}
