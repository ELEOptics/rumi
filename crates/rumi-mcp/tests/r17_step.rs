//! R17 (roadmap row `step-faces`, spec E3-09 v2) on the triplet of `fixtures/step/triplet.step`: the STEP read and
//! meshed in-house with its six optical faces named by their spheres (`faces`), through `thermal_steady` and
//! `structural_static`, against the Gmsh run of the same file with the same tags from `triplet.faces.json`.
//!
//! oracle: property every export of the chain, both meshers and every size run, carries `opt:0` to `opt:5` with a
//! finite `T_K` or `u_mm` at each node (spec E3-09 v2: the tags given by value reach the fields)
//!
//! oracle: metamorphic R17's band (roadmap R9, R17), whenever two sizes run: per face the in-house value at the
//! finer size is within twice its own change under one halving of the Gmsh value Richardson-extrapolated from
//! the two sizes (R9's band), the band no narrower than the Gmsh value's own change under one halving (R17's
//! floor, the user's 2026-12-08)
//!
//! By default each mesher runs at 1.5 mm only, which asserts the tags and no band: the default is kept for the
//! gate's time. `RUMI_STEP_SIZES=1` (mm, comma-separated, as `RUMI_MIRROR_SIZES` for `rumi-structural`'s
//! `mirror_under_load.rs`) adds sizes by hand: about an hour on a loaded machine for 1 mm, so the gate does not
//! run it. With a second size, R17's band is asserted on each of the twelve scalars (and printed).

use std::path::{Path, PathBuf};

use rumi_mcp::call;
use serde_json::{Value, json};

/// The sizes of each mesher, in mm: 1.5 mm, then any `RUMI_STEP_SIZES` adds (comma-separated, by hand: 1 mm, the
/// size `rumi-mesh-inhouse`'s R6 test meshes the triplet at, makes the test about an hour on a loaded machine, so
/// the gate does not run it). 1.5 mm is the coarsest that meshes in-house: 2 mm does not (`invalid_mesh`, "2
/// interior faces are not locally Delaunay", measured 2026-12-07), 1.5 mm does (11,034 nodes, 42,830 tets), so the
/// size study refines by the ratio of the first two sizes (1.5 with `RUMI_STEP_SIZES=1`), not by a halving.
fn sizes_mm() -> Vec<f64> {
    let mut sizes = vec![1.5];
    if let Ok(more) = std::env::var("RUMI_STEP_SIZES") {
        sizes.extend(more.split(',').map(|s| {
            s.trim()
                .parse::<f64>()
                .expect("RUMI_STEP_SIZES: mm, comma-separated")
        }));
    }
    sizes
}
/// The order of the Richardson extrapolation of the Gmsh Tet4 value: 2, the order of a Tet4 field's nodal error
/// in a smooth solution (as `r17_mirror.rs`'s choice, made before the run). The same order scales the in-house
/// change under the refinement ratio `r` to the change under a halving: with error `C h^p`, a halving from `2 h`
/// changes the value by `C h^p (2^p - 1)`, a refinement from `r h` by `C h^p (r^p - 1)`.
const RICHARDSON_ORDER: i32 = 2;
/// R17's band: R9's, floored at the Gmsh run's own change (`tests/r9_band.rs`).
mod r9_band;

/// `(rim, z_bottom_apex, z_top_apex, R_bottom, a_bottom, R_top)` per lens, mm (`fixtures/step/triplet.py`,
/// `LENSES`). The bottom face of each lens is convex toward -z (centre above its apex), the top toward +z.
const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
    (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
    (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
    (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
];
/// The barrel's ends, mm (`triplet.py` `BARREL_Z`).
const BARREL_Z: [f64; 2] = [-1.914, 19.5];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The six optical faces by value: `opt:2k` the bottom of lens `k`, `opt:2k+1` its top, as `triplet.faces.json`
/// numbers them.
fn optical_faces() -> Value {
    let mut faces = Vec::new();
    for (k, (_, zb, zt, rb, _, rt)) in LENSES.into_iter().enumerate() {
        for (i, (centre, radius)) in [(zb + rb, rb), (zt - rt, rt)].into_iter().enumerate() {
            faces.push(json!({
                "tag": format!("opt:{}", 2 * k + i),
                "surface": {"kind": "sphere", "centre_mm": [0.0, 0.0, centre], "radius_mm": radius}
            }));
        }
    }
    Value::Array(faces)
}

/// Runs the chain on `mesh`: the barrel's ends held at 300 K and 310 K; then the triplet free to expand from
/// 300 K, its bottom end on rollers in z, two of that end's corners holding x, y and rotation. Returns the
/// thermal and the structural run's faces.
fn run_chain(mesh: &Value, runs: &Path) -> (Value, Value) {
    let thermal = json!({
        "mesh": mesh,
        "fixed": [
            {"axis": "z", "at_mm": BARREL_Z[0], "t_k": 300.0},
            {"axis": "z", "at_mm": BARREL_Z[1], "t_k": 310.0}
        ],
        "conductivity_w_per_m_k": {"barrel": 150.0, "lens1": 1.0, "lens2": 1.0, "lens3": 1.0}
    });
    let t = call("thermal_steady", &thermal.to_string(), runs)
        .unwrap_or_else(|e| panic!("thermal on {mesh}: {} {}", e.kind, e.detail));
    let glass = json!({"e_pa": 80e9, "nu": 0.2, "alpha_per_k": 7e-6});
    let structural = json!({
        "thermal_run_id": t.run_id,
        "t_ref_k": 300.0,
        "materials": {
            "barrel": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 23e-6},
            "lens1": glass, "lens2": glass, "lens3": glass
        },
        "rollers": [{"axis": "z", "at_mm": BARREL_Z[0], "fix": "z"}],
        "mounts": [
            {"at_mm": [14.5, 0.0, BARREL_Z[0]], "u_mm": [0.0, 0.0, null]},
            {"at_mm": [11.715, 0.0, BARREL_Z[0]], "u_mm": [null, 0.0, null]}
        ]
    });
    let s = call("structural_static", &structural.to_string(), runs)
        .unwrap_or_else(|e| panic!("structural on {mesh}: {} {}", e.kind, e.detail));
    let faces = |id: &str| read_json(&runs.join(id).join("export.json"))["faces"].take();
    (faces(&t.run_id), faces(&s.run_id))
}

/// The value at the apex of face `tag`: the constant of the least-squares fit `f = c0 + c2 r^2` over the face's
/// nodes, `f` the temperature (`T_K`) or `u_z`; and the node count.
fn apex(faces: &Value, tag: &str, field: &str) -> (f64, usize) {
    let face = &faces[tag];
    let xyz = face["xyz_mm"]
        .as_array()
        .unwrap_or_else(|| panic!("{tag} xyz_mm"));
    let values: Vec<f64> = face[field]
        .as_array()
        .unwrap_or_else(|| panic!("{tag} {field}"))
        .iter()
        .map(|v| {
            if field == "u_mm" {
                v[2].as_f64()
            } else {
                v.as_f64()
            }
            .expect("number")
        })
        .collect();
    let f = |v: &Value| v.as_f64().expect("number");
    let r2: Vec<f64> = xyz
        .iter()
        .map(|p| f(&p[0]).powi(2) + f(&p[1]).powi(2))
        .collect();
    let scale = r2.iter().copied().fold(0.0_f64, f64::max);
    let (mut n, mut s2, mut s4, mut b0, mut b2) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (r2, v) in r2.iter().zip(&values) {
        let r2 = r2 / scale;
        n += 1.0;
        s2 += r2;
        s4 += r2 * r2;
        b0 += v;
        b2 += v * r2;
    }
    ((b0 * s4 - b2 * s2) / (n * s4 - s2 * s2), values.len())
}

/// R9's band, measured 2026-12-07 (Gmsh 4.15.2; in-house and Gmsh Tet4 at 1.5 and 1 mm; band = twice the in-house
/// change scaled to a halving): within it, `T_K` on `opt:0` to `opt:3` (off 4.7e-4 to 1.3e-2 K, bands 6.0e-2 to
/// 9.1e-2 K) and `u_z` on `opt:2` to `opt:5` (off 9.1e-6 to 1.6e-4 mm, bands 3.9e-5 to 3.6e-4 mm); outside it, `u_z`
/// on `opt:0` (off 3.28e-5 mm, band 1.52e-5 mm, value -2.437e-4 mm) and `opt:1` (3.69e-5 against 2.78e-5 mm) and
/// `T_K` on `opt:4` (4.70e-2 against 2.80e-2 K) and `opt:5` (4.75e-2 against 1.40e-2 K). The Gmsh run moves more
/// between the two sizes than the in-house run (`u_z` on `opt:0` by 14 % against 1.3 %), so its extrapolation at
/// ratio 1.5 carries most of the distance; the in-house mesh holds its curved faces to `MESH_CHORD` at either size
/// (11-quirks.md), so its change under the size is small and its band narrow. A refinement by 2 is not available:
/// the in-house mesher refuses the triplet at 2 mm. The user then floored the band at the Gmsh run's own change
/// (roadmap R17, 2026-12-08), which is asserted whenever two sizes run. The refinement is by 1.5, not a halving,
/// so the Gmsh change is scaled to a halving as the in-house change is: by `(2^p - 1) / (r^p - 1)`. That scales the
/// Gmsh 1.5 to 1 mm change to a halving by 2.4 at p = 2 (3 / 1.25), and the unscaled change would leave `opt:5`'s
/// `T_K` outside (floor 4.07e-2 K against 4.75e-2 K off; scaled, 9.78e-2 K).
///
/// The band was measured with `RUMI_STEP_SIZES=1`; the default run (1.5 mm only) asserts the tags and prints no
/// band.
///
/// Given `triplet.step` copied without its face map, meshed in-house (Tet4) with `opt:0` to `opt:5` given by their
/// spheres, and the fixture itself meshed by Gmsh (Tet4) with the same tags from `triplet.faces.json`, each at 1.5 mm
/// (and at each `RUMI_STEP_SIZES` size); when each runs the barrel held at 300 K and 310 K at its ends through
/// `thermal_steady`, then `structural_static` free expansion from 300 K; then every export carries `opt:0` to
/// `opt:5` with a finite `T_K` (thermal) or `u_mm` (structural) at each of its nodes; and, given a second size, per
/// face the apex temperature and apex `u_z` of the in-house run at the finer size is within R17's band of Gmsh's
/// extrapolated value (each printed with the bands).
#[test]
fn the_tagged_triplet_runs_the_chain_inhouse_beside_gmsh() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("r17_step");
    let _ = std::fs::remove_dir_all(&runs);
    std::fs::create_dir_all(&runs).expect("runs");
    let fixture = repo().join("fixtures/step/triplet.step");
    let copy = runs.join("triplet.step");
    std::fs::copy(&fixture, &copy).expect("copy");
    let inhouse = |h: f64| json!({"step_path": copy, "size_mm": h, "order": "linear", "mesher": "inhouse", "faces": optical_faces()});
    let gmsh = |h: f64| json!({"step_path": fixture, "size_mm": h, "order": "linear"});
    let sizes = sizes_mm();
    let i: Vec<_> = sizes
        .iter()
        .map(|&h| run_chain(&inhouse(h), &runs))
        .collect();
    let g: Vec<_> = sizes.iter().map(|&h| run_chain(&gmsh(h), &runs)).collect();
    for (name, runs) in [("in-house", &i), ("Gmsh", &g)] {
        for (s, (thermal, structural)) in runs.iter().enumerate() {
            for tag in (0..6).map(|k| format!("opt:{k}")) {
                for (faces, field) in [(thermal, "T_K"), (structural, "u_mm")] {
                    let face = &faces[&tag];
                    let n = face["nodes"].as_array().map_or(0, Vec::len);
                    let values = face[field].as_array().map_or(&[][..], Vec::as_slice);
                    assert!(n > 0, "{name} {} mm: no {tag}", sizes[s]);
                    assert_eq!(values.len(), n, "{name} {} mm {tag}: {field}", sizes[s]);
                    let finite = |v: &Value| match v.as_array() {
                        Some(u) => u.iter().all(|c| c.as_f64().is_some_and(f64::is_finite)),
                        None => v.as_f64().is_some_and(f64::is_finite),
                    };
                    assert!(
                        values.iter().all(finite),
                        "{name} {} mm {tag}: a {field} that is not finite",
                        sizes[s]
                    );
                }
            }
        }
    }
    if sizes.len() < 2 {
        return;
    }
    let ratio = sizes[0] / sizes[1];
    let mut outside = Vec::new();
    for tag in (0..6).map(|k| format!("opt:{k}")) {
        for (field, unit, which) in [("T_K", "K", 0), ("u_mm", "mm", 1)] {
            let pick = |runs: &[(Value, Value)], s: usize| {
                let faces = if which == 0 { &runs[s].0 } else { &runs[s].1 };
                apex(faces, &tag, field)
            };
            let (ic, inc) = pick(&i, 0);
            let (ifine, inf) = pick(&i, 1);
            let (gc, gnc) = pick(&g, 0);
            let (gfine, gnf) = pick(&g, 1);
            let extrapolated = gfine + (gfine - gc) / (ratio.powi(RICHARDSON_ORDER) - 1.0);
            let to_halving =
                (2.0_f64.powi(RICHARDSON_ORDER) - 1.0) / (ratio.powi(RICHARDSON_ORDER) - 1.0);
            let change = (ifine - ic).abs() * to_halving;
            let gmsh_change = (gfine - gc).abs() * to_halving;
            let band = r9_band::band(change, gmsh_change);
            let off = (ifine - extrapolated).abs();
            println!(
                "{tag} {field}: in-house {ic:.9e} ({inc} nodes) {ifine:.9e} ({inf}) {unit}, change scaled to a halving {change:.3e}; \
                 Gmsh {gc:.9e} ({gnc}) {gfine:.9e} ({gnf}), extrapolated {extrapolated:.9e}, change scaled to a halving \
                 {gmsh_change:.3e}; off {off:.3e}, R9's band {:.3e}, R17's band {band:.3e}",
                r9_band::BAND_FACTOR * change
            );
            if off > band {
                outside.push(format!(
                    "{tag} {field}: in-house {ifine:e} {unit} is {off:e} {unit} from Gmsh's extrapolated {extrapolated:e} {unit}; R17's band is {band:e} {unit}"
                ));
            }
        }
    }
    println!("R17's band: {} of 12 scalars outside it", outside.len());
    assert!(outside.is_empty(), "{}", outside.join("\n"));
}
