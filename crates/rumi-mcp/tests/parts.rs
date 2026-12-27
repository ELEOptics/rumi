//! Spec E4-18 and E8-01's `parts` field: the `mesh` tool builds parts from parameters and meshes them in-house.
//! oracle: property same inputs give the same run id (ADR-0010 content hash); spec E4-18 (tags and errors)
//! oracle: closed-form 1D conduction (a linear field is exact on Tet4, and on Tet10 as the corners' mean)
//! oracle: spec `CLAUDE.md` invariant "rumi knows no optics" (no optics word in a request's field or kind name)

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use rumi_core::{Conductivity, HeatGeneration, Length, Temperature};
use rumi_mcp::call;
use rumi_mesh_inhouse::{Order, mesh_parts_run};
use rumi_parts::{PartSpec, Ring, axis_frame};

mod tolerances;
use tolerances::PARTS_TEMPERATURE_K;

fn runs(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A spacer: inner radius 9 mm, outer 12 mm, 2.5 mm long, in the global frame.
fn spacer() -> serde_json::Value {
    serde_json::json!({
        "kind": "spacer", "name": "spacer",
        "inner_radius_mm": 9.0, "outer_radius_mm": 12.0, "length_mm": 2.5
    })
}

/// Given a `mesh` request with `parts` (one spacer), 1 mm, `mesher: inhouse`; when `call` runs it twice; then
/// the run id is the one `rumi_mesh_inhouse::mesh_parts_run` gives for the same typed parameters, the region is
/// the part's name, the faces are its four tags, and the second call is a hit.
/// oracle: property same inputs give the same run id; spec E4-18 (a ring's tags)
#[test]
fn a_mesh_of_parts_is_the_core_call() {
    let root = runs("a_mesh_of_parts_is_the_core_call");
    let request = serde_json::json!({"parts": [spacer()], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"});
    let out = call("mesh", &request.to_string(), &root).expect("mesh call");
    assert_eq!(out.result["hit"], false);
    assert_eq!(out.result["regions"], serde_json::json!(["spacer"]));
    assert_eq!(
        out.result["faces"],
        serde_json::json!(["spacer:end0", "spacer:end1", "spacer:inner", "spacer:outer"])
    );
    let typed = PartSpec::Spacer(Ring {
        name: "spacer".into(),
        frame: axis_frame(),
        inner_radius: Length::new(9.0),
        outer_radius: Length::new(12.0),
        length: Length::new(2.5),
    });
    let (direct, mesh) =
        mesh_parts_run(&[typed], Length::new(1.0), Order::Linear, &root).expect("direct");
    assert!(direct.hit);
    assert_eq!(out.run_id, direct.id.as_str());
    assert_eq!(out.result["nodes"], mesh.nodes.len());
    assert_eq!(out.result["tets"], mesh.tets.len());

    let again = call("mesh", &request.to_string(), &root).expect("second mesh call");
    assert_eq!(again.result["hit"], true);
    assert_eq!(again.run_id, out.run_id);
}

/// Given a `thermal_steady` request whose mesh is the spacer from parameters at 1 mm, `mesher: inhouse`,
/// `order: quadratic`, with 300 K on z = 0 and 400 K on z = 2.5 mm; when it runs; then the thermal run's
/// upstream is the Tet10 mesh run, it has a temperature at every node of that mesh (more than the Tet4 mesh
/// has), 300 K on z = 0, 400 K on z = 2.5 mm and nothing outside 300 to 400 K between (no source: the
/// extremes of a steady field are on its boundary). The field is not asked to be linear: the faceted bore and
/// rim are not parallel to z, so the faceted body's own solution bends by the chord's sag over the edge.
/// oracle: property the maximum principle of steady conduction without a source; spec E8-01 (upstream)
#[test]
fn a_quadratic_inhouse_mesh_of_parts_runs_thermal_steady() {
    let root = runs("a_quadratic_inhouse_mesh_of_parts_runs_thermal_steady");
    let mesh = serde_json::json!({
        "parts": [spacer()], "size_mm": 1.0, "mesher": "inhouse", "order": "quadratic"
    });
    let request = serde_json::json!({
        "mesh": mesh,
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 2.5, "t_k": 400.0}
        ],
        "conductivity_w_per_m_k": {"spacer": 1.0}
    });
    let out = call("thermal_steady", &request.to_string(), &root).expect("thermal call");
    let meshed = call("mesh", &mesh.to_string(), &root).expect("Tet10 mesh call");
    assert_eq!(meshed.result["hit"], true);
    let linear = serde_json::json!({"parts": [spacer()], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"});
    let tet4 = call("mesh", &linear.to_string(), &root).expect("Tet4 mesh call");
    assert_ne!(tet4.run_id, meshed.run_id);
    assert_eq!(tet4.result["tets"], meshed.result["tets"]);
    assert!(meshed.result["nodes"].as_u64() > tet4.result["nodes"].as_u64());

    let dir = root.join(&out.run_id);
    let read = |path: PathBuf| -> serde_json::Value {
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let nodal = read(dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert_eq!(nodes.len() as u64, meshed.result["nodes"].as_u64().unwrap());
    let mut bend = 0.0_f64;
    for n in nodes {
        let z = n["xyz_mm"][2].as_f64().unwrap();
        let t = n["T_K"].as_f64().unwrap();
        if z == 0.0 {
            assert_eq!(t, 300.0, "node {} on z = 0", n["id"]);
        } else if z == 2.5 {
            assert_eq!(t, 400.0, "node {} on z = 2.5", n["id"]);
        }
        assert!((300.0..=400.0).contains(&t), "node {}: T {t}", n["id"]);
        bend = bend.max((t - (300.0 + 40.0 * z)).abs());
    }
    println!(
        "spacer 1 mm Tet10 through thermal_steady: {} nodes ({} corners), at most {bend:e} K off 300 + 40 z",
        nodes.len(),
        tet4.result["nodes"]
    );
    let manifest = read(dir.join("manifest.json"));
    assert_eq!(manifest["upstream"], serde_json::json!([meshed.run_id]));
}

/// Given the Tet10 mesh of the spacer from parameters (1 mm, through the `mesh` tool) with every boundary
/// corner node held at 300 + 40 z (K, z in mm) and no source; when `rumi_fem::solve_conduction` solves it;
/// then every node, the interior corners and every mid-edge node included, has 300 + 40 z within
/// `PARTS_TEMPERATURE_K`: the patch test of a linear field. The gradient is along the part's axis, on which a
/// mid-edge node moved onto the bore or the rim keeps its corners' mean coordinate.
/// oracle: closed-form a linear field solves steady conduction and is exact on Tet4 (the patch test)
#[test]
fn a_quadratic_inhouse_mesh_of_parts_passes_the_linear_patch_test() {
    let root = runs("a_quadratic_inhouse_mesh_of_parts_passes_the_linear_patch_test");
    let request = serde_json::json!({
        "parts": [spacer()], "size_mm": 1.0, "mesher": "inhouse", "order": "quadratic"
    });
    let out = call("mesh", &request.to_string(), &root).expect("Tet10 mesh call");
    let mesh = rumi_mesh_inhouse::open_mesh(&root.join(&out.run_id)).expect("the run opens");
    assert_eq!(mesh.tet_mids.len(), mesh.tets.len());
    let field = |n: usize| 300.0 + 40.0 * mesh.nodes[n].z.value();
    let fixed: BTreeMap<usize, Temperature> = mesh
        .boundary
        .values()
        .flatten()
        .flatten()
        .map(|&n| (n, Temperature::new(field(n))))
        .collect();
    let corners: BTreeSet<usize> = mesh.tets.iter().flatten().copied().collect();
    assert!(
        fixed.len() < corners.len(),
        "no interior corner node: nothing is solved for"
    );
    let k = vec![Conductivity::new(1.0); mesh.tets.len()];
    let source = vec![HeatGeneration::default(); mesh.nodes.len()];
    let solved = rumi_fem::solve_conduction(&mesh, &k, &source, &fixed).expect("the solve");
    let mut worst = 0.0_f64;
    for (n, t) in solved.temperature.iter().enumerate() {
        let off = (t.value() - field(n)).abs();
        worst = worst.max(off);
        assert!(
            off <= PARTS_TEMPERATURE_K,
            "node {n}: T {} K, linear field {} K",
            t.value(),
            field(n)
        );
    }
    println!(
        "spacer 1 mm Tet10 patch test: {} nodes, {} corners of which {} interior, worst error {worst:e} K",
        mesh.nodes.len(),
        corners.len(),
        corners.len() - fixed.len()
    );
}

/// Given `mesh` requests that name both a STEP and parts, neither, parts with `mesher: gmsh`, no part, an
/// unknown kind, an unknown field of a part, and a ring whose inner radius is over its outer; when `call`
/// runs each; then each is `invalid_request` (the last naming the part), and no runs root is made. Given a
/// capped disc whose cap subtends 45 degrees or more; then `not_implemented`.
/// oracle: spec E4-18 (Errors) and spec E8-01 (error kinds)
#[test]
fn a_bad_parts_request_is_refused_typed() {
    let root = runs("a_bad_parts_request_is_refused_typed");
    let refused = |request: serde_json::Value| {
        call("mesh", &request.to_string(), &root).expect_err("the request is refused")
    };
    let both = refused(serde_json::json!({
        "step_path": "a.step", "parts": [spacer()], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"
    }));
    assert_eq!(both.kind, "invalid_request", "{}", both.detail);
    assert!(both.detail.contains("not both"), "{}", both.detail);
    let neither =
        refused(serde_json::json!({"size_mm": 1.0, "order": "linear", "mesher": "inhouse"}));
    assert_eq!(neither.kind, "invalid_request", "{}", neither.detail);
    let gmsh = refused(serde_json::json!({"parts": [spacer()], "size_mm": 1.0, "order": "linear"}));
    assert_eq!(gmsh.kind, "invalid_request", "{}", gmsh.detail);
    assert!(gmsh.detail.contains("inhouse"), "{}", gmsh.detail);
    let none = refused(
        serde_json::json!({"parts": [], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"}),
    );
    assert_eq!(none.kind, "invalid_request", "{}", none.detail);
    let kind = refused(serde_json::json!({
        "parts": [{"kind": "cone", "name": "c"}], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"
    }));
    assert_eq!(kind.kind, "invalid_request", "{}", kind.detail);
    let mut extra = spacer();
    extra["chamfer_mm"] = 0.1.into();
    let field = refused(
        serde_json::json!({"parts": [extra], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"}),
    );
    assert_eq!(field.kind, "invalid_request", "{}", field.detail);
    let mut inside_out = spacer();
    inside_out["inner_radius_mm"] = 13.0.into();
    let ring = refused(
        serde_json::json!({"parts": [inside_out], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"}),
    );
    assert_eq!(ring.kind, "invalid_request", "{}", ring.detail);
    assert!(ring.detail.contains("spacer"), "{}", ring.detail);

    // A face of radius 2.5 mm out to a rim of 2 mm subtends asin(2 / 2.5) = 53 degrees.
    let ball = refused(serde_json::json!({
        "parts": [{
            "kind": "capped_disc", "name": "ball", "radius_mm": 2.0, "thickness_mm": 3.0,
            "front": {"curvature_radius_mm": 2.5}
        }],
        "size_mm": 1.0, "order": "linear", "mesher": "inhouse"
    }));
    assert_eq!(ball.kind, "not_implemented", "{}", ball.detail);
    assert!(!root.exists(), "a refused request made {}", root.display());
}

/// Words no field or kind name of a request may contain (as `crates/rumi-parts/tests/boundary.rs`).
const OPTICS_WORDS: [&str; 7] = [
    "lens",
    "mirror",
    "optic",
    "zernike",
    "wavefront",
    "ray",
    "aperture",
];

/// Every property name and every string `const` or `enum` value (a `kind`) in `schema`, recursively.
fn schema_names(schema: &serde_json::Value, out: &mut BTreeSet<String>) {
    match schema {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                match key.as_str() {
                    "properties" => {
                        if let Some(props) = value.as_object() {
                            out.extend(props.keys().cloned());
                        }
                    }
                    "const" => out.extend(value.as_str().map(str::to_string)),
                    "enum" => out.extend(
                        value
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|v| v.as_str().map(str::to_string)),
                    ),
                    _ => {}
                }
                schema_names(value, out);
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|v| schema_names(v, out)),
        _ => {}
    }
}

/// Given the input schema of every tool (what `rumi tools` prints); when its field and kind names are read;
/// then none holds an optics word, and the scan sees the parts' kinds and tags.
#[test]
fn no_request_name_is_an_optics_word() {
    let mut names = BTreeSet::new();
    for tool in rumi_mcp::tools() {
        schema_names(&tool.input_schema, &mut names);
    }
    for want in [
        "parts",
        "disc",
        "capped_disc",
        "barrel",
        "front_tag",
        "back_tag",
    ] {
        assert!(
            names.contains(want),
            "the scan does not see {want}: {names:?}"
        );
    }
    for name in &names {
        let lower = name.to_lowercase();
        for word in OPTICS_WORDS {
            assert!(
                !lower.contains(word),
                "request name `{name}` contains `{word}`"
            );
        }
    }
}

/// Given a spacer whose frame's `axis` is (0, 0, 2), and one whose `x_axis` is not normal to `axis`; when `call`
/// runs each; then `invalid_request` naming the frame (refused, not normalised), and no runs root is made.
/// oracle: spec E4-18 (Errors: a frame that is not orthonormal is refused, never repaired)
#[test]
fn a_frame_that_is_not_orthonormal_is_invalid_request() {
    let root = runs("a_frame_that_is_not_orthonormal_is_invalid_request");
    for frame in [
        serde_json::json!({"axis": [0.0, 0.0, 2.0]}),
        serde_json::json!({"axis": [0.0, 0.0, 1.0], "x_axis": [0.6, 0.0, 0.8]}),
    ] {
        let mut part = spacer();
        part["frame"] = frame.clone();
        let request = serde_json::json!({"parts": [part], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"});
        let e = call("mesh", &request.to_string(), &root).expect_err("the frame is refused");
        assert_eq!(e.kind, "invalid_request", "{frame}: {}", e.detail);
        assert!(e.detail.contains("frame"), "{frame}: {}", e.detail);
    }
    assert!(!root.exists(), "a refused request made {}", root.display());
}

/// Given two spacers whose names differ and a disc given one spacer's face as its `front_tag`; when `call`
/// meshes them; then `invalid_request` naming the tag, and no runs root is made.
/// oracle: spec E4-18 (Errors: a tag given by two parts is refused); spec E8-01 (`invalid_request`)
#[test]
fn a_tag_two_parts_give_is_invalid_request() {
    let root = runs("a_tag_two_parts_give_is_invalid_request");
    let disc = serde_json::json!({
        "kind": "disc", "name": "plate", "radius_mm": 20.0, "thickness_mm": 2.0,
        "front_tag": "spacer:outer", "frame": {"origin_mm": [0.0, 0.0, 10.0]}
    });
    let request = serde_json::json!({"parts": [spacer(), disc], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"});
    let e = call("mesh", &request.to_string(), &root).expect_err("the tag is refused");
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
    assert!(e.detail.contains("spacer:outer"), "{}", e.detail);
    assert!(!root.exists(), "a refused request made {}", root.display());
}

/// Given a spacer and a retainer on its end, `order: quadratic`, `mesher: inhouse`; when `call` meshes them; then
/// a Tet10 run (ten nodes a tet, the boundary's Tri6 mid-edge nodes present, every mesh check passed) whose
/// `params.json` names the order: a Tet10 of more than one part is offered (ADR-0070).
/// oracle: spec E4-18 and E8-01 (`order: quadratic` with `parts`); property `rumi-validate` checkers
#[test]
fn a_quadratic_mesh_of_two_parts_is_tet10() {
    use rumi_validate::{Check, Validate};
    let root = runs("a_quadratic_mesh_of_two_parts_is_tet10");
    let retainer = serde_json::json!({
        "kind": "retainer", "name": "retainer", "frame": {"origin_mm": [0.0, 0.0, 2.5]},
        "inner_radius_mm": 9.0, "outer_radius_mm": 12.0, "length_mm": 2.5
    });
    let request = serde_json::json!({
        "parts": [spacer(), retainer], "size_mm": 1.0, "mesher": "inhouse", "order": "quadratic"
    });
    let out = call("mesh", &request.to_string(), &root).expect("two parts as Tet10");
    let dir = root.join(&out.run_id);
    let mesh = rumi_mesh_inhouse::open_mesh(&dir).expect("open the Tet10 run");
    assert!(!mesh.tets.is_empty());
    assert_eq!(
        mesh.tet_mids.len(),
        mesh.tets.len(),
        "one mid-edge set per tet"
    );
    assert!(
        !mesh.boundary_mids.is_empty(),
        "Tri6 mid-edge nodes on the boundary"
    );
    let report = mesh.validate();
    assert!(
        report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c)),
        "{report}"
    );
    let params = std::fs::read_to_string(dir.join("params.json")).expect("params.json");
    assert!(params.contains(r#""order":"quadratic""#), "{params}");
}
