//! Plan #3571, #3591: `run_static` on a joined mesh (ADR-0106). The bar is 1 x 1 x 2 mm: a Hex8 for z 0..1, and
//! above it a Pyramid5 on the hex's top face with its apex at the middle of the upper box, the rest of that box
//! being ten Tet10. The pyramid's eight edges are shared with the Tet10, so the run has to add their rows.
//!
//! oracle: closed-form free thermal expansion and statics; spec ADR-0106

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::MPC_ROUND_OFF_REL;
use rumi_core::{
    BodyForce, Conductivity, Cte, Error, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mesh::VolumeMesh;
use rumi_structural::{
    Axis, ElasticMaterial, ExportDetail, FacePlane, Mount, StaticInput, StaticOptions, run_static,
};

const T_REF: f64 = 300.0;
const DT: f64 = 50.0;
const ALPHA: f64 = 2e-5;
const E: f64 = 70e9;

fn pt(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn joined_bar() -> VolumeMesh {
    const APEX: usize = 12;
    let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let mut nodes: Vec<Point3> = [0.0, 1.0, 2.0]
        .into_iter()
        .flat_map(|z| square.map(|(x, y)| pt(x, y, z)))
        .collect();
    nodes.push(pt(0.5, 0.5, 1.5));
    // The upper box's top and four sides, counter-clockwise seen from outside. The sides start on the
    // pyramid's base edge.
    let faces = [
        [8, 9, 10, 11],
        [4, 5, 9, 8],
        [5, 6, 10, 9],
        [6, 7, 11, 10],
        [7, 4, 8, 11],
    ];
    let mut mids = BTreeMap::new();
    let mut mid = |a: usize, b: usize, nodes: &mut Vec<Point3>| {
        *mids.entry([a.min(b), a.max(b)]).or_insert_with(|| {
            let (p, q) = (nodes[a], nodes[b]);
            let half = |p: Length, q: Length| 0.5 * (p.value() + q.value());
            nodes.push(pt(half(p.x, q.x), half(p.y, q.y), half(p.z, q.z)));
            nodes.len() - 1
        })
    };
    let (mut tets, mut tet_mids) = (Vec::new(), Vec::new());
    let mut boundary = BTreeMap::from([("top".to_string(), Vec::new())]);
    let mut boundary_mids = BTreeMap::from([("top".to_string(), Vec::new())]);
    boundary.insert("upper".to_string(), Vec::new());
    boundary_mids.insert("upper".to_string(), Vec::new());
    for (f, [a, b, c, d]) in faces.into_iter().enumerate() {
        for [p, q, r] in [[a, b, c], [a, c, d]] {
            let t = [p, r, q, APEX];
            tets.push(t);
            tet_mids.push(
                [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]]
                    .map(|[i, j]| mid(t[i], t[j], &mut nodes)),
            );
            let tag = if f == 0 { "top" } else { "upper" };
            boundary.get_mut(tag).expect("tag").push([p, q, r]);
            let m = [
                mid(p, q, &mut nodes),
                mid(q, r, &mut nodes),
                mid(r, p, &mut nodes),
            ];
            boundary_mids.get_mut(tag).expect("tag").push(m);
        }
    }
    let quads = [
        ("bottom", [0, 3, 2, 1]),
        ("y0", [0, 1, 5, 4]),
        ("x1", [1, 2, 6, 5]),
        ("y1", [2, 3, 7, 6]),
        ("x0", [3, 0, 4, 7]),
    ];
    VolumeMesh {
        nodes,
        tets,
        tet_mids,
        hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7]],
        pyramids: vec![[4, 5, 6, 7, APEX]],
        regions: vec!["bar".to_string(); 12],
        boundary,
        boundary_mids,
        boundary_quads: quads
            .into_iter()
            .map(|(tag, q)| (tag.to_string(), vec![q]))
            .collect(),
        ..VolumeMesh::default()
    }
}

/// A new, empty runs root and the thermal run of `mesh` with both ends held at `T_REF + DT`.
fn thermal_run(mesh: &VolumeMesh, name: &str) -> (PathBuf, rumi_jobs::RunId) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("joined_bar_{name}"));
    let _ = std::fs::remove_dir_all(&root);
    let mesh_run = rumi_jobs::Run::create(&root, "test", "1", &[("a", b"a")], &[]).expect("run");
    let t = Temperature::new(T_REF + DT);
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };
    let thermal = rumi_thermal::run_steady_on_mesh(
        mesh,
        &mesh_run.id,
        &[(plane(0.0), t), (plane(2.0), t)],
        &[],
        &BTreeMap::from([("bar".to_string(), Conductivity::new(50.0))]),
        HeatGeneration::default(),
        &root,
    )
    .expect("thermal run");
    (root, thermal)
}

/// A 3-2-1 support at the corners (0, 0, z), (1, 0, z) and (0, 1, z).
fn three_two_one(z: f64) -> Vec<Mount> {
    let zero = Some(Length::new(0.0));
    let point = |x, y, u| Mount::Point { at: pt(x, y, z), u };
    vec![
        point(0.0, 0.0, [zero, zero, zero]),
        point(1.0, 0.0, [None, zero, zero]),
        point(0.0, 1.0, [None, None, zero]),
    ]
}

fn solve(
    mesh: &VolumeMesh,
    thermal: &rumi_jobs::RunId,
    mounts: &[Mount],
    body_force_z: f64,
    root: &Path,
) -> Result<rumi_jobs::RunId, Error> {
    let material = ElasticMaterial {
        e: Stress::new(E),
        nu: Ratio::new(0.3),
        alpha: Cte::new(ALPHA),
    };
    let materials = BTreeMap::from([("bar".to_string(), material)]);
    let input = StaticInput {
        t_ref: Temperature::new(T_REF),
        materials: &materials,
        body_force: [
            BodyForce::default(),
            BodyForce::default(),
            BodyForce::new(body_force_z),
        ],
        rollers: &[],
        mounts,
        nodal_stress: false,
    };
    let options = StaticOptions {
        mesh: Some(mesh),
        export: ExportDetail::Stress,
        ..Default::default()
    };
    run_static(thermal, &input, &options, root)
}

fn read(root: &Path, run: &rumi_jobs::RunId, file: &str) -> serde_json::Value {
    let bytes = std::fs::read(root.join(run.as_str()).join(file)).expect(file);
    serde_json::from_slice(&bytes).expect(file)
}

#[test]
fn a_joined_bar_expands_freely() {
    // oracle: closed-form free thermal expansion about the fixed corner: u = alpha dT x and no stress
    let mesh = joined_bar();
    let (root, thermal) = thermal_run(&mesh, "free");
    let run = solve(&mesh, &thermal, &three_two_one(0.0), 0.0, &root).expect("static run");
    let round_off = MPC_ROUND_OFF_REL.ratio().value();
    let strain = ALPHA * DT;

    let nodal = read(&root, &run, "nodal.json");
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert_eq!(nodes.len(), mesh.nodes.len());
    for n in nodes {
        for k in 0..3 {
            let want = strain * n["xyz_mm"][k].as_f64().expect("xyz_mm");
            let got = n["u_mm"][k].as_f64().expect("u_mm");
            // The bar is 2 mm long.
            assert!(
                (got - want).abs() <= round_off * strain * 2.0,
                "{n}: {want}"
            );
        }
    }
    let stress = read(&root, &run, "stress.json");
    let cells = stress.as_array().expect("stress.json is an array");
    assert_eq!(cells.len(), mesh.cell_count());
    for cell in cells {
        for s in cell["sigma_Pa"].as_array().expect("sigma_Pa") {
            let s = s.as_f64().expect("Pa");
            assert!(s.abs() <= round_off * E * strain, "{cell}");
        }
    }
}

#[test]
fn a_joined_bars_supports_carry_its_weight() {
    // oracle: closed-form statics: the supports' forces sum to minus the body force times the 2 mm^3 volume.
    // The supports are on the pyramid's base, so they carry the mid-edge nodes' share only through the rows.
    let mesh = joined_bar();
    let (root, thermal) = thermal_run(&mesh, "weight");
    let body_force = 1e9;
    let run = solve(&mesh, &thermal, &three_two_one(1.0), body_force, &root).expect("static run");
    let export = read(&root, &run, "export.json");
    let reactions = export["reactions"].as_array().expect("reactions");
    assert_eq!(reactions.len(), 3);
    let sum: f64 = reactions
        .iter()
        .map(|r| r["force_N"][2].as_f64().expect("force_N"))
        .sum();
    let weight = body_force * 2e-9;
    // The thermal expansion loads the same nodes with forces of this size that cancel.
    let scale = E * ALPHA * DT * 1e-6;
    assert!(
        (sum + weight).abs() <= MPC_ROUND_OFF_REL.ratio().value() * scale,
        "{sum} N against {weight} N"
    );
}

#[test]
fn a_support_on_a_shared_mid_edge_node_is_refused_by_name() {
    // oracle: spec ADR-0106: that node follows its edge's two ends, so no support can hold it too
    let mesh = joined_bar();
    let (root, thermal) = thermal_run(&mesh, "refusal");
    let node = (mesh.nodes.iter())
        .position(|&p| p == pt(0.5, 0.0, 1.0))
        .expect("the mid-edge node of edge 4-5");
    let mut mounts = three_two_one(0.0);
    mounts.push(Mount::Point {
        at: pt(0.5, 0.0, 1.0),
        u: [None, Some(Length::new(0.0)), None],
    });
    let runs_before = std::fs::read_dir(&root).expect("runs").count();
    match solve(&mesh, &thermal, &mounts, 0.0, &root) {
        Err(Error::Failed {
            what: "mount",
            detail,
        }) => {
            let want = format!("shared mid-edge node {node} is held by mount 3 (component 1)");
            assert!(detail.starts_with(&want), "{detail}");
            assert!(detail.contains("nodes 4 and 5"), "{detail}");
        }
        other => panic!("want Error::Failed {{ what: \"mount\" }}, got {other:?}"),
    }
    let runs_after = std::fs::read_dir(&root).expect("runs").count();
    assert_eq!(runs_after, runs_before, "a refusal leaves no run");
}
