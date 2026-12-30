//! Spike #3399 (plan #3390, M1): the tied triplet against the all-tet run and CalculiX. A measurement, not
//! production code and not a test; `README.md` beside it says how to run it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use rumi_core::tolerance::{IMPORT_BOOLEAN, XCHECK_T, XCHECK_U_REL};
use rumi_core::units::{Length, Point3};
use rumi_core::{BodyForce, HeatGeneration, Temperature};
use rumi_fem::{
    Constraint, ElasticMaterial, ElasticOptions, ExtraLoads, Interp, Loads, Tie,
    solve_conduction_constrained, solve_elastic_constrained, tie_rows,
};
use rumi_mcp::hex_lenses::tied_mesh;
use rumi_mesh::{Axis, FacePlane, VolumeMesh};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
use rumi_parts::{CapFace, CappedDisc, Profile, axis_frame};

/// `fixtures/step/triplet.py`'s `LENSES`, as `tests/hex_lenses.rs` has them.
const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
    (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
    (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
    (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
];
const Z_BOTTOM: f64 = -1.914;
const X_OUTER: f64 = 14.5;
const X_INNER: f64 = 11.715;
/// N-BK7 `(E Pa, nu, alpha 1/K, k W/(m K))`, as `tests/hex_lenses.rs`.
const N_BK7: (f64, f64, f64, f64) = (82e9, 0.206, 7.1e-6, 1.114);
const T_REF: f64 = 293.15;
const T_HELD: f64 = 313.15;

fn lenses() -> Vec<CappedDisc> {
    let sphere = |r: f64| Profile::Sphere {
        radius: Length::new(r),
    };
    LENSES
        .iter()
        .enumerate()
        .map(|(k, &(rim, zb, zt, rb, ab, rt))| {
            let mut frame = axis_frame();
            frame.origin = Point3 {
                z: Length::new(zb),
                ..Point3::default()
            };
            CappedDisc {
                name: format!("lens{}", k + 1),
                frame,
                radius: Length::new(rim),
                thickness: Length::new(zt - zb),
                front: CapFace {
                    profile: sphere(rb),
                    cap_radius: Some(Length::new(ab)),
                },
                back: CapFace {
                    profile: sphere(-rt),
                    cap_radius: None,
                },
                front_tag: Some(format!("opt:{}", 2 * k)),
                back_tag: Some(format!("opt:{}", 2 * k + 1)),
            }
        })
        .collect()
}

fn barrel() -> rumi_materials::Material {
    rumi_materials::lookup("6061-T6", Temperature::new(T_REF)).expect("6061-T6")
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The all-Tet10 Gmsh mesh at `h` (a cached `rumi-jobs` run under `dir`) and, when `tied`, the tied mesh and ties.
fn mesh(dir: &Path, h: f64, tied: bool) -> (VolumeMesh, Vec<Tie>) {
    let spec = MeshSpec {
        size: Length::new(h),
        order: ElementOrder::Quadratic,
        boolean_tolerance: IMPORT_BOOLEAN.length(),
    };
    let step = repo().join("fixtures/step/triplet.step");
    let (run, all) = mesh_step_spec(&step, &spec, &dir.join("runs")).expect("gmsh");
    eprintln!("gmsh run {} hit {}", run.id.as_str(), run.hit);
    if tied {
        tied_mesh(&all, &lenses(), Length::new(h)).expect("tied mesh")
    } else {
        (all, Vec::new())
    }
}

fn rows(mesh: &VolumeMesh, ties: &[Tie], interp: Interp, components: usize) -> Vec<Constraint> {
    ties.iter()
        .flat_map(|t| tie_rows(mesh, t, interp, components).expect("tie rows"))
        .collect()
}

fn cells(mesh: &VolumeMesh) -> usize {
    mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len()
}

fn fixed_t(mesh: &VolumeMesh) -> BTreeMap<usize, Temperature> {
    let plane = FacePlane {
        axis: Axis::Z,
        at: Length::new(Z_BOTTOM),
    };
    let mut fixed =
        rumi_thermal::fixed_nodes(mesh, &[(plane, Temperature::new(T_REF))]).expect("bottom plane");
    // `thermal_steady`'s `fixed_faces`: the tag's corner nodes.
    for tag in ["opt:1", "opt:3", "opt:5"] {
        for n in mesh.face_nodes(tag, false) {
            fixed.insert(n, Temperature::new(T_HELD));
        }
    }
    fixed
}

fn conductivity(region: &str) -> rumi_core::Conductivity {
    if region == "barrel" {
        barrel().k
    } else {
        rumi_core::Conductivity::new(N_BK7.3)
    }
}

fn save<T: serde::Serialize>(path: &Path, value: &T) {
    std::fs::write(path, serde_json::to_vec(value).expect("json")).expect("write");
}

fn load<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    serde_json::from_slice(&std::fs::read(path).unwrap_or_else(|e| panic!("{path:?}: {e}")))
        .expect("json")
}

fn t_path(dir: &Path, h: f64, v: &str) -> PathBuf {
    dir.join(format!("t_{h}_{v}.json"))
}

fn u_path(dir: &Path, h: f64, v: &str) -> PathBuf {
    dir.join(format!("u_{h}_{v}.json"))
}

fn temperatures(dir: &Path, h: f64, v: &str) -> Vec<Temperature> {
    load::<Vec<f64>>(&t_path(dir, h, v))
        .into_iter()
        .map(Temperature::new)
        .collect()
}

fn thermal(dir: &Path, h: f64, v: &str) {
    let (mesh, ties) = mesh(dir, h, v == "tied");
    let tie = rows(&mesh, &ties, Interp::Tri3, 1);
    println!(
        "{v} H={h}: nodes {}, tets {}, hexes {}, wedges {}, thermal tie rows {}",
        mesh.nodes.len(),
        mesh.tets.len(),
        mesh.hexes.len(),
        mesh.wedges.len(),
        tie.len()
    );
    let k: Vec<_> = mesh.regions.iter().map(|r| conductivity(r)).collect();
    let source = vec![HeatGeneration::new(0.0); mesh.nodes.len()];
    let sol =
        solve_conduction_constrained(&mesh, &k, &source, &fixed_t(&mesh), &[], &[], &[], &tie)
            .expect("conduction");
    let t: Vec<f64> = sol.temperature.iter().map(|t| t.value()).collect();
    save(&t_path(dir, h, v), &t);
}

fn mounts() -> Vec<rumi_structural::Mount> {
    let zero = Some(Length::new(0.0));
    let at = |x: f64| Point3 {
        x: Length::new(x),
        y: Length::new(0.0),
        z: Length::new(Z_BOTTOM),
    };
    vec![
        rumi_structural::Mount::Point {
            at: at(X_OUTER),
            u: [zero, zero, None],
        },
        rumi_structural::Mount::Point {
            at: at(X_INNER),
            u: [None, zero, None],
        },
    ]
}

fn rollers() -> Vec<(FacePlane, Axis)> {
    vec![(
        FacePlane {
            axis: Axis::Z,
            at: Length::new(Z_BOTTOM),
        },
        Axis::Z,
    )]
}

fn elastic(region: &str) -> ElasticMaterial {
    if region == "barrel" {
        let m = barrel();
        ElasticMaterial {
            e: m.e,
            nu: m.nu,
            alpha: m.alpha,
        }
    } else {
        ElasticMaterial {
            e: rumi_core::Stress::new(N_BK7.0),
            nu: rumi_core::Ratio::new(N_BK7.1),
            alpha: rumi_core::Cte::new(N_BK7.2),
        }
    }
}

/// `v` is `tied` or `tet`; a `-uniform` suffix replaces the thermal field with 313.15 K everywhere (a control).
fn static_temperature(dir: &Path, h: f64, v: &str, nodes: usize) -> Vec<Temperature> {
    if v.ends_with("-uniform") {
        vec![Temperature::new(T_HELD); nodes]
    } else {
        temperatures(dir, h, v)
    }
}

fn structural(dir: &Path, h: f64, v: &str) {
    let (mesh, ties) = mesh(dir, h, v.starts_with("tied"));
    // As `run_static` chooses on a Tet10 mesh: the slave's mid-edge nodes are tied too.
    let tie = rows(&mesh, &ties, Interp::Tri6, 3);
    println!(
        "{v} H={h}: structural tie rows {}, cells {}",
        tie.len(),
        cells(&mesh)
    );
    let material: Vec<_> = mesh.regions.iter().map(|r| elastic(r)).collect();
    let t = static_temperature(dir, h, v, mesh.nodes.len());
    let body = vec![[BodyForce::new(0.0); 3]; mesh.nodes.len()];
    let loads = Loads {
        temperature: &t,
        t_ref: Temperature::new(T_REF),
        body_force: &body,
    };
    let fixed = rumi_structural::constraints(&mesh, &rollers(), &mounts()).expect("supports");
    let sol = solve_elastic_constrained(
        &mesh,
        &material,
        &loads,
        &ExtraLoads::default(),
        &[],
        &fixed,
        &tie,
        &[],
        &ElasticOptions::default(),
    )
    .expect("elastic");
    let u: Vec<[f64; 3]> = sol.u.iter().map(|u| u.map(|c| c.value())).collect();
    save(&u_path(dir, h, v), &u);
}

fn where_is(mesh: &VolumeMesh, n: usize) -> String {
    let p = mesh.nodes[n];
    let (x, y, z) = (p.x.value(), p.y.value(), p.z.value());
    let mut kinds = Vec::new();
    if mesh.hexes.iter().any(|c| c.contains(&n)) {
        kinds.push("hex");
    }
    if mesh.wedges.iter().any(|c| c.contains(&n)) {
        kinds.push("wedge");
    }
    if mesh.tets.iter().any(|c| c.contains(&n)) {
        kinds.push("tet");
    }
    if kinds.is_empty() {
        kinds.push("tet mid-edge");
    }
    format!(
        "node {n} at ({x:.4}, {y:.4}, {z:.4}) mm, r = {:.4} mm, {}",
        x.hypot(y),
        kinds.join("+")
    )
}

/// The largest of `d` over `nodes` and its node.
fn largest(nodes: &BTreeSet<usize>, d: &dyn Fn(usize) -> f64) -> (f64, usize) {
    nodes
        .iter()
        .map(|&n| (d(n), n))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((0.0, 0))
}

/// The largest difference on wedge-cell nodes and on the others, and the wedge nodes' share of `Σ d²`.
fn wedge_share(mesh: &VolumeMesh, label: &str, nodes: &BTreeSet<usize>, d: &dyn Fn(usize) -> f64) {
    let wedge: BTreeSet<usize> = mesh.wedges.iter().flatten().copied().collect();
    let on: BTreeSet<usize> = nodes.intersection(&wedge).copied().collect();
    let off: BTreeSet<usize> = nodes.difference(&wedge).copied().collect();
    let sq = |s: &BTreeSet<usize>| s.iter().map(|&n| d(n) * d(n)).sum::<f64>();
    println!(
        "  wedge ring, {label}: {} of {} nodes; largest on them {:.4e}, largest off them {:.4e}; \
         share of the sum of squared differences {:.1}% (node share {:.1}%)",
        on.len(),
        nodes.len(),
        largest(&on, d).0,
        largest(&off, d).0,
        100.0 * sq(&on) / sq(nodes).max(f64::MIN_POSITIVE),
        100.0 * on.len() as f64 / nodes.len() as f64
    );
}

fn opt_nodes(mesh: &VolumeMesh, mids: bool) -> BTreeSet<usize> {
    (0..6)
        .flat_map(|k| mesh.face_nodes(&format!("opt:{k}"), mids))
        .collect()
}

fn ccx_thermal(dir: &Path, h: f64, ccx: &Path) {
    let (mut mesh, ties) = mesh(dir, h, true);
    let tie = rows(&mesh, &ties, Interp::Tri3, 1);
    mesh.tet_mids.clear();
    mesh.boundary_mids.clear();
    // `rumi_ccx::ThermalCase` holds planes only, so the deck is written with the node map rumi solved with.
    let model = rumi_ccx::inp::Model {
        t_ref: Temperature::new(T_REF),
        k: ["barrel", "lens1", "lens2", "lens3"]
            .into_iter()
            .map(|r| (r.to_string(), conductivity(r)))
            .collect(),
        fixed: fixed_t(&mesh),
        equations: tie,
        ..Default::default()
    };
    let mut job = rumi_ccx::inp::write_model(&mesh, &model).expect("deck");
    job.push_str(
        &rumi_ccx::inp::write_step(&mesh, &rumi_ccx::inp::Step::Thermal { convection: &[] })
            .expect("step"),
    );
    let at = dir.join("ccx-thermal");
    std::fs::create_dir_all(&at).expect("dir");
    std::fs::write(at.join("job.inp"), job).expect("inp");
    let _ = std::fs::remove_file(at.join("job.dat"));
    let out = Command::new(ccx)
        .args(["-i", "job"])
        .current_dir(&at)
        .output()
        .expect("ccx");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && !stdout.contains("*ERROR"),
        "{stdout}"
    );
    let dat = std::fs::read_to_string(at.join("job.dat")).expect("dat");
    let theirs = rumi_ccx::dat::read(&dat, mesh.nodes.len())
        .expect("dat")
        .temperature
        .expect("NT");
    let ours = temperatures(dir, h, "tied");
    let d = |n: usize| (ours[n].value() - theirs[n].value()).abs();
    let tol = XCHECK_T.kelvin().value();
    println!("A3, H = {h}, XCHECK_T = {tol:e} K");
    for k in 0..6 {
        let nodes: BTreeSet<usize> = mesh
            .face_nodes(&format!("opt:{k}"), false)
            .into_iter()
            .collect();
        let (v, n) = largest(&nodes, &d);
        println!(
            "  opt:{k}: {} corner nodes, largest {v:.4e} K (rumi {:.7}, ccx {:.7}) at {}",
            nodes.len(),
            ours[n].value(),
            theirs[n].value(),
            where_is(&mesh, n)
        );
    }
    let opt = opt_nodes(&mesh, false);
    let (v, n) = largest(&opt, &d);
    println!("  all opt: largest {v:.4e} K at {}", where_is(&mesh, n));
    wedge_share(&mesh, "opt: corner nodes", &opt, &d);
    let corners: BTreeSet<usize> = mesh
        .tets
        .iter()
        .flatten()
        .chain(mesh.hexes.iter().flatten())
        .chain(mesh.wedges.iter().flatten())
        .copied()
        .collect();
    let (v, n) = largest(&corners, &d);
    println!(
        "  every cell corner: largest {v:.4e} K at {}",
        where_is(&mesh, n)
    );
}

/// `rumi_ccx::run_static_tied` on the tied mesh with the `interp` rows, against rumi's stored `u` (solved with
/// Tri6 rows) and rumi's stored temperatures.
fn ccx_static(dir: &Path, h: f64, interp: Interp, v: &str) {
    let (mesh, ties) = mesh(dir, h, v.starts_with("tied"));
    let tie = rows(&mesh, &ties, interp, 3);
    let case = rumi_ccx::StaticCase {
        t_ref: Temperature::new(T_REF),
        materials: ["barrel", "lens1", "lens2", "lens3"]
            .into_iter()
            .map(|r| (r.to_string(), elastic(r)))
            .collect(),
        body_force: [BodyForce::new(0.0); 3],
        rollers: rollers(),
        mounts: mounts(),
    };
    let t = static_temperature(dir, h, v, mesh.nodes.len());
    let ccx = rumi_ccx::run_static_tied(&mesh, &case, &t, &tie, &[], &dir.join("runs-ccx"))
        .expect("ccx static");
    let ours: Vec<[f64; 3]> = load(&u_path(dir, h, v));
    let theirs: Vec<[f64; 3]> = ccx.u.iter().map(|u| u.map(|c| c.value())).collect();
    let norm = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let d = |n: usize| norm(std::array::from_fn(|i| ours[n][i] - theirs[n][i]));
    let tol = XCHECK_U_REL.ratio().value();
    let l2 = |s: &BTreeSet<usize>| {
        let a: f64 = s.iter().map(|&n| d(n) * d(n)).sum();
        let b: f64 = s.iter().map(|&n| norm(theirs[n]).powi(2)).sum();
        (a / b).sqrt()
    };
    println!("A5, H = {h}, {v}, rows {interp:?}, XCHECK_U_REL = {tol:e}");
    for k in 0..6 {
        let nodes: BTreeSet<usize> = mesh
            .face_nodes(&format!("opt:{k}"), true)
            .into_iter()
            .collect();
        let (v, n) = largest(&nodes, &d);
        let rel = |n: usize| d(n) / norm(theirs[n]);
        let (r, rn) = largest(&nodes, &rel);
        println!(
            "  opt:{k}: {} nodes, L2 rel {:.4e}; largest |du| {v:.4e} mm (|u| there {:.6e} mm) at {}; \
             largest per-node |du|/|u| {r:.4e} at node {rn}",
            nodes.len(),
            l2(&nodes),
            norm(theirs[n]),
            where_is(&mesh, n)
        );
    }
    let opt = opt_nodes(&mesh, true);
    let every: BTreeSet<usize> = mesh
        .tets
        .iter()
        .flatten()
        .chain(mesh.tet_mids.iter().flatten())
        .chain(mesh.hexes.iter().flatten())
        .chain(mesh.wedges.iter().flatten())
        .copied()
        .collect();
    let (v, n) = largest(&opt, &d);
    println!(
        "  all opt: L2 rel {:.4e}, largest |du| {v:.4e} mm at {}",
        l2(&opt),
        where_is(&mesh, n)
    );
    let (v, n) = largest(&every, &d);
    println!(
        "  every cell node: L2 rel {:.4e}, largest |du| {v:.4e} mm at {}",
        l2(&every),
        where_is(&mesh, n)
    );
    wedge_share(&mesh, "opt: nodes", &opt, &d);
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn tri_area(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let (u, v): ([f64; 3], [f64; 3]) = (
        std::array::from_fn(|k| b[k] - a[k]),
        std::array::from_fn(|k| c[k] - a[k]),
    );
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
}

/// The area-weighted mean of `f` over `tag`. `mids`: as `rumi-mesh-axi/tests/band.rs` (a Tri6 by its mid-edge
/// values); else each face's corners only (`tests/hex_lenses.rs`'s lumped corner areas).
fn mean(mesh: &VolumeMesh, tag: &str, mids: bool, f: &dyn Fn(usize) -> f64) -> f64 {
    let at = |i: usize| xyz(mesh.nodes[i]);
    let (mut sum, mut area) = (0.0, 0.0);
    let m = mesh.boundary_mids.get(tag).filter(|_| mids);
    for (k, t) in mesh.boundary.get(tag).into_iter().flatten().enumerate() {
        let a = tri_area(at(t[0]), at(t[1]), at(t[2]));
        let ends = m.map_or(*t, |m| m[k]);
        sum += a * ends.iter().map(|&n| f(n)).sum::<f64>() / 3.0;
        area += a;
    }
    for q in mesh.boundary_quads.get(tag).into_iter().flatten() {
        let a = tri_area(at(q[0]), at(q[1]), at(q[2])) + tri_area(at(q[0]), at(q[2]), at(q[3]));
        sum += a * q.iter().map(|&n| f(n)).sum::<f64>() / 4.0;
        area += a;
    }
    sum / area
}

fn report(dir: &Path) {
    let mut meshes = Vec::new();
    for v in ["tied", "tet"] {
        for h in [2.0, 1.0] {
            meshes.push((v, h, mesh(dir, h, v == "tied").0));
        }
    }
    for (field, unit) in [("T", "K"), ("u_z", "mm")] {
        for mids in [true, false] {
            println!(
                "\n{} {field} mean [{unit}], face rule: {}",
                if field == "T" { "A2" } else { "A4" },
                if mids { "band.rs" } else { "corner-lumped" }
            );
            println!(
                "| face | tied H | tied H/2 | all-tet H | all-tet H/2 | extrapolated | off | band | margin | verdict |"
            );
            println!("| -- | -- | -- | -- | -- | -- | -- | -- | -- | -- |");
            for k in 0..6 {
                let tag = format!("opt:{k}");
                let m: Vec<f64> = meshes
                    .iter()
                    .map(|(v, h, mesh)| {
                        if field == "T" {
                            let t = temperatures(dir, *h, v);
                            mean(mesh, &tag, mids, &|n| t[n].value())
                        } else {
                            let u: Vec<[f64; 3]> = load(&u_path(dir, *h, v));
                            mean(mesh, &tag, mids, &|n| u[n][2])
                        }
                    })
                    .collect();
                let extrapolated = m[3] + (m[3] - m[2]) / 3.0;
                let band = 2.0 * (m[1] - m[0]).abs().max((m[3] - m[2]).abs());
                let off = (m[1] - extrapolated).abs();
                println!(
                    "| {tag} | {:.9} | {:.9} | {:.9} | {:.9} | {extrapolated:.9} | {off:.3e} | {band:.3e} | {:.3e} | {} |",
                    m[0],
                    m[1],
                    m[2],
                    m[3],
                    band - off,
                    if off <= band { "in" } else { "OUT" }
                );
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or_default();
    let dir = PathBuf::from(arg(1));
    std::fs::create_dir_all(&dir).expect("out dir");
    let h = || arg(2).parse::<f64>().expect("h");
    match arg(0) {
        "mesh" => {
            let (m, ties) = mesh(&dir, h(), true);
            println!(
                "tied H={}: nodes {}, tets {}, hexes {}, wedges {}, ties {ties:?}",
                h(),
                m.nodes.len(),
                m.tets.len(),
                m.hexes.len(),
                m.wedges.len()
            );
        }
        "thermal" => thermal(&dir, h(), arg(3)),
        "static" => structural(&dir, h(), arg(3)),
        "ccx-thermal" => ccx_thermal(&dir, h(), Path::new(arg(3))),
        "ccx-static" => ccx_static(
            &dir,
            h(),
            if arg(3) == "tri3" {
                Interp::Tri3
            } else {
                Interp::Tri6
            },
            if arg(4).is_empty() { "tied" } else { arg(4) },
        ),
        "report" => report(&dir),
        other => panic!("unknown step {other:?}"),
    }
}
