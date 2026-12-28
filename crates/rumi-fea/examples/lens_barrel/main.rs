//! Three glass lenses in an aluminum barrel absorb sunlight. This example builds the assembly from its dimensions,
//! meshes it as one bonded body, solves for the temperature and the deformation, and reports what an optical engineer
//! needs from it: how warm each lens surface gets and how far it moves.
//!
//! ```text
//! cargo run -p rumi-fea --example lens_barrel
//! ```
//!
//! It also draws `runs/lens-barrel.svg`, the picture at the top of the repository's README. Every step is Rust, so
//! neither Gmsh nor CalculiX has to be installed. No exact answer exists for this shape. What can be checked is the
//! heat: all that the lenses absorb has to leave through the barrel, so the example prints both numbers.

mod section;

use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;

use rumi_fea::materials::lookup;
use rumi_fea::mesh::FieldExport;
use rumi_fea::mesh_inhouse::{Chords, Order, mesh_parts_run_chords};
use rumi_fea::parts::{
    Barrel, BoreStep, CapFace, CappedDisc, Frame, PartSpec, Profile, axis_frame,
};
use rumi_fea::structural::{ElasticMaterial, Mount, StaticInput, StaticOptions, run_static};
use rumi_fea::thermal::{ExportDetail, Power, SteadyLoads, run_steady_on_mesh_exporting};
use rumi_fea::tolerance::DistTol;
use rumi_fea::units::{
    BodyForce, HeatFlow, HeatGeneration, Length, Point3, Temperature, TemperatureChange,
};

/// A lens with two convex faces. Its front face stops 2 mm short of the rim, and the flat ring around it rests on a
/// shoulder of the barrel. Lengths are in mm, along the optical axis or from it.
struct Lens {
    name: &'static str,
    /// Where the shoulder it rests on is.
    seat: f64,
    /// The radius of the rim.
    rim: f64,
    /// The thickness on the axis.
    thickness: f64,
    /// The radii of curvature of the two faces.
    front_curvature: f64,
    back_curvature: f64,
    /// The sunlight it absorbs, in W.
    absorbed: f64,
}

const LENSES: [Lens; 3] = [
    Lens {
        name: "lens1",
        seat: 1.0,
        rim: 12.0,
        thickness: 4.5,
        front_curvature: 60.0,
        back_curvature: 40.0,
        absorbed: 0.5,
    },
    Lens {
        name: "lens2",
        seat: 9.0,
        rim: 7.0,
        thickness: 3.5,
        front_curvature: 25.0,
        back_curvature: 25.0,
        absorbed: 0.3,
    },
    Lens {
        name: "lens3",
        seat: 15.5,
        rim: 10.0,
        thickness: 4.0,
        front_curvature: 50.0,
        back_curvature: 50.0,
        absorbed: 0.2,
    },
];

/// The width of the flat ring around each front face, in mm.
const RING: f64 = 2.0;
/// The barrel starts here and each lens's bore ends at the matching entry, in mm.
const BARREL_START: f64 = -1.5;
const BORE_ENDS: [f64; 3] = [7.0, 13.5, 21.0];

/// The frame of a part whose origin is on the axis at `z` mm.
fn at(z: f64) -> Frame {
    Frame {
        origin: Point3 {
            z: Length::new(z),
            ..Point3::default()
        },
        ..axis_frame()
    }
}

fn lens(l: &Lens) -> PartSpec {
    // The front face bulges past the shoulder by its sag, so its vertex, the origin of the part, sits that far in
    // front of it.
    let front_face = l.rim - RING;
    let sag = l.front_curvature - (l.front_curvature.powi(2) - front_face.powi(2)).sqrt();
    PartSpec::CappedDisc(CappedDisc {
        name: l.name.into(),
        frame: at(l.seat - sag),
        radius: Length::new(l.rim),
        thickness: Length::new(l.thickness),
        front: CapFace {
            profile: Profile::Sphere {
                radius: Length::new(l.front_curvature),
            },
            cap_radius: Some(Length::new(front_face)),
        },
        back: CapFace {
            profile: Profile::Sphere {
                radius: Length::new(-l.back_curvature),
            },
            cap_radius: None,
        },
        front_tag: None, // the defaults, "lens1:front" and "lens1:back"
        back_tag: None,
    })
}

/// The barrel's bore narrows in front of each lens to make its shoulder, then fits its rim.
fn barrel() -> PartSpec {
    let mut bore = vec![];
    let mut z = BARREL_START;
    for (l, end) in LENSES.iter().zip(BORE_ENDS) {
        bore.push(BoreStep {
            radius: Length::new(l.rim - RING / 2.0),
            length: Length::new(l.seat - z),
        });
        bore.push(BoreStep {
            radius: Length::new(l.rim),
            length: Length::new(end - l.seat),
        });
        z = end;
    }
    PartSpec::Barrel(Barrel {
        name: "barrel".into(),
        frame: at(BARREL_START),
        outer_radius: Length::new(15.0),
        bore,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let runs = Path::new("runs");
    let ambient = Temperature::new(293.15);

    // One mesh of all four parts, its edges about 2 mm and its curved faces within 0.05 mm of the true ones. Where a
    // lens touches the barrel the two share nodes, so they are bonded there, as if glued.
    let mut parts = vec![barrel()];
    parts.extend(LENSES.iter().map(lens));
    let (mesh_run, mesh) = mesh_parts_run_chords(
        &parts,
        Length::new(2.0),
        Order::Quadratic,
        &Chords {
            default: Some(DistTol::new(Length::new(0.05))),
            ..Chords::default()
        },
        runs,
    )?;

    // Materials are given per part, from the cited records of `rumi-materials`. A part with no material is an error,
    // never a default.
    let aluminum = lookup("6061-T6", ambient)?;
    let glass = lookup("N-BK7", ambient)?;
    let mut materials = BTreeMap::from([("barrel".to_string(), aluminum)]);
    materials.extend(LENSES.iter().map(|l| (l.name.to_string(), glass)));

    // The temperature: each lens absorbs its sunlight at the front face, and the outside of the barrel is held at room
    // temperature. Loads name the faces they act on.
    let sunlight: Vec<Power> = LENSES
        .iter()
        .map(|l| Power {
            face: format!("{}:front", l.name),
            p: HeatFlow::new(l.absorbed),
        })
        .collect();
    let thermal_run = run_steady_on_mesh_exporting(
        &mesh,
        &mesh_run.id,
        &SteadyLoads {
            fixed: &[],
            fixed_faces: &[("barrel:outer".into(), ambient)],
            convection: &[],
            flux: &[],
            power: &sunlight,
            k: &materials.iter().map(|(n, m)| (n.clone(), m.k)).collect(),
            q: HeatGeneration::new(0.0),
            source: None,
        },
        ExportDetail::Faces,
        runs,
    )?;

    // The deformation: the front end of the barrel is bolted to something rigid.
    let elastic = materials.iter().map(|(name, m)| {
        let (e, nu, alpha) = (m.e, m.nu, m.alpha);
        (name.clone(), ElasticMaterial { e, nu, alpha })
    });
    let structural_run = run_static(
        &thermal_run,
        &StaticInput {
            t_ref: ambient,
            materials: &elastic.collect(),
            body_force: [BodyForce::new(0.0); 3],
            rollers: &[],
            mounts: &[Mount::Face {
                name: "barrel:end0".into(),
                u: [Some(Length::new(0.0)); 3],
            }],
            nodal_stress: false,
        },
        &StaticOptions {
            mesh: Some(&mesh),
            ..StaticOptions::default()
        },
        runs,
    )?;

    // The results, read back from the files each run wrote.
    let thermal_dir = runs.join(thermal_run.as_str());
    let structural_dir = runs.join(structural_run.as_str());
    let warm: FieldExport =
        serde_json::from_slice(&std::fs::read(thermal_dir.join("export.json"))?)?;
    let moved: FieldExport =
        serde_json::from_slice(&std::fs::read(structural_dir.join("export.json"))?)?;
    let heat: BTreeMap<String, f64> =
        serde_json::from_slice(&std::fs::read(thermal_dir.join("reactions.json"))?)?;

    println!(
        "mesh      {} nodes, {} tetrahedra in {} parts",
        mesh.nodes.len(),
        mesh.tets.len(),
        parts.len()
    );
    println!(
        "heat      {:.4} W into the lenses, {:.4} W out through the barrel",
        sunlight.iter().map(|p| p.p.value()).sum::<f64>(),
        -heat["barrel:outer"]
    );
    println!("\n              warmer than the barrel     center moves");
    println!("surface       center         edge        along the axis");
    for tag in LENSES
        .iter()
        .flat_map(|l| [format!("{}:front", l.name), format!("{}:back", l.name)])
    {
        let face = &warm.faces[&tag];
        let t = face.t_k.as_ref().ok_or("a thermal run exports T")?;
        let u = moved.faces[&tag]
            .u_mm
            .as_ref()
            .ok_or("a structural run exports u")?;
        let r = |i: &usize| face.xyz_mm[*i][0].hypot(face.xyz_mm[*i][1]);
        let by_radius = |a: &usize, b: &usize| r(a).total_cmp(&r(b));
        let center = (0..t.len()).min_by(by_radius).ok_or("an empty face")?;
        let edge = (0..t.len()).max_by(by_radius).ok_or("an empty face")?;
        println!(
            "{tag:<12}  {:6.2} K     {:6.2} K     {:8.3} um",
            t[center] - ambient.value(),
            t[edge] - ambient.value(),
            u[center][2] * 1.0e3
        );
    }

    let nodal: Vec<serde_json::Value> =
        serde_json::from_slice(&std::fs::read(thermal_dir.join("nodal.json"))?)?;
    let rise: Vec<TemperatureChange> = nodal
        .iter()
        .map(|n| Some(TemperatureChange::new(n["T_K"].as_f64()? - ambient.value())))
        .collect::<Option<_>>()
        .ok_or("a nodal temperature is missing")?;
    let labels = LENSES.map(|l| {
        let middle = Length::new(l.seat + l.thickness / 2.0);
        (format!("{:.1} W", l.absorbed), middle)
    });
    let svg = runs.join("lens-barrel.svg");
    std::fs::write(&svg, section::draw(&mesh, &rise, &labels))?;
    println!("\ndrew {}", svg.display());
    Ok(())
}
