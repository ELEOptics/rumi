//! Plan #834 O3: the planar fixtures read into `rumi-brep` and match the recorded oracle.
//!
//! oracle: fixture `fixtures/step/<stem>.oracle.json`, recorded by `step_import` (OCCT through Gmsh's `occ`
//! kernel, versions in the file)

use std::path::PathBuf;

use rumi_core::tolerance::{
    IMPORT_BOOLEAN, IMPORT_COOKE, MASS_OCCT_BSPLINE_REL, MASS_OCCT_REL, MASS_ONSHAPE_REL,
    ORACLE_BBOX, ORACLE_BBOX_TESS,
};
use rumi_validate::{BrepChecks, Validate};
use serde::Deserialize;

mod common;
use common::{
    Mass, MassRecord, MassVolume, Record, Volume, has_bspline, mass_of, mass_within, xyz,
};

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
        for s in &model.solids {
            let report = s.brep.validate();
            assert!(report.is_pass(), "{stem}: {report}");
        }
        let r = record(stem);
        let summary = model.summary().unwrap();
        assert_eq!(summary.free_curves, 0, "{stem}");
        assert_eq!(summary.solids.len(), r.volumes.len(), "{stem}");
        // Perfect matching, greedy in file order: matching volumes are interchangeable within the tolerance.
        let tol = ORACLE_BBOX.length().value();
        let mut free: Vec<&Volume> = r.volumes.iter().collect();
        for (k, s) in summary.solids.iter().enumerate() {
            let (lo, hi) = (xyz(s.bbox.0), xyz(s.bbox.1));
            let at = free.iter().position(|v| {
                v.faces == s.faces
                    && v.edges - v.degenerate_edges == s.edges + s.turns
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
        for s in &model.solids {
            let report = s.brep.validate();
            assert!(report.is_pass(), "{stem}: {report}");
        }
        let r = record(stem);
        let summary = model.summary().unwrap();
        assert_eq!(summary.free_curves, 0, "{stem}");
        assert_eq!(summary.solids.len(), r.volumes.len(), "{stem}");
        let tol = ORACLE_BBOX.length().value();
        let mut free: Vec<&Volume> = r.volumes.iter().collect();
        for (k, s) in summary.solids.iter().enumerate() {
            let (lo, hi) = (xyz(s.bbox.0), xyz(s.bbox.1));
            let at = free.iter().position(|v| {
                v.faces == s.faces
                    && v.edges - v.degenerate_edges == s.edges + s.turns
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
fn rotated_sphere_box_is_exact() {
    let text = std::fs::read_to_string(fixtures().join("sphere.step")).unwrap();
    let line = "DIRECTION('',(1.,0.,-0.));";
    assert_eq!(text.matches(line).count(), 2, "#14 and #26");
    let (s, c) = 0.3_f64.sin_cos();
    let bytes = text
        .replace(line, &format!("DIRECTION('',({c:?},{s:?},0.));"))
        .into_bytes();
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap();
    let summary = model.summary().unwrap();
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
    let model =
        rumi_step::read(&bytes, IMPORT_COOKE, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"));
    for s in &model.solids {
        let report = s.brep.validate();
        assert!(report.is_pass(), "{stem}: {report}");
    }
    let r = record(stem);
    let summary = model.summary().unwrap();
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
                && v.edges - v.degenerate_edges == s.edges + s.turns + healed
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

// Plan #965 O4 and O5: mass properties against OCCT and Onshape (`<stem>.mass.json` from `step_import`, #976;
// `<stem>.props.json` from the user's Onshape, #978).

/// `<stem>.props.json` entry (`agent_docs/oracles/onshape-manual.md` step 4).
#[derive(Debug, Deserialize)]
struct Props {
    volume_mm3: f64,
    area_mm2: f64,
    centroid_mm: [f64; 3],
}

const STEMS: [&str; 7] = [
    "bar",
    "two_slab",
    "cutters",
    "overlap3",
    "triplet",
    "sphere",
    "Cooke Triplet Barrel Demo",
];

/// The table of the demo: rumi, OCCT, Onshape, one block per fixture solid (printed under `--nocapture`).
fn print_row(stem: &str, product: &str, source: &str, got: &Mass, want: &Mass) {
    println!(
        "{stem} / {product} [{source}]\n  area     rumi {:.9} want {:.9}\n  volume   rumi {:.9} want {:.9}\n  centroid rumi {:?} want {:?}",
        got.area, want.area, got.volume, want.volume, got.centroid, want.centroid
    );
}

fn read_solids(stem: &str) -> rumi_step::StepModel {
    let bytes = std::fs::read(fixtures().join(format!("{stem}.step"))).unwrap();
    // The Cooke's export lies up to 1.253 um off its faces (#1152), so it alone reads at `IMPORT_COOKE`.
    let import = if stem.starts_with("Cooke") {
        IMPORT_COOKE
    } else {
        IMPORT_BOOLEAN
    };
    rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

/// Plan #965 O4: each solid's area, volume and centroid match one OCCT volume, one to one, and the bar and the sphere
/// also match their closed forms.
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/<stem>.mass.json`, ADR-0004); closed-form
/// `bar.geo` (4200 mm^2, 10000 mm^3, (5, 5, 50)) and `sphere.py` (R = 10 mm: 400 pi, 4000 pi / 3, the origin)
#[test]
fn mass_properties_match_the_oracle() {
    for stem in STEMS {
        let model = read_solids(stem);
        let path = fixtures().join(format!("{stem}.mass.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let record: MassRecord =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{stem}: {e}"));
        assert_eq!(model.solids.len(), record.volumes.len(), "{stem}");
        let rel = if has_bspline(stem) {
            MASS_OCCT_BSPLINE_REL
        } else {
            MASS_OCCT_REL
        }
        .ratio()
        .value();
        let mut free: Vec<&MassVolume> = record.volumes.iter().collect();
        for (k, s) in model.solids.iter().enumerate() {
            let got = mass_of(&s.brep, s.brep.solid_ids().next().unwrap());
            let at = free.iter().position(|v| {
                let want = Mass {
                    area: v.area,
                    volume: v.volume,
                    centroid: v.centroid,
                };
                mass_within(&got, &want, rel)
            });
            // The free volume with the smallest residual: the largest scaled deviation over area, volume, centroid.
            let residual = |v: &&MassVolume| {
                let d = |g: f64, w: f64| (g - w).abs() / w.abs().max(1.0);
                [d(got.area, v.area), d(got.volume, v.volume)]
                    .into_iter()
                    .chain((0..3).map(|a| d(got.centroid[a], v.centroid[a])))
                    .fold(0.0, f64::max)
            };
            let nearest = free
                .iter()
                .min_by(|a, b| residual(a).total_cmp(&residual(b)))
                .map(|v| Mass {
                    area: v.area,
                    volume: v.volume,
                    centroid: v.centroid,
                });
            print_row(
                stem,
                &s.product,
                "OCCT",
                &got,
                &at.map_or(nearest, |i| {
                    Some(Mass {
                        area: free[i].area,
                        volume: free[i].volume,
                        centroid: free[i].centroid,
                    })
                })
                .unwrap_or(got),
            );
            let Some(at) = at else {
                panic!("{stem}: solid {k} {got:?} matches none of {free:?}");
            };
            free.remove(at);
        }
        assert!(free.is_empty(), "{stem}: unmatched {free:?}");
        if stem == "bar" || stem == "sphere" {
            let want = if stem == "bar" {
                Mass {
                    area: 4200.0,
                    volume: 10000.0,
                    centroid: [5.0, 5.0, 50.0],
                }
            } else {
                Mass {
                    area: 400.0 * std::f64::consts::PI,
                    volume: 4000.0 * std::f64::consts::PI / 3.0,
                    centroid: [0.0; 3],
                }
            };
            let s = &model.solids[0];
            let got = mass_of(&s.brep, s.brep.solid_ids().next().unwrap());
            assert!(
                mass_within(&got, &want, MASS_OCCT_REL.ratio().value()),
                "{stem}: {got:?} vs closed form {want:?}"
            );
        }
    }
}

/// Plan #965 O5: the same match against the user's Onshape mass properties, keyed by STEP product name.
///
/// oracle: fixture `fixtures/step/<stem>.props.json`, the user's Onshape mass properties (E3-11)
#[test]
fn mass_properties_match_onshape() {
    for stem in STEMS {
        let model = read_solids(stem);
        let path = fixtures().join(format!("{stem}.props.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let props: std::collections::BTreeMap<String, Props> =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{stem}: {e}"));
        for s in &model.solids {
            let p = props
                .get(&s.product)
                .unwrap_or_else(|| panic!("{stem}: no Onshape entry for product {:?}", s.product));
            let want = Mass {
                area: p.area_mm2,
                volume: p.volume_mm3,
                centroid: p.centroid_mm,
            };
            let got = mass_of(&s.brep, s.brep.solid_ids().next().unwrap());
            let rel = if has_bspline(stem) {
                MASS_OCCT_BSPLINE_REL
            } else {
                MASS_ONSHAPE_REL
            }
            .ratio()
            .value();
            print_row(stem, &s.product, "Onshape", &got, &want);
            assert!(
                mass_within(&got, &want, rel),
                "{stem} / {}: {got:?} vs Onshape {want:?}",
                s.product
            );
        }
    }
}

/// `<stem>.props.json` entries in file order, so a duplicate product key survives (a map would collapse it).
struct PropsEntries(Vec<(String, Props)>);

impl<'de> Deserialize<'de> for PropsEntries {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = PropsEntries;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a map from product name to Onshape properties")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut m: A,
            ) -> Result<Self::Value, A::Error> {
                let mut out = Vec::new();
                while let Some(kv) = m.next_entry::<String, Props>()? {
                    out.push(kv);
                }
                Ok(PropsEntries(out))
            }
        }
        d.deserialize_map(V)
    }
}

/// Every record is used by exactly one solid: the record keys and the solid product names are the same set, each once.
fn one_to_one(keys: &[&str], products: &[&str]) -> Result<(), String> {
    let mut k = keys.to_vec();
    let mut p = products.to_vec();
    k.sort_unstable();
    p.sort_unstable();
    if k == p && !k.windows(2).any(|w| w[0] == w[1]) {
        return Ok(());
    }
    Err(format!("Onshape keys {k:?} vs solid products {p:?}"))
}

/// Plan #965 O5 support: each `props.json` matches its fixture's solids one to one (no unused entry, no duplicate key,
/// no solid without an entry).
///
/// oracle: fixture `fixtures/step/<stem>.props.json`, the user's Onshape mass properties (E3-11)
#[test]
fn onshape_records_match_the_solids_one_to_one() {
    for stem in STEMS {
        let model = read_solids(stem);
        let path = fixtures().join(format!("{stem}.props.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let entries: PropsEntries =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let keys: Vec<&str> = entries.0.iter().map(|(k, _)| k.as_str()).collect();
        let products: Vec<&str> = model.solids.iter().map(|s| s.product.as_str()).collect();
        if let Err(e) = one_to_one(&keys, &products) {
            panic!("{stem}: {e}");
        }
        // A duplicate key, an unused key and a missing key each fail (the checker, on a copy, not a fixture file).
        let mut dup = keys.clone();
        dup.push(keys[0]);
        assert!(one_to_one(&dup, &products).is_err(), "{stem}: duplicate");
        let mut unused = keys.clone();
        unused.push("unused product");
        assert!(one_to_one(&unused, &products).is_err(), "{stem}: unused");
        assert!(
            one_to_one(&keys[1..], &products).is_err(),
            "{stem}: missing"
        );
        // A product that repeats, with a record key repeating as often, still fails.
        assert!(
            one_to_one(&["a", "a"], &["a", "a"]).is_err(),
            "{stem}: repeated on both sides"
        );
    }
}

/// Plan #1569 O2: a cone with radius 0 at its placement (Gmsh `occ` `addCone`, `fixtures/step/apex.py`) reads: its
/// face and edge counts, bbox, area and volume match the `step_import` records, and it validates.
///
/// The mass compares at `MASS_OCCT_BSPLINE_REL`: ADR-0029 classes a solid with a fitted pcurve (the base disk's
/// circle pcurve on its plane) at that tier.
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/apex.oracle.json`, `apex.mass.json`, ADR-0004)
#[test]
fn apex_matches_the_oracle() {
    let stem = "apex";
    let model = read_solids(stem);
    for s in &model.solids {
        let report = s.brep.validate();
        assert!(report.is_pass(), "{stem}: {report}");
    }
    let r = record(stem);
    let summary = model.summary().unwrap();
    assert_eq!(summary.free_curves, 0, "{stem}");
    assert_eq!(summary.solids.len(), r.volumes.len(), "{stem}");
    let tol = ORACLE_BBOX.length().value();
    let v = &r.volumes[0];
    let s = &summary.solids[0];
    let (lo, hi) = (xyz(s.bbox.0), xyz(s.bbox.1));
    assert_eq!(s.faces, v.faces, "{stem}: faces");
    assert_eq!(
        s.edges + s.turns,
        v.edges - v.degenerate_edges,
        "{stem}: edges"
    );
    for a in 0..3 {
        assert!((lo[a] - v.bbox.min[a]).abs() <= tol, "{stem}: bbox min {a}");
        assert!((hi[a] - v.bbox.max[a]).abs() <= tol, "{stem}: bbox max {a}");
    }
    let text = std::fs::read_to_string(fixtures().join(format!("{stem}.mass.json"))).unwrap();
    let mass: MassRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(model.solids.len(), mass.volumes.len(), "{stem}");
    let m = &mass.volumes[0];
    let got = mass_of(
        &model.solids[0].brep,
        model.solids[0].brep.solid_ids().next().unwrap(),
    );
    let want = Mass {
        area: m.area,
        volume: m.volume,
        centroid: m.centroid,
    };
    assert!(
        mass_within(&got, &want, MASS_OCCT_BSPLINE_REL.ratio().value()),
        "{stem}: {got:?} vs {want:?}"
    );
}

/// Plan #1569 O2: `apex.step` is a cone to its apex: a `CONICAL_SURFACE` of radius 0 and records that parse.
#[test]
fn apex_fixture_is_a_cone_to_its_apex() {
    let text = std::fs::read_to_string(fixtures().join("apex.step")).unwrap();
    assert!(
        text.lines()
            .any(|l| l.contains("CONICAL_SURFACE('',#") && l.contains(",0.,")),
        "no CONICAL_SURFACE of radius 0"
    );
    let r = record("apex");
    assert_eq!(r.volumes.len(), 1);
    let mass: MassRecord =
        serde_json::from_str(&std::fs::read_to_string(fixtures().join("apex.mass.json")).unwrap())
            .unwrap();
    assert_eq!(mass.volumes.len(), 1);
}

/// Plan #1752 O2, case A: a sphere octant (Gmsh `occ` `addSphere`, `fixtures/step/octant.py`) whose patch has a vertex
/// at its pole reads: face and edge counts, bbox, area and volume match the `step_import` records, and it validates.
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/octant.oracle.json`, `octant.mass.json`, ADR-0004)
#[test]
fn octant_matches_the_oracle() {
    let stem = "octant";
    let model = read_solids(stem);
    for s in &model.solids {
        let report = s.brep.validate();
        assert!(report.is_pass(), "{stem}: {report}");
    }
    let r = record(stem);
    let summary = model.summary().unwrap();
    assert_eq!(summary.free_curves, 0, "{stem}");
    assert_eq!(summary.solids.len(), r.volumes.len(), "{stem}");
    let tol = ORACLE_BBOX.length().value();
    let v = &r.volumes[0];
    let s = &summary.solids[0];
    let (lo, hi) = (xyz(s.bbox.0), xyz(s.bbox.1));
    assert_eq!(s.faces, v.faces, "{stem}: faces");
    assert_eq!(
        s.edges + s.turns,
        v.edges - v.degenerate_edges,
        "{stem}: edges"
    );
    for a in 0..3 {
        assert!((lo[a] - v.bbox.min[a]).abs() <= tol, "{stem}: bbox min {a}");
        assert!((hi[a] - v.bbox.max[a]).abs() <= tol, "{stem}: bbox max {a}");
    }
    let text = std::fs::read_to_string(fixtures().join(format!("{stem}.mass.json"))).unwrap();
    let mass: MassRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(model.solids.len(), mass.volumes.len(), "{stem}");
    let m = &mass.volumes[0];
    let got = mass_of(
        &model.solids[0].brep,
        model.solids[0].brep.solid_ids().next().unwrap(),
    );
    let want = Mass {
        area: m.area,
        volume: m.volume,
        centroid: m.centroid,
    };
    assert!(
        mass_within(&got, &want, MASS_OCCT_REL.ratio().value()),
        "{stem}: {got:?} vs {want:?}"
    );
}

/// The two-tier box of spec E3-06 "Bounding box", as `cooke_matches_the_oracle` applies it: rumi's box is within
/// `ORACLE_BBOX_TESS` of the record's `tessellation_bbox` and inside the loose `bbox` by `ORACLE_BBOX`; the loose
/// box alone when the record has no `tessellation_bbox`.
fn two_tier_bbox(stem: &str, (lo, hi): ([f64; 3], [f64; 3]), v: &Volume) {
    let (tess, loose) = (
        ORACLE_BBOX_TESS.length().value(),
        ORACLE_BBOX.length().value(),
    );
    let t = v.tessellation_bbox.as_ref().unwrap_or(&v.bbox);
    for a in 0..3 {
        assert!(
            (lo[a] - t.min[a]).abs() <= tess,
            "{stem}: tess bbox min {a}"
        );
        assert!(
            (hi[a] - t.max[a]).abs() <= tess,
            "{stem}: tess bbox max {a}"
        );
        assert!(lo[a] >= v.bbox.min[a] - loose, "{stem}: bbox min {a}");
        assert!(hi[a] <= v.bbox.max[a] + loose, "{stem}: bbox max {a}");
    }
}

/// One fixture of plan #1752 against its `step_import` records: the same checks as `octant_matches_the_oracle`, with
/// the mass tolerance the case's class takes.
fn matches_the_records(stem: &str, mass_rel: f64) {
    let model = read_solids(stem);
    for s in &model.solids {
        let report = s.brep.validate();
        assert!(report.is_pass(), "{stem}: {report}");
    }
    let r = record(stem);
    let summary = model.summary().unwrap();
    assert_eq!(summary.free_curves, 0, "{stem}");
    assert_eq!(summary.solids.len(), r.volumes.len(), "{stem}");
    let v = &r.volumes[0];
    let s = &summary.solids[0];
    assert_eq!(s.faces, v.faces, "{stem}: faces");
    assert_eq!(
        s.edges + s.turns,
        v.edges - v.degenerate_edges,
        "{stem}: edges"
    );
    two_tier_bbox(stem, (xyz(s.bbox.0), xyz(s.bbox.1)), v);
    let text = std::fs::read_to_string(fixtures().join(format!("{stem}.mass.json"))).unwrap();
    let mass: MassRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(model.solids.len(), mass.volumes.len(), "{stem}");
    let m = &mass.volumes[0];
    let got = mass_of(
        &model.solids[0].brep,
        model.solids[0].brep.solid_ids().next().unwrap(),
    );
    let want = Mass {
        area: m.area,
        volume: m.volume,
        centroid: m.centroid,
    };
    assert!(
        mass_within(&got, &want, mass_rel),
        "{stem}: {got:?} vs {want:?}"
    );
}

/// Plan #1752 O3, case B: the cylinder fillet face of NIST FTC 7 ap242-e2 as a small solid
/// (`fixtures/step/seam_fillet.py`), its loop across the cylinder's `u = 0` with B-spline edges: face and edge
/// counts, bbox, area and volume match the `step_import` records, and it validates.
///
/// The mass compares at `MASS_OCCT_BSPLINE_REL`, not `MASS_OCCT_REL`: ADR-0030 classes a solid with a fitted pcurve
/// at that tier.
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/seam_fillet.oracle.json`, `seam_fillet.mass.json`, ADR-0004)
#[test]
fn seam_fillet_matches_the_oracle() {
    matches_the_records("seam_fillet", MASS_OCCT_BSPLINE_REL.ratio().value());
}

/// Plan #1752 O3, case C: a quarter cylinder (`fixtures/step/closure_gap.py`) whose cylinder face has 4 edges, two
/// cubic B-spline arcs lying up to 2.5e-3 mm off the surface (declared uncertainty 5e-3 mm) and a fitted loop that
/// misses closing by 3.1e-3 mm, as NIST FTC 11 ap242-e2's does: face and edge counts, bbox, area and volume match
/// the `step_import` records, and it validates.
///
/// The mass compares at `MASS_OCCT_BSPLINE_REL`: ADR-0030 classes a solid with a fitted pcurve at that tier.
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/closure_gap.oracle.json`, `closure_gap.mass.json`, ADR-0004)
#[test]
fn closure_gap_matches_the_oracle() {
    matches_the_records("closure_gap", MASS_OCCT_BSPLINE_REL.ratio().value());
}

/// Plan #1752 O3, case D: a cylinder whose band is a rational B-spline surface closed one way and bounded by two
/// `FACE_BOUND`s (`fixtures/step/band.py`, as NIST CTC 2 ap203's): face and edge counts, bbox, area and volume match
/// the `step_import` records, and it validates.
///
/// The mass compares at `MASS_OCCT_BSPLINE_REL`: ADR-0030 classes a solid with a B-spline face at that tier, and
/// OCCT's own mass of this band is off its closed form by a few parts in 1e4 (centroid x 0.013 mm).
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/band.oracle.json`, `band.mass.json`, ADR-0004)
#[test]
fn band_matches_the_oracle() {
    matches_the_records("band", MASS_OCCT_BSPLINE_REL.ratio().value());
}

/// Plan #1914 O2, case F: a square pyramid whose four sides are degree 1 x 2 B-spline surfaces with their `u = 0`
/// row collapsed onto the apex, as NIST CTC 2 ap242-e2 face #2891 is (`fixtures/step/pole_row.py`): face and edge
/// counts, bbox, area and volume match the `step_import` records, and it validates.
///
/// The mass compares at `MASS_OCCT_BSPLINE_REL`: ADR-0030 classes a solid with a B-spline face at that tier.
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/pole_row.oracle.json`, `pole_row.mass.json`, ADR-0004)
#[test]
fn pole_row_matches_the_oracle() {
    matches_the_records("pole_row", MASS_OCCT_BSPLINE_REL.ratio().value());
}

/// Plan #1914 O3, case G: a cylinder whose band is a rational B-spline surface closed one way, 14 mm tall so both rims
/// lie inside it, the rims' vertices at 0.6 and 1.2 rad round the closed direction, as NIST CTC 2 ap203's are
/// (`fixtures/step/band_skew.py`): OCCT reads 3 faces and 4 edges (the seam, and a split of the second rim). Face and
/// edge counts, bbox, area and volume match the `step_import` records, and it validates.
///
/// The mass compares at `MASS_OCCT_BSPLINE_REL`: ADR-0030 classes a solid with a B-spline face at that tier.
///
/// oracle: reference OCCT through Gmsh's `occ` kernel (`fixtures/step/band_skew.oracle.json`, `band_skew.mass.json`, ADR-0004)
#[test]
fn band_skew_matches_the_oracle() {
    matches_the_records("band_skew", MASS_OCCT_BSPLINE_REL.ratio().value());
}
