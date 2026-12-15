//! Plan #2470 item #2481, a measurement: meshes every solid of a STEP alone with the in-house pipeline and prints one
//! line per solid.
//!
//! ```text
//! cargo run --release -p rumi-mesh-inhouse --example solids -- fixtures/step/triplet.step 1.0 [--only "Lens 1"] [--sized | --band]
//! ```
//!
//! The production path, each stage timed on its own line as it ends: `recover_split` with `RESTORE_SPLIT_ROUNDS`
//! (`<name>: recover_split 12.3 s`), then `refine_frozen_sized` (`<name>: refine_frozen_sized 45.6 s`), then `improve`
//! (`<name>: improve 789.0 s`), then the interior edges' (edges of no boundary triangle) maximum, p95 and median over `h`
//! with the longest surface edge's. `--sized` sizes the interior with a bound of `h`, `--band` with sqrt 2 `h` (what
//! `mesh_solids` passes, ADR-0071); with neither the stage is rule v2's `refine_frozen` and prints under that name.
//!
//! Each line: `<product>: Ok, nodes N, tets M, exception E of T, min dihedral D (outside the exception D', annuli A),
//! under 15 deg U, boundary B, annulus min angle G, size share S, wall W s` (an error prints `<product>: <error>`).
//! `W` is the wall seconds of the three stages together. `M` is the improved mesh's tet count. `E` is the number of tets of `refine_frozen`'s exception (`improve` leaves
//! none) and `T` the frozen mesh's tet count; `D'` is the minimum over the improved tets with no vertex among that exception's vertices (node ids are
//! kept by `improve`); `U` is the number of improved tets under 15 degrees; `B` is `same` when the improved mesh's
//! boundary triangles and their nodes equal the frozen mesh's bit for bit, else `differs`. Degrees; `S` is the share of
//! the tets' edges within 1/sqrt(2) to sqrt(2) of `h`; `A` is the minimum dihedral of the tets with a vertex on an
//! overlay annulus and `G` the minimum triangle angle of the overlaid triangles, both `-` for a solid that bonds nothing.
//! A STEP whose file name starts with `Cooke` is meshed one solid at a time with no overlay (its assembly is
//! Gmsh-only); any other STEP with more than one solid is overlaid first (`interface::overlay`), so each solid is
//! meshed on its overlaid surface. `--only <product>` meshes just that solid (the dev-profile wall time).
//! No test, constant or production code: a record, not a gate.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE, RESTORE_SPLIT_ROUNDS};
use rumi_core::units::{Angle, Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_inhouse::interface::overlay;
use rumi_mesh_surf::{Params, Sizing};
use rumi_mesh_tet::{
    DEFAULT_RADIUS_EDGE, improve, recover_split, refine_frozen, refine_frozen_sized,
};
use rumi_validate::{BrepChecks, Check, Validate};

type V3 = [f64; 3];

fn v(p: Point3) -> V3 {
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

/// The six dihedral angles of a tet in degrees (angle between the outward normals of the two faces at an edge,
/// subtracted from 180).
fn dihedrals(p: [V3; 4]) -> [f64; 6] {
    let mut n = [[0.0; 3]; 4];
    for (i, ni) in n.iter_mut().enumerate() {
        let f: Vec<V3> = (0..4).filter(|&j| j != i).map(|j| p[j]).collect();
        let mut c = cross(sub(f[1], f[0]), sub(f[2], f[0]));
        if dot(c, sub(f[0], p[i])) < 0.0 {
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

fn min_angle(t: [V3; 3]) -> f64 {
    (0..3)
        .map(|i| {
            let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
            let (u, w) = (sub(b, a), sub(c, a));
            (dot(u, w) / (norm(u) * norm(w)))
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees()
        })
        .fold(f64::INFINITY, f64::min)
}

fn show(x: Option<f64>) -> String {
    x.map_or("-".into(), |x| format!("{x:.1}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(path), Some(h)) = (
        args.first(),
        args.get(1).and_then(|s| s.parse::<f64>().ok()),
    ) else {
        eprintln!("usage: solids <file.step> <h mm> [--only <product>] [--sized | --band]");
        std::process::exit(2);
    };
    let only = args
        .iter()
        .position(|a| a == "--only")
        .and_then(|i| args.get(i + 1));
    let sized = args.iter().any(|a| a == "--sized" || a == "--band");
    // `--band`: the size bound is sqrt(2) h, the top of the unit-mesh band.
    let bound = if args.iter().any(|a| a == "--band") {
        Length::new(h * std::f64::consts::SQRT_2)
    } else {
        Length::new(h)
    };
    let stem = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let cooke = stem.starts_with("Cooke");
    let import = if cooke { IMPORT_COOKE } else { IMPORT_BOOLEAN };
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let model =
        rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{path}: {e}"));
    let max_edge = Length::new(h);
    let params = Params {
        sizing: Some(Sizing {
            max_edge,
            min_angle: Angle::new(20.0_f64.to_radians()),
        }),
        ..Params::default()
    };

    let mut surfaces: Vec<Result<SurfaceMesh, String>> = model
        .solids
        .iter()
        .map(|s| {
            let id = s.brep.solid_ids().next().ok_or("no shell")?;
            rumi_mesh_surf::mesh(&s.brep, id, &params).map_err(|e| e.to_string())
        })
        .collect();
    let mut bonds = Vec::new();
    if !cooke && model.solids.len() > 1 && surfaces.iter().all(Result::is_ok) {
        let meshes: Vec<SurfaceMesh> = surfaces.iter().map(|s| s.clone().unwrap()).collect();
        match overlay(&meshes, max_edge) {
            Ok(o) => {
                bonds = o.bonds;
                surfaces = o.meshes.into_iter().map(Ok).collect();
            }
            Err(e) => {
                println!("overlay: {e}");
                return;
            }
        }
    }

    for (k, solid) in model.solids.iter().enumerate() {
        if only.is_some_and(|o| *o != solid.product) {
            continue;
        }
        let name = &solid.product;
        let surface = match &surfaces[k] {
            Ok(s) => s,
            Err(e) => {
                println!("{name}: surface: {e}");
                continue;
            }
        };
        // Annulus nodes and triangles of this solid's side of every bond.
        let mut annulus_nodes = BTreeSet::new();
        let mut annulus_angle: Option<f64> = None;
        for b in &bonds {
            let side = if b.a.0 == k {
                0
            } else if b.b.0 == k {
                1
            } else {
                continue;
            };
            for (ta, tb) in &b.shared {
                let t = if side == 0 { ta } else { tb };
                annulus_nodes.extend(t.iter().copied());
                let c = t.map(|i| v(surface.nodes[i]));
                let a = min_angle(c);
                annulus_angle = Some(annulus_angle.map_or(a, |m: f64| m.min(a)));
            }
        }

        let start = Instant::now();
        let max_nodes = surface.nodes.len().saturating_mul(100);
        let run = || -> Result<(rumi_mesh_tet::Frozen, rumi_mesh_tet::Improved), String> {
            let t = Instant::now();
            let r = recover_split(surface, &[], RESTORE_SPLIT_ROUNDS)
                .map_err(|e| format!("recover_split: {e}"))?;
            println!("{name}: recover_split {:.1} s", t.elapsed().as_secs_f64());
            let t = Instant::now();
            let (stage, f) = if sized {
                (
                    "refine_frozen_sized",
                    refine_frozen_sized(&r, DEFAULT_RADIUS_EDGE, bound, max_nodes),
                )
            } else {
                (
                    "refine_frozen",
                    refine_frozen(&r, DEFAULT_RADIUS_EDGE, max_nodes),
                )
            };
            let f = f.map_err(|e| format!("{stage}: {e}"))?;
            println!("{name}: {stage} {:.1} s", t.elapsed().as_secs_f64());
            let t = Instant::now();
            let i = improve(&f.refined, max_nodes).map_err(|e| format!("improve: {e}"))?;
            println!("{name}: improve {:.1} s", t.elapsed().as_secs_f64());
            Ok((f, i))
        };
        let (frozen, improved) = match run() {
            Ok(x) => x,
            Err(e) => {
                println!("{name}: {e}, wall {:.1} s", start.elapsed().as_secs_f64());
                continue;
            }
        };
        let wall = start.elapsed().as_secs_f64();
        let mesh = &improved.refined.mesh;
        let report = mesh.validate();
        let ok = report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c));
        let fmesh = &frozen.refined.mesh;
        let exc_nodes: BTreeSet<usize> = frozen
            .refined
            .exception
            .iter()
            .flat_map(|&i| fmesh.tets[i])
            .collect();
        let same_boundary = mesh.boundary == fmesh.boundary
            && mesh.boundary.values().flatten().flatten().all(|&j| {
                v(mesh.nodes[j]).map(f64::to_bits) == v(fmesh.nodes[j]).map(f64::to_bits)
            });
        let mut under15 = 0usize;

        let (mut all, mut outside, mut annuli) = (f64::INFINITY, f64::INFINITY, None::<f64>);
        let (mut near, mut edges) = (0usize, 0usize);
        for t in &mesh.tets {
            let p = t.map(|j| v(mesh.nodes[j]));
            let d = dihedrals(p).into_iter().fold(f64::INFINITY, f64::min);
            all = all.min(d);
            if !t.iter().any(|j| exc_nodes.contains(j)) {
                outside = outside.min(d);
            }
            if d < 15.0 {
                under15 += 1;
            }
            if t.iter().any(|j| annulus_nodes.contains(j)) {
                annuli = Some(annuli.map_or(d, |m| m.min(d)));
            }
            for a in 0..4 {
                for b in a + 1..4 {
                    let len = norm(sub(p[a], p[b]));
                    edges += 1;
                    if (h / 2f64.sqrt()..=h * 2f64.sqrt()).contains(&len) {
                        near += 1;
                    }
                }
            }
        }
        let on_surface: BTreeSet<[usize; 2]> = mesh
            .boundary
            .values()
            .flatten()
            .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        let mut inner: Vec<f64> = Vec::new();
        let mut seen: BTreeSet<[usize; 2]> = BTreeSet::new();
        for t in &mesh.tets {
            for a in 0..4 {
                for b in a + 1..4 {
                    let e = [t[a].min(t[b]), t[a].max(t[b])];
                    if !on_surface.contains(&e) && seen.insert(e) {
                        inner.push(norm(sub(v(mesh.nodes[e[0]]), v(mesh.nodes[e[1]]))) / h);
                    }
                }
            }
        }
        inner.sort_by(f64::total_cmp);
        let outer = on_surface
            .iter()
            .map(|e| norm(sub(v(mesh.nodes[e[0]]), v(mesh.nodes[e[1]]))) / h)
            .fold(0.0, f64::max);
        let pick = |q: f64| {
            inner
                .get(((inner.len() as f64 - 1.0) * q) as usize)
                .copied()
                .unwrap_or(f64::NAN)
        };
        println!(
            "{name}: edges over h: interior max {:.2}, p95 {:.2}, median {:.2}; surface max {outer:.2}",
            pick(1.0),
            pick(0.95),
            pick(0.5)
        );
        let state = if ok { "Ok" } else { "Ok but fails a check" };
        println!(
            "{name}: {state}, nodes {}, tets {}, exception {} of {}, min dihedral {all:.1} (outside the exception {outside:.1}, annuli {}), under 15 deg {under15}, boundary {}, annulus min angle {}, size share {:.2}, wall {wall:.1} s",
            mesh.nodes.len(),
            mesh.tets.len(),
            frozen.refined.exception.len(),
            fmesh.tets.len(),
            show(annuli),
            if same_boundary { "same" } else { "differs" },
            show(annulus_angle),
            near as f64 / edges as f64,
        );
        if !ok {
            println!("{name}: {report}");
        }
    }
}
