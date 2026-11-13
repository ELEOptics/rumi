//! Plan #1994 question 2 probe (scratch only; `run.sh` copies this file into the scratch `crates/rumi-step/src/`,
//! and `q2.patch` adds `pub mod ad_probe;`). Never in the tree.
//!
//! Per analytic face of a file (plane, cylinder, cone, sphere, torus), the loops of its bounds walked as
//! `topology` walks them before a refusal: the `SURFACE_CURVE` / `SEAM_CURVE` unwrap, the `VERTEX_POINT`s and the
//! `EDGE_CURVE`'s `same_sense`, the `ORIENTED_EDGE` flag against the bound's, a `VERTEX_LOOP` bound. Each edge is
//! sampled through `Geometry::curve` (no healing), every sample goes through `Quadric::coords`, and `(u, v)` is
//! unwrapped around the loop (a step of more than half a period is a wrap). Not redone: the shell-wide edge-use repair
//! (it reverses a loop, which changes an area's sign, not a closure), placements (rigid), and `read`'s
//! split and synthesised seams (a seamless face's loops are measured as the file gives them).

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

use rumi_core::tolerance::{COINCIDENT, IMPORT_COOKE};
use rumi_core::units::{Param as UParam, Point3};

use crate::Error;
use crate::geometry::{Geometry, Quadric, Shape, dist};
use crate::part21::{self, Instance, Param as P};

/// Samples per edge: a full circle steps 5.6 degrees, far under the half period that would alias an unwrap.
const SAMPLES: usize = 64;

type Ix<'a> = &'a HashMap<u64, &'a Instance>;

/// One loop of one bound, unwrapped.
#[derive(Debug, Clone)]
pub struct Loop {
    pub bound: u64,
    pub outer: bool,
    /// `edges` or `vertex`.
    pub kind: &'static str,
    pub edges: usize,
    /// `(u, v)` along the loop in travel order, unwrapped (u in rad or mm, v in mm or rad; `Quadric::coords`).
    pub coords: Vec<[f64; 2]>,
    /// Whole periods the unwrapped `u` and `v` advance from first sample to last (a plane's are 0).
    pub turns: [i64; 2],
    /// Closure residual in mm after removing whole periods; `u` is scaled by the largest radius on the loop.
    pub residual: f64,
    /// The largest 3D distance between an edge's last sample and the next edge's first (cyclic), mm.
    pub joint_gap: f64,
    /// Samples at a pole or apex (lateral distance within `COINCIDENT`), where `u` is undefined.
    pub poles: usize,
    pub failure: Option<String>,
}

/// One `ADVANCED_FACE`.
#[derive(Debug, Clone)]
pub struct Face {
    pub id: u64,
    pub surface: String,
    pub same_sense: bool,
    pub loops: Vec<Loop>,
    pub failure: Option<String>,
}

/// One `MANIFOLD_SOLID_BREP`.
#[derive(Debug, Clone)]
pub struct SolidReport {
    pub id: u64,
    /// Analytic faces only.
    pub faces: Vec<Face>,
    /// Faces on any other surface (B-spline, revolution, extrusion, ...).
    pub other_faces: usize,
}

impl SolidReport {
    pub fn all_analytic(&self) -> bool {
        self.other_faces == 0
    }

    pub fn clean(&self) -> bool {
        self.faces.iter().all(|f| f.failure.is_none())
    }
}

#[derive(Debug, Clone)]
pub struct FileReport {
    pub system: String,
    pub solids: Vec<SolidReport>,
    /// File-level notes (units fallback).
    pub notes: Vec<String>,
}

fn params<'a>(ix: Ix<'a>, id: u64, name: &str) -> Result<&'a [P], String> {
    match ix.get(&id).map(|i| i.parts.as_slice()) {
        Some([p]) if p.name == name => Ok(&p.params),
        Some([p, ..]) => Err(format!("#{id} is {} not {name}", p.name)),
        _ => Err(format!("#{id} missing ({name})")),
    }
}

fn name_of<'a>(ix: Ix<'a>, id: u64) -> &'a str {
    ix.get(&id)
        .and_then(|i| i.parts.first())
        .map_or("", |p| p.name.as_str())
}

fn refer(id: u64, ps: &[P], at: usize) -> Result<u64, String> {
    match ps.get(at) {
        Some(P::Ref(r)) => Ok(*r),
        _ => Err(format!("#{id}: parameter {at} is not a reference")),
    }
}

fn refs(id: u64, ps: &[P], at: usize) -> Result<Vec<u64>, String> {
    match ps.get(at) {
        Some(P::List(items)) => items
            .iter()
            .map(|p| match p {
                P::Ref(r) => Ok(*r),
                _ => Err(format!("#{id}: parameter {at} holds a non-reference")),
            })
            .collect(),
        _ => Err(format!("#{id}: parameter {at} is not a list")),
    }
}

fn flag(id: u64, ps: &[P], at: usize) -> Result<bool, String> {
    match ps.get(at) {
        Some(P::Enum(e)) if e == "T" => Ok(true),
        Some(P::Enum(e)) if e == "F" => Ok(false),
        _ => Err(format!("#{id}: parameter {at} is not .T. or .F.")),
    }
}

/// The step from `prev` to `raw`, wrapped into `(-pi, pi]`.
fn wrap(a: f64) -> f64 {
    let w = a.rem_euclid(TAU);
    if w > PI { w - TAU } else { w }
}

const ANALYTIC: [&str; 5] = [
    "PLANE",
    "CYLINDRICAL_SURFACE",
    "CONICAL_SURFACE",
    "SPHERICAL_SURFACE",
    "TOROIDAL_SURFACE",
];

/// The samples of every oriented edge of a loop, in travel order: `bound_ori` is the `FACE_BOUND` flag.
fn walk(
    g: &Geometry,
    ix: Ix,
    uses: &[(u64, bool)],
    bound_ori: bool,
) -> Result<Vec<Vec<Point3>>, String> {
    let mut order: Vec<(u64, bool)> = uses.to_vec();
    if !bound_ori {
        order.reverse();
    }
    let mut out = Vec::new();
    for (ec, ori) in order {
        let forward = ori == bound_ori;
        let ps = params(ix, ec, "EDGE_CURVE")?;
        let (a, z) = (refer(ec, ps, 1)?, refer(ec, ps, 2)?);
        let same_sense = flag(ec, ps, 4)?;
        let mut geom = refer(ec, ps, 3)?;
        if let Some(p) = ix.get(&geom).and_then(|i| i.parts.first())
            && (p.name == "SURFACE_CURVE" || p.name == "SEAM_CURVE")
        {
            geom = refer(geom, &p.params, 1)?;
        }
        let vertex = |v: u64| -> Result<Point3, String> {
            let vps = params(ix, v, "VERTEX_POINT")?;
            g.point(refer(v, vps, 1)?).map_err(|e| format!("{e}"))
        };
        let (pa, pz) = (vertex(a)?, vertex(z)?);
        let through = if same_sense { [pa, pz] } else { [pz, pa] };
        let curve = g
            .curve(geom, through[0], through[1])
            .map_err(|e| format!("edge #{ec} curve #{geom}: {e}"))?;
        let reversed = forward != same_sense;
        let (c, d) = curve.domain();
        let mut pts = Vec::with_capacity(SAMPLES + 1);
        for k in 0..=SAMPLES {
            let s = k as f64 / SAMPLES as f64;
            let s = if reversed { 1.0 - s } else { s };
            let t = c.value() + s * (d.value() - c.value());
            pts.push(
                curve
                    .evaluate(UParam::new(t))
                    .map_err(|e| format!("edge #{ec} evaluate: {e}"))?,
            );
        }
        out.push(pts);
    }
    Ok(out)
}

/// The loop of `points` (travel order) on `q`, unwrapped and closed against itself.
fn unwrap_loop(q: &Quadric, edges: &[Vec<Point3>]) -> Loop {
    let mut pts: Vec<Point3> = edges.iter().flatten().copied().collect();
    let u_per = q.shape != Shape::Plane;
    let v_per = matches!(q.shape, Shape::Torus(..));
    let pole = |p: &Point3| u_per && q.lateral(*p) <= COINCIDENT.length().value();
    // A loop that starts at a pole or apex starts there with `u` undefined, and its first and last samples would
    // take different inherited `u`: start it at its first sample off the pole (the last sample repeats the first).
    if let Some(k) = pts.iter().position(|p| !pole(p))
        && k > 0
        && pts.len() > 1
    {
        let last = pts.len() - 1;
        let mut rotated: Vec<Point3> = pts[k..last].to_vec();
        rotated.extend_from_slice(&pts[..=k]);
        pts = rotated;
    }
    let raw: Vec<[f64; 2]> = pts.iter().map(|p| q.coords(*p)).collect();
    let poles = pts.iter().filter(|p| pole(p)).count();
    // `u` at a pole or apex is undefined: it takes the last defined one (the first defined, at the start).
    let mut u: Vec<Option<f64>> = pts
        .iter()
        .zip(&raw)
        .map(|(p, r)| (!pole(p)).then_some(r[0]))
        .collect();
    let first = u.iter().flatten().next().copied().unwrap_or(0.0);
    let mut last = first;
    for x in &mut u {
        match x {
            Some(v) => last = *v,
            None => *x = Some(last),
        }
    }
    let mut coords: Vec<[f64; 2]> = Vec::with_capacity(raw.len());
    for (k, r) in raw.iter().enumerate() {
        let ru = u[k].unwrap_or(r[0]);
        let c = match coords.last() {
            None => [ru, r[1]],
            Some(p) => [
                if u_per { p[0] + wrap(ru - p[0]) } else { ru },
                if v_per {
                    p[1] + wrap(r[1] - p[1])
                } else {
                    r[1]
                },
            ],
        };
        coords.push(c);
    }
    let (a, b) = (coords[0], coords[coords.len() - 1]);
    let (du, dv) = (b[0] - a[0], b[1] - a[1]);
    let split = |d: f64, per: bool| -> (i64, f64) {
        if per {
            let t = (d / TAU).round();
            (t as i64, d - t * TAU)
        } else {
            (0, d)
        }
    };
    let ((tu, ru), (tv, rv)) = (split(du, u_per), split(dv, v_per));
    let radius = pts.iter().map(|p| q.lateral(*p)).fold(0.0, f64::max);
    let ru_mm = if u_per { ru * radius } else { ru };
    let rv_mm = rv * q.v_scale();
    let mut joint_gap: f64 = 0.0;
    for k in 0..edges.len() {
        let next = &edges[(k + 1) % edges.len()];
        if let (Some(end), Some(start)) = (edges[k].last(), next.first()) {
            joint_gap = joint_gap.max(dist(*end, *start));
        }
    }
    Loop {
        bound: 0,
        outer: false,
        kind: "edges",
        edges: edges.len(),
        coords,
        turns: [tu, tv],
        residual: ru_mm.hypot(rv_mm),
        joint_gap,
        poles,
        failure: None,
    }
}

fn face_loops(g: &Geometry, ix: Ix, q: &Quadric, bounds: &[u64]) -> Vec<Loop> {
    let one = |b: u64| -> Result<Loop, String> {
        let outer = name_of(ix, b) == "FACE_OUTER_BOUND";
        let ps = params(
            ix,
            b,
            if outer {
                "FACE_OUTER_BOUND"
            } else {
                "FACE_BOUND"
            },
        )?;
        let lp = refer(b, ps, 1)?;
        let bound_ori = flag(b, ps, 2)?;
        let mut l = match name_of(ix, lp) {
            "EDGE_LOOP" => {
                let lps = params(ix, lp, "EDGE_LOOP")?;
                let mut uses = Vec::new();
                for oe in refs(lp, lps, 1)? {
                    let ops = params(ix, oe, "ORIENTED_EDGE")?;
                    uses.push((refer(oe, ops, 3)?, flag(oe, ops, 4)?));
                }
                if uses.is_empty() {
                    return Err(format!("loop #{lp} has no edges"));
                }
                let edges = walk(g, ix, &uses, bound_ori)?;
                unwrap_loop(q, &edges)
            }
            "VERTEX_LOOP" => {
                let lps = params(ix, lp, "VERTEX_LOOP")?;
                let v = refer(lp, lps, 1)?;
                let vps = params(ix, v, "VERTEX_POINT")?;
                let p = g
                    .point(refer(v, vps, 1)?)
                    .map_err(|e| format!("vertex #{v}: {e}"))?;
                let mut l = unwrap_loop(q, &[vec![p]]);
                l.kind = "vertex";
                l.edges = 0;
                l
            }
            other => return Err(format!("loop #{lp} is a {other}")),
        };
        l.bound = b;
        l.outer = outer;
        Ok(l)
    };
    bounds
        .iter()
        .map(|&b| {
            one(b).unwrap_or_else(|e| Loop {
                bound: b,
                outer: name_of(ix, b) == "FACE_OUTER_BOUND",
                kind: "edges",
                edges: 0,
                coords: Vec::new(),
                turns: [0, 0],
                residual: f64::NAN,
                joint_gap: f64::NAN,
                poles: 0,
                failure: Some(e),
            })
        })
        .map(|mut l| {
            // A loop closes when its unwrapped ends meet within the largest import tolerance (`IMPORT_COOKE`).
            let limit = IMPORT_COOKE.length().value();
            if l.failure.is_none() && l.residual > limit {
                l.failure = Some(format!("not closed: residual {:e} mm", l.residual));
            }
            if l.failure.is_none() && l.joint_gap > limit {
                l.failure = Some(format!("edges do not meet: gap {:e} mm", l.joint_gap));
            }
            l
        })
        .collect()
}

/// Probes every `MANIFOLD_SOLID_BREP` of a Part 21 file.
pub fn probe(bytes: &[u8]) -> Result<FileReport, Error> {
    let file = part21::parse(bytes)?;
    let mut notes = Vec::new();
    let g = match Geometry::new(&file) {
        Ok(g) => g,
        Err(e) => {
            notes.push(format!("units fell back to 1 mm / 1 rad: {e}"));
            Geometry::indexed(&file)
        }
    };
    let system = file
        .header
        .iter()
        .find(|p| p.name == "FILE_NAME")
        .and_then(|p| match p.params.get(5) {
            Some(P::Str(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
            _ => None,
        })
        .unwrap_or_else(|| "(unknown)".to_string());
    let ix = g.instances();
    let mut solids = Vec::new();
    for inst in &file.instances {
        let [part] = inst.parts.as_slice() else {
            continue;
        };
        if part.name != "MANIFOLD_SOLID_BREP" {
            continue;
        }
        let shell = refer(inst.id, &part.params, 1);
        let faces = shell.and_then(|s| {
            let sps = params(ix, s, "CLOSED_SHELL")?;
            refs(s, sps, 1)
        });
        let mut report = SolidReport {
            id: inst.id,
            faces: Vec::new(),
            other_faces: 0,
        };
        let Ok(faces) = faces else {
            // A solid whose shell cannot be read has no known faces: not all-analytic.
            report.other_faces = 1;
            solids.push(report);
            continue;
        };
        for f in faces {
            let analytic = params(ix, f, "ADVANCED_FACE").ok().and_then(|ps| {
                let sid = refer(f, ps, 2).ok()?;
                ANALYTIC
                    .contains(&name_of(ix, sid))
                    .then_some((sid, ps, name_of(ix, sid)))
            });
            let Some((sid, ps, surface)) = analytic else {
                report.other_faces += 1;
                continue;
            };
            let same_sense = flag(f, ps, 3).unwrap_or(true);
            let mut face = Face {
                id: f,
                surface: surface.to_string(),
                same_sense,
                loops: Vec::new(),
                failure: None,
            };
            match (g.quadric(sid), refs(f, ps, 1)) {
                (Ok(q), Ok(bounds)) => {
                    face.loops = face_loops(&g, ix, &q, &bounds);
                    face.failure = face
                        .loops
                        .iter()
                        .find_map(|l| l.failure.clone())
                        .map(|r| format!("bound: {r}"));
                }
                (Err(e), _) => face.failure = Some(format!("surface: {e}")),
                (_, Err(e)) => face.failure = Some(e),
            }
            report.faces.push(face);
        }
        solids.push(report);
    }
    Ok(FileReport {
        system,
        solids,
        notes,
    })
}

/// One loop as printed.
fn loop_str(l: &Loop) -> String {
    let role = if l.outer { "outer" } else { "bound" };
    match &l.failure {
        Some(r) if l.coords.is_empty() => format!("{role}[FAIL {r}]"),
        _ => format!(
            "{role}[{} e={} turns=({},{}) res={:.1e} gap={:.1e} poles={}{}]",
            l.kind,
            l.edges,
            l.turns[0],
            l.turns[1],
            l.residual,
            l.joint_gap,
            l.poles,
            l.failure
                .as_ref()
                .map_or(String::new(), |r| format!(" FAIL {r}"))
        ),
    }
}

/// Prints one file's report; returns (analytic faces, loops, failed faces, solids, all-analytic solids).
fn print_file(
    label: &str,
    r: &FileReport,
    mode: u8,
    hist: &mut HashMap<String, usize>,
    fails: &mut HashMap<String, usize>,
) -> [usize; 5] {
    let solids = r.solids.len();
    let all_analytic = r.solids.iter().filter(|s| s.all_analytic()).count();
    let clean = r
        .solids
        .iter()
        .filter(|s| s.all_analytic() && s.clean())
        .count();
    let faces: usize = r.solids.iter().map(|s| s.faces.len()).sum();
    let other: usize = r.solids.iter().map(|s| s.other_faces).sum();
    let loops: usize = r
        .solids
        .iter()
        .flat_map(|s| &s.faces)
        .map(|f| f.loops.len())
        .sum();
    let failed: usize = r
        .solids
        .iter()
        .flat_map(|s| &s.faces)
        .filter(|f| f.failure.is_some())
        .count();
    println!("--- {label} [{}] ---", r.system);
    for n in &r.notes {
        println!("  note: {n}");
    }
    let all_loops = || {
        r.solids
            .iter()
            .flat_map(|s| &s.faces)
            .flat_map(|f| &f.loops)
    };
    let turned = all_loops().filter(|l| l.turns != [0, 0]).count();
    let poled = all_loops().filter(|l| l.poles > 0).count();
    let vertex = all_loops().filter(|l| l.kind == "vertex").count();
    let worst = |f: fn(&Loop) -> f64| {
        all_loops()
            .map(f)
            .filter(|x| x.is_finite())
            .fold(0.0, f64::max)
    };
    println!(
        "  solids {solids}; all-analytic {all_analytic} (no failure {clean}); analytic faces {faces}, other faces {other}; loops {loops} (with a turn {turned}, at a pole {poled}, vertex {vertex}); failed faces {failed}; largest residual {:.1e} mm, joint gap {:.1e} mm",
        worst(|l| l.residual),
        worst(|l| l.joint_gap)
    );
    for s in &r.solids {
        for f in &s.faces {
            // `RUMI_Q2_FACES=all` prints every face, `notable` adds those with a turn, a pole or a vertex loop; else failed faces.
            let notable = f.failure.is_some()
                || f.loops
                    .iter()
                    .any(|l| l.turns != [0, 0] || l.poles > 0 || l.kind == "vertex");
            for l in &f.loops {
                if l.failure.is_none() {
                    let key = format!(
                        "{} {} turns=({},{}){}",
                        f.surface,
                        if l.outer { "outer" } else { "bound" },
                        l.turns[0],
                        l.turns[1],
                        if l.kind == "vertex" {
                            " vertex-loop"
                        } else {
                            ""
                        }
                    );
                    *hist.entry(key).or_default() += 1;
                }
            }
            if let Some(r) = &f.failure {
                let class = r.split(':').take(2).collect::<Vec<_>>().join(":");
                let class: String = class
                    .chars()
                    .filter(|c| !c.is_ascii_digit() && *c != '#')
                    .collect();
                *fails
                    .entry(class.split(" residual").next().unwrap_or("").to_string())
                    .or_default() += 1;
            }
            if !(mode >= 2 || (mode == 1 && notable) || f.failure.is_some()) {
                continue;
            }
            let loops = f.loops.iter().map(loop_str).collect::<Vec<_>>().join(" ");
            let fail = f
                .failure
                .as_ref()
                .map_or(String::new(), |r| format!(" FAILED: {r}"));
            println!(
                "  solid #{} face #{} {}{}: {loops}{fail}",
                s.id,
                f.id,
                f.surface,
                if f.same_sense { "" } else { " (reversed)" }
            );
        }
    }
    [faces, loops, failed, solids, all_analytic]
}

fn files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("stp" | "step")))
        .collect();
    v.sort();
    v
}

/// Question 2's loops: `RUMI_CORPUS` (the 33 files) and the Cooke, or only `RUMI_Q2_FILE`.
#[test]
fn q2_print() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let paths: Vec<std::path::PathBuf> = match std::env::var("RUMI_Q2_FILE") {
        Ok(f) if !f.is_empty() => vec![f.into()],
        _ => {
            let dir = std::env::var("RUMI_CORPUS")
                .map_or_else(|_| manifest.join("../../fixtures/fetched/nist"), Into::into);
            let mut v = files(&dir);
            v.push(manifest.join("../../fixtures/step/Cooke Triplet Barrel Demo.step"));
            v
        }
    };
    println!(
        "closure limit {:e} mm (IMPORT_COOKE); {SAMPLES} samples per edge; faces: analytic only",
        IMPORT_COOKE.length().value()
    );
    let mode = match std::env::var("RUMI_Q2_FACES").as_deref() {
        Ok("all") => 2,
        Ok("notable") => 1,
        _ => 0,
    };
    println!(
        "faces printed: {}",
        [
            "failed faces and every Cooke face",
            "failed faces, faces with a turn, a pole or a vertex loop, and every Cooke face",
            "every analytic face"
        ][mode as usize]
    );
    let mut hist: HashMap<String, usize> = HashMap::new();
    let mut fails: HashMap<String, usize> = HashMap::new();
    let mut total = [0usize; 5];
    let mut unread = Vec::new();
    for p in &paths {
        let label = p.file_stem().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        match probe(&bytes) {
            Ok(r) => {
                let t = print_file(
                    &label,
                    &r,
                    if label.starts_with("Cooke") { 2 } else { mode },
                    &mut hist,
                    &mut fails,
                );
                for k in 0..5 {
                    total[k] += t[k];
                }
            }
            Err(e) => {
                println!("--- {label} ---\n  not parsed: {e}");
                unread.push(label);
            }
        }
    }
    println!("--- loops that closed, by surface, role and turns ---");
    let mut rows: Vec<_> = hist.into_iter().collect();
    rows.sort();
    for (k, n) in rows {
        println!("  {k}: {n}");
    }
    println!("--- failed faces by reason ---");
    let mut rows: Vec<_> = fails.into_iter().collect();
    rows.sort();
    for (k, n) in rows {
        println!("  {k}: {n}");
    }
    println!(
        "--- total: files {}, solids {}, all-analytic solids {}, analytic faces {}, loops {}, failed faces {}, not parsed {} ---",
        paths.len(),
        total[3],
        total[4],
        total[0],
        total[1],
        total[2],
        unread.len()
    );
}
