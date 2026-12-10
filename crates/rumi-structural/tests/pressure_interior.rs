//! Row `loads-by-face` (review): a pressure on a tag whose triangle lies between two elements is refused
//! before the run starts, naming the face, and leaves no run directory.
//!
//! oracle: property a face that two elements share has no outward side, so it can carry no pressure;
//! the refusal is the request's (`pressure`, naming the tag), made before the run starts

mod common;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, Error, HeatGeneration, Length, Ratio, Stress, Temperature,
};
use rumi_structural::{
    Axis, ElasticMaterial, ExportDetail, FacePlane, Pressure, StaticInput, StaticOptions,
    run_static,
};

use common::upstream_of;

#[test]
fn a_pressure_on_a_face_between_two_elements_is_refused_before_the_run() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("pressure_interior");
    let _ = std::fs::remove_dir_all(&runs_root);
    let t = Temperature::new(300.0);
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(1.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(0.0), t), (plane(50.0), t)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let manifest = common::read_json(&runs_root.join(thermal.as_str()).join("manifest.json"));
    let mut mesh =
        rumi_mesh_gmsh::open_mesh(&runs_root.join(upstream_of(&manifest))).expect("open mesh");

    // A triangle two tets share, tagged as if it were a boundary face.
    let mut count: HashMap<[usize; 3], (usize, [usize; 3])> = HashMap::new();
    for tet in &mesh.tets {
        for skip in 0..4 {
            let tri: Vec<usize> = (0..4).filter(|&i| i != skip).map(|i| tet[i]).collect();
            let tri = [tri[0], tri[1], tri[2]];
            let mut key = tri;
            key.sort_unstable();
            count.entry(key).or_insert((0, tri)).0 += 1;
        }
    }
    let mut shared: Vec<[usize; 3]> = count
        .values()
        .filter(|(n, _)| *n == 2)
        .map(|(_, tri)| *tri)
        .collect();
    shared.sort_unstable();
    let inner = *shared.first().expect("a triangle two tets share");
    mesh.boundary.insert("inner".to_string(), vec![inner]);

    let material = |e: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(0.0),
        alpha: Cte::new(23e-6),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), material(70e9)),
        ("glass".to_string(), material(80e9)),
    ]
    .into();
    let input = StaticInput {
        t_ref: t,
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &[
            (plane(0.0), Axis::Z),
            (
                FacePlane {
                    axis: Axis::X,
                    at: Length::new(0.0),
                },
                Axis::X,
            ),
            (
                FacePlane {
                    axis: Axis::Y,
                    at: Length::new(0.0),
                },
                Axis::Y,
            ),
        ],
        mounts: &[],
        nodal_stress: false,
    };
    let pressure = [Pressure {
        face: "inner".to_string(),
        p: Stress::new(1e5),
    }];
    let options = StaticOptions {
        export: ExportDetail::Faces,
        pressure: &pressure,
        gravity: None,
        ..Default::default()
    };
    let runs_before = std::fs::read_dir(&runs_root).expect("runs root").count();
    let refused = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions {
            mesh: Some(&mesh),
            ..options
        },
        &runs_root,
    );
    match refused {
        Err(Error::Failed { what, detail }) => {
            assert_eq!(what, "pressure", "{detail}");
            assert!(detail.contains("inner"), "names the face: {detail}");
        }
        other => panic!("want a refusal of the face, got {other:?}"),
    }
    let runs_after = std::fs::read_dir(&runs_root).expect("runs root").count();
    assert_eq!(runs_before, runs_after, "no run directory is left");
}
