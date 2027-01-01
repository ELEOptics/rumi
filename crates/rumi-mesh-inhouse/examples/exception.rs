//! Plan #2470 item #2530, a measurement: what the input-derived exception of spec E4-08 flags on a solid, and how
//! many of its tets under 15 degrees touch each flagged group.
//!
//! ```text
//! cargo run --release -p rumi-mesh-inhouse --example exception -- fixtures/step/triplet.step 1.0 --only lens2
//! ```
//!
//! The pipeline is `solids.rs`'s up to `refine_frozen` (`recover`, `refine_frozen`; `improve` leaves no exception, so
//! its exception and "under 15 deg" counts are `refine_frozen`'s mesh, before `improve`), 20 degree surface minimum angle, no overlay,
//! a STEP whose file name starts with `Cooke` read with `IMPORT_COOKE`). `input_exception` of
//! `rumi-mesh-tet/src/refine.rs` is private, so `flagged` below mirrors its rule from `Recovered`'s public fields
//! (`mesh.nodes`, `patches`); read it against that function if the rule changes. Per flagged group (the sorted pair of
//! face tags of an acute dihedral segment) it prints the number of segments, the smallest and largest facet angle (the
//! angle between the two faces' in-face vectors perpendicular to the segment, in degrees) and the shortfall under 90.
//! Then the acute vertices (nodes where two feature segments leave under 90 degrees), and the count of exception tets
//! under 15 degrees (dihedral) that touch each group: a tet touches a group when one of its vertices is an endpoint of
//! one of the group's segments or lies on one (the subsegment points). The groups' counts can overlap.
//! `--only <product>` meshes just that solid. No test, constant or production code: a record, not a gate.

use std::collections::{BTreeMap, BTreeSet};

use rumi_core::tolerance::{FEATURE_ANGLE, IMPORT_BOOLEAN, IMPORT_COOKE, PLANAR_SNAP};
use rumi_core::units::{Angle, Length, Point3};
use rumi_mesh_surf::{Params, Sizing};
use rumi_mesh_tet::{DEFAULT_RADIUS_EDGE, Recovered, recover, refine_frozen};
use rumi_validate::BrepChecks;

type V3 = [f64; 3];

fn v(p: &Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn acute(u: V3, w: V3) -> bool {
    dot(u, w) > PLANAR_SNAP.length().value() * norm(u).max(norm(w))
}
fn angle_between(u: V3, w: V3) -> f64 {
    (dot(u, w) / (norm(u) * norm(w)))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// The six dihedral angles of a tet in degrees.
fn dihedrals(p: [V3; 4]) -> [f64; 6] {
    let mut n = [[0.0; 3]; 4];
    for (i, ni) in n.iter_mut().enumerate() {
        let f: Vec<V3> = (0..4).filter(|&j| j != i).map(|j| p[j]).collect();
        let mut c = cross(sub(f[1], f[0]), sub(f[2], f[0]));
        // One convention for the whole tet, as `rumi-validate`'s: in this order the faces opposite 1 and 3 wind toward
        // their corner on a positive tet (all four are then outward; on a negative tet all inward, the same angles).
        // A side test per face is rounding noise on a flat tet and reads it as 180 degrees everywhere (#3318).
        if i % 2 == 1 {
            c = [-c[0], -c[1], -c[2]];
        }
        let len = norm(c);
        *ni = [c[0] / len, c[1] / len, c[2] / len];
    }
    let mut out = [0.0; 6];
    let mut k = 0;
    for i in 0..4 {
        for j in i + 1..4 {
            out[k] = 180.0 - dot(n[i], n[j]).clamp(-1.0, 1.0).acos().to_degrees();
            k += 1;
        }
    }
    out
}

/// One acute dihedral segment: its node pair, its two face tags (sorted) and its facet angle in degrees.
struct Seg {
    nodes: [u32; 2],
    tags: (String, String),
    angle: f64,
    /// Whether the rule flags it (convex and under 90 degrees); the others are convex wedges at 90 or more.
    flagged: bool,
}

/// The rule of `input_exception` in `refine.rs` (mirrored, not called: it is private): the acute dihedral segments
/// and the acute vertices of `r`.
fn flagged(r: &Recovered) -> (Vec<Seg>, BTreeSet<u32>) {
    let p: Vec<V3> = r.mesh.nodes.iter().map(v).collect();
    let mut at_edge: BTreeMap<[u32; 2], Vec<(usize, [usize; 3])>> = BTreeMap::new();
    for (i, patch) in r.patches.iter().enumerate() {
        for &t in &patch.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let e = [a.min(b) as u32, a.max(b) as u32];
                at_edge.entry(e).or_default().push((i, t));
            }
        }
    }
    let mut segs = Vec::new();
    let mut leaving: BTreeMap<u32, Vec<V3>> = BTreeMap::new();
    for (e, inc) in &at_edge {
        let outline = inc
            .iter()
            .any(|&(i, _)| inc.iter().filter(|&&(j, _)| j == i).count() == 1);
        if !outline {
            continue;
        }
        let [pa, pb] = e.map(|x| p[x as usize]);
        let normal = |t: [usize; 3]| cross(sub(p[t[1]], p[t[0]]), sub(p[t[2]], p[t[0]]));
        let feature = inc.len() != 2 || r.patches[inc[0].0].tag != r.patches[inc[1].0].tag || {
            let (n1, n2) = (normal(inc[0].1), normal(inc[1].1));
            angle_between(n1, n2).to_radians() > FEATURE_ANGLE.radians()
        };
        if !feature {
            continue;
        }
        leaving.entry(e[0]).or_default().push(sub(pb, pa));
        leaving.entry(e[1]).or_default().push(sub(pa, pb));
        if inc.len() == 2 {
            let ax = sub(pb, pa);
            let inward = |t: [usize; 3]| {
                let c = t
                    .iter()
                    .map(|&x| x as u32)
                    .find(|x| !e.contains(x))
                    .expect("a third vertex");
                let d = sub(p[c as usize], pa);
                let k = dot(d, ax) / dot(ax, ax);
                [0, 1, 2].map(|i| d[i] - ax[i] * k)
            };
            let (w, n) = (inward(inc[0].1), normal(inc[1].1));
            let convex = dot(w, n) < -PLANAR_SNAP.length().value() * norm(w) * norm(n);
            let w2 = inward(inc[1].1);
            if convex {
                let (mut a, mut b) = (
                    r.patches[inc[0].0].tag.clone(),
                    r.patches[inc[1].0].tag.clone(),
                );
                if a > b {
                    std::mem::swap(&mut a, &mut b);
                }
                segs.push(Seg {
                    nodes: *e,
                    tags: (a, b),
                    angle: angle_between(w, w2),
                    flagged: acute(w, w2),
                });
            }
        }
    }
    let vertices = leaving
        .into_iter()
        .filter(|(_, vs)| {
            vs.iter()
                .enumerate()
                .any(|(i, &u)| vs[i + 1..].iter().any(|&w| acute(u, w)))
        })
        .map(|(n, _)| n)
        .collect();
    (segs, vertices)
}

/// Whether `q` lies on the segment `a`-`b` within `PLANAR_SNAP`.
fn on_segment(q: V3, a: V3, b: V3) -> bool {
    let ab = sub(b, a);
    let t = (dot(sub(q, a), ab) / dot(ab, ab)).clamp(0.0, 1.0);
    let foot = [0, 1, 2].map(|i| a[i] + ab[i] * t);
    norm(sub(q, foot)) <= PLANAR_SNAP.length().value()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(path), Some(h)) = (
        args.first(),
        args.get(1).and_then(|s| s.parse::<f64>().ok()),
    ) else {
        eprintln!("usage: exception <file.step> <h mm> [--only <product>]");
        std::process::exit(2);
    };
    let only = args
        .iter()
        .position(|a| a == "--only")
        .and_then(|i| args.get(i + 1));
    let cooke = std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.starts_with("Cooke"));
    let import = if cooke { IMPORT_COOKE } else { IMPORT_BOOLEAN };
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let model =
        rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{path}: {e}"));
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(h),
            min_angle: Angle::new(20.0_f64.to_radians()),
        }),
        ..Params::default()
    };
    for solid in &model.solids {
        if only.is_some_and(|o| *o != solid.product) {
            continue;
        }
        let name = &solid.product;
        let Some(id) = solid.brep.solid_ids().next() else {
            println!("{name}: no shell");
            continue;
        };
        let surface = match rumi_mesh_surf::mesh(&solid.brep, id, &params) {
            Ok(s) => s,
            Err(e) => {
                println!("{name}: surface: {e}");
                continue;
            }
        };
        let max_nodes = surface.nodes.len().saturating_mul(100);
        let run = || -> Result<(Recovered, rumi_mesh_tet::Frozen), String> {
            let r = recover(&surface, &[]).map_err(|e| format!("recover: {e}"))?;
            let f = refine_frozen(&r, DEFAULT_RADIUS_EDGE, max_nodes)
                .map_err(|e| format!("refine_frozen: {e}"))?;
            Ok((r, f))
        };
        let (r, frozen) = match run() {
            Ok(x) => x,
            Err(e) => {
                println!("{name}: {e}");
                continue;
            }
        };
        let (all_segs, vertices) = flagged(&r);
        let segs: Vec<&Seg> = all_segs.iter().filter(|s| s.flagged).collect();
        let mesh = &frozen.refined.mesh;
        let exception: BTreeSet<usize> = frozen.refined.exception.iter().copied().collect();
        let pts: Vec<V3> = mesh.nodes.iter().map(v).collect();
        let low: Vec<usize> = exception
            .iter()
            .copied()
            .filter(|&i| {
                let p = mesh.tets[i].map(|j| pts[j]);
                dihedrals(p).into_iter().fold(f64::INFINITY, f64::min) < 15.0
            })
            .collect();
        println!(
            "{name}: exception {} of {} tets, {} under 15 deg, {} acute segments, {} acute vertices",
            exception.len(),
            mesh.tets.len(),
            low.len(),
            segs.len(),
            vertices.len(),
        );
        let mut groups: BTreeMap<(String, String), Vec<&Seg>> = BTreeMap::new();
        for &s in &segs {
            groups.entry(s.tags.clone()).or_default().push(s);
        }
        let mut touched_any = BTreeSet::new();
        for ((a, b), g) in &groups {
            let (lo, hi) = g.iter().fold((f64::INFINITY, 0.0_f64), |(lo, hi), s| {
                (lo.min(s.angle), hi.max(s.angle))
            });
            let ends: BTreeSet<u32> = g.iter().flat_map(|s| s.nodes).collect();
            let touching = low
                .iter()
                .filter(|&&i| {
                    mesh.tets[i].iter().any(|&j| {
                        ends.contains(&(j as u32))
                            || g.iter().any(|s| {
                                on_segment(
                                    pts[j],
                                    v(&r.mesh.nodes[s.nodes[0] as usize]),
                                    v(&r.mesh.nodes[s.nodes[1] as usize]),
                                )
                            })
                    })
                })
                .copied()
                .collect::<Vec<_>>();
            let rest: Vec<f64> = all_segs
                .iter()
                .filter(|s| !s.flagged && s.tags == (a.clone(), b.clone()))
                .map(|s| s.angle)
                .collect();
            let (rlo, rhi) = rest.iter().fold((f64::INFINITY, 0.0_f64), |(lo, hi), &x| {
                (lo.min(x), hi.max(x))
            });
            touched_any.extend(touching.iter().copied());
            println!(
                "  group {a} | {b}: {} segments, facet angle {lo:.2} to {hi:.2} deg (under 90 by {:.2} to {:.2}), {} endpoints, {} of the {} low tets touch it",
                g.len(),
                90.0 - hi,
                90.0 - lo,
                ends.len(),
                touching.len(),
                low.len(),
            );
            println!(
                "    same pair, convex but not flagged (90 or more): {} segments{}",
                rest.len(),
                if rest.is_empty() {
                    String::new()
                } else {
                    format!(", {rlo:.2} to {rhi:.2} deg")
                }
            );
        }
        let vtouch = low
            .iter()
            .filter(|&&i| mesh.tets[i].iter().any(|&j| vertices.contains(&(j as u32))))
            .count();
        println!(
            "  acute vertices {}: {} low tets touch one; low tets touching no group: {}",
            vertices.len(),
            vtouch,
            low.len() - touched_any.len()
        );
        for n in &vertices {
            let q = v(&r.mesh.nodes[*n as usize]);
            println!("    vertex {n} at ({:.4}, {:.4}, {:.4})", q[0], q[1], q[2]);
        }
    }
}
