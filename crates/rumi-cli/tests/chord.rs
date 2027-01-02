//! B2 of #3325: the `mesh` tool's `chord_mm` and `chord_by_tag` (the user's "Both: B1 default, B2 override" and
//! "Allow finer", 2026-12-16) are the in-house mesher's `Chords`, and each value it cannot honour is refused.
//! oracle: property same inputs give the same run id (ADR-0010 content hash); spec E8-01 (`invalid_request` for a
//! request the tool refuses)

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::Length;
use rumi_core::tolerance::DistTol;
use rumi_mcp::call;
use rumi_mesh_inhouse::{Chords, Order, mesh_parts_run_chords};
use rumi_parts::{PartSpec, Ring, axis_frame};

fn runs(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn spacer() -> serde_json::Value {
    serde_json::json!({
        "kind": "spacer", "name": "spacer",
        "inner_radius_mm": 9.0, "outer_radius_mm": 12.0, "length_mm": 2.5
    })
}

/// A `mesh` request of the spacer at 1 mm, in-house, with `extra`'s fields.
fn request(extra: serde_json::Value) -> String {
    let mut r = serde_json::json!({"parts": [spacer()], "size_mm": 1.0, "order": "linear", "mesher": "inhouse"});
    for (k, v) in extra.as_object().unwrap() {
        r[k] = v.clone();
    }
    r.to_string()
}

/// Given a `mesh` request with `chord_mm` 0.005 and the outside's `chord_by_tag` 0.002; when `call` runs it; then the
/// run is the one `mesh_parts_run_chords` gives for the same `Chords`, and the second call is a hit.
#[test]
fn the_chords_of_a_request_are_the_core_call() {
    let root = runs("mcp_chord_core_call");
    let r = request(serde_json::json!({
        "chord_mm": 0.005,
        "chord_by_tag": [{"tag": "spacer:outer", "chord_mm": 0.002}]
    }));
    let out = call("mesh", &r, &root).expect("mesh call");
    assert_eq!(out.result["hit"], false);
    let typed = PartSpec::Spacer(Ring {
        name: "spacer".into(),
        frame: axis_frame(),
        inner_radius: Length::new(9.0),
        outer_radius: Length::new(12.0),
        length: Length::new(2.5),
    });
    let chords = Chords {
        default: Some(DistTol::new(Length::new(0.005))),
        by_tag: BTreeMap::from([("spacer:outer".to_string(), DistTol::new(Length::new(0.002)))]),
    };
    let (direct, _) =
        mesh_parts_run_chords(&[typed], Length::new(1.0), Order::Linear, &chords, &root)
            .expect("direct");
    assert!(direct.hit);
    assert_eq!(out.run_id, direct.id.as_str());
    let again = call("mesh", &r, &root).expect("again");
    assert_eq!(again.result["hit"], true);
}

/// Given `mesh` requests whose chord is 0, negative or over `size_mm`, a tag given twice, a tag no face has, or either
/// field with `mesher: gmsh`; when `call` runs each; then each is `invalid_request` naming the field.
#[test]
fn a_chord_the_mesher_cannot_honour_is_an_invalid_request() {
    let root = runs("mcp_chord_refused");
    let by_tag = |tag: &str, c: f64| serde_json::json!([{"tag": tag, "chord_mm": c}]);
    let cases = [
        ("chord_mm", serde_json::json!({"chord_mm": 0.0})),
        ("chord_mm", serde_json::json!({"chord_mm": -0.01})),
        ("chord_mm", serde_json::json!({"chord_mm": 1.5})),
        (
            "chord_by_tag",
            serde_json::json!({"chord_by_tag": by_tag("spacer:inner", 0.0)}),
        ),
        (
            "chord_by_tag",
            serde_json::json!({"chord_by_tag": by_tag("spacer:inner", 1.5)}),
        ),
        (
            "chord_by_tag",
            serde_json::json!({"chord_by_tag": [
                {"tag": "spacer:inner", "chord_mm": 0.005},
                {"tag": "spacer:inner", "chord_mm": 0.002}
            ]}),
        ),
        (
            "spacer:outter",
            serde_json::json!({"chord_by_tag": by_tag("spacer:outter", 0.005)}),
        ),
    ];
    for (names, extra) in cases {
        let e = call("mesh", &request(extra.clone()), &root).expect_err("refused");
        assert_eq!(e.kind, "invalid_request", "{extra}: {}", e.detail);
        assert!(e.detail.contains(names), "{extra}: {}", e.detail);
    }
    for extra in [
        serde_json::json!({"chord_mm": 0.005}),
        serde_json::json!({"chord_by_tag": by_tag("brep:0", 0.005)}),
    ] {
        let r = serde_json::json!({
            "step_path": "fixtures/step/bar.step", "size_mm": 5.0, "order": "linear", "mesher": "gmsh"
        });
        let mut r = r;
        for (k, v) in extra.as_object().unwrap() {
            r[k] = v.clone();
        }
        let e = call("mesh", &r.to_string(), &root).expect_err("gmsh refuses");
        assert_eq!(e.kind, "invalid_request", "{extra}: {}", e.detail);
        assert!(e.detail.contains("inhouse"), "{extra}: {}", e.detail);
    }
}

/// Given the `mesh` tool's input schema (what `rumi tools` prints); when its properties are read; then `chord_mm` and
/// `chord_by_tag` are there, each described as `inhouse` only, so an agent reading the schema knows where they apply.
#[test]
fn the_mesh_schema_describes_both_chord_fields_as_inhouse_only() {
    let mesh = rumi_mcp::tools()
        .into_iter()
        .find(|t| t.name == "mesh")
        .expect("the mesh tool");
    let text = mesh.input_schema.to_string();
    let props = &mesh.input_schema["properties"];
    for field in ["chord_mm", "chord_by_tag"] {
        let description = props[field]["description"].as_str().unwrap_or_default();
        assert!(description.contains("`inhouse` only"), "{field}: {text}");
    }
    let by_tag = props["chord_by_tag"]["description"]
        .as_str()
        .unwrap_or_default();
    assert!(
        by_tag.contains("sharing an edge with them"),
        "the bonded-face rule: {by_tag}"
    );
    let chord = props["chord_mm"]["description"]
        .as_str()
        .unwrap_or_default();
    assert!(
        chord.contains("other diagonal") && chord.contains("#3364"),
        "where the volume mesh may sag past the chord: {chord}"
    );
}
