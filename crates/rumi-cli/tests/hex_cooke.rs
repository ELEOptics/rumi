//! Plan #3571 (row AY), O1 to O3: the Cooke's Lens 1 and Lens 3 meshed as hexahedra and wedges read from the STEP,
//! sharing nodes with a Gmsh Tet10 barrel through a layer of pyramids, through the `mesh`, `thermal_steady` and
//! `structural_static` tools.
//!
//! oracle: property `rumi-validate`'s checkers and `rumi_brep::closest_point`; spec E2-04 (a run id is the hash of its
//! inputs)
//! oracle: fixture `Cooke Triplet Barrel Demo.mass.json` (OCCT's volumes)
//! oracle: metamorphic R9's band (roadmap R9, ADR-0086)
//! oracle: reference CalculiX 2.23 (`agent_docs/oracles/calculix.md`) on the same mesh, within `XCHECK_T` and
//! `XCHECK_U_REL`
//!
//! Load case (A2 to A5): the healed Cooke (`heal.json`: Lens 1, Lens 3, Barrel), the barrel 6061-T6 and the lenses
//! N-BK7; the barrel's bottom plane at 293.15 K and each lens's back face (`opt:1`, `opt:5`) at 313.15 K; every other
//! face insulated. The structural run takes that field on one z roller on the bottom plane and two point mounts.
//!
//! Pyramids are read from `mesh.vtk` as VTK type 14 cells, last in the cell order (plan #3571).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, IMPORT_COOKE, XCHECK_T, XCHECK_U_REL};
use rumi_mcp::call;
use rumi_mesh::VolumeMesh;
use rumi_validate::{BrepChecks, Validate, validate_cells};
use serde_json::{Value, json};

mod tolerances;
use tolerances::{BAND_FACTOR, RICHARDSON_ORDER};

const STEM: &str = "Cooke Triplet Barrel Demo";
/// The coarse size `H`, mm; the fine size is `H / 2`.
const H_MM: f64 = 1.0;
/// The barrel's bottom plane, mm: the STEP's vertices there (read 2026-12-30; the file is in m).
const Z_BOTTOM: f64 = -1.91390912242583;
/// The `x` of the barrel's two vertices on the bottom plane, mm, at `y = 0`: the point mounts.
const X_OUTER: f64 = -12.032729971328;
const X_INNER: f64 = -9.49839419535417;

/// Each lens: its name, its front and back optical faces, its rim radius in mm (the STEP's rim vertex; no radius of
/// the lens is smaller, since a spherical cap reaches no farther than its sphere) and its place in `mass.json`'s
/// `volumes`.
const LENSES: [(&str, [&str; 2], f64, usize); 2] = [
    ("Lens 1", ["opt:0", "opt:1"], 9.5, 0),
    ("Lens 3", ["opt:4", "opt:5"], 7.5, 1),
];
const OPT: [&str; 4] = ["opt:0", "opt:1", "opt:4", "opt:5"];
/// The lenses' back faces, which the load case holds at `HELD_T_K`.
const HELD: [&str; 2] = ["opt:1", "opt:5"];
const HELD_T_K: f64 = 313.15;

/// Spec E4-13's chord bound on a volume, dimensionless: at most `2 s A` summed over the curved faces, `s` the sagitta
/// `l² / (8 rho)` of a face's largest edge or diagonal `l`.
const CHORD_FACTOR: f64 = 2.0;

/// Each Hex8's and Wedge6's faces by local index, wound outward (ADR-0058's node order).
const HEX_FACES: [&[usize]; 6] = [
    &[0, 3, 2, 1],
    &[4, 5, 6, 7],
    &[0, 1, 5, 4],
    &[1, 2, 6, 5],
    &[2, 3, 7, 6],
    &[3, 0, 4, 7],
];
const WEDGE_FACES: [&[usize]; 5] = [
    &[0, 2, 1],
    &[3, 4, 5],
    &[0, 1, 4, 3],
    &[1, 2, 5, 4],
    &[2, 0, 3, 5],
];

/// N-BK7 by value, as `tests/hex_lenses.rs`'s `N_BK7`: `(E in Pa, nu, alpha in 1/K, k in W/(m K))`.
const N_BK7: (f64, f64, f64, f64) = (82e9, 0.206, 7.1e-6, 1.114);

/// The barrel's 6061-T6 from the cited record at the reference temperature.
fn barrel_6061() -> rumi_materials::Material {
    rumi_materials::lookup("6061-T6", rumi_core::Temperature::new(293.15))
        .expect("6061-T6 at 293.15 K")
}

fn fixture(extension: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{STEM}.{extension}"))
}

fn runs(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn read_text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&read_text(path)).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A `mesh` object on the Cooke at size `h`: a Gmsh Tet10 run, with the two lenses as hexahedra or kept as tets.
fn mesh_request(h: f64, hex: bool) -> Value {
    let mut mesh = json!({
        "step_path": fixture("step"),
        "size_mm": h, "mesher": "gmsh", "order": "quadratic",
    });
    if hex {
        mesh["hex_solids"] = (LENSES.iter())
            .map(|(name, ..)| json!({"kind": "step_solid", "name": name}))
            .collect();
    }
    mesh
}

/// The thermal request on `mesh`: the load case.
fn thermal_request(mesh: &Value) -> Value {
    json!({
        "mesh": mesh,
        "fixed": [{"axis": "z", "at_mm": Z_BOTTOM, "t_k": 293.15}],
        "fixed_faces": HELD.map(|face| json!({"face": face, "t_k": HELD_T_K})),
        "conductivity_w_per_m_k": {
            "Barrel": barrel_6061().k.value(),
            "Lens 1": N_BK7.3, "Lens 3": N_BK7.3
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
            "Barrel": {"e_pa": al.e.value(), "nu": al.nu.value(), "alpha_per_k": al.alpha.value()},
            "Lens 1": glass, "Lens 3": glass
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

/// The mesh of the mesh run `mesh_run_id`: a `hex-lenses` run when it has `ties.json`, else Gmsh's.
fn run_mesh(root: &Path, mesh_run_id: &str) -> VolumeMesh {
    let dir = root.join(mesh_run_id);
    if dir.join("ties.json").exists() {
        rumi_mcp::hex_lenses::read_run(&dir)
            .expect("the joined run")
            .0
    } else {
        rumi_mesh_gmsh::read_run(&dir).expect("the Gmsh run")
    }
}

/// The lines of the legacy VTK block `key`: as many as its header counts.
fn block<'a>(text: &'a str, key: &'static str) -> impl Iterator<Item = &'a str> {
    let mut lines = text.lines().skip_while(move |l| !l.starts_with(key));
    let header = lines.next().unwrap_or_else(|| panic!("mesh.vtk: no {key}"));
    let count: usize = header
        .split_whitespace()
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("mesh.vtk: {header}"));
    lines.take(count)
}

/// The pyramids of the run's `mesh.vtk`: its type 14 cells, base first and apex last.
fn pyramids(root: &Path, mesh_run_id: &str) -> Vec<[usize; 5]> {
    let text = read_text(&root.join(mesh_run_id).join("mesh.vtk"));
    block(&text, "CELLS ")
        .zip(block(&text, "CELL_TYPES "))
        .filter(|(_, kind)| kind.trim() == "14")
        .map(|(cell, _)| {
            let nodes: Vec<usize> = cell
                .split_whitespace()
                .skip(1)
                .map(|n| n.parse().expect("a node id"))
                .collect();
            nodes.try_into().expect("a pyramid has 5 nodes")
        })
        .collect()
}

fn xyz(mesh: &VolumeMesh, n: usize) -> [f64; 3] {
    let p = mesh.nodes[n];
    [p.x.value(), p.y.value(), p.z.value()]
}

/// The signed volume, mm3, of the tetrahedron from the origin to the triangle.
fn origin_tet(mesh: &VolumeMesh, [a, b, c]: [usize; 3]) -> f64 {
    let (a, b, c) = (xyz(mesh, a), xyz(mesh, b), xyz(mesh, c));
    (a[0] * (b[1] * c[2] - b[2] * c[1])
        + a[1] * (b[2] * c[0] - b[0] * c[2])
        + a[2] * (b[0] * c[1] - b[1] * c[0]))
        / 6.0
}

fn area(mesh: &VolumeMesh, [a, b, c]: [usize; 3]) -> f64 {
    let (a, b, c) = (xyz(mesh, a), xyz(mesh, b), xyz(mesh, c));
    let u: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
    let v: [f64; 3] = std::array::from_fn(|k| c[k] - a[k]);
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    n[0].hypot(n[1]).hypot(n[2]) / 2.0
}

/// A face's area, a quad's as two triangles.
fn face_area(mesh: &VolumeMesh, face: &[usize]) -> f64 {
    (1..face.len() - 1)
        .map(|k| area(mesh, [face[0], face[k], face[k + 1]]))
        .sum()
}

/// The volume an outward face adds to its cell's, mm3. A quad is bilinear: its share is the mean of its two splits.
fn face_volume(mesh: &VolumeMesh, face: &[usize]) -> f64 {
    match *face {
        [a, b, c] => origin_tet(mesh, [a, b, c]),
        [a, b, c, d] => {
            (origin_tet(mesh, [a, b, c])
                + origin_tet(mesh, [a, c, d])
                + origin_tet(mesh, [a, b, d])
                + origin_tet(mesh, [b, c, d]))
                / 2.0
        }
        _ => panic!("a face of {} nodes", face.len()),
    }
}

/// Spec E4-13's chord bound, mm3, for one curved face of the mesh made of `faces`, on a surface whose smallest radius
/// of curvature is `rho` mm.
fn chord_bound(mesh: &VolumeMesh, faces: &[Vec<usize>], rho: f64) -> f64 {
    let largest = faces
        .iter()
        .flat_map(|f| f.iter().flat_map(|&a| f.iter().map(move |&b| (a, b))))
        .map(|(a, b)| {
            let (a, b) = (xyz(mesh, a), xyz(mesh, b));
            (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
        })
        .fold(0.0, f64::max);
    let sagitta = largest * largest / (8.0 * rho);
    let total: f64 = faces.iter().map(|f| face_area(mesh, f)).sum();
    CHORD_FACTOR * sagitta * total
}

fn sorted(face: &[usize]) -> Vec<usize> {
    let mut face = face.to_vec();
    face.sort_unstable();
    face
}

/// The boundary triangles and quads of tag `tag`.
fn tag_faces(mesh: &VolumeMesh, tag: &str) -> Vec<Vec<usize>> {
    let tris = mesh.boundary.get(tag).into_iter().flatten();
    let quads = mesh.boundary_quads.get(tag).into_iter().flatten();
    tris.map(|f| f.to_vec())
        .chain(quads.map(|f| f.to_vec()))
        .collect()
}

/// Every node of the four optical faces lies on the STEP's own face, the one its `faces.json` point names, within
/// `COINCIDENT`; a rim node, whose closest point is on an edge of the face, within `IMPORT_COOKE` (CR #3604): it is
/// shared with the barrel, on the STEP's edge, which is off the face by the file's own gap.
fn assert_optical_nodes_on_the_step(mesh: &VolumeMesh) {
    let bytes = std::fs::read(fixture("step")).expect("the fixture");
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("the Cooke reads");
    let solids: Vec<(&rumi_brep::Brep, &str)> = (model.solids.iter())
        .map(|s| (&s.brep, s.product.as_str()))
        .collect();
    let map = read_json(&fixture("faces.json"));
    let queries: Vec<rumi_mesh_inhouse::faces::FaceQuery> = (map.as_object().expect("a map"))
        .iter()
        .map(|(tag, at)| {
            let c = |k: usize| rumi_core::Length::new(at[k].as_f64().expect("a number"));
            rumi_mesh_inhouse::faces::FaceQuery {
                tag: tag.clone(),
                surface: None,
                at: Some(rumi_core::units::Point3 {
                    x: c(0),
                    y: c(1),
                    z: c(2),
                }),
                solid: None,
            }
        })
        .collect();
    let matched = rumi_mesh_inhouse::faces::match_faces(&solids, &queries).expect("the face map");
    assert_eq!(matched.len(), OPT.len());
    for face in matched {
        let nodes = mesh.face_nodes(&face.tag, false);
        assert!(!nodes.is_empty(), "{} has no nodes", face.tag);
        for n in nodes {
            let near =
                rumi_brep::query::closest_point(solids[face.solid].0, face.face, mesh.nodes[n])
                    .expect("closest point");
            let tol = if near.on_edge.is_some() {
                IMPORT_COOKE
            } else {
                COINCIDENT
            };
            let (off, tol) = (near.distance.value(), tol.length().value());
            assert!(
                off <= tol,
                "{}: node {n} is {off} mm off the STEP",
                face.tag
            );
        }
    }
}

/// Given the Cooke STEP with its two sidecar files and `hex_solids` naming `Lens 1` and `Lens 3` with no dimensions;
/// when `mesh` runs twice; then both lenses are Hex8 and Wedge6, `Barrel` is Tet10 and Pyramid5 with one pyramid per
/// rim quad, `ties` is empty, `rumi_validate`'s six checks and `validate_cells` pass on the whole mesh as one, `faces`
/// lists the four optical faces, every hex and wedge node on an optical face lies on the STEP's own surface within
/// `COINCIDENT`, a rim node (closest point on an edge of the cap) within `IMPORT_COOKE`, each lens's volume is OCCT's within spec E4-13's chord bound, and the second call returns the same
/// run id with `hit` true.
/// oracle: property `rumi-validate`'s checkers and `rumi_brep::closest_point`; fixture
/// `Cooke Triplet Barrel Demo.mass.json` (OCCT's volumes); spec E2-04
#[test]
#[ignore = "#3588: hex_solids does not take a STEP solid by name yet"]
fn the_joined_cooke_passes_the_checkers_and_reproduces() {
    let root = runs("hex_cooke_mesh");
    let request = mesh_request(H_MM, true);
    let first = run_ok("mesh", &request, &root);
    assert_eq!(
        first.result["regions"],
        json!(["Barrel", "Lens 1", "Lens 3"])
    );
    assert_eq!(first.result["ties"], json!([]));
    let faces = first.result["faces"].as_array().expect("faces");
    for tag in OPT {
        assert!(faces.contains(&json!(tag)), "{tag}");
    }

    let mesh = run_mesh(&root, &first.run_id);
    let pyramids = pyramids(&root, &first.run_id);
    assert!(!pyramids.is_empty());
    assert_eq!(first.result["pyramids"], json!(pyramids.len()));
    let cells = mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len() + pyramids.len();
    assert_eq!(mesh.regions.len(), cells);
    let (tets, rest) = mesh.regions.split_at(mesh.tets.len());
    let (lens_cells, tail) = rest.split_at(mesh.hexes.len() + mesh.wedges.len());
    assert!(!tets.is_empty() && tets.iter().chain(tail).all(|r| r == "Barrel"));
    assert_eq!(mesh.tet_mids.len(), mesh.tets.len());

    let report = Validate::validate(&mesh);
    assert!(report.is_pass(), "{report}");
    let report = validate_cells(&mesh);
    assert!(report.is_pass(), "{report}");
    assert_optical_nodes_on_the_step(&mesh);

    let tagged: BTreeSet<Vec<usize>> = (mesh.face_tags().into_iter())
        .flat_map(|tag| tag_faces(&mesh, tag))
        .map(|f| sorted(&f))
        .collect();
    let volumes = read_json(&fixture("mass.json"));
    let mut rim_quads = BTreeSet::new();
    for (name, tags, rim_radius, volume) in LENSES {
        let in_lens = |c: usize| lens_cells[c] == name;
        let hexes: Vec<&[usize; 8]> = (mesh.hexes.iter().enumerate())
            .filter(|(c, _)| in_lens(*c))
            .map(|(_, h)| h)
            .collect();
        let wedges: Vec<&[usize; 6]> = (mesh.wedges.iter().enumerate())
            .filter(|(c, _)| in_lens(mesh.hexes.len() + *c))
            .map(|(_, w)| w)
            .collect();
        assert!(!hexes.is_empty() && !wedges.is_empty(), "{name}");
        let cell_faces: Vec<Vec<usize>> = (hexes.iter())
            .flat_map(|h| HEX_FACES.map(|f| f.iter().map(|&k| h[k]).collect()))
            .chain(
                wedges
                    .iter()
                    .flat_map(|w| WEDGE_FACES.map(|f| f.iter().map(|&k| w[k]).collect())),
            )
            .collect();

        // The lens's skin is its faces in one lens cell: its two caps, and the rim the pyramids stand on.
        let mut uses: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
        for face in &cell_faces {
            *uses.entry(sorted(face)).or_default() += 1;
        }
        let rim: Vec<Vec<usize>> = (cell_faces.iter())
            .filter(|f| uses[&sorted(f)] == 1 && !tagged.contains(&sorted(f)))
            .cloned()
            .collect();
        assert!(
            !rim.is_empty() && rim.iter().all(|f| f.len() == 4),
            "{name}"
        );
        rim_quads.extend(rim.iter().map(|f| sorted(f)));

        let mut bound = chord_bound(&mesh, &rim, rim_radius);
        for tag in tags {
            let cap = tag_faces(&mesh, tag);
            assert!(
                cap.iter().all(|f| uses.get(&sorted(f)) == Some(&1)),
                "{tag} is not a face of {name}"
            );
            bound += chord_bound(&mesh, &cap, rim_radius);
        }
        let got: f64 = cell_faces.iter().map(|f| face_volume(&mesh, f)).sum();
        let want = volumes["volumes"][volume]["volume"]
            .as_f64()
            .expect("volume");
        println!("{name}: volume {got} mm3, OCCT {want} mm3, bound {bound} mm3");
        assert!((got - want).abs() <= bound, "{name}: {got} against {want}");
    }
    let bases: BTreeSet<Vec<usize>> = pyramids.iter().map(|p| sorted(&p[..4])).collect();
    assert_eq!(pyramids.len(), rim_quads.len());
    assert_eq!(bases, rim_quads);

    let second = run_ok("mesh", &request, &root);
    assert_eq!(second.run_id, first.run_id);
    assert_eq!(second.result["hit"], json!(true));
}

/// The area each node of face `tag` carries in the run `mesh_run_id`: each corner triangle's and quad's area shared
/// equally among its corners, by node id.
fn node_areas(root: &Path, mesh_run_id: &str, tag: &str) -> BTreeMap<usize, f64> {
    let mesh = run_mesh(root, mesh_run_id);
    let mut areas = BTreeMap::new();
    for face in tag_faces(&mesh, tag) {
        let share = face_area(&mesh, &face) / face.len() as f64;
        for n in face {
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

/// Runs the load case at `H` and `H / 2`, with `hex_solids` and without, and asserts that on every `opt:` face the
/// joined run's mean of `field` at `H / 2` is within ADR-0086's band of the all-tet value extrapolated (Richardson,
/// order 2): at most `BAND_FACTOR` times the larger of the two runs' own changes under one halving. A temperature on a
/// face the load case holds does not change with the size, so there the mean is `HELD_T_K` within `XCHECK_T` instead
/// (CR #3614).
fn assert_within_r9s_band(root: &Path, field: &str) {
    // Each case's mesh and result run ids, at `H` and `H / 2`.
    let [joined_runs, tet_runs] = [true, false].map(|hex| {
        [H_MM, H_MM / 2.0].map(|h| {
            let mesh = mesh_request(h, hex);
            let m = run_ok("mesh", &mesh, root);
            let mut out = run_ok("thermal_steady", &thermal_request(&mesh), root);
            if field == "u_mm" {
                out = run_ok("structural_static", &structural_request(&out.run_id), root);
            }
            (m.run_id, out.run_id)
        })
    });
    for tag in OPT {
        let mean = |(m, r): &(String, String)| face_mean(root, m, r, tag, field);
        let joined = joined_runs.each_ref().map(mean);
        if field == "T_K" && HELD.contains(&tag) {
            let off = (joined[1] - HELD_T_K).abs();
            println!("{tag} {field}: joined {joined:?}, off the held {off}");
            assert!(off <= XCHECK_T.kelvin().value(), "{tag} {field}: off {off}");
            continue;
        }
        let tet = tet_runs.each_ref().map(mean);
        let extrapolated = tet[1] + (tet[1] - tet[0]) / (2.0_f64.powi(RICHARDSON_ORDER) - 1.0);
        let band = BAND_FACTOR * (joined[1] - joined[0]).abs().max((tet[1] - tet[0]).abs());
        let off = (joined[1] - extrapolated).abs();
        println!("{tag} {field}: joined {joined:?}, all-tet {tet:?}, off {off}, band {band}");
        assert!(off <= band, "{tag} {field}: off {off}, band {band}");
    }
}

/// Given the load case at `H` and `H / 2`, with `hex_solids` and without; when `thermal_steady` runs on each; then on
/// `opt:0` and `opt:4` the joined run's mean temperature at `H / 2` is within R9's band of the all-tet value
/// extrapolated, and on `opt:1` and `opt:5`, which the load case holds, it is 313.15 K within `XCHECK_T` (CR #3614).
/// oracle: metamorphic R9's band (roadmap R9, ADR-0086)
#[test]
#[ignore = "#3588: hex_solids does not take a STEP solid by name yet"]
fn thermal_is_within_r9s_band_of_the_all_tet_run() {
    assert_within_r9s_band(&runs("hex_cooke_thermal"), "T_K");
}

/// `v` as it reads back from a run's JSON: `serde_json` can parse a written number one bit off, so a solve's value is
/// equal to a tool's only after the same round trip.
fn as_written(v: f64) -> f64 {
    serde_json::from_str(&json!(v).to_string()).expect("number")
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

/// Given the joined mesh at `H` and the load case's held nodes; when `rumi_fem` solves it with CalculiX's integration
/// rules (CR #3448) and no equation, and `rumi_ccx` solves its corner mesh (ADR-0024); then every `opt:` face corner
/// node's temperature matches within `XCHECK_T`. And with rumi's own rules the same direct solve is the
/// `thermal_steady` tool's `nodal.json`, node for node, so the tool's result is the one compared.
/// oracle: reference CalculiX 2.23
#[test]
#[ignore = "#3588: hex_solids does not take a STEP solid by name yet"]
fn thermal_matches_calculix_on_the_same_mesh() {
    let root = runs("hex_cooke_thermal_ccx");
    let mesh = mesh_request(H_MM, true);
    let mesh_out = run_ok("mesh", &mesh, &root);
    let thermal = run_ok("thermal_steady", &thermal_request(&mesh), &root);
    let solved = run_mesh(&root, &mesh_out.run_id);

    let plane = rumi_thermal::FacePlane {
        axis: rumi_thermal::Axis::Z,
        at: rumi_core::Length::new(Z_BOTTOM),
    };
    let mut held =
        rumi_thermal::fixed_nodes(&solved, &[(plane, rumi_core::Temperature::new(293.15))])
            .expect("the barrel's bottom plane");
    for tag in HELD {
        for n in solved.face_nodes(tag, false) {
            held.insert(n, rumi_core::Temperature::new(HELD_T_K));
        }
    }
    let k: BTreeMap<String, rumi_core::Conductivity> = [
        ("Barrel", barrel_6061().k.value()),
        ("Lens 1", N_BK7.3),
        ("Lens 3", N_BK7.3),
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
            &[],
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
    let ccx = rumi_ccx::run_thermal_held(&corner_mesh, &held, &k, &[], &root)
        .expect("CalculiX thermal on the joined mesh");
    let ours = direct(rumi_fem::Integration::Calculix);
    let tol = XCHECK_T.kelvin().value();
    for tag in OPT {
        let nodes = corner_mesh.face_nodes(tag, false);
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

/// Given the load case at `H` and `H / 2`, with `hex_solids` and without; when `structural_static` runs from each
/// thermal run; then on every `opt:` face the joined run's mean `u_z` at `H / 2` is within R9's band of the all-tet
/// value extrapolated.
/// oracle: metamorphic R9's band (roadmap R9, ADR-0086)
#[test]
#[ignore = "#3592: structural_static does not take a mesh with pyramids yet"]
fn structure_is_within_r9s_band_of_the_all_tet_run() {
    assert_within_r9s_band(&runs("hex_cooke_structural"), "u_mm");
}

/// A row `u_mid = (u_a + u_b) / 2`, per component, for each tet mid-edge node on an edge a hex, wedge or pyramid of
/// the mesh shares.
fn shared_edge_rows(mesh: &VolumeMesh, pyramids: &[[usize; 5]]) -> Vec<rumi_fem::Constraint> {
    const HEX: [(usize, usize); 12] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    const WEDGE: [(usize, usize); 9] = [
        (0, 1),
        (1, 2),
        (2, 0),
        (3, 4),
        (4, 5),
        (5, 3),
        (0, 3),
        (1, 4),
        (2, 5),
    ];
    const PYRAMID: [(usize, usize); 8] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (0, 4),
        (1, 4),
        (2, 4),
        (3, 4),
    ];
    // VTK_QUADRATIC_TETRA's mid-edge node order.
    const TET: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];
    fn edges<'a>(
        cell: &'a [usize],
        local: &'a [(usize, usize)],
    ) -> impl Iterator<Item = [usize; 2]> + 'a {
        local.iter().map(|&(a, b)| {
            let (a, b) = (cell[a], cell[b]);
            [a.min(b), a.max(b)]
        })
    }
    let linear: BTreeSet<[usize; 2]> = (mesh.hexes.iter().flat_map(|c| edges(c, &HEX)))
        .chain(mesh.wedges.iter().flat_map(|c| edges(c, &WEDGE)))
        .chain(pyramids.iter().flat_map(|c| edges(c, &PYRAMID)))
        .collect();
    let shared: BTreeMap<usize, [usize; 2]> = (mesh.tets.iter().zip(&mesh.tet_mids))
        .flat_map(|(tet, mids)| mids.iter().copied().zip(edges(tet, &TET)))
        .filter(|(_, edge)| linear.contains(edge))
        .collect();
    shared
        .into_iter()
        .flat_map(|(mid, [a, b])| {
            (0..3).map(move |c| rumi_fem::Constraint {
                slave: (mid, c),
                terms: vec![((a, c), 0.5), ((b, c), 0.5)],
                gap: None,
                b: 0.0,
            })
        })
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
        materials: [("Barrel", barrel), ("Lens 1", glass), ("Lens 3", glass)]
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

/// Given the joined mesh at `H`, the `*EQUATION` rows of its shared edges and its thermal run; when `rumi_fem` solves
/// it with CalculiX's integration rules and `rumi_ccx` solves it with the same rows; then on every `opt:` face the two
/// displacements' relative L2 difference is within `XCHECK_U_REL`. And with rumi's own rules the same direct solve is
/// the `structural_static` tool's `nodal.json`, node for node, so the tool's result is the one compared.
/// oracle: reference CalculiX 2.23 `C3D10`, `C3D8` and `C3D6`
#[test]
#[ignore = "#3592: structural_static does not take a mesh with pyramids yet"]
fn structure_matches_calculix_on_the_same_mesh() {
    let root = runs("hex_cooke_structural_ccx");
    let mesh = mesh_request(H_MM, true);
    let mesh_out = run_ok("mesh", &mesh, &root);
    let thermal = run_ok("thermal_steady", &thermal_request(&mesh), &root);
    let structural = run_ok(
        "structural_static",
        &structural_request(&thermal.run_id),
        &root,
    );
    let solved = run_mesh(&root, &mesh_out.run_id);
    let rows = shared_edge_rows(&solved, &pyramids(&root, &mesh_out.run_id));
    assert!(!rows.is_empty());
    let temperature = tool_temperatures(&root, &thermal.run_id);
    let case = static_case();

    let material = rumi_mesh::per_region(&solved, &case.materials, "material").expect("material");
    let body = vec![case.body_force; solved.nodes.len()];
    let loads = rumi_fem::Loads {
        temperature: &temperature,
        t_ref: case.t_ref,
        body_force: &body,
    };
    let fixed =
        rumi_structural::constraints(&solved, &case.rollers, &case.mounts).expect("supports");
    let direct = |integration| {
        let mut options = rumi_fem::ElasticOptions::default();
        options.integration = integration;
        rumi_fem::solve_elastic_constrained(
            &solved,
            &material,
            &loads,
            &rumi_fem::ExtraLoads::default(),
            &[],
            &fixed,
            &rows,
            &[],
            &options,
        )
        .expect("rumi's direct solve")
        .u
    };

    let nodal = read_json(&root.join(&structural.run_id).join("nodal.json"));
    let own = direct(rumi_fem::Integration::Rumi);
    assert_eq!(nodal.as_array().expect("nodal").len(), own.len());
    for (n, u) in own.iter().enumerate() {
        let tool: [f64; 3] = std::array::from_fn(|i| nodal[n]["u_mm"][i].as_f64().expect("u_mm"));
        assert_eq!(tool, u.map(|c| as_written(c.value())), "node {n}");
    }

    let ours = direct(rumi_fem::Integration::Calculix);
    let theirs = rumi_ccx::run_static_tied(&solved, &case, &temperature, &rows, &[], &root)
        .expect("CalculiX static on the joined mesh")
        .u;
    let norm = |v: [f64; 3]| v[0].hypot(v[1]).hypot(v[2]);
    let tol = XCHECK_U_REL.ratio().value();
    for tag in OPT {
        let nodes = solved.face_nodes(tag, true);
        assert!(!nodes.is_empty(), "{tag} has no nodes");
        let (mut apart, mut size) = (0.0, 0.0);
        for n in nodes {
            let difference: [f64; 3] =
                std::array::from_fn(|i| ours[n][i].value() - theirs[n][i].value());
            apart += norm(difference).powi(2);
            size += norm(theirs[n].map(|c| c.value())).powi(2);
        }
        let rel = (apart / size).sqrt();
        println!("{tag}: relative L2 difference {rel:e}");
        assert!(rel <= tol, "{tag}: relative L2 {rel:e} against {tol:e}");
    }
}
