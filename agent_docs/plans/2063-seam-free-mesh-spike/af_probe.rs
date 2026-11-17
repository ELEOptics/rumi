//! Plan #2063 scratch probe, run only in the `git archive` copy `run.sh` makes (never built by the workspace).
//!
//! `counts_print` (item #2066): per solid of each named file, the seam-free B-rep beside today's, the count rule of
//! the plan, and per face its index, surface kind and box in both columns. One test function, so one thread; the two
//! columns come from one build (`rumi_step::read` and the patched `rumi_step::read_seam_free`).
//!
//! `q3_print` (item #2067): the same two columns meshed by `rumi_mesh_surf::mesh` (the seam-free one through the
//! patched `face::triangulate`, the cut): per full-turn face its area against its reference and the nodes and
//! triangles in both columns, per solid `Check::SURFACE` and the mesh area and volume against `.mass.json`. A mesh
//! refusal is printed whole, with the (u, v) spade refused.
//!
//! `mass_print` (item #2069): per solid of each named file, `rumi_brep::mass::properties` on the seam-free B-rep (the
//! patched `mass.rs`, which gives a face whose loops close by a whole period the cut's term) beside today's and the
//! OCCT volume's, and the residual as `rumi-step`'s `fixtures.rs` computes it (the largest of area, volume and each
//! centroid coordinate, each as `|got - want| / max(1, |want|)`) against the bound that file has today.
//!
//! Files come from `RUMI_AF_FILES` (space-separated stems of `fixtures/step`, `cooke` for the Cooke triplet).

use std::collections::HashSet;
use std::path::PathBuf;

use rumi_brep::{Brep, BrepChecker};
use rumi_core::tolerance::{
    DistTol, IMPORT_BOOLEAN, IMPORT_COOKE, MASS_OCCT_BSPLINE_REL, MASS_OCCT_REL, MESH_OCCT_REL,
    ORACLE_BBOX, ORACLE_BBOX_TESS,
};
use rumi_core::units::{Param, Point3};
use rumi_step::topology::{SolidProbe, read_seam_free, take_probe};
use rumi_step::{StepModel, read};
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::{BrepChecks, Check, Validate};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct BBox {
    min: [f64; 3],
    max: [f64; 3],
}

#[derive(Debug, Deserialize)]
struct Volume {
    faces: usize,
    edges: usize,
    degenerate_edges: usize,
    bbox: BBox,
    tessellation_bbox: Option<BBox>,
}

#[derive(Debug, Deserialize)]
struct Record {
    volumes: Vec<Volume>,
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

/// The box of a face's surface patch over a 129 x 129 grid of its domain (not `rumi_brep::query`, which the plan
/// does not run on a seam-free face). A grid step of a full turn is 2.8 degrees, so two columns that cut the turn
/// at different angles agree to R * (1 - cos 1.4 degrees) = 0.0003 R.
fn face_box(brep: &Brep, face: usize) -> [[f64; 3]; 2] {
    let f = &brep.faces()[face];
    let s = brep.surface(f.surface);
    let ((u0, u1), (v0, v1)) = s.domains();
    let mut b = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    const N: usize = 128;
    for i in 0..=N {
        for j in 0..=N {
            let u = u0.value() + (u1.value() - u0.value()) * i as f64 / N as f64;
            let v = v0.value() + (v1.value() - v0.value()) * j as f64 / N as f64;
            if let Ok(p) = s.evaluate(Param::new(u), Param::new(v)) {
                let p = xyz(p);
                for a in 0..3 {
                    b[0][a] = b[0][a].min(p[a]);
                    b[1][a] = b[1][a].max(p[a]);
                }
            }
        }
    }
    b
}

fn edges_of(brep: &Brep) -> usize {
    brep.trims()
        .iter()
        .filter_map(|t| t.edge)
        .collect::<HashSet<_>>()
        .len()
}

fn fmt_box(b: [[f64; 3]; 2]) -> String {
    format!(
        "[{:.3} {:.3} {:.3}] [{:.3} {:.3} {:.3}]",
        b[0][0], b[0][1], b[0][2], b[1][0], b[1][1], b[1][2]
    )
}

type Column = (Result<StepModel, String>, Vec<SolidProbe>);

/// One column: its model (or why it failed) and the reader's
/// per-solid data.
fn column(bytes: &[u8], import: DistTol, seam_free: bool) -> Column {
    let _ = take_probe();
    let model = if seam_free {
        read_seam_free(bytes, import, BrepChecks)
    } else {
        read(bytes, import, BrepChecks)
    };
    // `build()` runs the checker only in debug builds and `run.sh` runs `--release`, so run `BrepChecks` here.
    let model = model.and_then(|m| {
        for (k, s) in m.solids.iter().enumerate() {
            if let Err(f) = BrepChecks.check(&s.brep) {
                return Err(rumi_step::Error::BadParameter {
                    id: s.instance,
                    entity: "MANIFOLD_SOLID_BREP",
                    detail: format!("solid {k} fails {f}"),
                });
            }
        }
        Ok(m)
    });
    match model {
        Ok(m) => (Ok(m), take_probe()),
        Err(e) => {
            let _ = take_probe();
            (Err(e.to_string()), Vec::new())
        }
    }
}

#[test]
fn counts_print() {
    let names = std::env::var("RUMI_AF_FILES").unwrap_or_default();
    assert!(!names.trim().is_empty(), "RUMI_AF_FILES names no file");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let (tess, loose) = (
        ORACLE_BBOX_TESS.length().value(),
        ORACLE_BBOX.length().value(),
    );
    for name in names.split_whitespace() {
        let (stem, import) = if name == "cooke" {
            ("Cooke Triplet Barrel Demo", IMPORT_COOKE)
        } else {
            (name, IMPORT_BOOLEAN)
        };
        let bytes = std::fs::read(dir.join(format!("{stem}.step"))).unwrap();
        let record: Record = serde_json::from_str(
            &std::fs::read_to_string(dir.join(format!("{stem}.oracle.json"))).unwrap(),
        )
        .unwrap();
        let today = column(&bytes, import, false);
        let free = column(&bytes, import, true);
        let cols = [("today", &today), ("seam-free", &free)];
        for (label, (model, _)) in cols {
            if let Err(why) = model {
                println!("{name} / {label}: read FAILED: {why}");
            }
        }
        // The oracle volume of each solid is found by box, as `rumi-step`'s `cooke_matches_the_oracle` does, from
        // today's column (a solid's box is the same in both).
        let Ok(today_model) = &today.0 else { continue };
        let mut unmatched: Vec<&Volume> = record.volumes.iter().collect();
        let mut oracle_of = Vec::new();
        for s in &today_model.solids {
            let solid = s.brep.solid_ids().next().unwrap();
            let (lo, hi) = rumi_brep::query::bbox(&s.brep, solid)
                .map_or(([0.0; 3], [0.0; 3]), |b| (xyz(b.0), xyz(b.1)));
            let at = unmatched.iter().position(|v| {
                let t = v.tessellation_bbox.as_ref().unwrap_or(&v.bbox);
                (0..3).all(|a| {
                    (lo[a] - t.min[a]).abs() <= tess
                        && (hi[a] - t.max[a]).abs() <= tess
                        && lo[a] >= v.bbox.min[a] - loose
                        && hi[a] <= v.bbox.max[a] + loose
                })
            });
            oracle_of.push(at.map(|i| unmatched.remove(i)));
        }
        for (k, want) in oracle_of.iter().enumerate() {
            let Some(want) = want else {
                println!("{name} / solid {k}: no OCCT volume has its box");
                continue;
            };
            let target = want.edges - want.degenerate_edges;
            for (label, (model, probe)) in cols {
                let Ok(model) = model else { continue };
                let (Some(s), Some(p)) = (model.solids.get(k), probe.get(k)) else {
                    println!("{name} / solid {k} / {label}: no such solid");
                    continue;
                };
                let faces = s.brep.faces().len();
                let edges = edges_of(&s.brep);
                let full: Vec<usize> = p.faces.iter().map(|f| f.1).collect();
                let turn_faces = full.iter().filter(|d| **d > 0).count();
                let dirs = full.iter().sum::<usize>();
                let add = if label == "today" { 0 } else { dirs };
                let holds = faces == want.faces && edges + add == target;
                let sum = if label == "today" {
                    format!(
                        "edges {edges} ({} split) = {} - {}",
                        p.splits, want.edges, want.degenerate_edges
                    )
                } else {
                    format!(
                        "edges {edges} ({} split) + {dirs} = {} - {}",
                        p.splits, want.edges, want.degenerate_edges
                    )
                };
                println!(
                    "{name} / solid {k} / {label}: read ok; faces {faces} = {}; {sum}; {}; full-turn faces {turn_faces}, closed directions {dirs}",
                    want.faces,
                    if holds { "holds" } else { "breaks" }
                );
            }
            // Per face: index, kind and box in both columns, and whether they are the same face.
            if let (Ok(a), Ok(b)) = (&free.0, &today.0)
                && let (Some(sa), Some(sb), Some(pa), Some(pb)) = (
                    a.solids.get(k),
                    b.solids.get(k),
                    free.1.get(k),
                    today.1.get(k),
                )
            {
                if sa.brep.faces().len() != sb.brep.faces().len() {
                    println!(
                        "{name} / solid {k}: face counts differ between the columns: FACE INDEX MISMATCH"
                    );
                    continue;
                }
                for i in 0..sa.brep.faces().len() {
                    let (ba, bb) = (face_box(&sa.brep, i), face_box(&sb.brep, i));
                    let near = (0..3).all(|c| {
                        (ba[0][c] - bb[0][c]).abs() <= 0.01 && (ba[1][c] - bb[1][c]).abs() <= 0.01
                    });
                    let same = pa.faces[i].0 == pb.faces[i].0 && near;
                    println!(
                        "{name} / solid {k} / face {i}: {}; closed directions {}; seam-free box {}; today box {}; {}",
                        pa.faces[i].0,
                        pa.faces[i].1,
                        fmt_box(ba),
                        fmt_box(bb),
                        if same {
                            "same face"
                        } else {
                            "FACE INDEX MISMATCH"
                        }
                    );
                }
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct MassRecord {
    volumes: Vec<MassVolume>,
}

#[derive(Debug, Deserialize)]
struct MassVolume {
    area: f64,
    volume: f64,
    centroid: [f64; 3],
}

/// What one solid's mesh gave: the whole mesh, and per face (by index) its area, nodes and triangles.
struct Meshed {
    nodes: usize,
    triangles: usize,
    area: f64,
    volume: f64,
    faces: Vec<(f64, usize, usize)>,
    surface: String,
}

fn mesh_solid(brep: &Brep) -> Result<Meshed, String> {
    let solid = brep.solid_ids().next().ok_or("solid has no id")?;
    let m = mesh(brep, solid, &Params::default()).map_err(|e| e.to_string())?;
    let report = m.validate();
    let surface = if report.is_pass() && report.ran() == Check::SURFACE {
        "pass".to_string()
    } else {
        format!("FAIL: {report}")
    };
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (mut area, mut volume, mut triangles) = (0.0, 0.0, 0);
    let mut faces = Vec::new();
    let tags: Vec<String> = (0..brep.faces().len())
        .map(|i| {
            brep.faces()[i]
                .tag
                .clone()
                .unwrap_or_else(|| format!("brep:{i}"))
        })
        .collect();
    for (i, tag) in tags.iter().enumerate() {
        if tags.iter().filter(|t| *t == tag).count() > 1 {
            return Err(format!("face {i}: tag {tag} is shared, per-face figures would merge"));
        }
        let tris = m.boundary.get(tag).map_or(&[][..], Vec::as_slice);
        let (mut fa, mut used) = (0.0, HashSet::new());
        for tri in tris {
            let [a, b, c] = tri.map(|n| xyz(m.nodes[n]));
            let n = cross(sub(b, a), sub(c, a));
            fa += 0.5 * dot(n, n).sqrt();
            volume += dot(a, cross(b, c)) / 6.0;
            used.extend(tri.iter().copied());
        }
        area += fa;
        triangles += tris.len();
        faces.push((fa, used.len(), tris.len()));
    }
    Ok(Meshed {
        nodes: m.nodes.len(),
        triangles,
        area,
        volume,
        faces,
        surface,
    })
}

/// The closed form of a full-turn face of the three named files (plan "Per-face references"), mm^2, or none (the
/// Cooke's faces are referenced by today's mesher only).
fn closed_form(name: &str, kind: &str, bbox: [[f64; 3]; 2]) -> Option<f64> {
    use std::f64::consts::PI;
    match (name, kind) {
        ("sphere", "sphere") => Some(400.0 * PI),
        ("boss", "cylinder") => Some(80.0 * PI),
        // The base fillet (6, 1) spans radius 5..6, the top round (4, 1) radius 4..5.
        ("boss", "torus") if (bbox[1][0] - 6.0).abs() < 0.01 => Some(6.0 * PI * PI - 2.0 * PI),
        ("boss", "torus") if (bbox[1][0] - 5.0).abs() < 0.01 => Some(4.0 * PI * PI + 2.0 * PI),
        _ => None,
    }
}

#[test]
fn q3_print() {
    let names = std::env::var("RUMI_AF_FILES").unwrap_or_default();
    assert!(!names.trim().is_empty(), "RUMI_AF_FILES names no file");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    for name in names.split_whitespace() {
        let (stem, import, bspline) = if name == "cooke" {
            ("Cooke Triplet Barrel Demo", IMPORT_COOKE, true)
        } else {
            (name, IMPORT_BOOLEAN, false)
        };
        let rel = if bspline {
            MESH_OCCT_REL
                .ratio()
                .value()
                .max(MASS_OCCT_BSPLINE_REL.ratio().value())
        } else {
            MESH_OCCT_REL.ratio().value()
        };
        let bound = |r: f64| rel * r.abs().max(1.0);
        // Per face the plan fixes `MESH_OCCT_REL`; only the per-solid row widens `rel` for the Cooke.
        let face_bound = |r: f64| MESH_OCCT_REL.ratio().value() * r.abs().max(1.0);
        let bytes = std::fs::read(dir.join(format!("{stem}.step"))).unwrap();
        let mass: MassRecord = serde_json::from_str(
            &std::fs::read_to_string(dir.join(format!("{stem}.mass.json"))).unwrap(),
        )
        .unwrap();
        let today = column(&bytes, import, false);
        let free = column(&bytes, import, true);
        println!(
            "{name}: solid bound {rel:e}, face bound {:e}, each * max(1, |reference|), Params::default()",
            MESH_OCCT_REL.ratio().value()
        );
        for (label, (model, _)) in [("today", &today), ("seam-free", &free)] {
            if let Err(why) = model {
                println!("{name} / {label}: read FAILED: {why}");
            }
        }
        let (Ok(fm), Ok(tm)) = (&free.0, &today.0) else {
            continue;
        };
        for k in 0..fm.solids.len().min(tm.solids.len()) {
            let (sf, st) = (&fm.solids[k], &tm.solids[k]);
            let (mf, mt) = (mesh_solid(&sf.brep), mesh_solid(&st.brep));
            // Per solid.
            for (label, m) in [("today", &mt), ("seam-free", &mf)] {
                match m {
                    Err(why) => println!("{name} / solid {k} / {label}: mesh REFUSED: {why}"),
                    Ok(m) => {
                        // The OCCT volume nearest this mesh's area and volume (a mass record is not in solid order).
                        let near = mass.volumes.iter().min_by(|a, b| {
                            let d = |v: &MassVolume| {
                                ((m.area - v.area) / v.area.abs().max(1.0)).abs()
                                    + ((m.volume - v.volume) / v.volume.abs().max(1.0)).abs()
                            };
                            d(a).total_cmp(&d(b))
                        });
                        let against = near.map_or_else(
                            || "no .mass.json volume".to_string(),
                            |w| {
                                format!(
                                    "area {:.6} OCCT {:.6} diff/bound {:.3}; volume {:.6} OCCT {:.6} diff/bound {:.3}",
                                    m.area,
                                    w.area,
                                    (m.area - w.area).abs() / bound(w.area),
                                    m.volume,
                                    w.volume,
                                    (m.volume - w.volume).abs() / bound(w.volume)
                                )
                            },
                        );
                        println!(
                            "{name} / solid {k} / {label}: Check::SURFACE {}; nodes {} triangles {}; {against}",
                            m.surface, m.nodes, m.triangles
                        );
                    }
                }
            }
            // Per full-turn face.
            let Some(pf) = free.1.get(k) else { continue };
            for (i, (kind, dirs)) in pf.faces.iter().enumerate() {
                if *dirs == 0 {
                    continue;
                }
                let bx = face_box(&sf.brep, i);
                let today_of = mt.as_ref().ok().map(|m| m.faces[i]);
                let today_txt = today_of.map_or_else(
                    || "today: failed".to_string(),
                    |(_, n, t)| format!("today: nodes {n} triangles {t}"),
                );
                match &mf {
                    Err(why) => println!(
                        "{name} / solid {k} / face {i} {kind}: seam-free mesh REFUSED: {why} ({today_txt})"
                    ),
                    Ok(m) => {
                        let (area, nodes, tris) = m.faces[i];
                        let mut refs = String::new();
                        if let Some(r) = closed_form(name, kind, bx) {
                            refs += &format!(
                                "ref {r:.3} (closed form) diff/bound {:.3}",
                                (area - r).abs() / face_bound(r)
                            );
                        } else if name == "boss" && *kind == "torus" {
                            refs += "no closed form";
                        }
                        if let Some((r, _, _)) = today_of {
                            if !refs.is_empty() {
                                refs += "; ";
                            }
                            refs += &format!(
                                "ref {r:.3} (today's mesher) diff/bound {:.3}",
                                (area - r).abs() / face_bound(r)
                            );
                        }
                        println!(
                            "{name} / solid {k} / face {i} {kind}: area {area:.3} {refs}; nodes {nodes} triangles {tris} ({today_txt})"
                        );
                    }
                }
            }
        }
    }
}

/// Area, volume, centroid of one solid's `rumi_brep::mass::properties`, or why it failed.
fn mass_of(brep: &Brep) -> Result<[f64; 5], String> {
    let solid = brep.solid_ids().next().ok_or("solid has no id")?;
    let m = rumi_brep::mass::properties(brep, solid).map_err(|e| e.to_string())?;
    Ok([
        m.area.value(),
        m.volume.value(),
        m.centroid.x.value(),
        m.centroid.y.value(),
        m.centroid.z.value(),
    ])
}

/// `fixtures.rs`'s residual: the largest of `|got - want| / max(1, |want|)` over area, volume and the centroid.
fn residual(got: &[f64; 5], want: &MassVolume) -> f64 {
    let w = [
        want.area,
        want.volume,
        want.centroid[0],
        want.centroid[1],
        want.centroid[2],
    ];
    (0..5)
        .map(|i| (got[i] - w[i]).abs() / w[i].abs().max(1.0))
        .fold(0.0, f64::max)
}

#[test]
fn mass_print() {
    let names = std::env::var("RUMI_AF_FILES").unwrap_or_default();
    assert!(!names.trim().is_empty(), "RUMI_AF_FILES names no file");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    for name in names.split_whitespace() {
        let (stem, import) = if name == "cooke" {
            ("Cooke Triplet Barrel Demo", IMPORT_COOKE)
        } else {
            (name, IMPORT_BOOLEAN)
        };
        // `has_bspline` of `rumi-step`'s tests/common: the triplet, the boss, the rational file and the Cooke.
        let bspline = matches!(name, "triplet" | "boss" | "rational" | "cooke");
        let bound = if bspline {
            MASS_OCCT_BSPLINE_REL
        } else {
            MASS_OCCT_REL
        }
        .ratio()
        .value();
        let bytes = std::fs::read(dir.join(format!("{stem}.step"))).unwrap();
        let record: MassRecord = serde_json::from_str(
            &std::fs::read_to_string(dir.join(format!("{stem}.mass.json"))).unwrap(),
        )
        .unwrap();
        let today = column(&bytes, import, false);
        let free = column(&bytes, import, true);
        println!(
            "{name}: bound {bound:e} (MASS_OCCT{}_REL), residual = max over area, volume, centroid of |got - want| / max(1, |want|)",
            if bspline { "_BSPLINE" } else { "" }
        );
        for (label, (model, _)) in [("today", &today), ("seam-free", &free)] {
            if let Err(why) = model {
                println!("{name} / {label}: read FAILED: {why}");
            }
        }
        let (Ok(fm), Ok(tm)) = (&free.0, &today.0) else {
            continue;
        };
        let mut unmatched: Vec<&MassVolume> = record.volumes.iter().collect();
        for k in 0..fm.solids.len().min(tm.solids.len()) {
            let (gf, gt) = (mass_of(&fm.solids[k].brep), mass_of(&tm.solids[k].brep));
            // The free OCCT volume nearest today's result (a mass record is not in solid order), taken one to one as
            // `fixtures.rs` does. Without today's result there is nothing to match against.
            let Some(g) = gt.as_ref().ok() else {
                println!("{name} / solid {k}: no today result");
                continue;
            };
            let Some(at) = (0..unmatched.len())
                .min_by(|&a, &b| residual(g, unmatched[a]).total_cmp(&residual(g, unmatched[b])))
            else {
                println!("{name} / solid {k}: no OCCT volume left to match");
                continue;
            };
            let want = unmatched.remove(at);
            let verdict = |g: &Result<[f64; 5], String>| match g {
                Err(why) => format!("FAILED: {why}"),
                Ok(g) => {
                    let r = residual(g, want);
                    format!(
                        "residual {r:.3e} (bound {bound:e}), {}",
                        if r <= bound { "within" } else { "OVER" }
                    )
                }
            };
            let pick = |g: &Result<[f64; 5], String>, i: usize| {
                g.as_ref().map_or("failed".to_string(), |g| format!("{:.9}", g[i]))
            };
            let w = [
                want.area,
                want.volume,
                want.centroid[0],
                want.centroid[1],
                want.centroid[2],
            ];
            for (i, what) in ["area", "volume", "centroid x", "centroid y", "centroid z"]
                .iter()
                .enumerate()
            {
                println!(
                    "{name} / solid {k}: {what} rumi {} today {} OCCT {:.9}",
                    pick(&gf, i),
                    pick(&gt, i),
                    w[i]
                );
            }
            println!("{name} / solid {k}: seam-free {}", verdict(&gf));
            println!("{name} / solid {k}: today {}", verdict(&gt));
        }
    }
}
