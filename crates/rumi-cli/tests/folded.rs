//! ADR-0099 and ADR-0100 through the tools (spec E8-01): a Tet10 mesh from Gmsh with a folded element is repaired at the mesh
//! step, and every tool that makes or inspects the mesh warns of the nodes that moved. A folded run from before the repair is
//! `invalid_mesh`, or is warned of in its `inspect` report.
//!
//! oracle: property `fixtures/step/triplet.step` at 3.9 mm has elements folded for a displacement and `boss.step` at
//! 2.7 mm elements folded only for the other two, as counted by a separate numpy evaluation of `det J` on the nodes
//! Gmsh gives (ADR-0099, Context)

use std::path::{Path, PathBuf};
use std::process::Command;

use rumi_mcp::call;
use serde_json::{Value, json};

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("mcp-folded-{name}"));
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

fn mesh_request(stem: &str, size: f64, order: &str) -> Value {
    let step = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{stem}.step"));
    json!({"step_path": step, "size_mm": size, "order": order})
}

fn ok(tool: &str, request: &Value, runs: &Path) -> Value {
    call(tool, &request.to_string(), runs)
        .unwrap_or_else(|e| panic!("{tool}: {e:?}"))
        .result
}

/// The `detail` of an `invalid_mesh` that names a folded element.
fn folded(tool: &str, request: &Value, runs: &Path) -> String {
    let e = call(tool, &request.to_string(), runs).expect_err(tool);
    assert_eq!(e.kind, "invalid_mesh", "{tool}: {}", e.detail);
    assert!(e.detail.contains("quadratic tet"), "{tool}: {}", e.detail);
    assert!(e.detail.contains(" folded "), "{tool}: {}", e.detail);
    e.detail
}

/// The texts about a folded element among the `warnings` of a result, which may hold others.
fn warnings(made: &Value) -> Vec<&str> {
    (made["warnings"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .filter(|text| text.contains("quadratic tet"))
        .collect()
}

fn name(list: &Value) -> &str {
    list[0].as_str().expect("a name")
}

fn thermal_request(mesh: &Value, made: &Value) -> Value {
    json!({
        "mesh": mesh,
        "fixed": [],
        "fixed_faces": [{"face": name(&made["faces"]), "t_k": 300.0}],
        "conductivity_w_per_m_k": each_region(made, 1.0),
    })
}

/// `x` for each region of the mesh `made`.
fn each_region(made: &Value, x: f64) -> Value {
    let regions = made["regions"].as_array().expect("regions").iter();
    regions
        .map(|r| (r.as_str().expect("a name").to_string(), json!(x)))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// Given `triplet.step` at 3.9 mm; when `mesh`, `thermal_steady` and `thermal_transient` are asked for it in `quadratic`, the
/// first two of them twice; then each result warns of the same repair, with the optical faces among those it names; and in
/// `linear` none does.
#[test]
fn a_part_gmsh_folds_is_repaired_and_each_result_says_so() {
    let runs = fresh("repaired");
    let mesh = |order: &str| mesh_request("triplet", 3.9, order);
    let made = ok("mesh", &mesh("quadratic"), &runs);
    let [text] = warnings(&made)[..] else {
        panic!("one text about a folded element: {made}");
    };
    for part in [
        "folded",
        "nodes by up to",
        "\"opt:2\"",
        "\"opt:4\"",
        "in-house mesher",
    ] {
        assert!(text.contains(part), "{text:?} lacks {part:?}");
    }
    let transient = |order: &str| {
        json!({
            "mesh": mesh(order),
            "fixed": [],
            "conductivity_w_per_m_k": each_region(&made, 1.0),
            "density_kg_per_m3": each_region(&made, 2500.0),
            "specific_heat_j_per_kg_k": each_region(&made, 800.0),
            "t0_k": 300.0,
            "dt_s": 1.0,
            "output_times_s": [1.0],
        })
    };
    let steady = |order: &str| thermal_request(&mesh(order), &made);
    for (tool, request) in [
        ("mesh", mesh("quadratic")),
        ("thermal_steady", steady("quadratic")),
        ("thermal_steady", steady("quadratic")),
        ("thermal_transient", transient("quadratic")),
    ] {
        let again = ok(tool, &request, &runs);
        assert_eq!(warnings(&again), [text], "{tool}");
    }
    for (tool, request) in [
        ("mesh", mesh("linear")),
        ("thermal_steady", steady("linear")),
        ("thermal_transient", transient("linear")),
    ] {
        let result = ok(tool, &request, &runs);
        assert!(warnings(&result).is_empty(), "{tool}: {result}");
    }
}

/// Given `boss.step` at 2.7 mm in `quadratic`; when it is meshed, twice, inspected and solved on; then both `mesh`
/// results warn of the same repair, the `inspect` report, which finds no violation, holds that warning, and
/// `structural_static`, with every `export`, and `modal` solve on it.
#[test]
fn a_part_folded_at_a_node_warns_and_solves_a_displacement() {
    let runs = fresh("warned");
    let mesh = mesh_request("boss", 2.7, "quadratic");
    let made = ok("mesh", &mesh, &runs);
    let [text] = warnings(&made)[..] else {
        panic!("one text about a folded element: {made}");
    };
    for part in ["folded", "nodes by up to"] {
        assert!(text.contains(part), "{text:?} lacks {part:?}");
    }
    let again = ok("mesh", &mesh, &runs);
    assert_eq!(again["hit"], true);
    assert_eq!(again["warnings"], made["warnings"]);
    let inspected = ok("inspect", &json!({"mesh_run_id": made["run_id"]}), &runs);
    let report = inspected["report"].as_str().expect("a report");
    let lines: Vec<&str> = report.lines().collect();
    assert!(lines[0].contains("no violation"), "{report}");
    assert!(
        lines.contains(&format!("warning: {text}").as_str()),
        "{report}"
    );
    let told = lines.iter().filter(|l| l.contains("quadratic tet"));
    assert_eq!(told.count(), 1, "{report}");

    let thermal = ok("thermal_steady", &thermal_request(&mesh, &made), &runs);
    let (face, region) = (name(&made["faces"]), name(&made["regions"]));
    let held = json!([{"face": face, "u_mm": [0.0, 0.0, 0.0]}]);
    let static_request = |export: &str| {
        json!({
            "thermal_run_id": thermal["run_id"],
            "t_ref_k": 293.15,
            "materials": {region: {"e_pa": 7e10, "nu": 0.3, "alpha_per_k": 1e-5}},
            "rollers": [],
            "mounts": held,
            "export": export,
        })
    };
    for export in ["faces", "stress", "regions"] {
        ok("structural_static", &static_request(export), &runs);
    }
    let modal = json!({
        "mesh_run_id": made["run_id"],
        "materials": {region: {"e_pa": 7e10, "nu": 0.3}},
        "density_kg_per_m3": {region: 2700.0},
        "rollers": [],
        "mounts": held,
        "modes": 1,
    });
    ok("modal", &modal, &runs);
}

/// Bends an edge of the mesh run's first Tet10 until it is folded: its mid-edge node moves by 0.45 of the edge from
/// corner 0 to corner 2 (`rumi-validate/tests/folded.rs`), and the run's manifest takes the file's new hash, so the
/// run is what an older rumi, which did not look for folds, would have left.
fn fold_a_tet(run: &Path) {
    let path = run.join("mesh.msh");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let words = |l: &str| l.split_whitespace().map(String::from).collect::<Vec<_>>();
    let at = |lines: &[String], section: &str| lines.iter().position(|l| l == section).unwrap();
    // `$Nodes`: blocks of `<dim> <entity> <parametric> <n>`, n tags, then n lines of coordinates.
    let mut line_of = std::collections::BTreeMap::new();
    let mut i = at(&lines, "$Nodes") + 2;
    while lines[i] != "$EndNodes" {
        let n: usize = words(&lines[i])[3].parse().unwrap();
        for k in 1..=n {
            line_of.insert(lines[i + k].trim().to_string(), i + n + k);
        }
        i += 2 * n + 1;
    }
    // The first block of 10-node tets (`3 <tag> 11 <count>`): `<tet> <4 corners> <mid of corners 0 and 1> ...`.
    let block = (at(&lines, "$Elements")..lines.len())
        .find(|&i| matches!(&words(&lines[i])[..], [d, _, k, _] if d == "3" && k == "11"))
        .expect("a Tet10 block");
    let tet = words(&lines[block + 1]);
    let xyz = |lines: &[String], tag: &str| -> Vec<f64> {
        (words(&lines[line_of[tag]]).iter())
            .map(|w| w.parse().unwrap())
            .collect()
    };
    let (from, to) = (xyz(&lines, &tet[1]), xyz(&lines, &tet[3]));
    let mid = xyz(&lines, &tet[5]);
    let moved: Vec<String> = (0..3)
        .map(|c| (mid[c] + 0.45 * (to[c] - from[c])).to_string())
        .collect();
    lines[line_of[&tet[5]]] = moved.join(" ");
    set_output(run, "mesh.msh", Some(&(lines.join("\n") + "\n")));
}

/// Makes `text` the output `file` of the run `run`, or takes that output away, and the run's manifest says so too.
fn set_output(run: &Path, file: &str, text: Option<&str>) {
    let (path, manifest) = (run.join(file), run.join("manifest.json"));
    let mut json: Value = serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
    let outputs = json["outputs"].as_object_mut().expect("outputs");
    outputs.remove(file).expect("listed");
    if let Some(text) = text {
        std::fs::write(&path, text).unwrap();
        let out = Command::new("shasum")
            .args(["-a", "256"])
            .arg(&path)
            .output()
            .expect("shasum");
        let hash = String::from_utf8(out.stdout).unwrap();
        outputs.insert(file.into(), json!(hash[..64]));
    } else {
        std::fs::remove_file(path).unwrap();
    }
    std::fs::write(manifest, json.to_string()).unwrap();
}

/// Given the run of `boss.step` at 2.7 mm in `quadratic` as a rumi from before the repair would have left it, with a warning
/// about something else or with none; when it is inspected; then the report has that warning, and after it one of what cannot
/// be solved on that mesh.
#[test]
fn an_inspected_run_from_before_the_repair_is_warned_of() {
    let runs = fresh("inspected");
    let made = ok("mesh", &mesh_request("boss", 2.7, "quadratic"), &runs);
    let run = runs.join(made["run_id"].as_str().expect("an id"));
    for kept in [Some("something else"), None] {
        let note = kept.map(|text| json!({"warnings": [text]}).to_string());
        set_output(&run, "mesh_notes.json", note.as_deref());
        let inspected = ok("inspect", &json!({"mesh_run_id": made["run_id"]}), &runs);
        let report = inspected["report"].as_str().expect("a report");
        let warned: Vec<&str> = (report.lines())
            .filter_map(|l| l.strip_prefix("warning: "))
            .collect();
        let (text, others) = warned.split_last().expect("a warning");
        assert_eq!(others, kept.as_slice(), "{report}");
        for part in ["quadratic tet", "but neither frequencies nor the stress"] {
            assert!(text.contains(part), "{text:?} lacks {part:?}");
        }
    }
}

/// Given a mesh run with a folded element that an older rumi left; when it is reused, inspected or solved on; then it
/// is `invalid_mesh`, as a new one is.
#[test]
fn a_folded_run_from_before_the_check_is_invalid_mesh() {
    let runs = fresh("old");
    let mesh = mesh_request("bar", 10.0, "quadratic");
    let made = ok("mesh", &mesh, &runs);
    fold_a_tet(&runs.join(made["run_id"].as_str().unwrap()));
    folded("mesh", &mesh, &runs);
    let inspect = json!({"mesh_run_id": made["run_id"]});
    folded("inspect", &inspect, &runs);
    let region = name(&made["regions"]);
    let modal = json!({
        "mesh_run_id": made["run_id"],
        "materials": {region: {"e_pa": 7e10, "nu": 0.3}},
        "density_kg_per_m3": {region: 2700.0},
        "rollers": [],
        "mounts": [{"face": name(&made["faces"]), "u_mm": [0.0, 0.0, 0.0]}],
        "modes": 1,
    });
    folded("modal", &modal, &runs);
}
