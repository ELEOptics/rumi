//! Plan #1077 O2: `bar.step` meshes watertight, one tag per B-rep face, with its exact area and volume.
//!
//! oracle: closed-form `fixtures/step/bar.geo`: a 10 x 10 x 100 mm box, area 4200 mm², volume 10000 mm³

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_brep::query;
use rumi_core::tolerance::{
    IMPORT_BOOLEAN, IMPORT_COOKE, MASS_OCCT_BSPLINE_REL, MASS_OCCT_REL, MESH_OCCT_REL,
};
use rumi_core::units::{Length, Point3};
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::{BrepChecks, Check, Validate};
use serde::Deserialize;

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[test]
fn bar_is_watertight_and_exact() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let model = rumi_step::read(&std::fs::read(path).unwrap(), IMPORT_BOOLEAN, BrepChecks).unwrap();
    let brep = &model.solids[0].brep;
    let solid = brep.solid_ids().next().unwrap();
    let params = Params::default();
    let m = mesh(brep, solid, &params).unwrap();

    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    assert_eq!(report.ran(), Check::SURFACE);
    assert_eq!(m.boundary.len(), 6);
    assert_eq!(m.boundary.len(), brep.faces().len());

    let (mut area, mut volume) = (0.0, 0.0);
    for tri in m.boundary.values().flatten() {
        let [a, b, c] = tri.map(|i| xyz(m.nodes[i]));
        area += 0.5 * dot(cross(sub(b, a), sub(c, a)), cross(sub(b, a), sub(c, a))).sqrt();
        volume += dot(a, cross(b, c)) / 6.0;
    }
    let rel = MASS_OCCT_REL.ratio().value();
    assert!((area - 4200.0).abs() <= rel * 4200.0, "area {area}");
    assert!((volume - 10000.0).abs() <= rel * 10000.0, "volume {volume}");
}

/// Plan #1077 O3: every fixture solid meshes watertight, its nodes on its faces, its triangle centroids within
/// the chord of the true surface, its area and volume against OCCT's.
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/<stem>.mass.json`, ADR-0004); property the
/// surface checks, node-on-face and centroid-sag by `query::closest_point`
#[test]
fn every_fixture_meshes_watertight_within_chord() {
    for stem in STEMS {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
        let bytes = std::fs::read(dir.join(format!("{stem}.step"))).unwrap();
        // The Cooke's export lies up to 1.253 um off its faces (#1152), so it alone reads at `IMPORT_COOKE`.
        let import = if stem.starts_with("Cooke") {
            IMPORT_COOKE
        } else {
            IMPORT_BOOLEAN
        };
        let model =
            rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let path = dir.join(format!("{stem}.mass.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let record: MassRecord =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_eq!(model.solids.len(), record.volumes.len(), "{stem}");
        // The B-spline class is routed to the looser of the two, as `rumi-step`'s fixtures.rs routes it.
        let rel = if has_bspline(stem) {
            MESH_OCCT_REL
                .ratio()
                .value()
                .max(MASS_OCCT_BSPLINE_REL.ratio().value())
        } else {
            MESH_OCCT_REL.ratio().value()
        };
        let params = Params::default();
        let chord = params.chord.length().value();
        let on_face = import.length().value();
        let mut free: Vec<&MassVolume> = record.volumes.iter().collect();
        for (k, s) in model.solids.iter().enumerate() {
            let brep = &s.brep;
            let solid = brep.solid_ids().next().unwrap();
            let m = mesh(brep, solid, &params).unwrap_or_else(|e| panic!("{stem} {k}: {e}"));
            let report = m.validate();
            assert!(report.is_pass(), "{stem} {k}: {report}");
            assert_eq!(report.ran(), Check::SURFACE, "{stem} {k}");

            // The faces of each tag, as `mesh` tags them: `Face::tag`, else `brep:<index>`.
            let mut faces: BTreeMap<String, Vec<rumi_brep::FaceId>> = BTreeMap::new();
            for f in brep
                .solid(solid)
                .shells
                .iter()
                .flat_map(|&sh| brep.shell(sh).faces.iter().copied())
            {
                let tag = brep
                    .face(f)
                    .tag
                    .clone()
                    .unwrap_or_else(|| format!("brep:{}", f.index()));
                faces.entry(tag).or_default().push(f);
            }
            let dist = |tag: &str, p: Point3| {
                faces[tag]
                    .iter()
                    .map(|&f| {
                        query::closest_point(brep, f, p)
                            .unwrap_or_else(|e| panic!("{stem} {k} {tag}: {e}"))
                            .distance
                            .value()
                    })
                    .fold(f64::INFINITY, f64::min)
            };
            let (mut area, mut volume) = (0.0, 0.0);
            let mut worst = 0.0_f64;
            for (tag, tris) in &m.boundary {
                for tri in tris {
                    let [a, b, c] = tri.map(|i| xyz(m.nodes[i]));
                    for (corner, node) in tri.iter().enumerate() {
                        let d = dist(tag, m.nodes[*node]);
                        assert!(
                            d <= on_face,
                            "{stem} {k} {tag}: node {corner} is {d} mm off"
                        );
                    }
                    let centroid = Point3 {
                        x: Length::new((a[0] + b[0] + c[0]) / 3.0),
                        y: Length::new((a[1] + b[1] + c[1]) / 3.0),
                        z: Length::new((a[2] + b[2] + c[2]) / 3.0),
                    };
                    let d = dist(tag, centroid);
                    worst = worst.max(d);
                    assert!(
                        d <= chord,
                        "{stem} {k} {tag}: centroid {d} mm off, chord {chord}"
                    );
                    let n = cross(sub(b, a), sub(c, a));
                    area += 0.5 * dot(n, n).sqrt();
                    volume += dot(a, cross(b, c)) / 6.0;
                }
            }
            let near = |g: f64, w: f64| (g - w).abs() <= rel * w.abs().max(1.0);
            let at = free
                .iter()
                .position(|v| near(area, v.area) && near(volume, v.volume));
            // The table of the demo, one row per solid (printed under `--nocapture`); output only.
            let triangles: usize = m.boundary.values().map(Vec::len).sum();
            let want = at.map_or(&record.volumes[0], |i| free[i]);
            println!(
                "{stem} / solid {k}: nodes {} triangles {triangles}\n  area   mesh {area:.9} OCCT {:.9}\n  volume mesh {volume:.9} OCCT {:.9}\n  worst centroid distance {worst:.3e} mm (chord {chord})",
                m.nodes.len(),
                want.area,
                want.volume
            );
            let Some(at) = at else {
                panic!("{stem}: solid {k} area {area} volume {volume} matches none of {free:?}");
            };
            free.remove(at);
        }
        assert!(free.is_empty(), "{stem}: unmatched {free:?}");
    }
}

/// `<stem>.mass.json`, recorded by `step_import`: one entry per OCCT volume.
#[derive(Debug, Deserialize)]
struct MassRecord {
    volumes: Vec<MassVolume>,
}

#[derive(Debug, Deserialize)]
struct MassVolume {
    area: f64,
    volume: f64,
}

const STEMS: [&str; 7] = [
    "bar",
    "two_slab",
    "cutters",
    "overlap3",
    "sphere",
    "triplet",
    "Cooke Triplet Barrel Demo",
];

/// A fixture with a B-spline face or a fitted pcurve (ADR-0029, ADR-0030).
fn has_bspline(stem: &str) -> bool {
    stem == "triplet" || stem.starts_with("Cooke")
}

/// Plan #1077 #1146: `triplet`'s exported pcurves sit up to 18 µm off their edges; `mesh` places such a
/// sample by closest-point inversion and fails only if the edge itself is off its face past the tolerance.
///
/// oracle: property spec E4-05, edge nodes lie on the face within the edge tolerance (`Error::Failed` otherwise)
#[test]
fn triplet_edge_samples_lie_on_their_faces() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let bytes = std::fs::read(dir.join("triplet.step")).unwrap();
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap();
    for (k, s) in model.solids.iter().enumerate() {
        let brep = &s.brep;
        let solid = brep.solid_ids().next().unwrap();
        if let Err(e) = mesh(brep, solid, &Params::default()) {
            let msg = e.to_string();
            assert!(!msg.contains("off the face"), "triplet {k}: {msg}");
        }
    }
}

/// Plan #1077 #1152: the Cooke's export lies up to 1.253 µm off its faces; read at `IMPORT_COOKE`, `build()`
/// widens each edge to its gap, so `mesh` finds no edge sample off its face.
///
/// oracle: property spec E4-05, edge nodes lie on the face within the edge tolerance (`Error::Failed` otherwise)
#[test]
fn cooke_edge_samples_lie_on_their_faces() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let bytes = std::fs::read(dir.join("Cooke Triplet Barrel Demo.step")).unwrap();
    let model = rumi_step::read(&bytes, IMPORT_COOKE, BrepChecks).unwrap();
    for (k, s) in model.solids.iter().enumerate() {
        let brep = &s.brep;
        let solid = brep.solid_ids().next().unwrap();
        if let Err(e) = mesh(brep, solid, &Params::default()) {
            let msg = e.to_string();
            assert!(!msg.contains("off the face"), "Cooke {k}: {msg}");
        }
    }
}

/// Plan #1077 #1175: every solid of the triplet and of the Cooke meshes `Ok`; the two edge-sample tests above
/// tolerate any error but "off the face", so a different failure would pass them.
///
/// oracle: property spec E4-05, `mesh` returns `Ok` for a valid solid
#[test]
fn triplet_and_cooke_solids_mesh() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    for (stem, tol) in [
        ("triplet", IMPORT_BOOLEAN),
        ("Cooke Triplet Barrel Demo", IMPORT_COOKE),
    ] {
        let bytes = std::fs::read(dir.join(format!("{stem}.step"))).unwrap();
        let model = rumi_step::read(&bytes, tol, BrepChecks).unwrap();
        for (k, s) in model.solids.iter().enumerate() {
            let brep = &s.brep;
            let solid = brep.solid_ids().next().unwrap();
            if let Err(e) = mesh(brep, solid, &Params::default()) {
                panic!("{stem} solid {k}: {e}");
            }
        }
    }
}

/// Plan #1208 O6: the Cooke read healed meshes as O3 requires: watertight, its nodes within the largest
/// tolerance of their face's edges (after healing, so solid 3's edge 0 at its widened 1.253 µm where O3 uses
/// `IMPORT_COOKE`), its centroids within the chord, its area and volume against OCCT's.
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`Cooke Triplet Barrel Demo.mass.json`, ADR-0004);
/// property the surface checks, node-on-face and centroid-sag by `query::closest_point`
#[test]
#[ignore = "#1216: unskipped there; read_healed refuses the Cooke at IMPORT_BOOLEAN (an edge needs 1.247e-3 mm, ceiling 1e-3 mm), see #1215"]
fn healed_cooke_meshes_watertight_within_chord() {
    let stem = "Cooke Triplet Barrel Demo";
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let bytes = std::fs::read(dir.join(format!("{stem}.step"))).unwrap();
    let healed = rumi_step::read_healed(
        &bytes,
        IMPORT_BOOLEAN,
        rumi_core::tolerance::IMPORT_HEAL,
        BrepChecks,
    )
    .unwrap_or_else(|e| panic!("{stem}: {e}"));
    let path = dir.join(format!("{stem}.mass.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let record: MassRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(healed.model.solids.len(), record.volumes.len());
    let rel = MESH_OCCT_REL
        .ratio()
        .value()
        .max(MASS_OCCT_BSPLINE_REL.ratio().value());
    let params = Params::default();
    let chord = params.chord.length().value();
    let mut free: Vec<&MassVolume> = record.volumes.iter().collect();
    for (k, s) in healed.model.solids.iter().enumerate() {
        let brep = &s.brep;
        let solid = brep.solid_ids().next().unwrap();
        let m = mesh(brep, solid, &params).unwrap_or_else(|e| panic!("{k}: {e}"));
        let report = m.validate();
        assert!(report.is_pass(), "{k}: {report}");
        assert_eq!(report.ran(), Check::SURFACE, "{k}");

        let mut faces: BTreeMap<String, Vec<rumi_brep::FaceId>> = BTreeMap::new();
        for f in brep
            .solid(solid)
            .shells
            .iter()
            .flat_map(|&sh| brep.shell(sh).faces.iter().copied())
        {
            let tag = brep
                .face(f)
                .tag
                .clone()
                .unwrap_or_else(|| format!("brep:{}", f.index()));
            faces.entry(tag).or_default().push(f);
        }
        // The largest tolerance among the edges of a tag's faces, after healing.
        let on_face = |tag: &str| {
            faces[tag]
                .iter()
                .flat_map(|&f| brep.face(f).loops.iter())
                .flat_map(|&l| brep.loop_(l).trims.iter())
                .filter_map(|&t| brep.trim(t).edge)
                .map(|e| brep.edge(e).tolerance.length().value())
                .fold(0.0, f64::max)
        };
        let dist = |tag: &str, p: Point3| {
            faces[tag]
                .iter()
                .map(|&f| {
                    query::closest_point(brep, f, p)
                        .unwrap_or_else(|e| panic!("{k} {tag}: {e}"))
                        .distance
                        .value()
                })
                .fold(f64::INFINITY, f64::min)
        };
        let (mut area, mut volume) = (0.0, 0.0);
        for (tag, tris) in &m.boundary {
            let bound = on_face(tag);
            for tri in tris {
                let [a, b, c] = tri.map(|i| xyz(m.nodes[i]));
                for (corner, node) in tri.iter().enumerate() {
                    let d = dist(tag, m.nodes[*node]);
                    assert!(
                        d <= bound,
                        "{k} {tag}: node {corner} is {d} mm off, bound {bound}"
                    );
                }
                let centroid = Point3 {
                    x: Length::new((a[0] + b[0] + c[0]) / 3.0),
                    y: Length::new((a[1] + b[1] + c[1]) / 3.0),
                    z: Length::new((a[2] + b[2] + c[2]) / 3.0),
                };
                let d = dist(tag, centroid);
                assert!(d <= chord, "{k} {tag}: centroid {d} mm off, chord {chord}");
                let n = cross(sub(b, a), sub(c, a));
                area += 0.5 * dot(n, n).sqrt();
                volume += dot(a, cross(b, c)) / 6.0;
            }
        }
        let near = |g: f64, w: f64| (g - w).abs() <= rel * w.abs().max(1.0);
        let at = free
            .iter()
            .position(|v| near(area, v.area) && near(volume, v.volume));
        let Some(at) = at else {
            panic!("solid {k} area {area} volume {volume} matches none of {free:?}");
        };
        free.remove(at);
    }
    assert!(free.is_empty(), "unmatched {free:?}");
}
