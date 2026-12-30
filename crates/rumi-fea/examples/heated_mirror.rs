//! A mirror that is warmer at the back than at the front bows. This example builds the mirror from its dimensions,
//! meshes it, solves for the temperature and then for the deformation, and compares every node of the front face with
//! the exact answer.
//!
//! ```text
//! cargo run -p rumi-fea --example heated_mirror
//! ```
//!
//! Every step is Rust: the in-house mesher makes the mesh, so neither Gmsh nor CalculiX has to be installed.
//! `docs/getting-started.md` walks through the same analysis from the command line.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;

use rumi_fea::materials::lookup;
use rumi_fea::mesh::{Axis, FacePlane, FieldExport};
use rumi_fea::mesh_inhouse::{Order, mesh_parts_run};
use rumi_fea::parts::{Disc, PartSpec, Profile, axis_frame};
use rumi_fea::structural::{ElasticMaterial, Mount, StaticInput, StaticOptions, run_static};
use rumi_fea::thermal::run_steady_on_mesh;
use rumi_fea::units::{BodyForce, HeatGeneration, Length, Point3, Temperature};

const NM_PER_MM: f64 = 1.0e6;

fn main() -> Result<(), Box<dyn Error>> {
    // Every step writes its inputs and results to a directory of its own under this one.
    let runs = Path::new("runs");

    // The part: a flat disc 200 mm across and 10 mm thick, its front face on the plane z = 0. Each quantity is a type
    // with one unit, so a length (mm) cannot be passed where a temperature (K) belongs.
    let radius = Length::new(100.0);
    let thickness = Length::new(10.0);
    let mirror = PartSpec::Disc(Disc {
        name: "mirror".into(),
        frame: axis_frame(),
        radius,
        thickness,
        front: Profile::Flat,
        front_tag: None, // the default, "mirror:front"
        pads: vec![],
    });

    // The material: fused silica as Corning publishes it. The record holds the source and the valid temperatures, and
    // the lookup fails outside them.
    let front = Temperature::new(293.15);
    let back = Temperature::new(294.15);
    let silica = lookup("Corning 7980", front)?;

    // The mesh: ten-node tetrahedra with edges of about 10 mm.
    let (mesh_run, mesh) = mesh_parts_run(&[mirror], Length::new(10.0), Order::Quadratic, runs)?;

    // The temperature: the front face is held at 293.15 K and the back face 1 K warmer.
    let plane = |z| FacePlane {
        axis: Axis::Z,
        at: z,
    };
    let thermal_run = run_steady_on_mesh(
        &mesh,
        &mesh_run.id,
        &[(plane(Length::new(0.0)), front), (plane(thickness), back)],
        &[], // no convection
        &BTreeMap::from([("mirror".into(), silica.k)]),
        HeatGeneration::new(0.0),
        runs,
    )?;

    // The deformation, free of stress at the front's temperature. Three points on the rim stop the mirror from moving
    // as a whole and hold nothing else, so it is free to bow.
    let held = Some(Length::new(0.0));
    let point = |x: f64, y: f64, u| Mount::Point {
        at: Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        },
        u,
    };
    let structural_run = run_static(
        &thermal_run,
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
                point(100.0, 0.0, [None, held, held]),
                point(-100.0, 0.0, [None, held, held]),
                point(0.0, 100.0, [held, None, held]),
            ],
            nodal_stress: false,
        },
        &StaticOptions {
            mesh: Some(&mesh),
            ..StaticOptions::default()
        },
        runs,
    )?;

    // The check. A free plate whose temperature rises by dT through its thickness h bends into a shallow bowl and
    // carries no stress. Measured from the rim, a point of the front face at radius r moves by
    // alpha dT (a^2 - r^2) / (2 h) along +z, where a is the plate's radius.
    let (a, h) = (radius.value(), thickness.value());
    let d_t = back.value() - front.value();
    let exact = |r2: f64| silica.alpha.value() * d_t * (a * a - r2) / (2.0 * h);

    let export = std::fs::read(runs.join(structural_run.as_str()).join("export.json"))?;
    let export: FieldExport = serde_json::from_slice(&export)?;
    let face = &export.faces["mirror:front"];
    let displacement = face
        .u_mm
        .as_ref()
        .ok_or("a structural run exports displacement")?;

    let mut worst = 0.0_f64;
    let mut center = (f64::INFINITY, 0.0);
    for (p, u) in face.xyz_mm.iter().zip(displacement) {
        let r2 = p[0] * p[0] + p[1] * p[1];
        worst = worst.max((u[2] - exact(r2)).abs());
        if r2 < center.0 {
            center = (r2, u[2]);
        }
    }

    println!(
        "mesh         {} nodes, {} tetrahedra",
        mesh.nodes.len(),
        mesh.tets.len()
    );
    println!("center bow   {:.4} nm computed", center.1 * NM_PER_MM);
    println!("             {:.4} nm exact", exact(center.0) * NM_PER_MM);
    println!(
        "worst error  {:.4} nm over the {} nodes of the front face",
        worst * NM_PER_MM,
        face.nodes.len()
    );
    println!(
        "results      {}",
        runs.join(structural_run.as_str()).display()
    );
    Ok(())
}
