//! Spec E4-18 and E8-01's `parts` field with several parts: the triplet built from parameters (`triplet.py`'s barrel
//! and three lenses as capped discs) meshes in-house as one bonded Tet4 mesh through the `mesh` tool, and a thermal
//! run on it gives a temperature at every node of every `opt:` face.
//! oracle: property `rumi-validate` checkers (`open_mesh`) and R6's 15 degrees; spec E4-18 (regions and tags)
//! oracle: property a steady temperature is finite on every face (the chain runs end to end)

use std::collections::BTreeSet;
use std::path::PathBuf;

use rumi_mcp::call;
use rumi_validate::Validate;

mod tolerances;
use tolerances::ON_SURFACE_MM;

/// R6's bar: the smallest dihedral of every tet, in degrees, must be above this (as `rumi-mesh-inhouse`'s r6.rs).
const R6_MIN_DIHEDRAL_DEG: f64 = 15.0;

fn runs(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// `fixtures/step/triplet.py`'s `LENSES`: rim radius, `z` of the front and back vertices, the front's radius of
/// curvature and cap radius, the back's radius of curvature, in mm.
const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
    (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
    (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
    (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
];

fn sag(r: f64, a: f64) -> f64 {
    r - (r * r - a * a).sqrt()
}

/// The triplet's `parts`: the barrel (`triplet.py`'s `BARREL_Z` -1.914 to 19.5 mm, outer 14.5, `CEIL1` 6,
/// `CEIL2` 12.5, `CLEARANCE` 0.5: per lens a hole of radius (cap radius + rim) / 2 up to its seat plane, then a bore
/// of the rim plus the clearance up to the next ceiling) and lens `k` as a capped disc `lens<k + 1>` seated on its
/// shoulder, its caps `opt:<2 k>` and `opt:<2 k + 1>`.
fn triplet() -> serde_json::Value {
    let (z0, z1, ceil1, ceil2, clearance) = (-1.914, 19.5, 6.0, 12.5, 0.5);
    let seat = |k: usize| LENSES[k].1 + sag(LENSES[k].3, LENSES[k].4);
    let hole = |k: usize| (LENSES[k].4 + LENSES[k].0) / 2.0;
    let bore = |k: usize| LENSES[k].0 + clearance;
    let steps = [
        (hole(0), z0, seat(0)),
        (bore(0), seat(0), ceil1),
        (hole(1), ceil1, seat(1)),
        (bore(1), seat(1), ceil2),
        (hole(2), ceil2, seat(2)),
        (bore(2), seat(2), z1),
    ];
    let mut parts = vec![serde_json::json!({
        "kind": "barrel", "name": "barrel", "frame": {"origin_mm": [0.0, 0.0, z0]},
        "outer_radius_mm": 14.5,
        "bore": steps.iter().map(|&(r, a, b)| serde_json::json!({"radius_mm": r, "length_mm": b - a}))
            .collect::<Vec<_>>(),
    })];
    for (k, &(rim, zb, zt, rb, ab, rt)) in LENSES.iter().enumerate() {
        parts.push(serde_json::json!({
            "kind": "capped_disc", "name": format!("lens{}", k + 1),
            "frame": {"origin_mm": [0.0, 0.0, zb]},
            "radius_mm": rim, "thickness_mm": zt - zb,
            "front": {"curvature_radius_mm": rb, "cap_radius_mm": ab},
            "back": {"curvature_radius_mm": -rt},
            "front_tag": format!("opt:{}", 2 * k), "back_tag": format!("opt:{}", 2 * k + 1),
        }));
    }
    serde_json::Value::Array(parts)
}

/// Given the triplet from parameters as a `mesh` request (`parts`, 1 mm, `mesher: inhouse`); when `call` meshes it
/// and a `thermal_steady` request on the same mesh holds the barrel's outer face at 293 K and puts 0.5 W into
/// `opt:0`; then the mesh run opens (every checker passes), its smallest dihedral is above R6's 15 degrees, its
/// regions are the four names and its faces include `opt:0` to `opt:5` and no wholly bonded face; the thermal run's
/// upstream is the mesh run and every node of every `opt:` face has a finite temperature.
/// oracle: property `rumi-validate` checkers and R6's 15 degrees; spec E4-18 (regions and tags); property finite
#[test]
fn the_triplet_from_parameters_meshes_and_runs_thermal() {
    let root = runs("the_triplet_from_parameters_meshes_and_runs_thermal");
    let mesh = serde_json::json!({"parts": triplet(), "size_mm": 1.0, "order": "linear", "mesher": "inhouse"});
    let out = call("mesh", &mesh.to_string(), &root).expect("mesh call");
    assert_eq!(
        out.result["regions"],
        serde_json::json!(["barrel", "lens1", "lens2", "lens3"])
    );
    let faces: BTreeSet<String> = out.result["faces"]
        .as_array()
        .expect("faces")
        .iter()
        .map(|f| f.as_str().expect("a tag").to_string())
        .collect();
    let opt: Vec<String> = (0..6).map(|k| format!("opt:{k}")).collect();
    for tag in &opt {
        assert!(faces.contains(tag), "{tag} missing from {faces:?}");
    }
    // Every face is exposed somewhere: a lens's seat and the barrel's three lens seats only in part.
    assert_eq!(faces.len(), 3 + 6 + 5 + 3 * 4, "{faces:?}");
    let m = rumi_mesh_inhouse::open_mesh(&root.join(&out.run_id)).expect("the run opens");
    let min = m
        .validate()
        .min_dihedral()
        .expect("a dihedral range")
        .radians()
        .to_degrees();
    assert!(min > R6_MIN_DIHEDRAL_DEG, "minimum dihedral {min} degrees");

    let request = serde_json::json!({
        "mesh": mesh,
        "fixed": [],
        "fixed_faces": [{"face": "barrel:outer", "t_k": 293.0}],
        "power": [{"face": "opt:0", "p_w": 0.5}],
        "conductivity_w_per_m_k": {"barrel": 167.0, "lens1": 1.1, "lens2": 1.1, "lens3": 1.1}
    });
    let thermal = call("thermal_steady", &request.to_string(), &root).expect("thermal call");
    let dir = root.join(&thermal.run_id);
    let read = |name: &str| -> serde_json::Value {
        let path = dir.join(name);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    assert_eq!(
        read("manifest.json")["upstream"],
        serde_json::json!([out.run_id])
    );
    let nodal = read("nodal.json");
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert_eq!(nodes.len(), m.nodes.len());
    let t = |n: usize| {
        assert_eq!(nodes[n]["id"].as_u64(), Some(n as u64));
        nodes[n]["T_K"].as_f64().expect("T_K is a number")
    };
    for tag in &opt {
        let ids: BTreeSet<usize> = m.boundary[tag].iter().flatten().copied().collect();
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for &n in &ids {
            let v = t(n);
            assert!(v.is_finite(), "{tag}: node {n} has T {v}");
            (lo, hi) = (lo.min(v), hi.max(v));
        }
        println!(
            "triplet 1 mm thermal: {tag} {} nodes, {lo:.4} to {hi:.4} K",
            ids.len()
        );
    }
    println!(
        "triplet from parameters 1 mm through `mesh`: {} nodes, {} tets, minimum dihedral {min:.2} degrees, {} faces",
        m.nodes.len(),
        m.tets.len(),
        faces.len()
    );
}

/// Given the triplet from parameters as a `mesh` request (`parts`, 1 mm, `mesher: inhouse`, `order: quadratic`); when
/// `call` meshes it; then a Tet10 run of the four regions that passes every mesh check (the Jacobian check of
/// `promote` passed first), with ten nodes a tet, its corner tets above R6's 15 degrees, and every mid-edge node of
/// a boundary triangle on the closed form of its face within `ON_SURFACE_MM`: each lens's caps on their spheres,
/// its rim on its cylinder and its seat on its plane, the barrel's outside and bores on their cylinders and its
/// ends and seats on their planes. A Tet10 of more than one part is offered through `mesh` (ADR-0070).
/// oracle: closed forms `|x - c| = R` of a sphere, `x^2 + y^2 = r^2` of a cylinder about `z`, `z = c` of a plane;
/// property `rumi-validate` checkers and R6's 15 degrees; spec E4-18 (regions and tags)
#[test]
fn the_triplet_from_parameters_meshes_as_tet10() {
    let root = runs("the_triplet_from_parameters_meshes_as_tet10");
    let mesh = serde_json::json!({
        "parts": triplet(), "size_mm": 1.0, "mesher": "inhouse", "order": "quadratic"
    });
    let out = call("mesh", &mesh.to_string(), &root).expect("mesh call");
    assert_eq!(
        out.result["regions"],
        serde_json::json!(["barrel", "lens1", "lens2", "lens3"])
    );
    let m = rumi_mesh_inhouse::open_mesh(&root.join(&out.run_id)).expect("the run opens");
    assert!(!m.tets.is_empty());
    assert_eq!(m.tet_mids.len(), m.tets.len(), "one mid-edge set per tet");
    assert!(
        !m.boundary_mids.is_empty(),
        "Tri6 mid-edge nodes on the boundary"
    );
    let report = m.validate();
    assert!(
        report.is_pass()
            && rumi_validate::Check::ALL
                .iter()
                .all(|c| report.ran().contains(c)),
        "{report}"
    );
    let min = report
        .min_dihedral()
        .expect("a dihedral range")
        .radians()
        .to_degrees();
    assert!(min > R6_MIN_DIHEDRAL_DEG, "minimum dihedral {min} degrees");

    // Each boundary face's closed form, as `triplet` builds it: a distance from the surface, in mm, of a point.
    type Off = Box<dyn Fn([f64; 3]) -> f64>;
    let sphere = |cz: f64, r: f64| -> Off {
        Box::new(move |x: [f64; 3]| {
            ((x[0] * x[0] + x[1] * x[1] + (x[2] - cz).powi(2)).sqrt() - r).abs()
        })
    };
    let cylinder = |r: f64| -> Off { Box::new(move |x: [f64; 3]| (x[0].hypot(x[1]) - r).abs()) };
    let plane = |z: f64| -> Off { Box::new(move |x: [f64; 3]| (x[2] - z).abs()) };
    let (z0, z1, ceil1, ceil2, clearance) = (-1.914, 19.5, 6.0, 12.5, 0.5);
    let seat = |k: usize| LENSES[k].1 + sag(LENSES[k].3, LENSES[k].4);
    let hole = |k: usize| (LENSES[k].4 + LENSES[k].0) / 2.0;
    let bore = |k: usize| LENSES[k].0 + clearance;
    let steps = [
        (hole(0), seat(0)),
        (bore(0), ceil1),
        (hole(1), seat(1)),
        (bore(1), ceil2),
        (hole(2), seat(2)),
        (bore(2), z1),
    ];
    let mut faces: Vec<(String, Off)> = vec![
        ("barrel:outer".into(), cylinder(14.5)),
        ("barrel:end0".into(), plane(z0)),
        ("barrel:end1".into(), plane(z1)),
    ];
    for (k, &(r, top)) in steps.iter().enumerate() {
        faces.push((format!("barrel:bore{k}"), cylinder(r)));
        if k + 1 < steps.len() {
            faces.push((format!("barrel:seat{k}"), plane(top)));
        }
    }
    for (k, &(rim, zb, zt, rb, ab, rt)) in LENSES.iter().enumerate() {
        faces.push((format!("opt:{}", 2 * k), sphere(zb + rb, rb)));
        faces.push((format!("opt:{}", 2 * k + 1), sphere(zt - rt, rt)));
        faces.push((format!("lens{}:rim", k + 1), cylinder(rim)));
        faces.push((format!("lens{}:seat0", k + 1), plane(zb + sag(rb, ab))));
    }
    let xyz = |n: usize| {
        [
            m.nodes[n].x.value(),
            m.nodes[n].y.value(),
            m.nodes[n].z.value(),
        ]
    };
    let mut worst = 0.0_f64;
    let mut checked = 0;
    for (tag, mids) in &m.boundary_mids {
        let (_, off) = faces
            .iter()
            .find(|(t, _)| t == tag)
            .unwrap_or_else(|| panic!("no closed form for boundary face {tag}"));
        for &id in mids.iter().flatten() {
            let d = off(xyz(id));
            worst = worst.max(d);
            checked += 1;
            assert!(
                d <= ON_SURFACE_MM,
                "{tag}: mid-edge node {id} is {d} mm off"
            );
        }
    }
    println!(
        "triplet from parameters Tet10 1 mm through `mesh`: {} nodes, {} tets, minimum corner dihedral {min:.2} \
         degrees, {} boundary faces, worst of {checked} boundary mid-edge nodes {worst:e} mm off its face",
        m.nodes.len(),
        m.tets.len(),
        m.boundary_mids.len()
    );
}
