//! A mesh can hold pyramids, and every tool that cannot use them yet refuses the mesh by name (#3577,
//! ADR-0106). `rumi-cli` depends on every crate asked here.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::units::{BodyForce, Cte, Density, Force, SpecificHeat};
use rumi_core::{Acceleration, Conductivity, HeatGeneration, Length, Point3, Ratio, Stress};
use rumi_core::{Temperature, Time};
use rumi_fem::{ElasticMaterial, ExtraLoads, Loads};
use rumi_mesh::{VolumeMesh, merge};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// One pyramid on the unit square, apex above its middle, its five faces tagged.
fn pyramid() -> VolumeMesh {
    VolumeMesh {
        nodes: vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 0.0, 0.0),
            p(1.0, 1.0, 0.0),
            p(0.0, 1.0, 0.0),
            p(0.5, 0.5, 1.0),
        ],
        pyramids: vec![[0, 1, 2, 3, 4]],
        regions: vec!["a".into()],
        boundary: BTreeMap::from([(
            "side".to_string(),
            vec![[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]],
        )]),
        boundary_quads: BTreeMap::from([("base".to_string(), vec![[0, 3, 2, 1]])]),
        ..VolumeMesh::default()
    }
}

#[test]
fn a_mesh_holds_a_pyramid() {
    // oracle: spec ADR-0106 (a pyramid is a cell, and not a tet)
    assert_eq!(pyramid().cell_count(), 1);
    assert!(!pyramid().is_all_tets());
}

#[test]
fn merging_keeps_the_cell_order() {
    // oracle: spec ADR-0106 (tets, hexes, wedges, pyramids; `regions` follows)
    let mixed = |name: &str| VolumeMesh {
        nodes: vec![p(0.0, 0.0, 0.0); 8],
        tets: vec![[0, 1, 2, 3]],
        hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7]],
        wedges: vec![[0, 1, 2, 3, 4, 5]],
        pyramids: vec![[0, 1, 2, 3, 4]],
        regions: ["t", "h", "w", "p"].map(|r| format!("{r}{name}")).to_vec(),
        ..VolumeMesh::default()
    };
    let m = merge(&mixed("a"), &mixed("b")).unwrap();
    assert_eq!(m.regions, ["ta", "tb", "ha", "hb", "wa", "wb", "pa", "pb"]);
    assert_eq!(m.pyramids, [[0, 1, 2, 3, 4], [8, 9, 10, 11, 12]]);
    assert_eq!(m.cell_count(), 8);
}

fn says_pyramids<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) {
    let Err(e) = r else {
        panic!("{what} took a mesh with a pyramid");
    };
    assert!(e.to_string().contains("pyramid"), "{what}: {e}");
}

const MATERIAL: ElasticMaterial = ElasticMaterial {
    e: Stress::new(70e9),
    nu: Ratio::new(0.3),
    alpha: Cte::new(23e-6),
};

#[test]
fn each_solve_refuses_a_pyramid() {
    let mesh = pyramid();
    let n = mesh.nodes.len();
    let t = vec![Temperature::new(300.0); n];
    let body_force = vec![[BodyForce::new(0.0); 3]; n];
    let loads = Loads {
        temperature: &t,
        t_ref: Temperature::new(293.15),
        body_force: &body_force,
    };
    let u = vec![[Length::new(0.0); 3]; n];
    says_pyramids(
        "solve_modes",
        rumi_fem::solve_modes(&mesh, &[MATERIAL], &[Density::new(2700.0)], &[], 1),
    );
    says_pyramids(
        "inertia_force",
        rumi_fem::inertia_force(
            &mesh,
            &[Density::new(2700.0)],
            &vec![[Acceleration::new(0.0); 3]; n],
        ),
    );
    says_pyramids("pressure_load", rumi_fem::pressure_load(&mesh, &[]));
    let force: Vec<[Force; 3]> = Vec::new();
    let body = [[BodyForce::new(0.0); 3]];
    let extra = ExtraLoads {
        nodal_force: &force,
        tet_body_force: &body,
    };
    says_pyramids(
        "a per-tet body force",
        rumi_fem::reactions_with(&mesh, &[MATERIAL], &loads, &extra, &u),
    );
}

#[test]
fn the_elastic_solve_and_stress_take_a_pyramid() {
    // oracle: closed-form free thermal expansion: the base held at u = α ΔT x, the apex follows it, and there
    // is no stress and no force (ADR-0106)
    let mesh = pyramid();
    let n = mesh.nodes.len();
    let dt = 50.0;
    let t_ref = Temperature::new(293.15);
    let t = vec![Temperature::new(t_ref.value() + dt); n];
    let body_force = vec![[BodyForce::new(0.0); 3]; n];
    let loads = Loads {
        temperature: &t,
        t_ref,
        body_force: &body_force,
    };
    let strain = MATERIAL.alpha.value() * dt;
    let free = |i: usize| {
        let p = mesh.nodes[i];
        [p.x, p.y, p.z].map(|c| Length::new(strain * c.value()))
    };
    let held: Vec<_> = (0..4)
        .flat_map(|node| {
            [rumi_mesh::Axis::X, rumi_mesh::Axis::Y, rumi_mesh::Axis::Z]
                .into_iter()
                .zip(free(node))
                .map(move |(a, c)| (node, a, c))
        })
        .collect();
    let round_off = rumi_core::tolerance::MPC_ROUND_OFF_REL.ratio().value();
    let u = rumi_fem::solve_elastic(&mesh, &[MATERIAL], &loads, &held).expect("solve");
    for (got, want) in u[4].iter().zip(free(4)) {
        assert!(
            (got.value() - want.value()).abs() <= round_off * strain,
            "{got:?} {want:?}"
        );
    }
    let stress = MATERIAL.e.value() * strain;
    let sigma = rumi_fem::element_stress(&mesh, &[MATERIAL], &loads, &u).expect("stress");
    assert!(
        sigma[0]
            .iter()
            .all(|s| s.value().abs() <= round_off * stress),
        "{sigma:?}"
    );
    let nodal = rumi_fem::nodal_stress(&mesh, &sigma).expect("nodal stress");
    assert_eq!(nodal["a"].len(), n);
    let r = rumi_fem::reactions_with(&mesh, &[MATERIAL], &loads, &ExtraLoads::default(), &u)
        .expect("reactions");
    // Stress times the base of 1 mm², in N.
    for f in r.iter().flatten() {
        assert!(f.value().abs() <= round_off * stress * 1e-6, "{f:?}");
    }
}

type Writer = fn(&VolumeMesh) -> String;

#[test]
fn conduction_takes_a_pyramid() {
    // oracle: closed-form one temperature held at a node, no source and every face insulated: that
    // temperature everywhere (ADR-0106)
    let mesh = pyramid();
    let held = Temperature::new(300.0);
    let solved = rumi_fem::solve_conduction(
        &mesh,
        &[Conductivity::new(1.0)],
        &vec![HeatGeneration::new(0.0); mesh.nodes.len()],
        &BTreeMap::from([(0, held)]),
    )
    .expect("conduction");
    for t in &solved.temperature {
        let tolerance = rumi_core::tolerance::MPC_ROUND_OFF_REL.ratio().value() * held.value();
        assert!((t.value() - held.value()).abs() <= tolerance, "{t:?}");
    }
    let (root, id) = runs("steady");
    let k = BTreeMap::from([("a".to_string(), Conductivity::new(1.0))]);
    let fixed = [(
        rumi_mesh::FacePlane {
            axis: rumi_mesh::Axis::Z,
            at: Length::new(0.0),
        },
        held,
    )];
    let q = HeatGeneration::new(0.0);
    rumi_thermal::run_steady_on_mesh(&mesh, &id, &fixed, &[], &k, q, &root)
        .expect("steady thermal");
}

#[test]
fn each_mesh_tool_refuses_a_pyramid() {
    let mesh = pyramid();
    says_pyramids("drop_regions", rumi_mesh::merge::drop_regions(&mesh, &[]));
    let mut two = mesh.clone();
    two.pyramids.push([0, 1, 2, 3, 4]);
    two.regions.push("b".into());
    says_pyramids(
        "split_interface",
        rumi_mesh::split_interface(&two, "a", "b"),
    );
    let writes: [(&str, Writer); 2] = [
        ("write_export_modal", |m| {
            let fields = rumi_mesh::ModalFields {
                frequency: &[],
                participation: &[],
                effective_mass: &[],
                shapes: &[],
                shake: None,
            };
            rumi_mesh::write_export_modal(m, "run", &[], &fields)
        }),
        ("write_export_series", |m| {
            rumi_mesh::write_export_series(m, "run", &[], &[], &[])
        }),
    ];
    for (what, write) in writes {
        let panic = std::panic::catch_unwind(|| write(&pyramid())).expect_err(what);
        let text = panic.downcast_ref::<&str>().map_or_else(
            || panic.downcast_ref::<String>().cloned().unwrap_or_default(),
            ToString::to_string,
        );
        assert!(text.contains("pyramid"), "{what}: {text}");
    }
}

#[test]
fn the_vtk_and_export_writers_take_a_pyramid() {
    // oracle: metamorphic write then read is the identity on the cells (ADR-0106)
    let mesh = pyramid();
    let back = rumi_mesh::vtk::read_vtk(&rumi_mesh::write_vtk(&mesh, None, None)).unwrap();
    assert_eq!(back.pyramids, mesh.pyramids);
    let text = rumi_mesh::write_export(&mesh, "run", &[], None, None);
    let export: rumi_mesh::FieldExport = serde_json::from_str(&text).unwrap();
    assert_eq!(export.faces["base"].nodes, [0, 1, 2, 3]);
}

#[test]
fn no_check_passes_a_pyramid() {
    let mesh = pyramid();
    let (what, report) = (
        "constrained_delaunay",
        rumi_validate::constrained_delaunay(&mesh),
    );
    assert!(!report.is_pass(), "{what} passes a pyramid: {report}");
    assert!(report.to_string().contains("pyramid"), "{what}: {report}");
    let regions = rumi_validate::validate_regions(&mesh, &[]);
    assert!(regions.iter().all(|(_, r)| !r.is_pass()));
    let sub = rumi_validate::region_mesh(&mesh, &[], "a");
    assert_eq!(
        sub,
        VolumeMesh {
            boundary: BTreeMap::new(),
            boundary_quads: BTreeMap::new(),
            ..pyramid()
        }
    );
}

/// A new, empty runs root and the id of a run in it, to stand for a mesh or thermal run.
fn runs(name: &str) -> (PathBuf, rumi_jobs::RunId) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("pyramids-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    let run = rumi_jobs::Run::create(&root, "test", "1", &[("a", b"a")], &[]).unwrap();
    (root, run.id)
}

#[test]
fn each_run_refuses_a_pyramid() {
    let mesh = pyramid();
    let (root, id) = runs("runs");
    let k = BTreeMap::from([("a".to_string(), Conductivity::new(1.0))]);
    let fixed = [(
        rumi_mesh::FacePlane {
            axis: rumi_mesh::Axis::Z,
            at: Length::new(0.0),
        },
        Temperature::new(300.0),
    )];
    let q = HeatGeneration::new(0.0);
    let rho = BTreeMap::from([("a".to_string(), Density::new(2700.0))]);
    let cp = BTreeMap::from([("a".to_string(), SpecificHeat::new(900.0))]);
    let input = rumi_thermal::TransientRunInput {
        fixed: &fixed,
        convection: &[],
        k: &k,
        q,
        t0: Temperature::new(293.15),
        dt: Time::new(1.0),
        times: &[Time::new(1.0)],
        rho: &rho,
        cp: &cp,
    };
    says_pyramids(
        "transient thermal",
        rumi_thermal::run_transient_on_mesh(&mesh, &id, &input, &root),
    );
    let materials = BTreeMap::from([("a".to_string(), MATERIAL)]);
    let input = rumi_structural::StaticInput {
        t_ref: Temperature::new(293.15),
        materials: &materials,
        body_force: [BodyForce::new(0.0); 3],
        rollers: &[],
        mounts: &[],
        nodal_stress: false,
    };
    let options = rumi_structural::StaticOptions {
        mesh: Some(&mesh),
        ..Default::default()
    };
    says_pyramids(
        "static",
        rumi_structural::run_static(&id, &input, &options, &root),
    );
    let input = rumi_structural::ModalInput {
        materials: &materials,
        density: &rho,
        rollers: &[(fixed[0].0, rumi_mesh::Axis::Z)],
        mounts: &[],
        modes: 1,
        base_shake: None,
    };
    says_pyramids(
        "modal",
        rumi_structural::run_modal_on_mesh(&mesh, &id, &input, &root),
    );
}

#[test]
fn a_calculix_deck_takes_a_pyramid() {
    // oracle: spec ADR-0106 (`C3D8` with the apex listed four times)
    let mesh = pyramid();
    let model = rumi_ccx::inp::Model {
        k: BTreeMap::from([("a".to_string(), Conductivity::new(1.0))]),
        ..Default::default()
    };
    let deck = rumi_ccx::inp::write_model(&mesh, &model).expect("write_model");
    assert!(deck.contains("*ELEMENT, TYPE=C3D8, ELSET=REGION1\n1, 1, 2, 3, 4, 5, 5, 5, 5\n"));
    let step = rumi_ccx::inp::Step::Thermal { convection: &[] };
    rumi_ccx::inp::write_step(&mesh, &step).expect("write_step");
}
