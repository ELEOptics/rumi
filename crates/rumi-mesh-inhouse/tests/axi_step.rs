//! Plan #3571 (#3584): `mesh_step_lens` reads a lens solid of the Cooke's STEP and meshes it as Hex8 with Wedge6 on
//! the axis, its caps on the STEP's own surfaces.
//!
//! oracle: property `rumi_brep::closest_point` for the cap nodes and `rumi-validate`'s cell checks
//! oracle: fixture `Cooke Triplet Barrel Demo.mass.json` (OCCT's volumes), within spec E4-13's chord bound
//! oracle: closed-form plan #3571's `4 ceil(2 pi a / (4 h))` sectors and `ceil(2 e / h)` rows, `a` the fixture's rim
//! radius (9.5 and 7.5 mm) and `e` its rim height (1 mm)

mod tolerances;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use rumi_brep::Brep;
use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_core::units::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::axi::Error;
use rumi_mesh_inhouse::axi_step::mesh_step_lens;
use rumi_mesh_inhouse::faces::{FaceQuery, match_faces};
use rumi_step::StepModel;
use rumi_validate::{BrepChecks, validate_cells};
use serde_json::Value;
use tolerances::axi::CHORD_FACTOR;

const STEM: &str = "Cooke Triplet Barrel Demo";

fn fixture(extension: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{STEM}.{extension}"))
}

fn json(extension: &str) -> Value {
    serde_json::from_slice(&std::fs::read(fixture(extension)).expect("the fixture")).expect("JSON")
}

fn cooke() -> StepModel {
    let bytes = std::fs::read(fixture("step")).expect("the fixture");
    rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("the Cooke reads")
}

fn solid<'a>(model: &'a StepModel, name: &str) -> &'a Brep {
    &(model.solids.iter())
        .find(|s| s.product == name)
        .unwrap_or_else(|| panic!("no solid {name}"))
        .brep
}

/// `faces.json`'s points.
fn points() -> Vec<(String, Point3)> {
    (json("faces.json").as_object().expect("a map"))
        .iter()
        .map(|(tag, at)| {
            let c = |k: usize| Length::new(at[k].as_f64().expect("a number"));
            (
                tag.clone(),
                Point3 {
                    x: c(0),
                    y: c(1),
                    z: c(2),
                },
            )
        })
        .collect()
}

fn xyz(mesh: &VolumeMesh, n: usize) -> [f64; 3] {
    let p = mesh.nodes[n];
    [p.x.value(), p.y.value(), p.z.value()]
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

/// The volume of the origin's tetrahedron on the triangle, and the triangle's area.
fn triangle(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> (f64, f64) {
    let cross = |u: [f64; 3], v: [f64; 3]| {
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    let bc = cross(b, c);
    let n = cross(
        std::array::from_fn(|k| b[k] - a[k]),
        std::array::from_fn(|k| c[k] - a[k]),
    );
    (
        (a[0] * bc[0] + a[1] * bc[1] + a[2] * bc[2]) / 6.0,
        distance(n, [0.0; 3]) / 2.0,
    )
}

/// The enclosed volume of the tagged boundary (a quad the mean of its two splits) and spec E4-13's chord bound on it,
/// with `rho` the smallest radius of curvature of the faces and their edge circles.
fn volume_and_bound(mesh: &VolumeMesh, rho: f64) -> (f64, f64) {
    let (mut volume, mut bound) = (0.0, 0.0);
    for tag in mesh.face_tags() {
        let faces: Vec<Vec<usize>> = (mesh.boundary.get(tag).into_iter().flatten())
            .map(|f| f.to_vec())
            .chain((mesh.boundary_quads.get(tag).into_iter().flatten()).map(|f| f.to_vec()))
            .collect();
        let (mut area, mut largest) = (0.0, 0.0_f64);
        for f in &faces {
            let p: Vec<[f64; 3]> = f.iter().map(|&n| xyz(mesh, n)).collect();
            for a in &p {
                for b in &p {
                    largest = largest.max(distance(*a, *b));
                }
            }
            if p.len() == 3 {
                let (v, a) = triangle(p[0], p[1], p[2]);
                volume += v;
                area += a;
            } else {
                let [one, two, three, four] = [[0, 1, 2], [0, 2, 3], [0, 1, 3], [1, 2, 3]]
                    .map(|t| triangle(p[t[0]], p[t[1]], p[t[2]]));
                volume += (one.0 + two.0 + three.0 + four.0) / 2.0;
                area += one.1 + two.1;
            }
        }
        bound += CHORD_FACTOR * largest * largest / (8.0 * rho) * area;
    }
    (volume, bound)
}

/// Given the Cooke read at `IMPORT_BOOLEAN` and `faces.json`'s points; when each lens is meshed at 1 and 0.5 mm; then
/// the caps are tagged by their `opt:` names, every cap node is on the STEP's cap (a node on the cap's edge within
/// `IMPORT_COOKE`, CR #3604), the cells pass, the volume is OCCT's, and the rim grid is the plan's.
#[test]
fn the_cookes_lenses_are_meshed_on_the_steps_own_caps() {
    let model = cooke();
    let points = points();
    let volumes = json("mass.json");
    // (name, its two opt: tags, rim radius, place in mass.json, sectors at 1 mm).
    let lenses = [
        ("Lens 1", ["opt:0", "opt:1"], 9.5, 0, 60),
        ("Lens 3", ["opt:4", "opt:5"], 7.5, 1, 48),
    ];
    for (name, tags, radius, volume, sectors) in lenses {
        let brep = solid(&model, name);
        for (h, sectors, rows) in [(1.0, sectors, 2), (0.5, 2 * sectors, 4)] {
            let lens = mesh_step_lens(brep, name, &points, Length::new(h))
                .unwrap_or_else(|e| panic!("{name} at {h}: {e}"));
            let mesh = &lens.mesh;
            assert_eq!((lens.sectors, lens.rows), (sectors, rows), "{name} at {h}");
            assert!(
                (lens.radius.value() - radius).abs() <= IMPORT_COOKE.length().value(),
                "{name}: rim radius {}",
                lens.radius.value()
            );
            let report = validate_cells(mesh);
            assert!(report.is_pass(), "{name} at {h}: {report}");
            assert!(mesh.tets.is_empty() && mesh.regions.iter().all(|r| r == name));

            let rim = format!("{name}:rim");
            let want: BTreeSet<&str> = [tags[0], tags[1], rim.as_str()].into();
            let got: BTreeSet<&str> = mesh.face_tags().into_iter().collect();
            assert_eq!(got, want);
            assert_eq!(mesh.boundary_quads[&rim].len(), sectors * rows);

            // The rim's rows are even between the two edges, as Gmsh's transfinite quads on the barrel are: what
            // the caps' move is along the axis, the rows between follow, so the two grids weld (plan #3571).
            let up: BTreeMap<usize, usize> = (mesh.boundary_quads[&rim].iter())
                .map(|q| (q[0], q[3]))
                .collect();
            let front: BTreeSet<usize> = mesh.face_nodes(tags[0], false).into_iter().collect();
            let back: BTreeSet<usize> = mesh.face_nodes(tags[1], false).into_iter().collect();
            let starts: Vec<usize> = (up.keys().copied())
                .filter(|n| front.contains(n) || back.contains(n))
                .collect();
            assert_eq!(starts.len(), sectors, "{name} at {h}: rim columns");
            for start in starts {
                let column: Vec<usize> =
                    std::iter::successors(Some(start), |n| up.get(n).copied()).collect();
                assert_eq!(column.len(), rows + 1);
                let (first, last) = (xyz(mesh, start), xyz(mesh, column[rows]));
                for (j, &n) in column.iter().enumerate() {
                    let t = j as f64 / rows as f64;
                    let even: [f64; 3] =
                        std::array::from_fn(|k| (1.0 - t) * first[k] + t * last[k]);
                    let off = distance(xyz(mesh, n), even);
                    assert!(
                        off <= COINCIDENT.length().value(),
                        "{name} at {h}: rim node {n} is {off} mm off an even row"
                    );
                }
            }

            let queries: Vec<FaceQuery> = (points.iter())
                .filter(|(tag, _)| tags.contains(&tag.as_str()))
                .map(|(tag, at)| FaceQuery {
                    tag: tag.clone(),
                    surface: None,
                    at: Some(*at),
                    solid: None,
                })
                .collect();
            for face in match_faces(&[(brep, name)], &queries).expect("the lens's caps") {
                let nodes = mesh.face_nodes(&face.tag, false);
                assert!(!nodes.is_empty(), "{} has no nodes", face.tag);
                let mut on_edge = 0;
                for n in nodes {
                    let near = rumi_brep::query::closest_point(brep, face.face, mesh.nodes[n])
                        .expect("closest point");
                    let tol = if near.on_edge.is_some() {
                        on_edge += 1;
                        IMPORT_COOKE
                    } else {
                        COINCIDENT
                    };
                    assert!(
                        near.distance.value() <= tol.length().value(),
                        "{} at {h}: node {n} is {} mm off the STEP",
                        face.tag,
                        near.distance.value()
                    );
                }
                assert!(on_edge <= sectors, "{}: {on_edge} rim nodes", face.tag);
            }

            let (got, bound) = volume_and_bound(mesh, radius);
            let want = volumes["volumes"][volume]["volume"]
                .as_f64()
                .expect("volume");
            println!("{name} at {h}: volume {got}, OCCT {want}, bound {bound}");
            assert!((got - want).abs() <= bound, "{name}: {got} against {want}");
        }
    }
}

/// The barrel is not two caps and a rim.
#[test]
fn the_barrel_is_refused() {
    let model = cooke();
    let got = mesh_step_lens(
        solid(&model, "Barrel"),
        "Barrel",
        &points(),
        Length::new(1.0),
    );
    assert!(
        matches!(&got, Err(Error::InvalidInput(detail)) if detail.contains("two caps and a rim")),
        "{:?}",
        got.map(|l| l.sectors)
    );
}
