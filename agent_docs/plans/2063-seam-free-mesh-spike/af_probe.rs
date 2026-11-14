//! Plan #2063 scratch probe, run only in the `git archive` copy `run.sh` makes (never built by the workspace).
//!
//! `counts_print` (item #2066): per solid of each named file, the seam-free B-rep beside today's, the count rule of
//! the plan, and per face its index, surface kind and box in both columns. One test function, so one thread; the two
//! columns come from one build (`rumi_step::read` and the patched `rumi_step::read_seam_free`).
//!
//! Files come from `RUMI_AF_FILES` (space-separated stems of `fixtures/step`, `cooke` for the Cooke triplet).

use std::collections::HashSet;
use std::path::PathBuf;

use rumi_brep::{Brep, BrepChecker, NoChecker};
use rumi_core::tolerance::{DistTol, IMPORT_BOOLEAN, IMPORT_COOKE, ORACLE_BBOX, ORACLE_BBOX_TESS};
use rumi_core::units::{Param, Point3};
use rumi_step::topology::{SolidProbe, read_seam_free, take_probe};
use rumi_step::{StepModel, read};
use rumi_validate::BrepChecks;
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

/// One column: its model (or why it failed, with the first failing check of an unchecked read) and the reader's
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
            let unchecked = if seam_free {
                read_seam_free(bytes, import, NoChecker)
            } else {
                read(bytes, import, NoChecker)
            };
            let why = match unchecked {
                Ok(m) => {
                    let first = m
                        .solids
                        .iter()
                        .find_map(|s| BrepChecks.check(&s.brep).err());
                    match first {
                        Some(f) => format!("{e}; unchecked read ok, first failing check: {f}"),
                        None => format!("{e}; unchecked read ok and every solid passes"),
                    }
                }
                Err(e2) => format!("{e}; unchecked read: {e2}"),
            };
            let _ = take_probe();
            (Err(why), Vec::new())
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
