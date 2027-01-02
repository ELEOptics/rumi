//! `structural_static` refuses an isotropic material no solid has, as `modal` does (spec E8-01).

use std::path::PathBuf;

use rumi_mcp::call;

/// Given a request whose region "glass" has a stiffness or a Poisson's ratio out of range, and a thermal run that does not exist;
/// when `structural_static` and `modal` are called; then both are `invalid_request`, naming the region and both values, before any
/// run is looked up; and with values in range `structural_static` gets as far as the missing run.
/// oracle: closed-form an isotropic solid is stable where E > 0 and -1 < nu < 0.5
#[test]
fn a_material_out_of_range_is_refused_as_modal_refuses_it() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a_material_out_of_range");
    let _ = std::fs::remove_dir_all(&runs);
    let none = "0".repeat(64);
    let of = |tool: &str, e: f64, nu: f64| {
        let request = match tool {
            "modal" => serde_json::json!({
                "mesh_run_id": none, "modes": 1, "rollers": [], "density_kg_per_m3": {"glass": 2500.0},
                "materials": {"glass": {"e_pa": e, "nu": nu}},
            }),
            _ => serde_json::json!({
                "thermal_run_id": none, "t_ref_k": 293.15, "rollers": [],
                "materials": {"glass": {"e_pa": e, "nu": nu, "alpha_per_k": 7.1e-6}},
            }),
        };
        call(tool, &request.to_string(), &runs).expect_err("refused")
    };
    for (e, nu) in [
        (0.0, 0.2),
        (-82.0e9, 0.2),
        (82.0e9, 0.5),
        (82.0e9, 0.7),
        (82.0e9, -1.0),
    ] {
        let (is, modal) = (of("structural_static", e, nu), of("modal", e, nu));
        assert_eq!(is.kind, "invalid_request", "{e} {nu}: {is:?}");
        assert!(is.detail.contains("glass"), "{is:?}");
        assert_eq!((is.kind, is.detail), (modal.kind, modal.detail));
    }
    for nu in [-0.99, 0.0, 0.499] {
        let is = of("structural_static", 82.0e9, nu);
        assert_eq!(is.kind, "run_not_found", "{nu}: {is:?}");
    }
}
