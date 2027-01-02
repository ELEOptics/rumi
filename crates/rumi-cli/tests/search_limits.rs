//! The limits a request can set on three searches of the in-house mesher (spec E8-01): `max_find_steps_per_tet`, `max_place_steps_per_tet` and
//! `max_put_backs`. One left out keeps the run, one given is in the run, and one for the other mesher or out of its range is `invalid_request`
//! by its name.
//!
//! oracle: property spec E2-04 (the same inputs give the same run id); spec E8-01 for the fields, the ranges and the error kinds

use std::path::{Path, PathBuf};

use rumi_mcp::call;
use serde_json::{Value, json};

const LIMITS: [&str; 3] = [
    "max_find_steps_per_tet",
    "max_place_steps_per_tet",
    "max_put_backs",
];

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

/// A mesh request of the 10 x 10 x 100 mm bar with the field `name` at `value`, unless that is null.
fn bar(mesher: &str, name: &str, value: &Value) -> String {
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let mut request =
        json!({"step_path": step, "size_mm": 5.0, "order": "linear", "mesher": mesher});
    if !value.is_null() {
        request[name] = value.clone();
    }
    request.to_string()
}

/// Given the bar; when each limit is given at the ends of its range; then the run is another than without it, its `params.json` holds the
/// limit, and its mesh is the same.
#[test]
fn a_search_limit_given_is_a_run_of_its_own_with_the_same_mesh() {
    let runs = fresh("mcp_search_limits_own_run");
    let made = |request: &str| {
        let out = call("mesh", request, &runs);
        out.unwrap_or_else(|e| panic!("{request}: {e:?}")).run_id
    };
    let read = |run: &str, file: &str| std::fs::read(runs.join(run).join(file)).expect(file);
    let params = |run: &str| serde_json::from_slice::<Value>(&read(run, "params.json")).unwrap();
    let without = made(&bar("inhouse", "", &Value::Null));
    for name in LIMITS {
        assert!(params(&without).get(name).is_none());
        for n in [1, u32::MAX] {
            let run = made(&bar("inhouse", name, &json!(n)));
            assert_ne!(run, without, "{name}");
            assert_eq!(params(&run)[name], n);
            assert_eq!(read(&run, "mesh.vtk"), read(&without, "mesh.vtk"), "{name}");
        }
    }
}

/// Given a limit that is no whole number of its range, or one with Gmsh; when a mesh is asked for; then it is `invalid_request` with the
/// limit's name, and no run is made.
#[test]
fn a_search_limit_out_of_range_or_for_gmsh_is_refused_by_name() {
    let runs = fresh("mcp_search_limits_refused");
    let refused = |request: &str| {
        let e = call("mesh", request, &runs).expect_err("a refusal");
        assert_eq!(e.kind, "invalid_request", "{request}: {}", e.detail);
        e.detail
    };
    for name in LIMITS {
        for value in [
            json!(-1),
            json!(0),
            json!(2.5),
            json!(4_294_967_296_u64),
            json!("9"),
        ] {
            let detail = refused(&bar("inhouse", name, &value));
            assert!(detail.contains(&format!("{name}: ")), "{value}: {detail}");
        }
        let detail = refused(&bar("gmsh", name, &json!(9)));
        let text = format!("{name}: mesher inhouse only");
        assert!(detail.contains(&text), "{detail}");
    }
    assert!(!runs.exists(), "a refused request makes no run");
}
