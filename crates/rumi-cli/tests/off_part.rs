//! ADR-0101 through the tools (spec E8-01): a mesh from Gmsh that lies far off the round faces of its part has a `warnings`
//! text, on the run that made it and on each reuse, and `inspect` and the thermal tools repeat it, beside the text of ADR-0100.
//!
//! oracle: property at 8 mm one element spans the half-round rims of `nist_ftc_11`, of 1.5 mm radius (`TOROIDAL_SURFACE` #168
//! of the file), and `bar.step` has flat faces only

use std::path::{Path, PathBuf};
use std::process::Command;

use rumi_mcp::call;
use serde_json::{Value, json};

/// Given `nist_ftc_11` at 8 mm in `linear`; when it is meshed, twice, and inspected; then both `mesh` results have one text,
/// the same, that says how far off, at which radius, on which face and which size to ask for, and the `inspect` report, which finds
/// no violation, holds it. `warn_angle_deg` 0 leaves out the warning of flat elements, which such a mesh has too. `bar.step` has no `warnings` key and nothing in its report.
#[test]
fn a_mesh_far_off_its_part_warns_in_its_result_and_in_inspect() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mcp-off-part");
    let _ = std::fs::remove_dir_all(&runs);
    let ok = |tool: &str, request: Value| {
        call(tool, &request.to_string(), &runs)
            .unwrap_or_else(|e| panic!("{tool}: {e:?}"))
            .result
    };
    let mesh = |name: &str| {
        let step = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(name);
        ok(
            "mesh",
            json!({"step_path": step, "size_mm": 8.0, "order": "linear", "mesher": "gmsh", "warn_angle_deg": 0.0}),
        )
    };
    let report = |made: &Value| {
        let report = ok("inspect", json!({"mesh_run_id": made["run_id"]}));
        report["report"].as_str().expect("a report").to_string()
    };

    let made = mesh("nist/nist_ftc_11_asme1_rb.stp");
    let texts = made["warnings"].as_array().expect("a list");
    let [text] = &texts[..] else {
        panic!("one text: {made}");
    };
    let text = text.as_str().expect("a text");
    for part in [
        "the mesh lies far off the part on 2 of its 6 faces",
        "mm off at a radius of 1.5 mm",
        "elements_per_turn 12",
        "an element size of 0.75 mm or less",
    ] {
        assert!(text.contains(part), "{text:?} lacks {part:?}");
    }
    let face = text.split('"').nth(1).expect("a quoted face");
    let faces = made["faces"].as_array().expect("a list");
    assert!(faces.contains(&json!(face)), "{face} in {made}");

    let again = mesh("nist/nist_ftc_11_asme1_rb.stp");
    assert_eq!(again["hit"], true);
    assert_eq!(again["warnings"], made["warnings"]);
    let inspected = report(&made);
    assert!(
        inspected.contains(&format!("\nwarning: {text}\n")),
        "{inspected}"
    );

    let bar = mesh("bar.step");
    assert!(bar.get("warnings").is_none(), "{bar}");
    assert!(!report(&bar).contains("warning: "));
}

/// Given `cut_hole.step` at 5 mm in `quadratic`, whose folded elements rumi repairs, which leaves the mesh far off a hole of 2 mm radius;
/// when it is meshed, inspected and solved for a temperature; then the result of `mesh` and of each thermal tool, and the `inspect` report, hold
/// both texts, the repair's first.
#[test]
fn a_repaired_mesh_far_off_its_part_gives_both_texts_in_each_result() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mcp-off-part-repaired");
    let _ = std::fs::remove_dir_all(&runs);
    let ok = |tool: &str, request: &Value| {
        call(tool, &request.to_string(), &runs)
            .unwrap_or_else(|e| panic!("{tool}: {e:?}"))
            .result
    };
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/cut_hole.step");
    let mesh = json!({"step_path": step, "size_mm": 5.0, "order": "quadratic", "mesher": "gmsh"});
    let mut angles = mesh.clone();
    angles["warn_angle_deg"] = json!(0.0);
    let made = ok("mesh", &angles);
    let texts: Vec<&str> = (made["warnings"].as_array().expect("a list").iter())
        .map(|text| text.as_str().expect("a text"))
        .collect();
    let [repair, off] = texts[..] else {
        panic!("two texts: {made}");
    };
    assert!(repair.contains("came out of Gmsh folded"), "{repair}");
    assert!(off.contains("the mesh lies far off the part"), "{off}");

    let inspected = ok("inspect", &json!({"mesh_run_id": made["run_id"]}));
    let report = inspected["report"].as_str().expect("a report");
    let told: Vec<&str> = (report.lines())
        .filter_map(|line| line.strip_prefix("warning: "))
        .collect();
    assert_eq!(told, texts, "{report}");

    let each_region = |x: f64| -> Value {
        let regions = made["regions"].as_array().expect("regions").iter();
        let named = regions.map(|r| (r.as_str().expect("a name").to_string(), json!(x)));
        Value::Object(named.collect())
    };
    let steady = json!({
        "mesh": mesh,
        "fixed": [],
        "fixed_faces": [{"face": made["faces"][0], "t_k": 300.0}],
        "conductivity_w_per_m_k": each_region(1.0),
    });
    let transient = json!({
        "mesh": mesh,
        "fixed": [],
        "conductivity_w_per_m_k": each_region(1.0),
        "density_kg_per_m3": each_region(2500.0),
        "specific_heat_j_per_kg_k": each_region(800.0),
        "t0_k": 300.0,
        "dt_s": 1.0,
        "output_times_s": [1.0],
    });
    for (tool, request) in [("thermal_steady", steady), ("thermal_transient", transient)] {
        assert_eq!(ok(tool, &request)["warnings"], made["warnings"], "{tool}");
    }
}

/// Makes the STEP file that is its argument: a `barrel`, a block with a square shaft, and in it `lens1`, seated on the shaft's floor round a
/// square hole. A groove of 1 mm radius runs down the barrel's outside, and one of 0.8 mm across the lens's dome.
const GROOVED: &str = r#"
import gmsh, math, sys
path = sys.argv[1]
gmsh.initialize()
occ = gmsh.model.occ
seat = 30 - math.sqrt(30**2 - 2.7**2)
edge = 4 - (8 - math.sqrt(8**2 - 3**2))
section = [(0, 0), (2.7, seat), (3, seat), (3, edge), (0, 4)]
points = [occ.addPoint(r, 0, z) for r, z in section]
centers = {0: 30, 3: 4 - 8}
lines = []
for i, p in enumerate(points):
    q = points[(i + 1) % 5]
    lines.append(occ.addCircleArc(p, occ.addPoint(0, 0, centers[i]), q) if i in centers else occ.addLine(p, q))
face = occ.addPlaneSurface([occ.addCurveLoop(lines)])
lens = [e for e in occ.revolve([(2, face)], 0, 0, 0, 0, 0, 1, 2 * math.pi) if e[0] == 3]
occ.cut(lens, [(3, occ.addCylinder(-9, 0, 4, 18, 0, 0, 0.8))])
tools = [
    (3, occ.addBox(-3.5, -3.5, seat, 7, 7, 99)),
    (3, occ.addBox(-2.75, -2.75, -9, 5.5, 5.5, 20)),
    (3, occ.addCylinder(6, 0, -9, 0, 0, 40, 1)),
]
occ.cut([(3, occ.addBox(-6, -6, -3, 12, 12, 9))], tools)
occ.synchronize()
kept = set(gmsh.model.getBoundary(gmsh.model.getEntities(3), False, False, True)) | set(gmsh.model.getEntities(3))
for dim in (2, 1, 0):
    occ.remove([e for e in gmsh.model.getEntities(dim) if e not in kept])
occ.synchronize()
high = [gmsh.model.getBoundingBox(3, v)[5] for _, v in gmsh.model.getEntities(3)]
gmsh.write(path)
text = open(path).read()
for i, z in enumerate(high):
    old = f"'Open CASCADE STEP translator 7.8 1.{i + 1}'"
    assert old in text, "Gmsh names the solids in another way"
    text = text.replace(old, "'barrel'" if z > 5 else "'lens1'")
open(path, "w").write(text)
"#;

/// Given a barrel and a lens with a small groove each, which Gmsh's elements cut off; when it is meshed at 8 mm without `hex_solids`, and with the lens
/// as `hex_solids`, which has no groove, twice, and solved for a temperature; then the first result tells of both grooves; and each of the others holds the
/// repair's text, then one of the barrel's groove alone, with its size and no in-house mesher, and one that the lens's dome was not
/// compared. The command line says on stderr which mesh Gmsh's texts are of, and then those of the mixed mesh.
/// oracle: closed-form half the radius of each groove: 0.50 and 0.40 mm
#[test]
fn a_mesh_with_hex_solids_is_compared_with_its_own_faces() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mcp-off-part-hex");
    let _ = std::fs::remove_dir_all(&runs);
    std::fs::create_dir_all(&runs).expect("a directory");
    let step = runs.join("grooved.step");
    let out = (Command::new("python3")
        .args(["-I", "-c", GROOVED])
        .arg(&step))
    .output()
    .expect("python3");
    assert!(out.status.success(), "{out:?}");
    let texts = |tool: &str, request: &Value| -> Vec<String> {
        let result = call(tool, &request.to_string(), &runs)
            .unwrap_or_else(|e| panic!("{tool}: {e:?}"))
            .result;
        let texts = result["warnings"].as_array().expect("a list").iter();
        texts.map(|t| t.as_str().expect("a text").into()).collect()
    };

    let tets = json!({"step_path": step, "size_mm": 8.0, "order": "quadratic", "mesher": "gmsh"});
    let quiet = |mesh: &Value| {
        let mut mesh = mesh.clone();
        mesh["warn_angle_deg"] = json!(0.0);
        mesh
    };
    let [repair, both] = &texts("mesh", &quiet(&tets))[..] else {
        panic!("two texts");
    };
    for part in [
        "far off the part on 2 of its",
        "0.50 mm or less to follow that face, 0.40 mm or less to follow all of them",
        "or, without hex_solids, with the in-house mesher",
    ] {
        assert!(both.contains(part), "{both:?} lacks {part:?}");
    }

    let mut hex = tets.clone();
    hex["hex_solids"] = json!([{
        "kind": "capped_disc", "name": "lens1", "radius_mm": 3.0, "thickness_mm": 4.0,
        "front": {"curvature_radius_mm": 30.0, "cap_radius_mm": 2.7},
        "back": {"curvature_radius_mm": -8.0},
        "front_tag": "opt:0", "back_tag": "opt:1",
    }]);
    let made = texts("mesh", &quiet(&hex));
    let [of_gmsh, barrel, dome] = &made[..] else {
        panic!("three texts: {made:?}");
    };
    let rest = of_gmsh.strip_prefix(repair).expect("the repair's text");
    assert!(
        rest.contains("before hex_solids replaced its lenses"),
        "{rest}"
    );
    for part in [
        "far off the part on 1 of its",
        "elements_per_turn 12",
        "at a radius of 1.0",
        "an element size of 0.50 mm or less; or",
    ] {
        assert!(barrel.contains(part), "{barrel:?} lacks {part:?}");
    }
    assert!(!barrel.contains("in-house"), "{barrel}");
    assert!(dome.contains("were not compared"), "{dome}");
    assert!(dome.ends_with(": \"opt:1\""), "{dome}");
    assert_eq!(texts("mesh", &quiet(&hex)), made, "a reused run");

    // The text of the mixed mesh knows the settings of the Gmsh mesh under it.
    let mut held = quiet(&hex);
    held["min_size_mm"] = json!(0.6);
    let told = texts("mesh", &held);
    let advice = "Mesh again without min_size_mm,";
    assert!(told[1].contains(advice), "{told:?}");
    assert!(!barrel.contains(advice), "{barrel}");

    let steady = json!({
        "mesh": hex, "fixed": [],
        "fixed_faces": [{"face": "opt:1", "t_k": 300.0}],
        "conductivity_w_per_m_k": {"barrel": 167.0, "lens1": 1.1},
    });
    assert_eq!(texts("thermal_steady", &steady), made);

    let request = runs.join("request.json");
    std::fs::write(&request, quiet(&hex).to_string()).expect("written");
    let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .args([
            "mesh".as_ref(),
            request.as_os_str(),
            "--runs".as_ref(),
            runs.as_os_str(),
        ])
        .output()
        .expect("rumi");
    let stderr = String::from_utf8_lossy(&out.stderr);
    let said: Vec<&str> = (stderr.lines())
        .filter_map(|line| line.strip_prefix("warning: "))
        .collect();
    let which = rest.trim_start_matches(". ");
    assert_eq!(said, [repair, both, which, barrel, dome], "{stderr}");
}

/// Given `nist_ftc_11` at 8 mm in `linear` with `max_nodes` and `max_cpu_s`, so a call in a process of its own; when `rumi mesh` makes it; then
/// the run holds the text of the comparison and stderr has it, once. With `max_nodes` 4 the mesh is refused by that name, with no such text.
/// oracle: property the limits do not change the mesh, which lies far off its part without them too
#[test]
fn a_mesh_made_under_limits_is_compared() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mcp-off-part-limits");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let step = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/nist/nist_ftc_11_asme1_rb.stp");
    let runs = root.join("runs");
    let mesh = |max_nodes: u32| {
        let request = root.join(format!("{max_nodes}.json"));
        let fields = json!({"step_path": step, "size_mm": 8.0, "order": "linear", "mesher": "gmsh", "max_nodes": max_nodes, "max_cpu_s": 600});
        std::fs::write(&request, fields.to_string()).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_rumi"))
            .arg("mesh")
            .arg(&request)
            .arg("--runs")
            .arg(&runs)
            .output()
            .unwrap();
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        (
            output.status.success(),
            text(output.stdout),
            text(output.stderr),
        )
    };
    let far = "the mesh lies far off the part on 2 of its 6 faces";

    let (made, id, said) = mesh(100_000);
    assert!(made, "{said}");
    assert_eq!(said.matches(far).count(), 1, "{said}");
    let kept = rumi_mesh_gmsh::run_warnings(&runs.join(id.trim())).unwrap();
    assert!(kept.iter().any(|text| text.contains(far)), "{kept:?}");

    let (made, _, said) = mesh(4);
    assert!(!made && said.contains("max_nodes"), "{said}");
    assert!(!said.contains("far off"), "{said}");
}
