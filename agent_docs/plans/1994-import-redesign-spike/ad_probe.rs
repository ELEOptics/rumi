//! Plan #1994 question 2 probe (scratch only; `run.sh` copies this file into the scratch `crates/rumi-step/src/`,
//! and `q2.patch` adds `pub mod ad_probe;`). Never in the tree.
//!
//! Per analytic face of a file (plane, cylinder, cone, sphere, torus), the loops of its bounds walked as
//! `topology` walks them before a refusal: the `SURFACE_CURVE` / `SEAM_CURVE` unwrap, the `VERTEX_POINT`s and the
//! `EDGE_CURVE`'s `same_sense`, the `ORIENTED_EDGE` flag against the bound's, a `VERTEX_LOOP` bound. Each edge is
//! sampled through `Geometry::curve` (no healing), every sample goes through `Quadric::coords`, and `(u, v)` is
//! unwrapped around the loop (a step of more than half a period is a wrap). Not redone: the shell-wide edge-use repair
//! (it reverses a loop, which changes an area's sign, not a closure), placements (rigid), and `read`'s
//! split and synthesised seams (a seamless face's loops are measured as the file gives them). Lengths are in mm: the
//! units are those of the representations that hold a solid, as `read` binds them.
//!
//! Areas (#1998): for a solid with no face off the five analytic surfaces, each face's area is the line integral of
//! its surface's closed-form 1-form over its unwrapped loops (see [`antiderivative`], [`face_area`]), summed per solid
//! and printed beside `.mass.json` and the reader's own area.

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
    /// Green's-theorem area in mm^2 (absolute value), for a face of an all-analytic solid whose loops all closed.
    pub area: Option<Result<f64, String>>,
    /// The signed integral came out negative: the loops run against the face's sense (the shell-wide repair is not redone).
    pub flipped: bool,
    /// The loops' turn counts differ between the area's quadrature levels: only the levels with the finest level's counts
    /// went into the area.
    pub level_dependent: bool,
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
    /// Faces whose area could not be measured (a failed loop or an unsupported loop).
    pub fn omitted(&self) -> usize {
        self.faces
            .iter()
            .filter(|f| !matches!(f.area, Some(Ok(_))))
            .count()
    }

    /// Green's-theorem area, mm^2: the sum over all faces, `None` unless this solid is all-analytic and no face is omitted.
    pub fn area(&self) -> Option<f64> {
        if !self.all_analytic() || self.omitted() > 0 {
            return None;
        }
        Some(
            self.faces
                .iter()
                .map(|f| {
                    f.area
                        .as_ref()
                        .and_then(|a| a.as_ref().ok())
                        .copied()
                        .unwrap_or(0.0)
                })
                .sum(),
        )
    }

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
    samples: usize,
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
        let mut pts = Vec::with_capacity(samples + 1);
        for k in 0..=samples {
            let s = k as f64 / samples as f64;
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
    face_loops_n(g, ix, q, bounds, SAMPLES)
}

/// [`face_loops`] with `samples` per edge.
fn face_loops_n(g: &Geometry, ix: Ix, q: &Quadric, bounds: &[u64], samples: usize) -> Vec<Loop> {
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
                let edges = walk(g, ix, &uses, bound_ori, samples)?;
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

/// Samples per edge of the three area levels: the area is the trapezoid sum at each, Romberg-extrapolated (the
/// error of a chord sum is even in the step), because 64 samples leave a full circle 1.6e-3 short.
const AREA_LEVELS: [usize; 3] = [512, 1024, 2048];

/// The antiderivative in `v` of the surface's area element (`Quadric::coords`' `v`): area = `-∮ G(v) du` over a loop
/// that bounds the face counterclockwise in `(u, v)`. Cylinder `r v`; cone `sqrt(1 + t^2) (r0 v + t v^2 / 2)` (radius
/// `r0 + v t`, `t = tan(semi-angle)`); sphere `r^2 sin v`; torus `r (R v + r sin v)`. A plane has no `G`: its form is `u dv`.
fn antiderivative(q: &Quadric, v: f64) -> f64 {
    match q.shape {
        Shape::Plane => 0.0,
        Shape::Cylinder(r) => r.value() * v,
        Shape::Cone(r0, half) => {
            let t = half.value().tan();
            t.hypot(1.0) * (r0.value() * v + t * v * v / 2.0)
        }
        Shape::Sphere(r) => r.value() * r.value() * v.sin(),
        Shape::Torus(big, r) => r.value() * (big.value() * v + r.value() * v.sin()),
    }
}

/// `∮` of the surface's 1-form over one unwrapped loop, with `pole` subtracted from `G` (the pole row's value, so a
/// loop around a pole closes on it; 0 elsewhere). The form is `G du` and not `u dv` because `u` is periodic.
fn loop_integral(q: &Quadric, l: &Loop, pole: f64) -> f64 {
    l.coords
        .windows(2)
        .map(|w| match q.shape {
            Shape::Plane => 0.5 * (w[0][0] + w[1][0]) * (w[1][1] - w[0][1]),
            _ => {
                -0.5 * (antiderivative(q, w[0][1]) + antiderivative(q, w[1][1]) - 2.0 * pole)
                    * (w[1][0] - w[0][0])
            }
        })
        .sum()
}

/// The signed area of one face (positive when the loops run counterclockwise about the face's own normal), mm^2.
fn face_area(
    g: &Geometry,
    ix: Ix,
    sid: u64,
    same_sense: bool,
    bounds: &[u64],
) -> Result<(f64, bool), String> {
    let mut q = g.quadric(sid).map_err(|e| format!("surface: {e}"))?;
    if matches!(q.shape, Shape::Torus(..)) {
        // Put the tube angle's cut opposite the loops' circular mean, so a band across the default cut at pi is not
        // split between branches of the non-periodic `G`.
        let (mut s, mut c) = (0.0, 0.0);
        for l in face_loops_n(g, ix, &q, bounds, SAMPLES) {
            for p in &l.coords {
                s += p[1].sin();
                c += p[1].cos();
            }
        }
        q.tube_cut = s.atan2(c) + PI;
    }
    let sign = if same_sense { 1.0 } else { -1.0 };
    let mut level = [0.0; 3];
    let mut turns: Vec<Vec<[i64; 2]>> = vec![Vec::new(); AREA_LEVELS.len()];
    for (k, &n) in AREA_LEVELS.iter().enumerate() {
        let loops = face_loops_n(g, ix, &q, bounds, n);
        if let Some(l) = loops.iter().find(|l| l.failure.is_some()) {
            return Err(l.failure.clone().unwrap_or_default());
        }
        if matches!(q.shape, Shape::Torus(..)) && loops.iter().any(|l| l.turns[1] != 0) {
            return Err("loop turns around the tube: not measured".into());
        }
        turns[k] = loops.iter().map(|l| l.turns).collect();
        let net: i64 = loops.iter().map(|l| l.turns[0]).sum();
        if net.abs() > 1 {
            return Err(format!("net turn {net} about the axis"));
        }
        let touches = loops.iter().any(|l| l.poles > 0) || net != 0;
        let pole = match q.shape {
            _ if !touches => 0.0,
            Shape::Sphere(r) => {
                // A loop around a pole runs +u about the north pole when the face's sense is +, -u about the south.
                let north = if net != 0 {
                    net * (sign as i64) > 0
                } else {
                    let top = loops
                        .iter()
                        .flat_map(|l| &l.coords)
                        .map(|p| p[1])
                        .fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a });
                    top > 0.0
                };
                (if north { 1.0 } else { -1.0 }) * r.value() * r.value()
            }
            Shape::Cone(r0, half) => {
                let t = half.value().tan();
                if t.is_finite() && t != 0.0 {
                    antiderivative(&q, -r0.value() / t)
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        level[k] = loops
            .iter()
            .map(|l| loop_integral(&q, l, pole))
            .sum::<f64>()
            * sign;
        if std::env::var("RUMI_Q2_DUMP").as_deref() == Ok("levels") && touches {
            println!(
                "    levels n={n} surface #{sid} area={:.9} poles={:?} turns={:?} pole_c={pole}",
                level[k],
                loops.iter().map(|l| l.poles).collect::<Vec<_>>(),
                loops.iter().map(|l| l.turns).collect::<Vec<_>>()
            );
        }
    }
    // A level whose loops turn a different number of times measures another loop (a pole-touching loop can unwrap either
    // way), so only the levels that agree with the finest go into the extrapolation. The finest has the most samples
    // near a pole.
    let agree = |k: usize| turns[k] == turns[2];
    let dependent = !agree(0) || !agree(1);
    let area = match (agree(0), agree(1)) {
        (true, true) => {
            let a1 = (4.0 * level[1] - level[0]) / 3.0;
            let a2 = (4.0 * level[2] - level[1]) / 3.0;
            (16.0 * a2 - a1) / 15.0
        }
        (false, true) => (4.0 * level[2] - level[1]) / 3.0,
        // Steps 512 and 2048 are a factor 4 apart: the error is even in the step, so the weights are 16 and 1.
        (true, false) => (16.0 * level[2] - level[0]) / 15.0,
        (false, false) => level[2],
    };
    Ok((area, dependent))
}

/// Probes every `MANIFOLD_SOLID_BREP` of a Part 21 file.
pub fn probe(bytes: &[u8]) -> Result<FileReport, Error> {
    let file = part21::parse(bytes)?;
    let mut notes = Vec::new();
    // The units of the representations that hold a solid, as `read` binds them (not the file's first units).
    let index = Geometry::indexed(&file);
    let solid_ids: std::collections::HashSet<u64> = file
        .instances
        .iter()
        .filter(|i| matches!(i.parts.as_slice(), [p] if p.name == "MANIFOLD_SOLID_BREP"))
        .map(|i| i.id)
        .collect();
    let mut contexts: Vec<Option<u64>> = file
        .instances
        .iter()
        .filter_map(|i| i.parts.first().map(|p| (i.id, p)))
        .filter(|(_, p)| matches!(p.params.get(1), Some(P::List(items)) if items.iter().any(|x| matches!(x, P::Ref(r) if solid_ids.contains(r)))))
        .map(|(id, p)| (id, match p.params.get(2) { Some(P::Ref(c)) => Some(*c), _ => None }))
        .collect::<Vec<_>>()
        .into_iter()
        .map(|(_, c)| c)
        .collect();
    contexts.sort();
    let g = match index.context_units(&file, &contexts) {
        Ok(u) => Geometry::indexed(&file).bound(u),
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
        let mut pending: Vec<(usize, u64, Vec<u64>)> = Vec::new();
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
                area: None,
                flipped: false,
                level_dependent: false,
            };
            match (g.quadric(sid), refs(f, ps, 1)) {
                (Ok(q), Ok(bounds)) => {
                    face.loops = face_loops(&g, ix, &q, &bounds);
                    face.failure = face
                        .loops
                        .iter()
                        .find_map(|l| l.failure.clone())
                        .map(|r| format!("bound: {r}"));
                    pending.push((report.faces.len(), sid, bounds));
                }
                (Err(e), _) => face.failure = Some(format!("surface: {e}")),
                (_, Err(e)) => face.failure = Some(e),
            }
            report.faces.push(face);
        }
        // Areas only for an all-analytic solid: a mixed solid has no closed-form total to compare.
        if report.all_analytic() {
            for (k, sid, bounds) in pending {
                let face = &mut report.faces[k];
                if let Some(r) = &face.failure {
                    face.area = Some(Err(r.clone()));
                    continue;
                }
                match face_area(&g, ix, sid, face.same_sense, &bounds) {
                    Ok((signed, dependent)) => {
                        face.level_dependent = dependent;
                        face.flipped = signed < 0.0;
                        face.area = Some(Ok(signed.abs()));
                    }
                    Err(e) => face.area = Some(Err(e)),
                }
            }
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
            if std::env::var("RUMI_Q2_DUMP")
                .ok()
                .and_then(|x| x.parse::<u64>().ok())
                == Some(f.id)
            {
                for l in &f.loops {
                    for (k, c) in l.coords.iter().enumerate() {
                        println!("    dump #{} [{k}] u={:.5} v={:.5}", f.id, c[0], c[1]);
                    }
                }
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

/// One all-analytic solid's area row.
struct AreaRow {
    file: String,
    solid: u64,
    faces: usize,
    omitted: usize,
    flipped: usize,
    green: Option<f64>,
    /// `.mass.json`'s area and how the entry was paired (`=` same face count, `?` none had it).
    want: Option<(f64, char)>,
    /// `read`'s (or `read_healed`'s) area for this solid, or why neither read the file.
    reader: Result<(f64, &'static str), String>,
}

/// `|got - want| / max(1, |want|)`: the scoreboard's comparison (`mass_within`).
fn rel(got: f64, want: f64) -> f64 {
    (got - want).abs() / want.abs().max(1.0)
}

fn json(path: std::path::PathBuf) -> Option<serde_json::Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// The reader's area per `MANIFOLD_SOLID_BREP` instance: `read`, else `read_healed` (the scoreboard's order).
fn reader_areas(
    bytes: &[u8],
    import: rumi_core::tolerance::DistTol,
) -> Result<(HashMap<u64, f64>, &'static str), String> {
    use rumi_core::tolerance::IMPORT_HEAL;
    use rumi_validate::BrepChecks;
    let areas = |m: &crate::StepModel| -> HashMap<u64, f64> {
        let mut out = HashMap::new();
        for s in &m.solids {
            let a = s
                .brep
                .solid_ids()
                .next()
                .and_then(|id| rumi_brep::mass::properties(&s.brep, id).ok())
                .map(|m| m.area.value());
            if let Some(a) = a {
                out.entry(s.instance).or_insert(a);
            }
        }
        out
    };
    match crate::read(bytes, import, BrepChecks) {
        Ok(m) => Ok((areas(&m), "read")),
        Err(e) => {
            let first = format!("{e:?}");
            let first = first
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
                .unwrap_or("")
                .to_string();
            match crate::read_healed(bytes, import, IMPORT_HEAL, BrepChecks) {
                Ok(h) => Ok((areas(&h.model), "healed")),
                Err(_) => Err(first),
            }
        }
    }
}

/// The area rows of one file: its all-analytic solids against the records beside it.
fn area_rows(path: &std::path::Path, bytes: &[u8], r: &FileReport, rows: &mut Vec<AreaRow>) {
    let label = path.file_stem().unwrap().to_string_lossy().into_owned();
    let dir = path.parent().unwrap_or(std::path::Path::new("."));
    let mass = json(dir.join(format!("{label}.mass.json")));
    let oracle = json(dir.join(format!("{label}.oracle.json")));
    // `[(faces, area)]` per OCCT volume, in the record's order.
    let entries: Vec<(Option<u64>, f64)> = mass
        .as_ref()
        .and_then(|m| m["volumes"].as_array())
        .map(|vs| {
            vs.iter()
                .enumerate()
                .map(|(i, v)| {
                    let faces = oracle
                        .as_ref()
                        .and_then(|o| o["volumes"][i]["faces"].as_u64());
                    (faces, v["area"].as_f64().unwrap_or(f64::NAN))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut used = vec![false; entries.len()];
    let solids: Vec<&SolidReport> = r.solids.iter().filter(|s| s.all_analytic()).collect();
    let measured = solids.iter().any(|s| s.area().is_some());
    let reader = if measured {
        // The Cooke's export lies off its faces, so it alone reads at `IMPORT_COOKE` (as `reader_class` does).
        let import = if label.starts_with("Cooke") {
            IMPORT_COOKE
        } else {
            rumi_core::tolerance::IMPORT_BOOLEAN
        };
        Some(reader_areas(bytes, import))
    } else {
        None
    };
    for s in solids {
        let green = s.area();
        let want = green.and_then(|g| {
            let pick = |same: bool| {
                (0..entries.len())
                    .filter(|&i| !used[i] && (!same || entries[i].0 == Some(s.faces.len() as u64)))
                    .min_by(|&a, &b| {
                        (entries[a].1 - g)
                            .abs()
                            .total_cmp(&(entries[b].1 - g).abs())
                    })
            };
            let (i, how) = match pick(true) {
                Some(i) => (i, '='),
                None => (pick(false)?, '?'),
            };
            used[i] = true;
            Some((entries[i].1, how))
        });
        rows.push(AreaRow {
            file: label.clone(),
            solid: s.id,
            faces: s.faces.len(),
            omitted: s.omitted(),
            flipped: s.faces.iter().filter(|f| f.flipped).count(),
            green,
            want,
            reader: match &reader {
                Some(Ok((m, how))) => m
                    .get(&s.id)
                    .map(|a| (*a, *how))
                    .ok_or_else(|| "solid not in the model".to_string()),
                Some(Err(e)) => Err(e.clone()),
                None => Err("-".into()),
            },
        });
    }
}

fn print_areas(rows: &[AreaRow]) {
    use rumi_core::tolerance::{MASS_OCCT_BSPLINE_REL, MASS_OCCT_REL};
    let (bar, bar_curved) = (
        MASS_OCCT_REL.ratio().value(),
        MASS_OCCT_BSPLINE_REL.ratio().value(),
    );
    println!(
        "--- areas of all-analytic solids: Green's theorem against .mass.json, beside the reader's residual (res = |got - oracle| / max(1, oracle)); scoreboard rel {bar:e} (a solid with curved pcurves: {bar_curved:e}) ---"
    );
    println!(
        "  file | solid | faces | omitted | flipped | Green mm^2 | oracle mm^2 (= paired by face count, ? not) | Green res | reader | reader res | verdict"
    );
    let (mut measured, mut paired, mut worse, mut refused_out, mut over_bar) = (0, 0, 0, 0, 0);
    let mut worst = 0.0f64;
    let mut worst_at = String::new();
    let mut greens = Vec::new();
    for r in rows {
        let g_res = r.green.zip(r.want).map(|(g, (w, _))| rel(g, w));
        let (reader, reader_res) = match &r.reader {
            Ok((a, how)) => ((*how).to_string(), r.want.map(|(w, _)| rel(*a, w))),
            Err(e) if e == "-" => ("-".to_string(), None),
            Err(e) => (format!("refused({e})"), None),
        };
        let verdict = match (r.green, g_res) {
            (None, _) => format!("not measured ({} of {} faces omitted)", r.omitted, r.faces),
            (Some(_), None) => "no record".to_string(),
            (Some(_), Some(g)) => {
                measured += 1;
                greens.push(g);
                over_bar += (g > bar) as usize;
                if g > worst {
                    worst = g;
                    worst_at = format!("{} #{}", r.file, r.solid);
                }
                match reader_res {
                    Some(x) if g > x => {
                        worse += 1;
                        format!("WORSE than reader ({x:.1e})")
                    }
                    Some(_) => "no worse than reader".to_string(),
                    None => {
                        refused_out += (g > bar) as usize;
                        format!(
                            "reader refused: {} {bar:e}; {} {bar_curved:e}",
                            if g > bar { "above" } else { "within" },
                            if g > bar_curved { "above" } else { "within" }
                        )
                    }
                }
            }
        };
        if g_res.is_some() {
            paired += 1;
        }
        let f = |x: Option<f64>| x.map_or("-".to_string(), |x| format!("{x:.6}"));
        println!(
            "  {} | #{} | {} | {} | {} | {} | {} {} | {} | {} | {} | {}",
            r.file,
            r.solid,
            r.faces,
            r.omitted,
            r.flipped,
            f(r.green),
            f(r.want.map(|w| w.0)),
            r.want.map_or(' ', |w| w.1),
            g_res.map_or("-".to_string(), |g| format!("{g:.1e}")),
            reader,
            reader_res.map_or("-".to_string(), |x| format!("{x:.1e}")),
            verdict
        );
    }
    greens.sort_by(f64::total_cmp);
    println!(
        "--- areas total: all-analytic solids {}, measured {measured} (with a record {paired}), not measured {}; Green res median {:.1e}, worst {worst:.1e} ({worst_at}); worse than the reader {worse}; above the scoreboard's {bar:e}: {over_bar}; reader refused and Green above {bar:e}: {refused_out} ---",
        rows.len(),
        rows.iter().filter(|r| r.green.is_none()).count(),
        greens.get(greens.len() / 2).copied().unwrap_or(f64::NAN)
    );
}

fn files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir: {e}"))
        .map(|e| e.unwrap().path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some(x) if x.eq_ignore_ascii_case("stp") || x.eq_ignore_ascii_case("step")))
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
    let mut area: Vec<AreaRow> = Vec::new();
    let mut reports: Vec<(String, FileReport)> = Vec::new();
    for p in &paths {
        let label = p.file_stem().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(p).unwrap_or_else(|e| panic!("read error: {e}"));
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
                area_rows(p, &bytes, &r, &mut area);
                reports.push((label.clone(), r));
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
    print_areas(&area);
    let mut dependent_total = (0, std::collections::HashSet::new());
    for (label, r) in &reports {
        for s in r.solids.iter().filter(|s| s.all_analytic()) {
            let list: Vec<String> = s
                .faces
                .iter()
                .filter(|f| f.level_dependent)
                .map(|f| format!("#{} {}", f.id, f.surface))
                .collect();
            if !list.is_empty() {
                println!(
                    "  level-dependent faces, {label} solid #{}: {}: {}",
                    s.id,
                    list.len(),
                    list.join(", ")
                );
                dependent_total.0 += list.len();
                dependent_total.1.insert((label.clone(), s.id));
            }
        }
    }
    println!(
        "--- level-dependent faces (loop turn counts differ between area levels; only levels with the finest's counts used): {} faces in {} solids ---",
        dependent_total.0,
        dependent_total.1.len()
    );
    if std::env::var("RUMI_Q2_AREAS").as_deref() == Ok("faces") {
        println!(
            "--- per-face areas (absolute, mm^2; flipped = the signed integral was negative) ---"
        );
        for r in &reports {
            for s in r.1.solids.iter().filter(|s| s.all_analytic()) {
                for f in &s.faces {
                    println!(
                        "  {} solid #{} face #{} {}{}: {} {} loops {}",
                        r.0,
                        s.id,
                        f.id,
                        f.surface,
                        if f.same_sense { "" } else { " (reversed)" },
                        match &f.area {
                            Some(Ok(a)) => format!("{a:.6}"),
                            Some(Err(e)) => format!("omitted: {e}"),
                            None => "-".to_string(),
                        },
                        match (f.flipped, f.level_dependent) {
                            (true, true) => "flipped level-dependent",
                            (true, false) => "flipped",
                            (false, true) => "level-dependent",
                            (false, false) => "",
                        },
                        f.loops.iter().map(loop_str).collect::<Vec<_>>().join(" ")
                    );
                }
            }
        }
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
