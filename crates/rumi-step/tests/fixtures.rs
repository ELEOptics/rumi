//! Plan #834 O3: the planar fixtures read into `rumi-brep` and match the recorded oracle.
//!
//! oracle: fixture `fixtures/step/<stem>.oracle.json`, recorded by `step_import` (OCCT through Gmsh's `occ`
//! kernel, versions in the file)

use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, ORACLE_BBOX, ORACLE_BBOX_TESS};
use rumi_step::part21;
use rumi_step::summary::{free_curve_sets, summarize};
use rumi_validate::{BrepChecks, Validate};
use serde::Deserialize;

/// The fields of `<stem>.oracle.json` the comparison reads (`rumi-mesh-gmsh`'s `StepSummary` writes it).
#[derive(Debug, Deserialize)]
struct Record {
    free_curves: usize,
    volumes: Vec<Volume>,
}

#[derive(Debug, Deserialize)]
struct Volume {
    faces: usize,
    edges: usize,
    degenerate_edges: usize,
    bbox: Bbox,
    #[serde(default)]
    tessellation_bbox: Option<Bbox>,
}

#[derive(Debug, Deserialize)]
struct Bbox {
    min: [f64; 3],
    max: [f64; 3],
}

fn xyz(p: rumi_core::units::Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

fn record(stem: &str) -> Record {
    let path = fixtures().join(format!("{stem}.oracle.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

#[test]
fn records_read_and_are_consistent() {
    for stem in ["bar", "two_slab", "cutters", "overlap3"] {
        let r = record(stem);
        assert_eq!(r.free_curves, 0, "{stem}");
        assert!(!r.volumes.is_empty(), "{stem}");
        for v in &r.volumes {
            // Euler: a closed shell has at least a tetrahedron's faces and edges.
            assert!(v.faces >= 4 && v.edges >= 6, "{stem}");
            assert_eq!(v.degenerate_edges, 0, "{stem}");
            for k in 0..3 {
                assert!(v.bbox.min[k] < v.bbox.max[k], "{stem}");
            }
        }
    }
}

#[test]
fn planar_fixtures_match_the_oracle() {
    for stem in ["bar", "two_slab", "cutters", "overlap3"] {
        let bytes = std::fs::read(fixtures().join(format!("{stem}.step"))).unwrap();
        let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks)
            .unwrap_or_else(|e| panic!("{stem}: {e}"));
        let file = part21::parse(&bytes).unwrap();
        for s in &model.solids {
            let report = s.brep.validate();
            assert!(report.is_pass(), "{stem}: {report}");
        }
        let r = record(stem);
        let summary = summarize(&model, free_curve_sets(&file)).unwrap();
        assert_eq!(summary.free_curves, 0, "{stem}");
        assert_eq!(summary.solids.len(), r.volumes.len(), "{stem}");
        // Perfect matching, greedy in file order: matching volumes are interchangeable within the tolerance.
        let tol = ORACLE_BBOX.length().value();
        let mut free: Vec<&Volume> = r.volumes.iter().collect();
        for (k, s) in summary.solids.iter().enumerate() {
            let (lo, hi) = (xyz(s.bbox.0), xyz(s.bbox.1));
            let at = free.iter().position(|v| {
                v.faces == s.faces
                    && v.edges - v.degenerate_edges == s.edges
                    && (0..3).all(|a| {
                        (lo[a] - v.bbox.min[a]).abs() <= tol && (hi[a] - v.bbox.max[a]).abs() <= tol
                    })
            });
            let Some(at) = at else {
                panic!(
                    "{stem}: solid {k} {s:?} matches none of {free:?}\nsummary: {:#?}\nrecord: {:#?}\nunmatched oracle volumes so far: {free:?}",
                    summary.solids, r.volumes
                );
            };
            free.remove(at);
        }
        assert!(
            free.is_empty(),
            "{stem}: unmatched {free:?}\nsummary: {:#?}\nrecord: {:#?}",
            summary.solids,
            r.volumes
        );
    }
}

/// Plan #834 O4: the analytic fixtures (cylinders, spheres, circles, seams, a vertex loop) read and match.
/// Degenerate edges are excluded on both sides and a seam counts once (spec E3-06, "Summary and the oracle
/// comparison"); the box has no B-spline face, so the `ORACLE_BBOX` tier applies.
#[test]
fn analytic_fixtures_match_the_oracle() {
    for stem in ["triplet", "sphere"] {
        let bytes = std::fs::read(fixtures().join(format!("{stem}.step"))).unwrap();
        let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks)
            .unwrap_or_else(|e| panic!("{stem}: {e}"));
        let file = part21::parse(&bytes).unwrap();
        for s in &model.solids {
            let report = s.brep.validate();
            assert!(report.is_pass(), "{stem}: {report}");
        }
        let r = record(stem);
        let summary = summarize(&model, free_curve_sets(&file)).unwrap();
        assert_eq!(summary.free_curves, 0, "{stem}");
        assert_eq!(summary.solids.len(), r.volumes.len(), "{stem}");
        let tol = ORACLE_BBOX.length().value();
        let mut free: Vec<&Volume> = r.volumes.iter().collect();
        for (k, s) in summary.solids.iter().enumerate() {
            let (lo, hi) = (xyz(s.bbox.0), xyz(s.bbox.1));
            let at = free.iter().position(|v| {
                v.faces == s.faces
                    && v.edges - v.degenerate_edges == s.edges
                    && (0..3).all(|a| {
                        (lo[a] - v.bbox.min[a]).abs() <= tol && (hi[a] - v.bbox.max[a]).abs() <= tol
                    })
            });
            let Some(at) = at else {
                panic!(
                    "{stem}: solid {k} {s:?} matches none of {free:?}\nsummary: {:#?}\nrecord: {:#?}",
                    summary.solids, r.volumes
                );
            };
            free.remove(at);
        }
        assert!(free.is_empty(), "{stem}: unmatched {free:?}");
    }
}

/// Plan #965 O2: a sphere whose frame is rotated 0.3 rad about Z still has a box of +-10 mm on every axis.
/// The frame's X axis is `#14` and `#26` in `sphere.step`; the rotation is made in memory.
///
/// oracle: closed-form `fixtures/step/sphere.py`: a sphere of radius 10 mm about the origin
#[test]
#[ignore = "#967: red until #920 computes the box by Newton on the NURBS"]
fn rotated_sphere_box_is_exact() {
    let text = std::fs::read_to_string(fixtures().join("sphere.step")).unwrap();
    let line = "DIRECTION('',(1.,0.,-0.));";
    assert_eq!(text.matches(line).count(), 2, "#14 and #26");
    let (s, c) = 0.3_f64.sin_cos();
    let bytes = text
        .replace(line, &format!("DIRECTION('',({c:?},{s:?},0.));"))
        .into_bytes();
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap();
    let file = part21::parse(&bytes).unwrap();
    let summary = summarize(&model, free_curve_sets(&file)).unwrap();
    assert_eq!(summary.solids.len(), 1);
    let (lo, hi) = (xyz(summary.solids[0].bbox.0), xyz(summary.solids[0].bbox.1));
    println!("rotated sphere box: {lo:?} {hi:?}");
    let tol = ORACLE_BBOX.length().value();
    for a in 0..3 {
        assert!(
            (lo[a] + 10.0).abs() <= tol && (hi[a] - 10.0).abs() <= tol,
            "box {lo:?} {hi:?}"
        );
    }
}

/// Plan #834 O5: the Onshape AP242 export (B-spline caps, a cone, free curves) reads and matches. The two-tier
/// box of spec E3-06 "Bounding box": rumi's box is within `ORACLE_BBOX_TESS` of the tessellation box and inside
/// the loose box by `ORACLE_BBOX`. Applied to every volume: the planar ones satisfy both tiers.
#[test]
fn cooke_matches_the_oracle() {
    let stem = "Cooke Triplet Barrel Demo";
    let bytes = std::fs::read(fixtures().join(format!("{stem}.step"))).unwrap();
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks)
        .unwrap_or_else(|e| panic!("{stem}: {e}"));
    let file = part21::parse(&bytes).unwrap();
    for s in &model.solids {
        let report = s.brep.validate();
        assert!(report.is_pass(), "{stem}: {report}");
    }
    let r = record(stem);
    let summary = summarize(&model, free_curve_sets(&file)).unwrap();
    assert_eq!(summary.free_curves, 40, "{stem}");
    assert_eq!(summary.solids.len(), r.volumes.len(), "{stem}");
    let (tess, loose) = (
        ORACLE_BBOX_TESS.length().value(),
        ORACLE_BBOX.length().value(),
    );
    let mut free: Vec<&Volume> = r.volumes.iter().collect();
    for (k, s) in summary.solids.iter().enumerate() {
        let (lo, hi) = (xyz(s.bbox.0), xyz(s.bbox.1));
        // Known healed split (spec E3-06, CR #943): Lens 2 (MANIFOLD_SOLID_BREP #298) has 2 EDGE_CURVEs in the file
        // (rumi counts 3 with its synthesised seam) and 4 in the recorded OCCT volume.
        // This one difference is allowed, on this solid only.
        let healed = usize::from(model.solids[k].instance == 298);
        let at = free.iter().position(|v| {
            let t = v.tessellation_bbox.as_ref().unwrap_or(&v.bbox);
            v.faces == s.faces
                && v.edges - v.degenerate_edges == s.edges + healed
                && (0..3).all(|a| {
                    (lo[a] - t.min[a]).abs() <= tess
                        && (hi[a] - t.max[a]).abs() <= tess
                        && lo[a] >= v.bbox.min[a] - loose
                        && hi[a] <= v.bbox.max[a] + loose
                })
        });
        let Some(at) = at else {
            panic!(
                "{stem}: solid {k} {s:?} matches none of {free:?}\nsummary: {:#?}",
                summary.solids
            );
        };
        free.remove(at);
    }
    assert!(free.is_empty(), "{stem}: unmatched {free:?}");
}
