//! Plan #3194 O1: `run_static` on a transient thermal run at a stored time (`StaticOptions::time`, spec E5-06
//! item 6). The triplet (`fixtures/step/triplet.step` with its `triplet.faces.json`, Gmsh Tet4 at 2 mm) is heated
//! from its barrel bottom, `z = -1.914`, from 293.15 K to 313.15 K, outputs at 5 s and 20 s; one transient run
//! and one steady run of the same mesh are made once and shared by every test (`OnceLock`).
//!
//! oracle: spec E5-06 Test plan "structural at a time": `rumi_fem::solve_elastic` fed the `T_K` of
//! `t/<key>/nodal.json`, exact, no tolerance; spec E5-06 item 6 (the error texts and their order).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rumi_core::{
    BodyForce, Conductivity, Cte, Density, Error, HeatGeneration, Length, Point3, Ratio,
    SpecificHeat, Stress, Temperature, Time,
};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{
    Axis, ElasticMaterial, FacePlane, Mount, RunId, StaticInput, StaticOptions, run_static,
};
use rumi_thermal::TransientRunInput;
use serde_json::{Value, json};

/// The JSON at `path`; panics naming the file on a read or parse error.
fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

const Z_BOTTOM: f64 = -1.914;
const X_OUTER: f64 = 14.5;
const X_INNER: f64 = 11.715;
const T_REF: f64 = 293.15;

/// The runs every test reads: the transient run (5 s and 20 s), a steady run of the same mesh, and their root.
struct Runs {
    root: PathBuf,
    transient: RunId,
    steady: RunId,
    mesh_run: RunId,
    materials: BTreeMap<String, ElasticMaterial>,
}

fn plane(at: f64) -> FacePlane {
    FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    }
}

fn step() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/triplet.step")
}

fn runs() -> &'static Runs {
    static RUNS: OnceLock<Runs> = OnceLock::new();
    RUNS.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("at_time");
        let _ = std::fs::remove_dir_all(&root);
        let t_ref = Temperature::new(T_REF);
        let al = rumi_materials::lookup("6061-T6", t_ref).expect("6061-T6");
        let glass = rumi_materials::lookup("N-BK7", t_ref).expect("N-BK7");
        // triplet_run.rs O2's conductivities: 6061-T6's record for the barrel, N-BK7's 1.114 W/(m K) for the lenses.
        let glass_k = Conductivity::new(1.114);
        let by_region = |barrel: f64, lens: f64| -> BTreeMap<String, f64> {
            [
                ("barrel", barrel),
                ("lens1", lens),
                ("lens2", lens),
                ("lens3", lens),
            ]
            .into_iter()
            .map(|(r, v)| (r.to_string(), v))
            .collect()
        };
        let k: BTreeMap<String, Conductivity> = [
            ("barrel", al.k),
            ("lens1", glass_k),
            ("lens2", glass_k),
            ("lens3", glass_k),
        ]
        .into_iter()
        .map(|(r, k)| (r.to_string(), k))
        .collect();
        let rho: BTreeMap<String, Density> = by_region(al.rho.value(), glass.rho.value())
            .into_iter()
            .map(|(r, v)| (r, Density::new(v)))
            .collect();
        let cp: BTreeMap<String, SpecificHeat> = by_region(al.cp.value(), glass.cp.value())
            .into_iter()
            .map(|(r, v)| (r, SpecificHeat::new(v)))
            .collect();
        let fixed = [(plane(Z_BOTTOM), Temperature::new(313.15))];
        let times = [Time::new(5.0), Time::new(20.0)];
        let spec = MeshSpec {
            size: Length::new(2.0),
            order: ElementOrder::Linear,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        };
        let transient = rumi_thermal::run_transient_meshed(
            &step(),
            &spec,
            &TransientRunInput {
                fixed: &fixed,
                convection: &[],
                k: &k,
                q: HeatGeneration::default(),
                t0: t_ref,
                dt: Time::new(1.0),
                times: &times,
                rho: &rho,
                cp: &cp,
            },
            &root,
        )
        .expect("transient run");
        let steady = rumi_thermal::run_steady_from_step(
            &step(),
            Length::new(2.0),
            &[
                (plane(Z_BOTTOM), Temperature::new(313.15)),
                (plane(19.5), Temperature::new(T_REF)),
            ],
            &k,
            HeatGeneration::default(),
            &root,
        )
        .expect("steady run");
        let mesh_run = rumi_jobs::Run::open(&root, &transient)
            .expect("open")
            .manifest
            .upstream[0]
            .clone();
        let material = |m: &rumi_materials::Material| ElasticMaterial {
            e: m.e,
            nu: m.nu,
            alpha: m.alpha,
        };
        // triplet_run.rs O2's materials: the barrel 6061-T6, the lenses N-BK7 by the data sheet's values.
        let lens = ElasticMaterial {
            e: Stress::new(82e9),
            nu: Ratio::new(0.206),
            alpha: Cte::new(7.1e-6),
        };
        let materials = [
            ("barrel", material(&al)),
            ("lens1", lens),
            ("lens2", lens),
            ("lens3", lens),
        ]
        .into_iter()
        .map(|(r, m)| (r.to_string(), m))
        .collect();
        Runs {
            root,
            transient,
            steady,
            mesh_run,
            materials,
        }
    })
}

/// triplet_run.rs O1's roller and point mounts.
fn mounts() -> [Mount; 2] {
    let point = |x: f64| Point3 {
        x: Length::new(x),
        y: Length::new(0.0),
        z: Length::new(Z_BOTTOM),
    };
    let zero = Some(Length::new(0.0));
    [
        Mount::Point {
            at: point(X_OUTER),
            u: [zero, zero, None],
        },
        Mount::Point {
            at: point(X_INNER),
            u: [None, zero, None],
        },
    ]
}

fn run_at(thermal: &RunId, time: Option<f64>) -> Result<RunId, Error> {
    run_at_in(&runs().root, thermal, time)
}

/// [`run_at`] on the runs under `root`.
fn run_at_in(root: &Path, thermal: &RunId, time: Option<f64>) -> Result<RunId, Error> {
    let r = runs();
    let rollers = [(plane(Z_BOTTOM), Axis::Z)];
    run_static(
        thermal,
        &StaticInput {
            t_ref: Temperature::new(T_REF),
            materials: &r.materials,
            body_force: [BodyForce::default(); 3],
            rollers: &rollers,
            mounts: &mounts(),
            nodal_stress: false,
        },
        &StaticOptions {
            time: time.map(Time::new),
            ..StaticOptions::default()
        },
        root,
    )
}

/// The `time` error's detail, or a panic.
fn time_error(result: Result<RunId, Error>) -> String {
    match result {
        Err(Error::Failed {
            what: "time",
            detail,
        }) => detail,
        other => panic!("expected the time error, got {other:?}"),
    }
}

/// A float as the parser reads it back from its own text, as `nodal.json`'s entries are read.
fn as_read(x: f64) -> f64 {
    json!(x)
        .to_string()
        .parse::<Value>()
        .expect("json")
        .as_f64()
        .expect("f64")
}

// oracle: spec E5-06 Test plan "structural at a time": `solve_elastic` fed the stored `T_K`, exact
#[test]
#[ignore = "#3195: unskipped by #3197, after the MCP tool"]
fn structural_at_a_time_equals_the_run_on_its_stored_result() {
    let r = runs();
    let mesh = rumi_mesh_gmsh::open_mesh(&r.root.join(r.mesh_run.as_str())).expect("mesh");
    let rollers = [(plane(Z_BOTTOM), Axis::Z)];
    let fixed = rumi_structural::constraints(&mesh, &rollers, &mounts()).expect("constraints");
    let per_tet =
        rumi_mesh::per_region(&mesh, &r.materials, "elastic material").expect("materials");
    let mut fields = Vec::new();
    let mut ids = Vec::new();
    for key in ["5", "20"] {
        let stored = read_json(
            &r.root
                .join(r.transient.as_str())
                .join("t")
                .join(key)
                .join("nodal.json"),
        );
        let mut temperature = vec![None; mesh.nodes.len()];
        for n in stored.as_array().expect("array") {
            temperature[n["id"].as_u64().expect("id") as usize] =
                Some(Temperature::new(n["T_K"].as_f64().expect("T_K")));
        }
        let temperature: Vec<Temperature> =
            temperature.into_iter().map(|t| t.expect("T_K")).collect();
        let want = rumi_fem::solve_elastic(
            &mesh,
            &per_tet,
            &rumi_fem::Loads {
                temperature: &temperature,
                t_ref: Temperature::new(T_REF),
                body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
            },
            &fixed,
        )
        .expect("solve_elastic");
        let time: f64 = key.parse().expect("key");
        let id = run_at(&r.transient, Some(time)).expect("structural run");
        let nodal = read_json(&r.root.join(id.as_str()).join("nodal.json"));
        let nodes = nodal.as_array().expect("array");
        assert_eq!(nodes.len(), mesh.nodes.len());
        for n in nodes {
            let i = n["id"].as_u64().expect("id") as usize;
            for c in 0..3 {
                assert_eq!(
                    n["u_mm"][c].as_f64().expect("u_mm"),
                    as_read(want[i][c].value()),
                    "{key} s, node {i}, component {c}"
                );
            }
        }
        fields.push(nodal);
        ids.push(id);
    }
    assert_ne!(ids[0], ids[1], "a different time is a different run");
    assert_ne!(fields[0], fields[1], "the two times differ in their fields");
    assert_eq!(run_at(&r.transient, Some(5.0)).expect("again"), ids[0]);
}

// oracle: spec E5-06 item 6 (text)
#[test]
#[ignore = "#3195: unskipped by #3197, after the MCP tool"]
fn a_transient_run_needs_a_time() {
    let r = runs();
    let detail = time_error(run_at(&r.transient, None));
    assert!(
        detail.contains(&format!(
            "thermal run {} is transient: time_s is required",
            r.transient.as_str()
        )),
        "{detail}"
    );
    assert!(detail.contains("stored: 5, 20"), "{detail}");
}

// oracle: spec E5-06 item 6 (text and order: the time error comes before `stale run`)
#[test]
#[ignore = "#3195: unskipped by #3197, after the MCP tool"]
fn a_time_not_stored_is_refused() {
    let r = runs();
    let detail = time_error(run_at(&r.transient, Some(7.0)));
    assert!(detail.contains("time_s 7 is not stored"), "{detail}");
    assert!(detail.contains("stored: 5, 20"), "{detail}");
    // The mesh file changed, in a private copy of both runs (the shared runs are read by parallel tests):
    // still the `time` error, not `stale run`.
    let private = r.root.join("private_stale");
    let _ = std::fs::remove_dir_all(&private);
    for id in [&r.transient, &r.mesh_run] {
        copy_dir(&r.root.join(id.as_str()), &private.join(id.as_str()));
    }
    let file = first_file(&private.join(r.mesh_run.as_str()));
    let mut changed = std::fs::read(&file).expect("read mesh file");
    changed.push(b'\n');
    std::fs::write(&file, &changed).expect("write");
    let detail = time_error(run_at_in(&private, &r.transient, Some(7.0)));
    assert!(detail.contains("time_s 7 is not stored"), "{detail}");
}

/// Some regular file of `dir` other than the manifest.
fn first_file(dir: &Path) -> PathBuf {
    std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.expect("entry").path())
        .find(|p| p.is_file() && p.file_name() != Some("manifest.json".as_ref()))
        .expect("a file")
}

// oracle: spec E5-06 item 6 (text)
#[test]
#[ignore = "#3195: unskipped by #3197, after the MCP tool"]
fn a_time_on_a_steady_run_is_refused() {
    let r = runs();
    let detail = time_error(run_at(&r.steady, Some(5.0)));
    assert!(
        detail.contains("time_s given to a steady thermal run"),
        "{detail}"
    );
}

/// A recursive copy of `from` to `to`.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for e in std::fs::read_dir(from).expect("dir") {
        let e = e.expect("entry");
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).expect("copy");
        }
    }
}
