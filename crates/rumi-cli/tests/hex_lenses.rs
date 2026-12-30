//! Plan #3390 (row AX), O1 to O3: the triplet's lenses meshed as `rumi_mesh_inhouse::axi` hexahedra and wedges, tied to a
//! Gmsh Tet10 barrel, through the `mesh`, `thermal_steady` and `structural_static` tools.
//!
//! oracle: property `rumi-validate`'s checkers and `tie_rows`' placement (ADR-0079); spec E2-04 (a run id is the
//! hash of its inputs)
//! oracle: metamorphic R9's band (roadmap R9, ADR-0086), written below
//! oracle: reference CalculiX 2.23 (`agent_docs/oracles/calculix.md`) on the same mesh and the same `*EQUATION`
//! rows (`rumi_fem::tie_rows`), within `XCHECK_T` and `XCHECK_U_REL`
//!
//! Load case (A2 to A5): the barrel's bottom plane at 293.15 K and each lens's back face (`opt:1`, `opt:3`,
//! `opt:5`) at 313.15 K; every other face insulated. The structural run takes that field on one z roller on the
//! bottom plane and two point mounts.

use std::path::{Path, PathBuf};

use rumi_mcp::call;
use serde_json::{Value, json};

mod tolerances;
use tolerances::{BAND_FACTOR, RICHARDSON_ORDER};

/// The coarse size `H`, mm; the fine size is `H / 2`.
const H_MM: f64 = 2.0;
/// The barrel's bottom plane, mm: `fixtures/step/triplet.py`'s `BARREL_Z[0]`.
const Z_BOTTOM: f64 = -1.914;
/// The barrel vertices the point mounts sit on, mm: (x, 0, `Z_BOTTOM`), `rumi-structural/tests/triplet_run.rs`'s
/// `X_OUTER` and `X_INNER`.
const X_OUTER: f64 = 14.5;
const X_INNER: f64 = 11.715;

/// `fixtures/step/triplet.py`'s `LENSES` (read 2026-12-23): rim radius, `z` of the front and back vertices, the front's radius of
/// curvature and cap radius, the back's radius of curvature, in mm.
const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
    (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
    (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
    (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn runs(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// N-BK7 by value, as `rumi-structural/tests/triplet_run.rs`'s `n_bk7()` (its source: Schott "Optical Glass Data
/// Sheets" (N-BK7, 517642.251, datasheet of 2023): E = 82 GPa, nu = 0.206, alpha(-30 to 70 C) = 7.1e-6 /K, lambda
/// (90 C, SCHOTT TIE-31 section 8) = 1.114 W/(m K)): `(E in Pa, nu, alpha in 1/K, k in W/(m K))`.
const N_BK7: (f64, f64, f64, f64) = (82e9, 0.206, 7.1e-6, 1.114);

/// The barrel's 6061-T6 from the cited record at the reference temperature, as `triplet_run.rs` takes it.
fn barrel_6061() -> rumi_materials::Material {
    rumi_materials::lookup("6061-T6", rumi_core::Temperature::new(293.15))
        .expect("6061-T6 at 293.15 K")
}

/// The three lenses as `capped_disc` parts `lens1` to `lens3`, their caps `opt:<2 k>` and `opt:<2 k + 1>`.
fn lens_parts() -> Value {
    let parts: Vec<Value> = LENSES
        .iter()
        .enumerate()
        .map(|(k, &(rim, zb, zt, rb, ab, rt))| {
            json!({
                "kind": "capped_disc", "name": format!("lens{}", k + 1),
                "frame": {"origin_mm": [0.0, 0.0, zb]},
                "radius_mm": rim, "thickness_mm": zt - zb,
                "front": {"curvature_radius_mm": rb, "cap_radius_mm": ab},
                "back": {"curvature_radius_mm": -rt},
                "front_tag": format!("opt:{}", 2 * k), "back_tag": format!("opt:{}", 2 * k + 1),
            })
        })
        .collect();
    Value::Array(parts)
}

/// A `mesh` object on `triplet.step` at size `h`: a Gmsh Tet10 run, with the lenses as hex lenses or kept as tets.
fn mesh_request(h: f64, hex: bool) -> Value {
    let mut mesh = json!({
        "step_path": repo().join("fixtures/step/triplet.step"),
        "size_mm": h, "mesher": "gmsh", "order": "quadratic",
    });
    if hex {
        mesh["hex_solids"] = lens_parts();
    }
    mesh
}

/// ADR-0086's rule, as `rumi-mesh-inhouse/tests/axi_band.rs` writes it: the tied run at `H / 2` is off the all-tet value
/// extrapolated from its two sizes by at most `BAND_FACTOR` times the larger of the two runs' own changes under
/// one halving. Returns `(off, band)`.
fn off_and_band(tied: [f64; 2], tet: [f64; 2]) -> (f64, f64) {
    let extrapolated = tet[1] + (tet[1] - tet[0]) / (2.0_f64.powi(RICHARDSON_ORDER) - 1.0);
    let band = BAND_FACTOR * (tied[1] - tied[0]).abs().max((tet[1] - tet[0]).abs());
    ((tied[1] - extrapolated).abs(), band)
}

/// The thermal request on `mesh`: the load case.
fn thermal_request(mesh: &Value) -> Value {
    json!({
        "mesh": mesh,
        "fixed": [{"axis": "z", "at_mm": Z_BOTTOM, "t_k": 293.15}],
        "fixed_faces": [
            {"face": "opt:1", "t_k": 313.15}, {"face": "opt:3", "t_k": 313.15}, {"face": "opt:5", "t_k": 313.15}
        ],
        "conductivity_w_per_m_k": {
            "barrel": barrel_6061().k.value(),
            "lens1": N_BK7.3, "lens2": N_BK7.3, "lens3": N_BK7.3
        }
    })
}

/// The structural request on the thermal run `thermal_run_id`.
fn structural_request(thermal_run_id: &str) -> Value {
    let glass = json!({"e_pa": N_BK7.0, "nu": N_BK7.1, "alpha_per_k": N_BK7.2});
    let al = barrel_6061();
    json!({
        "thermal_run_id": thermal_run_id,
        "t_ref_k": 293.15,
        "materials": {
            "barrel": {"e_pa": al.e.value(), "nu": al.nu.value(), "alpha_per_k": al.alpha.value()},
            "lens1": glass, "lens2": glass, "lens3": glass
        },
        "rollers": [{"axis": "z", "at_mm": Z_BOTTOM, "fix": "z"}],
        "mounts": [
            {"at_mm": [X_OUTER, 0.0, Z_BOTTOM], "u_mm": [0.0, 0.0, null]},
            {"at_mm": [X_INNER, 0.0, Z_BOTTOM], "u_mm": [null, 0.0, null]}
        ]
    })
}

fn run_ok(tool: &str, request: &Value, root: &Path) -> rumi_mcp::ToolOutput {
    call(tool, &request.to_string(), root)
        .unwrap_or_else(|e| panic!("{tool}: {} {}", e.kind, e.detail))
}

/// The area each node of face `tag` carries in the mixed run `mesh_run_id`: each corner triangle's and quad's area
/// shared equally among its corners (the lumped area of `rumi-mesh-inhouse/tests/axi_band.rs`'s face mean), by node id.
/// Written with the run reader of `rumi_mcp::hex_lenses` (#3400), which reads the quads too; an all-tet run is
/// Gmsh's.
fn node_areas(root: &Path, mesh_run_id: &str, tag: &str) -> std::collections::BTreeMap<usize, f64> {
    let dir = root.join(mesh_run_id);
    let mesh = if dir.join("ties.json").exists() {
        rumi_mcp::hex_lenses::read_run(&dir)
            .expect("the mixed run")
            .0
    } else {
        rumi_mesh_gmsh::read_run(&dir).expect("the Gmsh run")
    };
    let triangle = |[a, b, c]: [usize; 3]| {
        let xyz = |n: usize| {
            let p = mesh.nodes[n];
            [p.x.value(), p.y.value(), p.z.value()]
        };
        let (a, b, c) = (xyz(a), xyz(b), xyz(c));
        let u: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
        let v: [f64; 3] = std::array::from_fn(|k| c[k] - a[k]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        n[0].hypot(n[1]).hypot(n[2]) / 2.0
    };
    let mut areas = std::collections::BTreeMap::new();
    for &t in mesh.boundary.get(tag).into_iter().flatten() {
        let share = triangle(t) / 3.0;
        for n in t {
            *areas.entry(n).or_insert(0.0) += share;
        }
    }
    for &[a, b, c, d] in mesh.boundary_quads.get(tag).into_iter().flatten() {
        let share = (triangle([a, b, c]) + triangle([a, c, d])) / 4.0;
        for n in [a, b, c, d] {
            *areas.entry(n).or_insert(0.0) += share;
        }
    }
    areas
}

/// The area-weighted mean of `field` (`T_K`, or `u_mm`'s z component) over face `tag` of the run `run_id`, whose
/// export's nodes are weighted by `node_areas` of the mesh run `mesh_run_id`.
fn face_mean(root: &Path, mesh_run_id: &str, run_id: &str, tag: &str, field: &str) -> f64 {
    let export = read_json(&root.join(run_id).join("export.json"));
    let face = &export["faces"][tag];
    let nodes = face["nodes"]
        .as_array()
        .unwrap_or_else(|| panic!("{tag} nodes"));
    let values = face[field]
        .as_array()
        .unwrap_or_else(|| panic!("{tag} {field}"));
    let area = node_areas(root, mesh_run_id, tag);
    let (mut sum, mut weight) = (0.0, 0.0);
    for (n, v) in nodes.iter().zip(values) {
        let v = if field == "u_mm" { &v[2] } else { v }
            .as_f64()
            .expect("number");
        let w = area[&(n.as_u64().expect("node id") as usize)];
        sum += w * v;
        weight += w;
    }
    sum / weight
}

/// The tied mesh of `mesh_result`'s run as CalculiX takes it: the mixed mesh, its ties and the `*EQUATION` rows of
/// `rumi_fem::tie_rows` (`interp`; `components` 1 for thermal, 3 for structural). Written with the run
/// reader of `rumi_mcp::hex_lenses` (#3400).
fn tied_rows(
    root: &Path,
    mesh_run_id: &str,
    interp: rumi_fem::Interp,
    components: usize,
) -> (rumi_mesh::VolumeMesh, Vec<rumi_fem::Constraint>) {
    let (mesh, ties) =
        rumi_mcp::hex_lenses::read_run(&root.join(mesh_run_id)).expect("the mixed run");
    let rows = ties
        .iter()
        .flat_map(|tie| rumi_fem::tie_rows(&mesh, tie, interp, components).expect("tie rows"))
        .collect();
    (mesh, rows)
}

/// The temperature field of the `thermal_steady` run `thermal_run_id`, by node: its `nodal.json`.
fn tool_temperatures(root: &Path, thermal_run_id: &str) -> Vec<rumi_core::Temperature> {
    read_json(&root.join(thermal_run_id).join("nodal.json"))
        .as_array()
        .expect("nodal")
        .iter()
        .map(|n| rumi_core::Temperature::new(n["T_K"].as_f64().expect("T_K")))
        .collect()
}

/// `structural_request`'s reference temperature, materials, z roller and two point mounts, with no body force.
fn static_case() -> rumi_ccx::StaticCase {
    let al = barrel_6061();
    let barrel = rumi_fem::ElasticMaterial {
        e: al.e,
        nu: al.nu,
        alpha: al.alpha,
    };
    let glass = rumi_fem::ElasticMaterial {
        e: rumi_core::Stress::new(N_BK7.0),
        nu: rumi_core::Ratio::new(N_BK7.1),
        alpha: rumi_core::Cte::new(N_BK7.2),
    };
    let zero = Some(rumi_core::Length::new(0.0));
    let mount = |x: f64, u| rumi_structural::Mount::Point {
        at: rumi_core::units::Point3 {
            x: rumi_core::Length::new(x),
            y: rumi_core::Length::new(0.0),
            z: rumi_core::Length::new(Z_BOTTOM),
        },
        u,
    };
    let plane = rumi_mesh::FacePlane {
        axis: rumi_mesh::Axis::Z,
        at: rumi_core::Length::new(Z_BOTTOM),
    };
    rumi_ccx::StaticCase {
        t_ref: rumi_core::Temperature::new(293.15),
        materials: [
            ("barrel", barrel),
            ("lens1", glass),
            ("lens2", glass),
            ("lens3", glass),
        ]
        .into_iter()
        .map(|(r, m)| (r.to_string(), m))
        .collect(),
        body_force: [rumi_core::BodyForce::new(0.0); 3],
        rollers: vec![(plane, rumi_mesh::Axis::Z)],
        mounts: vec![
            mount(X_OUTER, [zero, zero, None]),
            mount(X_INNER, [None, zero, None]),
        ],
    }
}

/// One tied part of `mesh` as a mesh of its own: the barrel's tets, or the lenses' hexes and wedges, with the
/// nodes those cells use (renumbered in ascending order) and the tags whose faces lie on them. No cell of one
/// part shares a node with a cell of the other.
fn part(mesh: &rumi_mesh::VolumeMesh, barrel: bool) -> rumi_mesh::VolumeMesh {
    let mut out = mesh.clone();
    let tets = mesh.tets.len();
    if barrel {
        out.hexes.clear();
        out.wedges.clear();
        out.regions.truncate(tets);
    } else {
        out.tets.clear();
        out.tet_mids.clear();
        out.regions.drain(..tets);
    }
    let used: std::collections::BTreeSet<usize> = (out.tets.iter().flatten())
        .chain(out.tet_mids.iter().flatten())
        .chain(out.hexes.iter().flatten())
        .chain(out.wedges.iter().flatten())
        .copied()
        .collect();
    let new: std::collections::BTreeMap<usize, usize> =
        used.iter().enumerate().map(|(k, &n)| (n, k)).collect();
    out.nodes = used.iter().map(|&n| mesh.nodes[n]).collect();
    let own = |n: &usize| new.contains_key(n);
    out.boundary.retain(|_, f| f.iter().flatten().all(own));
    out.boundary_quads
        .retain(|_, f| f.iter().flatten().all(own));
    out.boundary_mids.retain(|_, f| f.iter().flatten().all(own));
    for n in (out.tets.iter_mut().flatten())
        .chain(out.tet_mids.iter_mut().flatten())
        .chain(out.hexes.iter_mut().flatten())
        .chain(out.wedges.iter_mut().flatten())
        .chain(out.boundary.values_mut().flatten().flatten())
        .chain(out.boundary_quads.values_mut().flatten().flatten())
        .chain(out.boundary_mids.values_mut().flatten().flatten())
    {
        *n = new[n];
    }
    out
}

/// Given `triplet.step` and the three lenses as `capped_disc` parts; when `mesh` runs with `hex_solids` twice; then
/// the mesh has Hex8 and Wedge6 cells in `lens1` to `lens3` and Tet10 in `barrel`, its `faces` list `opt:0` to
/// `opt:5`, it has three ties (`barrel:lens<k>` to `lens<k>:seat0`), and the second call returns the same run id
/// with `hit` true.
/// oracle: property `rumi-validate`'s checkers and `tie_rows`' placement (ADR-0079); spec E2-04
#[test]
fn the_tied_mesh_passes_the_checkers_and_reproduces() {
    let root = runs("hex_lenses_mesh");
    let request = mesh_request(H_MM, true);
    let first = run_ok("mesh", &request, &root);
    assert_eq!(
        first.result["regions"],
        json!(["barrel", "lens1", "lens2", "lens3"])
    );
    assert!(first.result["hexes"].as_u64().is_some_and(|n| n > 0));
    assert!(first.result["wedges"].as_u64().is_some_and(|n| n > 0));
    let faces: Vec<&str> = first.result["faces"]
        .as_array()
        .expect("faces")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for k in 0..6 {
        assert!(faces.contains(&format!("opt:{k}").as_str()), "opt:{k}");
    }
    let ties = first.result["ties"].as_array().expect("ties");
    assert_eq!(ties.len(), 3);
    for (k, tie) in ties.iter().enumerate() {
        assert_eq!(tie["slave"], json!(format!("barrel:lens{}", k + 1)));
        assert_eq!(tie["master"], json!(format!("lens{}:seat0", k + 1)));
    }
    // Every slave node is placed by `tie_rows`, and the mesh checks pass on each tied part (ADR-0088): the parts
    // meet at coincident, unshared nodes, which the whole mesh's conformity reports.
    let (mesh, rows) = tied_rows(&root, &first.run_id, rumi_fem::Interp::Tri3, 1);
    assert!(!rows.is_empty());
    for barrel in [true, false] {
        let report = rumi_validate::Validate::validate(&part(&mesh, barrel));
        assert!(report.is_pass(), "barrel {barrel}: {report}");
    }
    let second = run_ok("mesh", &request, &root);
    assert_eq!(second.run_id, first.run_id);
    assert_eq!(second.result["hit"], json!(true));
}

/// Given the load case at `H` and `H / 2`, with `hex_solids` and without; when `thermal_steady` runs on each; then
/// on every `opt:` face the tied run at `H / 2` is within R9's band of the all-tet value extrapolated (order 2).
/// oracle: metamorphic R9's band (roadmap R9, ADR-0086)
#[test]
fn thermal_is_within_r9s_band_of_the_all_tet_run() {
    let root = runs("hex_lenses_thermal");
    let sizes = [H_MM, H_MM / 2.0];
    // Each case's mesh and thermal run ids, at `H` and `H / 2`.
    let [tied_runs, tet_runs] = [true, false].map(|hex| {
        sizes.map(|h| {
            let mesh = mesh_request(h, hex);
            let m = run_ok("mesh", &mesh, &root);
            let t = run_ok("thermal_steady", &thermal_request(&mesh), &root);
            (m.run_id, t.run_id)
        })
    });
    for k in 0..6 {
        let tag = format!("opt:{k}");
        let mean = |(m, t): &(String, String)| face_mean(&root, m, t, &tag, "T_K");
        let tied = tied_runs.each_ref().map(mean);
        let tet = tet_runs.each_ref().map(mean);
        let (off, band) = off_and_band(tied, tet);
        println!("{tag}: tied {tied:?}, all-tet {tet:?}, off {off}, band {band}");
        assert!(off <= band, "{tag}: off {off} K, band {band} K");
    }
}

/// `v` as it reads back from a run's JSON: `serde_json` can parse a written number one bit off, so a solve's
/// value is equal to a tool's only after the same round trip.
fn as_written(v: f64) -> f64 {
    serde_json::from_str(&json!(v).to_string()).expect("number")
}

/// Given the tied mesh at `H`, its ties' rows (`Interp::Tri3`, one component) and the load case's held nodes;
/// when `rumi_fem` solves it with CalculiX's integration rules, and `rumi_ccx` solves its corner mesh (mid-edge
/// nodes cleared: rumi's conduction solves the corners, ADR-0024) with the same rows, held nodes and
/// conductivities; then every `opt:` face corner node's temperature matches within `XCHECK_T`. And with those
/// rules off the same direct solve is the `thermal_steady` tool's `nodal.json`, node for node, so the tool's
/// result is the one compared (CR #3448).
/// oracle: reference CalculiX 2.23
#[test]
fn thermal_matches_calculix_on_the_same_mesh() {
    let root = runs("hex_lenses_thermal_ccx");
    let mesh = mesh_request(H_MM, true);
    let mesh_out = run_ok("mesh", &mesh, &root);
    let thermal = run_ok("thermal_steady", &thermal_request(&mesh), &root);
    let (solved, rows) = tied_rows(&root, &mesh_out.run_id, rumi_fem::Interp::Tri3, 1);

    let plane = rumi_thermal::FacePlane {
        axis: rumi_thermal::Axis::Z,
        at: rumi_core::Length::new(Z_BOTTOM),
    };
    let mut held =
        rumi_thermal::fixed_nodes(&solved, &[(plane, rumi_core::Temperature::new(293.15))])
            .expect("the barrel's bottom plane");
    for tag in ["opt:1", "opt:3", "opt:5"] {
        for n in solved.face_nodes(tag, false) {
            held.insert(n, rumi_core::Temperature::new(313.15));
        }
    }
    let k: std::collections::BTreeMap<String, rumi_core::Conductivity> = [
        ("barrel", barrel_6061().k.value()),
        ("lens1", N_BK7.3),
        ("lens2", N_BK7.3),
        ("lens3", N_BK7.3),
    ]
    .into_iter()
    .map(|(r, k)| (r.to_string(), rumi_core::Conductivity::new(k)))
    .collect();
    let k_cell = rumi_mesh::per_region(&solved, &k, "conductivity").expect("k per cell");
    let source = vec![rumi_core::HeatGeneration::new(0.0); solved.nodes.len()];
    let direct = |integration| {
        let mut options = rumi_fem::ConductionOptions::default();
        options.integration = integration;
        rumi_fem::solve_conduction_options(
            &solved,
            &k_cell,
            &source,
            &held,
            &[],
            &[],
            &[],
            &rows,
            &options,
        )
        .expect("rumi's direct solve")
        .temperature
    };

    let nodal = read_json(&root.join(&thermal.run_id).join("nodal.json"));
    let own = direct(rumi_fem::Integration::Rumi);
    assert_eq!(nodal.as_array().expect("nodal").len(), own.len());
    for (n, t) in own.iter().enumerate() {
        let tool = nodal[n]["T_K"].as_f64().expect("T_K");
        assert_eq!(tool, as_written(t.value()), "node {n}");
    }

    let mut corner_mesh = solved.clone();
    corner_mesh.tet_mids.clear();
    corner_mesh.boundary_mids.clear();
    let ccx = rumi_ccx::run_thermal_held(&corner_mesh, &held, &k, &rows, &root)
        .expect("CalculiX thermal on the tied mesh");
    let ours = direct(rumi_fem::Integration::Calculix);
    let tol = rumi_core::tolerance::XCHECK_T.kelvin().value();
    for k in 0..6 {
        let tag = format!("opt:{k}");
        let nodes = corner_mesh.face_nodes(&tag, false);
        assert!(!nodes.is_empty(), "{tag} has no nodes");
        for n in nodes {
            let (ours, theirs) = (ours[n].value(), ccx.temperature[n].value());
            assert!(
                (ours - theirs).abs() <= tol,
                "{tag} node {n}: {ours} against {theirs}"
            );
        }
    }
}

/// The structural run's problem on the tied mesh, as a direct solve takes it: the mesh as meshed (Tet10, Hex8,
/// Wedge6), its ties' rows (`Interp::Tri6`, three components, as `structural_static` ties), the thermal run's
/// temperature field and `static_case`.
struct TiedStatic {
    solved: rumi_mesh::VolumeMesh,
    rows: Vec<rumi_fem::Constraint>,
    temperature: Vec<rumi_core::Temperature>,
    case: rumi_ccx::StaticCase,
}

impl TiedStatic {
    fn new(root: &Path, mesh_run_id: &str, thermal_run_id: &str) -> Self {
        let (solved, rows) = tied_rows(root, mesh_run_id, rumi_fem::Interp::Tri6, 3);
        Self {
            solved,
            rows,
            temperature: tool_temperatures(root, thermal_run_id),
            case: static_case(),
        }
    }

    /// `rumi_fem`'s displacements by node, with `integration`'s rules.
    fn direct(&self, integration: rumi_fem::Integration) -> Vec<[rumi_core::Length; 3]> {
        let material = rumi_mesh::per_region(&self.solved, &self.case.materials, "material")
            .expect("material");
        let body = vec![self.case.body_force; self.solved.nodes.len()];
        let loads = rumi_fem::Loads {
            temperature: &self.temperature,
            t_ref: self.case.t_ref,
            body_force: &body,
        };
        let fixed =
            rumi_structural::constraints(&self.solved, &self.case.rollers, &self.case.mounts)
                .expect("supports");
        let mut options = rumi_fem::ElasticOptions::default();
        options.integration = integration;
        rumi_fem::solve_elastic_constrained(
            &self.solved,
            &material,
            &loads,
            &rumi_fem::ExtraLoads::default(),
            &[],
            &fixed,
            &self.rows,
            &[],
            &options,
        )
        .expect("rumi's direct solve")
        .u
    }

    /// Solves directly with CalculiX's integration rules and with `rumi_ccx` on the same rows, and asserts that on
    /// every `opt:` face, mid-edge nodes included, the two displacements' relative L2 difference is within
    /// `XCHECK_U_REL`.
    fn assert_matches_calculix(&self, root: &Path) {
        let solved = &self.solved;
        let ours = self.direct(rumi_fem::Integration::Calculix);
        let theirs =
            rumi_ccx::run_static_tied(solved, &self.case, &self.temperature, &self.rows, &[], root)
                .expect("CalculiX static on the tied mesh")
                .u;

        let norm = |v: [f64; 3]| v[0].hypot(v[1]).hypot(v[2]);
        let difference = |n: usize| {
            norm(std::array::from_fn(|i| {
                ours[n][i].value() - theirs[n][i].value()
            }))
        };
        let tol = rumi_core::tolerance::XCHECK_U_REL.ratio().value();
        let mut off = Vec::new();
        // `(|u_a - u_b|, node, face)` of the largest difference on the `opt:` faces.
        let mut worst = (0.0, 0, String::new());
        for k in 0..6 {
            let tag = format!("opt:{k}");
            let nodes = solved.face_nodes(&tag, true);
            assert!(!nodes.is_empty(), "{tag} has no nodes");
            let (mut apart, mut size) = (0.0, 0.0);
            for n in nodes {
                apart += difference(n).powi(2);
                size += norm(theirs[n].map(|c| c.value())).powi(2);
                if difference(n) >= worst.0 {
                    worst = (difference(n), n, tag.clone());
                }
            }
            let rel = (apart / size).sqrt();
            println!("{tag}: relative L2 difference {rel:e}");
            off.push((tag, rel));
        }
        let (du, n, tag) = worst;
        let p = solved.nodes[n];
        println!(
            "largest difference {du:e} mm at node {n} on {tag}, ({}, {}, {}) mm",
            p.x.value(),
            p.y.value(),
            p.z.value()
        );
        for (tag, rel) in off {
            assert!(rel <= tol, "{tag}: relative L2 {rel:e} against {tol:e}");
        }
    }
}

/// Given the tied mesh at `H` and its thermal run; when `rumi_fem` solves `TiedStatic` with CalculiX's
/// integration rules and `rumi_ccx` solves it with the same rows; then on every `opt:` face, mid-edge nodes
/// included, the two displacements' relative L2 difference is within `XCHECK_U_REL`.
/// oracle: reference CalculiX 2.23 `C3D10`, `C3D8` and `C3D6`
#[test]
fn the_direct_structural_solve_matches_calculix_on_the_same_mesh() {
    let root = runs("hex_lenses_direct_structural_ccx");
    let mesh = mesh_request(H_MM, true);
    let mesh_out = run_ok("mesh", &mesh, &root);
    let thermal = run_ok("thermal_steady", &thermal_request(&mesh), &root);
    TiedStatic::new(&root, &mesh_out.run_id, &thermal.run_id).assert_matches_calculix(&root);
}

/// Given the load case at `H` and `H / 2`, with `hex_solids` and without; when `structural_static` runs from each
/// thermal run; then on every `opt:` face the tied run at `H / 2` is within R9's band of the all-tet value
/// extrapolated, on the face's mean `u_z`.
/// oracle: metamorphic R9's band (roadmap R9, ADR-0086)
#[test]
fn structure_is_within_r9s_band_of_the_all_tet_run() {
    let root = runs("hex_lenses_structural");
    let sizes = [H_MM, H_MM / 2.0];
    // Each case's mesh and structural run ids, at `H` and `H / 2`.
    let [tied_runs, tet_runs] = [true, false].map(|hex| {
        sizes.map(|h| {
            let mesh = mesh_request(h, hex);
            let m = run_ok("mesh", &mesh, &root);
            let t = run_ok("thermal_steady", &thermal_request(&mesh), &root);
            let s = run_ok("structural_static", &structural_request(&t.run_id), &root);
            (m.run_id, s.run_id)
        })
    });
    for k in 0..6 {
        let tag = format!("opt:{k}");
        let mean = |(m, s): &(String, String)| face_mean(&root, m, s, &tag, "u_mm");
        let tied = tied_runs.each_ref().map(mean);
        let tet = tet_runs.each_ref().map(mean);
        let (off, band) = off_and_band(tied, tet);
        println!("{tag}: tied {tied:?}, all-tet {tet:?}, off {off}, band {band}");
        assert!(off <= band, "{tag}: off {off} mm, band {band} mm");
    }
}

/// Given the tied mesh at `H` as solved (Tet10, Hex8, Wedge6) and `structural_static` on its thermal run; then the
/// run's `stress.json` has one finite entry per cell, hexes and wedges included; with rumi's own integration rules
/// the direct solve of `TiedStatic` is the tool's `nodal.json`, node for node, so the tool's result is the one
/// compared; and with CalculiX's rules it matches `rumi_ccx` on the same rows on every `opt:` face within
/// `XCHECK_U_REL` (CR #3448).
/// oracle: reference CalculiX 2.23 `C3D10`, `C3D8` and `C3D6`
#[test]
fn structure_matches_calculix_on_the_same_mesh() {
    let root = runs("hex_lenses_structural_ccx");
    let mesh = mesh_request(H_MM, true);
    let mesh_out = run_ok("mesh", &mesh, &root);
    let thermal = run_ok("thermal_steady", &thermal_request(&mesh), &root);
    let structural = run_ok(
        "structural_static",
        &structural_request(&thermal.run_id),
        &root,
    );
    let statics = TiedStatic::new(&root, &mesh_out.run_id, &thermal.run_id);
    let solved = &statics.solved;
    let stress = read_json(&root.join(&structural.run_id).join("stress.json"));
    let cells = solved.tets.len() + solved.hexes.len() + solved.wedges.len();
    let entries = stress.as_array().expect("stress.json is an array");
    assert_eq!(entries.len(), cells);
    assert!(entries.iter().all(|e| e.to_string().find("null").is_none()));
    let nodal = read_json(&root.join(&structural.run_id).join("nodal.json"));
    let own = statics.direct(rumi_fem::Integration::Rumi);
    assert_eq!(nodal.as_array().expect("nodal").len(), own.len());
    for (n, u) in own.iter().enumerate() {
        let tool: [f64; 3] = std::array::from_fn(|i| nodal[n]["u_mm"][i].as_f64().expect("u_mm"));
        assert_eq!(tool, u.map(|c| as_written(c.value())), "node {n}");
    }
    statics.assert_matches_calculix(&root);
}

/// Given `hex_solids` with a Gmsh setting beside them; when `thermal_steady` runs; then it stands on the tied run the `mesh` tool
/// makes with that setting, which is not the run without it: the setting reaches the Gmsh mesh under the lenses.
#[test]
fn a_thermal_run_on_hex_lenses_takes_the_gmsh_settings() {
    let root = runs("hex_lenses_gmsh_settings");
    let plain = mesh_request(H_MM, true);
    let mut set = plain.clone();
    set["elements_per_turn"] = json!(24);
    let [(meshed, nodes), (unset, unset_nodes)] = [&set, &plain].map(|request| {
        let out = run_ok("mesh", request, &root);
        let nodes = out.result["nodes"].as_u64().expect("nodes");
        (out.run_id, nodes)
    });
    assert_ne!(meshed, unset);
    assert_ne!(nodes, unset_nodes);
    let thermal = run_ok("thermal_steady", &thermal_request(&set), &root).run_id;
    let manifest = read_json(&root.join(&thermal).join("manifest.json"));
    assert_eq!(manifest["upstream"], json!([meshed]));
}

/// Given `triplet.step` at 3.9 mm, `quadratic`, whose Gmsh mesh is repaired; when `rumi` runs `mesh` and `thermal_steady` with
/// `hex_solids`, and `mesh` without it; then stderr says on exactly one line of its own, for each of the first two, that
/// the warning is of the Gmsh mesh before the lenses were replaced, and not at all for the third (CR #3568).
#[test]
fn the_command_line_says_which_mesh_a_repair_is_of() {
    const SENTENCE: &str = "This is of the Gmsh mesh before hex_solids replaced its lenses: the hexahedra have faces of \
                            their own, which no repair moved";
    let root = runs("hex_lenses_stderr");
    std::fs::create_dir_all(&root).unwrap();
    let stderr_of = |tool: &str, request: &Value| {
        let path = root.join("request.json");
        std::fs::write(&path, request.to_string()).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_rumi"))
            .args([tool.as_ref(), path.as_os_str(), "--runs".as_ref()])
            .arg(root.join("runs"))
            .output()
            .expect("run rumi");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(out.status.success(), "{tool}: {err}");
        assert!(err.contains("warning: "), "{tool}: no repair: {err:?}");
        err
    };
    let hex = mesh_request(3.9, true);
    for (tool, request) in [("mesh", &hex), ("thermal_steady", &thermal_request(&hex))] {
        let err = stderr_of(tool, request);
        let lines: Vec<&str> = err.lines().filter(|l| l.contains(SENTENCE)).collect();
        assert_eq!(lines, [format!("warning: {SENTENCE}")], "{tool}: {err:?}");
    }
    let err = stderr_of("mesh", &mesh_request(3.9, false));
    assert!(!err.contains(SENTENCE), "mesh without hex_solids: {err:?}");
}
