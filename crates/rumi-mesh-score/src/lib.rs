//! The in-house mesher scored on a corpus (roadmap R11, E4-11; row AZ).
//!
//! Each model is meshed by `rumi_mesh_inhouse` in a process of its own, this crate's binary (`rumi-mesh-score one`),
//! under a CPU-time limit (`ulimit -t`, POSIX `RLIMIT_CPU`), so a model that never finishes costs its budget and no
//! more, and a panic is an outcome, not a lost run. CPU time, not wall time, so the outcome does not depend on the
//! machine's load. The scoreboard is one [`Entry`] per model, written as `scoreboard.json` in a `rumi-jobs` run
//! ([`write_board`]); [`regressions`] compares it with a committed [`Baseline`].
//!
//! The outcomes are in R11's order, best first: [`Outcome::Pass`], [`Outcome::UnderBar`], [`Outcome::Checks`],
//! [`Outcome::Refused`], [`Outcome::OverBudget`], [`Outcome::Crashed`]. A model regresses when its outcome is later in
//! that order than its baseline's; a refusal of another kind is the same place, so it is reported (in its entry's
//! `detail`) and never fails the check.

use std::collections::BTreeMap;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rumi_core::tolerance::{IMPORT_BOOLEAN, R6_MIN_DIHEDRAL};
use rumi_core::units::{Angle, Point3};
use rumi_core::{Error, Length, Ratio};
use rumi_jobs::Run;
use rumi_mesh::{SurfaceMesh, VolumeMesh};
use rumi_validate::BrepChecks;
use serde_json::{Value, json};

/// The tool name of a scoreboard's run.
const TOOL: &str = "mesh-score";
/// The scoreboard's file in its run.
pub const BOARD: &str = "scoreboard.json";
/// `SIGXCPU`: the signal a process past its soft CPU limit gets (24 on Linux and macOS).
const SIGXCPU: i32 = 24;
/// `SIGKILL`: past the hard CPU limit, or killed from outside (crashed when it comes before the budget's wall time).
const SIGKILL: i32 = 9;
/// The thin tube of the `own-meshers` follow-up (the Phos lane, 2026-12-09): outer radius 4 mm, bore 2 mm, meshed at
/// 2 mm (the wall sets the mesh: a 2 mm size gives the same mesh as finer).
const TUBE_OUTER_MM: f64 = 4.0;
const TUBE_BORE_MM: f64 = 2.0;
const TUBE_SIZE_MM: f64 = 2.0;

/// One model of a corpus.
#[derive(Debug, Clone, PartialEq)]
pub enum Model {
    /// A STEP file, meshed at its bounding box's diagonal times [`Options::per_diagonal`].
    Step(PathBuf),
    /// The thin tube (outer radius 4 mm, bore 2 mm) of this length, a `rumi_parts` ring meshed at 2 mm: the
    /// `own-meshers` timing line.
    Tube {
        /// Its length along the axis.
        length: Length,
    },
    /// A closed surface in the dump format of `fixtures/repro/` ([`from_dump`]), volume-meshed alone
    /// (`rumi_mesh_inhouse::mesh_surface`) at [`Options::size`], which it needs: a repro of the tet stage.
    Dump(PathBuf),
}

impl Model {
    /// The model's name in the scoreboard: a STEP file's or a dump's stem, or `tube_<length>mm`.
    pub fn name(&self) -> String {
        match self {
            Model::Step(path) | Model::Dump(path) => path.file_stem().map_or_else(
                || path.display().to_string(),
                |s| s.to_string_lossy().into_owned(),
            ),
            Model::Tube { length } => format!("tube_{}mm", length.value()),
        }
    }
}

/// How models are scored.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// A STEP model's mesh size over its bounding box's diagonal.
    pub per_diagonal: Ratio,
    /// The CPU time each model's process may use.
    pub cpu: Duration,
    /// How many model processes run at once (at least one).
    pub jobs: usize,
    /// Also mesh each STEP model with Gmsh at the same size ([`Entry::reference`]).
    pub reference: bool,
    /// A STEP model's mesh size, in place of `per_diagonal` (a repro is meshed at its source's size).
    pub size: Option<Length>,
    /// A STEP model's own mesh size, by [`Model::name`], in place of `per_diagonal` when `size` is not set: a committed
    /// baseline's `sizes` (CR #3319). `score` and `score_here` both resolve it ([`Options::step_size`]).
    pub sizes: BTreeMap<String, Length>,
}

impl Options {
    /// The fixed size a STEP model named `model` is meshed at, if any: `size`, else its own size in `sizes` (CR #3319).
    /// `None` means `per_diagonal` of its diagonal.
    pub fn step_size(&self, model: &str) -> Option<Length> {
        self.size.or_else(|| self.sizes.get(model).copied())
    }
}

impl Default for Options {
    /// A twentieth of the diagonal, 90 CPU seconds, one process, no reference.
    fn default() -> Self {
        Options {
            per_diagonal: Ratio::new(0.05),
            cpu: Duration::from_secs(90),
            jobs: 1,
            reference: false,
            size: None,
            sizes: BTreeMap::new(),
        }
    }
}

impl Options {
    /// The wall time after which a model's process is killed whatever its CPU time: ten times the CPU budget and a
    /// minute, a safety net for a process that sleeps or waits (the CPU limit ends a busy one).
    pub fn wall(&self) -> Duration {
        self.cpu * 10 + Duration::from_secs(60)
    }
}

/// How a model scored, best first (R11's order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Meshed, every `rumi-validate` check passed, and every tet's smallest dihedral is above R6's bar.
    Pass,
    /// Meshed and every check passed, but a tet's smallest dihedral is at or below R6's bar.
    UnderBar,
    /// Meshed, and these checks failed (their display names, sorted).
    Checks(Vec<String>),
    /// The mesher (or the reader) returned an error of this kind ([`kind_of`]).
    Refused(String),
    /// The process ran out of its CPU budget or its wall cap.
    OverBudget,
    /// The process ended without a result: `exit <n>` (a panic is `exit 101`) or `signal <n>`.
    Crashed(String),
}

impl Outcome {
    /// Its place in R11's order: 0 for a pass, up to 5 for a crash.
    pub fn rank(&self) -> u8 {
        match self {
            Outcome::Pass => 0,
            Outcome::UnderBar => 1,
            Outcome::Checks(_) => 2,
            Outcome::Refused(_) => 3,
            Outcome::OverBudget => 4,
            Outcome::Crashed(_) => 5,
        }
    }

    /// As written in a scoreboard or a baseline: `pass`, `under-bar`, `checks:<a>,<b>`, `refused:<kind>`,
    /// `over-budget` or `crashed:<how>`.
    pub fn kind(&self) -> String {
        match self {
            Outcome::Pass => "pass".into(),
            Outcome::UnderBar => "under-bar".into(),
            Outcome::Checks(c) => format!("checks:{}", c.join(",")),
            Outcome::Refused(k) => format!("refused:{k}"),
            Outcome::OverBudget => "over-budget".into(),
            Outcome::Crashed(how) => format!("crashed:{how}"),
        }
    }

    /// The outcome [`Outcome::kind`] wrote, or `None`.
    pub fn parse(kind: &str) -> Option<Outcome> {
        match kind.split_once(':') {
            None if kind == "pass" => Some(Outcome::Pass),
            None if kind == "under-bar" => Some(Outcome::UnderBar),
            None if kind == "over-budget" => Some(Outcome::OverBudget),
            Some(("checks", c)) if !c.is_empty() => {
                Some(Outcome::Checks(c.split(',').map(str::to_string).collect()))
            }
            Some(("refused", k)) if !k.is_empty() => Some(Outcome::Refused(k.into())),
            Some(("crashed", how)) if !how.is_empty() => Some(Outcome::Crashed(how.into())),
            _ => None,
        }
    }
}

/// The kind of a `rumi` error: `not-implemented/<what>`, or `<what>` of a failure, followed by `/<word>` when its
/// detail starts with a word and a colon: the error variant, never its numbers. `rumi-mesh-surf`'s `what` holds a
/// space (`mesh-surf face`, `mesh-surf gap`, as `fixtures/step/nist/inhouse.baseline.json` records them).
pub fn kind_of(e: &Error) -> String {
    match e {
        Error::NotImplemented { what } => format!("not-implemented/{what}"),
        Error::Failed { what, detail } => {
            let word = detail.split_once(':').map(|(w, _)| w).filter(|w| {
                !w.is_empty()
                    && w.chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            });
            match word {
                Some(w) => format!("{what}/{w}"),
                None => (*what).to_string(),
            }
        }
        other => format!("other/{other}"),
    }
}

/// The kind of a Gmsh error: `gmsh/<variant>`.
fn gmsh_kind(e: &rumi_mesh_gmsh::Error) -> String {
    let variant = format!("{e:?}");
    let name: String = variant
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    format!("gmsh/{name}")
}

/// A mesh's size and quality.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    /// Its node count.
    pub nodes: usize,
    /// Its tet count.
    pub tets: usize,
    /// The smallest dihedral angle of any tet.
    pub min_dihedral: Angle,
    /// The largest aspect, the inverse of the smallest normalised radius ratio `3 r_in / R_circ` (1 for a regular
    /// tet); `None` when a tet has no volume.
    pub max_aspect: Option<Ratio>,
}

/// Gmsh's mesh of the same model at the same size.
#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    /// Gmsh's outcome, by the same rules.
    pub outcome: Outcome,
    /// Its mesh's quality, when it meshed.
    pub quality: Option<Quality>,
    /// Its wall time.
    pub elapsed: Duration,
}

/// One model's line of the scoreboard.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// [`Model::name`].
    pub model: String,
    /// The mesh size asked for; zero when the model was not read.
    pub size: Length,
    /// How it scored.
    pub outcome: Outcome,
    /// The error's text for a refusal, the process's last stderr line for a crash, else empty.
    pub detail: String,
    /// The in-house mesher's time: its own wall clock for a result, the process's wall clock otherwise.
    pub elapsed: Duration,
    /// The mesh's quality, when it meshed.
    pub quality: Option<Quality>,
    /// Gmsh's mesh, with [`Options::reference`].
    pub reference: Option<Reference>,
}

fn quality_json(q: &Option<Quality>) -> Value {
    match q {
        None => Value::Null,
        Some(q) => json!({
            "nodes": q.nodes,
            "tets": q.tets,
            "min_dihedral_rad": q.min_dihedral.value(),
            "max_aspect": q.max_aspect.map(Ratio::value),
        }),
    }
}

fn quality_from(v: &Value) -> Result<Option<Quality>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let count = |k: &str| v[k].as_u64().map(|n| n as usize).ok_or(format!("no {k}"));
    Ok(Some(Quality {
        nodes: count("nodes")?,
        tets: count("tets")?,
        min_dihedral: Angle::new(
            v["min_dihedral_rad"]
                .as_f64()
                .ok_or("no min_dihedral_rad")?,
        ),
        max_aspect: v["max_aspect"].as_f64().map(Ratio::new),
    }))
}

fn outcome_from(v: &Value) -> Result<Outcome, String> {
    let kind = v.as_str().ok_or("no outcome")?;
    Outcome::parse(kind).ok_or(format!("outcome {kind:?}"))
}

impl Entry {
    /// The entry as the scoreboard writes it.
    pub fn to_json(&self) -> Value {
        json!({
            "model": self.model,
            "size_mm": self.size.value(),
            "outcome": self.outcome.kind(),
            "detail": self.detail,
            "seconds": self.elapsed.as_secs_f64(),
            "quality": quality_json(&self.quality),
            "reference": self.reference.as_ref().map(|r| json!({
                "mesher": "gmsh",
                "outcome": r.outcome.kind(),
                "seconds": r.elapsed.as_secs_f64(),
                "quality": quality_json(&r.quality),
            })),
        })
    }

    /// The entry [`Entry::to_json`] wrote.
    ///
    /// # Errors
    /// `Failed` with `what` `"scoreboard"`, naming the field that is missing or wrong.
    pub fn from_json(v: &Value) -> Result<Entry, Error> {
        let read = || -> Result<Entry, String> {
            let secs = |v: &Value| {
                v.as_f64()
                    .filter(|s| *s >= 0.0)
                    .ok_or("no seconds".to_string())
            };
            let reference = match &v["reference"] {
                Value::Null => None,
                r => Some(Reference {
                    outcome: outcome_from(&r["outcome"])?,
                    quality: quality_from(&r["quality"])?,
                    elapsed: Duration::from_secs_f64(secs(&r["seconds"])?),
                }),
            };
            Ok(Entry {
                model: v["model"].as_str().ok_or("no model")?.to_string(),
                size: Length::new(v["size_mm"].as_f64().ok_or("no size_mm")?),
                outcome: outcome_from(&v["outcome"])?,
                detail: v["detail"].as_str().ok_or("no detail")?.to_string(),
                elapsed: Duration::from_secs_f64(secs(&v["seconds"])?),
                quality: quality_from(&v["quality"])?,
                reference,
            })
        };
        read().map_err(|detail| Error::Failed {
            what: "scoreboard",
            detail,
        })
    }

    /// One line for a log: the model, its outcome, size, time and quality, and Gmsh's.
    pub fn line(&self) -> String {
        let q = |q: &Option<Quality>| match q {
            None => String::new(),
            Some(q) => format!(
                ", {} tets, min dihedral {:.1} deg, max aspect {}",
                q.tets,
                q.min_dihedral.value().to_degrees(),
                q.max_aspect
                    .map_or("none".into(), |a| format!("{:.1}", a.value()))
            ),
        };
        let reference = self.reference.as_ref().map_or(String::new(), |r| {
            format!(
                "; gmsh {} in {:.1} s{}",
                r.outcome.kind(),
                r.elapsed.as_secs_f64(),
                q(&r.quality)
            )
        });
        format!(
            "{}: {} at {:.3} mm in {:.1} s{}{}",
            self.model,
            self.outcome.kind(),
            self.size.value(),
            self.elapsed.as_secs_f64(),
            q(&self.quality),
            reference
        )
    }
}

/// The outcome and quality of a mesh: the `rumi-validate` checks, then R6's bar on every tet's smallest dihedral.
pub fn judge(mesh: &VolumeMesh) -> (Outcome, Quality) {
    let inspection = rumi_validate::inspect(mesh);
    let tets = inspection.tets();
    let min_dihedral = tets
        .iter()
        .map(|t| t.min_dihedral.radians())
        .fold(f64::INFINITY, f64::min);
    let worst_ratio = tets
        .iter()
        .map(|t| t.aspect_ratio.value())
        .fold(f64::INFINITY, f64::min);
    let quality = Quality {
        nodes: mesh.nodes.len(),
        tets: mesh.tets.len(),
        min_dihedral: Angle::new(if tets.is_empty() { 0.0 } else { min_dihedral }),
        max_aspect: (worst_ratio > 0.0 && worst_ratio.is_finite())
            .then(|| Ratio::new(1.0 / worst_ratio)),
    };
    let report = inspection.report();
    let outcome = if !report.is_pass() {
        let mut failed: Vec<String> = report
            .violations()
            .iter()
            .map(|v| v.check.to_string())
            .collect();
        failed.sort();
        failed.dedup();
        if failed.is_empty() {
            failed.push("none-ran".into());
        }
        Outcome::Checks(failed)
    } else if quality.min_dihedral.value() <= R6_MIN_DIHEDRAL.radians() {
        Outcome::UnderBar
    } else {
        Outcome::Pass
    };
    (outcome, quality)
}

/// A surface dump's error: `what` `dump`, the 1-based line named.
fn dump_error(line: usize, why: &str) -> Error {
    Error::Failed {
        what: "dump",
        detail: format!("line {line}: {why}"),
    }
}

/// Reads a surface in the dump format of `fixtures/repro/` (`fixtures/README.md`): `n <x> <y> <z>` a node, each
/// coordinate an `f64`'s bits as 16 hex digits; `t <tag> <a> <b> <c>` a triangle of the tag, its corners node indices
/// from 0; `s <genus> <tag>...` a shell, in order.
///
/// # Errors
/// `Error::Failed` `dump`, naming the line: a line of another kind, a coordinate that is not 16 hex digits, a
/// corner that is not a node read before it, or a field missing or extra.
pub fn from_dump(text: &str) -> Result<SurfaceMesh, Error> {
    let mut s = SurfaceMesh::default();
    for (k, line) in text.lines().enumerate() {
        let n = k + 1;
        let w: Vec<&str> = line.split(' ').collect();
        match (w[0], w.len()) {
            ("n", 4) => {
                let mut c = [0.0; 3];
                for (i, x) in w[1..].iter().enumerate() {
                    if x.len() != 16 {
                        return Err(dump_error(n, "a coordinate is not 16 hex digits"));
                    }
                    c[i] = f64::from_bits(
                        u64::from_str_radix(x, 16)
                            .map_err(|_| dump_error(n, "a coordinate is not 16 hex digits"))?,
                    );
                }
                s.nodes.push(Point3 {
                    x: Length::new(c[0]),
                    y: Length::new(c[1]),
                    z: Length::new(c[2]),
                });
            }
            ("t", 5) => {
                let mut t = [0; 3];
                for (i, x) in w[2..].iter().enumerate() {
                    t[i] = x
                        .parse()
                        .ok()
                        .filter(|&v: &usize| v < s.nodes.len())
                        .ok_or_else(|| dump_error(n, "a corner is not a node read before it"))?;
                }
                s.boundary.entry(w[1].to_string()).or_default().push(t);
            }
            ("s", m) if m >= 2 => {
                s.genus.push(
                    w[1].parse()
                        .map_err(|_| dump_error(n, "the genus is not a count"))?,
                );
                s.shells
                    .push(w[2..].iter().map(|t| (*t).to_string()).collect());
            }
            _ => return Err(dump_error(n, "not an n, t or s line with its fields")),
        }
    }
    Ok(s)
}

/// Writes `surface` in the dump format [`from_dump`] reads: the nodes in order, the triangles tag by tag in the
/// map's order, then the shells (a shell with no genus entry written as genus 0), each line ending in a newline.
pub fn to_dump(surface: &SurfaceMesh) -> String {
    let mut out = String::new();
    for p in &surface.nodes {
        out += &format!(
            "n {:016x} {:016x} {:016x}\n",
            p.x.value().to_bits(),
            p.y.value().to_bits(),
            p.z.value().to_bits()
        );
    }
    for (tag, tris) in &surface.boundary {
        for [a, b, c] in tris {
            out += &format!("t {tag} {a} {b} {c}\n");
        }
    }
    for (k, shell) in surface.shells.iter().enumerate() {
        let genus = surface.genus.get(k).copied().unwrap_or(0);
        let mut line = format!("s {genus}");
        for tag in shell {
            line += " ";
            line += tag;
        }
        out += &line;
        out += "\n";
    }
    out
}

fn refused(model: String, size: Length, e: &Error, elapsed: Duration) -> Entry {
    Entry {
        model,
        size,
        outcome: Outcome::Refused(kind_of(e)),
        detail: e.to_string(),
        elapsed,
        quality: None,
        reference: None,
    }
}

/// The size a STEP model is meshed at: its solids' bounding box's diagonal times `per_diagonal`.
fn size_of(model: &rumi_step::StepModel, per_diagonal: Ratio) -> Result<Length, Error> {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for solid in &model.solids {
        for id in solid.brep.solid_ids() {
            let (a, b) = rumi_brep::query::bbox(&solid.brep, id)?;
            for (k, (a, b)) in [(a.x, b.x), (a.y, b.y), (a.z, b.z)].into_iter().enumerate() {
                lo[k] = lo[k].min(a.value());
                hi[k] = hi[k].max(b.value());
            }
        }
    }
    let diagonal = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f64>().sqrt();
    if !diagonal.is_finite() || diagonal <= 0.0 {
        return Err(Error::Failed {
            what: "size",
            detail: "the model has no extent".into(),
        });
    }
    Ok(Length::new(diagonal * per_diagonal.value()))
}

/// Scores one model in this process (the work of `rumi-mesh-score one`): reads it, meshes it with Gmsh first when
/// `options.reference` (so a model the in-house mesher never finishes still has its reference), then in house, and
/// judges each mesh. `runs_root` holds Gmsh's runs. Before the in-house mesh starts, `provisional` gets the entry as it
/// stands, over budget (the size and the reference known): a child prints it, so a model killed while meshing keeps
/// them.
pub fn score_here(
    model: &Model,
    options: &Options,
    runs_root: &Path,
    provisional: &mut dyn FnMut(&Entry),
) -> Entry {
    let name = model.name();
    let start = Instant::now();
    match model {
        Model::Tube { length } => {
            let ring = rumi_parts::Ring {
                name: "tube".into(),
                frame: rumi_parts::axis_frame(),
                inner_radius: Length::new(TUBE_BORE_MM),
                outer_radius: Length::new(TUBE_OUTER_MM),
                length: *length,
            };
            let size = Length::new(TUBE_SIZE_MM);
            let part = match rumi_parts::PartSpec::Spacer(ring).build(BrepChecks) {
                Ok(p) => p,
                Err(e) => {
                    let e = Error::Failed {
                        what: "part",
                        detail: e.to_string(),
                    };
                    return refused(name, size, &e, start.elapsed());
                }
            };
            provisional(&Entry {
                model: name.clone(),
                size,
                outcome: Outcome::OverBudget,
                detail: String::new(),
                elapsed: Duration::ZERO,
                quality: None,
                reference: None,
            });
            let start = Instant::now();
            match rumi_mesh_inhouse::mesh_parts(&[part], size) {
                Ok(mesh) => {
                    let elapsed = start.elapsed();
                    let (outcome, quality) = judge(&mesh);
                    Entry {
                        model: name,
                        size,
                        outcome,
                        detail: String::new(),
                        elapsed,
                        quality: Some(quality),
                        reference: None,
                    }
                }
                Err(e) => refused(name, size, &e, start.elapsed()),
            }
        }
        Model::Dump(path) => {
            let zero = Length::new(0.0);
            let Some(size) = options.size else {
                let e = Error::Failed {
                    what: "size",
                    detail: "a dump is meshed at a given size".into(),
                };
                return refused(name, zero, &e, start.elapsed());
            };
            let read = std::fs::read_to_string(path)
                .map_err(|e| Error::Failed {
                    what: "io",
                    detail: format!("{}: {e}", path.display()),
                })
                .and_then(|text| from_dump(&text));
            let surface = match read {
                Ok(s) => s,
                Err(e) => return refused(name, size, &e, start.elapsed()),
            };
            provisional(&Entry {
                model: name.clone(),
                size,
                outcome: Outcome::OverBudget,
                detail: String::new(),
                elapsed: Duration::ZERO,
                quality: None,
                reference: None,
            });
            let start = Instant::now();
            match rumi_mesh_inhouse::mesh_surface(&surface, size) {
                Ok(mesh) => {
                    let elapsed = start.elapsed();
                    let (outcome, quality) = judge(&mesh);
                    Entry {
                        model: name,
                        size,
                        outcome,
                        detail: String::new(),
                        elapsed,
                        quality: Some(quality),
                        reference: None,
                    }
                }
                Err(e) => refused(name, size, &e, start.elapsed()),
            }
        }
        Model::Step(path) => {
            let zero = Length::new(0.0);
            let bytes = match std::fs::read(path) {
                Ok(b) => b,
                Err(e) => {
                    let e = Error::Failed {
                        what: "io",
                        detail: format!("{}: {e}", path.display()),
                    };
                    return refused(name, zero, &e, start.elapsed());
                }
            };
            let read =
                rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).map_err(|e| Error::Failed {
                    what: "read",
                    detail: e.to_string(),
                });
            let step = match read {
                Ok(m) => m,
                Err(e) => return refused(name, zero, &e, start.elapsed()),
            };
            let size = match options
                .step_size(&name)
                .map_or_else(|| size_of(&step, options.per_diagonal), Ok)
            {
                Ok(s) => s,
                Err(e) => return refused(name, zero, &e, start.elapsed()),
            };
            let reference = options.reference.then(|| {
                let start = Instant::now();
                let (outcome, quality) = match rumi_mesh_gmsh::mesh_step(path, size, runs_root) {
                    Ok((_, mesh)) => {
                        let (o, q) = judge(&mesh);
                        (o, Some(q))
                    }
                    Err(e) => (Outcome::Refused(gmsh_kind(&e)), None),
                };
                Reference {
                    outcome,
                    quality,
                    elapsed: start.elapsed(),
                }
            });
            provisional(&Entry {
                model: name.clone(),
                size,
                outcome: Outcome::OverBudget,
                detail: String::new(),
                elapsed: Duration::ZERO,
                quality: None,
                reference: reference.clone(),
            });
            let spec = rumi_mesh_inhouse::Spec {
                max_edge: size,
                import_tolerance: IMPORT_BOOLEAN.length(),
            };
            let start = Instant::now();
            let mut entry = match rumi_mesh_inhouse::mesh_solids(&step, &spec) {
                Ok(mesh) => {
                    let elapsed = start.elapsed();
                    // SCRATCH (corner-fan CR, never for review): RUMI_CORNERN_DIR gets, per model, each sub-floor
                    // corner (at 20 degrees, the in-house floor) and its mesh nodes within 0.01 mm.
                    if let Ok(dir) = std::env::var("RUMI_CORNERN_DIR") {
                        use std::fmt::Write as _;
                        let mut out = String::new();
                        for solid in &step.solids {
                            let b = &solid.brep;
                            for sid in b.solid_ids() {
                                let Ok(cs) = rumi_mesh_surf::scratch_sub_floor_corners(
                                    b,
                                    sid,
                                    20f64.to_radians(),
                                ) else {
                                    let _ = writeln!(
                                        out,
                                        "CORNERN {name} {} scan failed",
                                        solid.product
                                    );
                                    continue;
                                };
                                for (fi, p, a) in cs {
                                    let n = mesh
                                        .nodes
                                        .iter()
                                        .filter(|q| {
                                            ((q.x.value() - p[0]).powi(2)
                                                + (q.y.value() - p[1]).powi(2)
                                                + (q.z.value() - p[2]).powi(2))
                                            .sqrt()
                                                <= 0.01
                                        })
                                        .count();
                                    let _ = writeln!(
                                        out,
                                        "CORNERN {name} {} face {fi} corner ({:.4}, {:.4}, {:.4}) angle {:.3} deg nodes {n}",
                                        solid.product,
                                        p[0],
                                        p[1],
                                        p[2],
                                        a.to_degrees()
                                    );
                                }
                            }
                        }
                        let _ = std::fs::write(format!("{dir}/{name}.txt"), out);
                    }
                    let (outcome, quality) = judge(&mesh);
                    Entry {
                        model: name,
                        size,
                        outcome,
                        detail: String::new(),
                        elapsed,
                        quality: Some(quality),
                        reference: None,
                    }
                }
                Err(e) => refused(name, size, &e, start.elapsed()),
            };
            entry.reference = reference;
            entry
        }
    }
}

/// The arguments of `rumi-mesh-score one` for a model: with a reference, `runs_root` last, where Gmsh's runs go.
fn child_args(model: &Model, options: &Options, runs_root: &Path) -> Vec<String> {
    let mut args = vec!["one".to_string()];
    match (model, options.step_size(&model.name())) {
        (Model::Step(path), None) => {
            args.extend(["step".into(), path.display().to_string()]);
            args.push(options.per_diagonal.value().to_string());
        }
        (Model::Step(path), Some(size)) => {
            args.extend(["step-at".into(), path.display().to_string()]);
            args.push(size.value().to_string());
        }
        (Model::Dump(path), size) => {
            args.extend(["dump-at".into(), path.display().to_string()]);
            // No size: 0, which `parse_child` refuses, so the child says so (`score_child` refuses it first).
            args.push(size.map_or(0.0, |s| s.value()).to_string());
        }
        (Model::Tube { length }, _) => {
            args.extend(["tube".into(), length.value().to_string()]);
            args.push(options.per_diagonal.value().to_string());
        }
    }
    args.push(
        if options.reference {
            "reference"
        } else {
            "alone"
        }
        .into(),
    );
    if options.reference {
        args.push(runs_root.display().to_string());
    }
    args
}

/// The model and options `rumi-mesh-score one` was given (`child_args`' inverse), or `None`.
pub fn parse_child(args: &[String]) -> Option<(Model, Options)> {
    let [kind, what, per, reference] = args else {
        return None;
    };
    let number: f64 = per
        .parse()
        .ok()
        .filter(|v: &f64| *v > 0.0 && v.is_finite())?;
    let (model, size) = match kind.as_str() {
        "step" => (Model::Step(PathBuf::from(what)), None),
        "step-at" => (Model::Step(PathBuf::from(what)), Some(Length::new(number))),
        "dump-at" => (Model::Dump(PathBuf::from(what)), Some(Length::new(number))),
        "tube" => (
            Model::Tube {
                length: Length::new(what.parse().ok()?),
            },
            None,
        ),
        _ => return None,
    };
    let reference = match reference.as_str() {
        "reference" => true,
        "alone" => false,
        _ => return None,
    };
    let options = Options {
        per_diagonal: if size.is_some() {
            Options::default().per_diagonal
        } else {
            Ratio::new(number)
        },
        size,
        reference,
        ..Options::default()
    };
    Some((model, options))
}

/// One model in a child process of `exe` (this crate's binary) under `options.cpu` of CPU time and
/// [`Options::wall`] of wall time; Gmsh's reference runs go under `runs_root`.
fn score_child(model: &Model, options: &Options, exe: &Path, runs_root: &Path) -> Entry {
    let name = model.name();
    let start = Instant::now();
    if matches!(model, Model::Dump(_)) && options.size.is_none() {
        // The child's own refusal, without a child: its arguments could not carry the missing size.
        return score_here(model, options, runs_root, &mut |_| {});
    }
    // The child's last JSON line: its provisional entry when it was killed while meshing.
    let last_json = |stdout: &str| {
        stdout
            .lines()
            .rev()
            .find(|l| l.starts_with('{'))
            .and_then(|l| serde_json::from_str::<Value>(l).ok())
            .map(|v| Entry::from_json(&v))
    };
    let lost = |outcome: Outcome, detail: String, stdout: &str| {
        let known = last_json(stdout).and_then(Result::ok);
        Entry {
            model: name.clone(),
            size: known.as_ref().map_or(Length::new(0.0), |e| e.size),
            outcome,
            detail,
            elapsed: start.elapsed(),
            quality: None,
            reference: known.and_then(|e| e.reference),
        }
    };
    // `ulimit -t` takes whole seconds: the limit set, which a `SIGKILL` is judged against.
    let limit = Duration::from_secs(options.cpu.as_secs().max(1));
    let cpu = limit.as_secs().to_string();
    let child = Command::new("sh")
        .arg("-c")
        .arg("ulimit -t \"$0\" && exec \"$@\"")
        .arg(&cpu)
        .arg(exe)
        .args(child_args(model, options, runs_root))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return lost(Outcome::Crashed("spawn".into()), e.to_string(), ""),
    };
    // Drain both pipes on threads so a chatty child never blocks on a full pipe.
    let drain = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_string(&mut text);
            }
            text
        })
    };
    let out = drain(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    );
    let err = drain(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    );
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() > options.wall() => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => break None,
        }
    };
    let stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    let last_err = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .to_string();
    let Some(status) = status else {
        return lost(
            Outcome::OverBudget,
            format!("killed at the wall cap of {:?}", options.wall()),
            &stdout,
        );
    };
    if let Some(sig) = status.signal() {
        // The child meshes on one thread, so its CPU time is at most its wall time: a `SIGKILL` before the wall
        // clock reaches the budget came from outside (the out-of-memory killer, a `kill -9`), not the CPU limit.
        let past_limit = sig == SIGXCPU || (sig == SIGKILL && start.elapsed() >= limit);
        return if past_limit {
            lost(
                Outcome::OverBudget,
                format!("past {cpu} CPU seconds"),
                &stdout,
            )
        } else {
            lost(Outcome::Crashed(format!("signal {sig}")), last_err, &stdout)
        };
    }
    if !status.success() {
        return lost(
            Outcome::Crashed(format!("exit {}", status.code().unwrap_or(-1))),
            last_err,
            &stdout,
        );
    }
    match last_json(&stdout) {
        Some(Ok(entry)) if !(entry.outcome == Outcome::OverBudget && entry.detail.is_empty()) => {
            entry
        }
        _ => lost(Outcome::Crashed("no result".into()), last_err, &stdout),
    }
}

/// Scores `models`, each in a child process of `exe` (this crate's binary), `options.jobs` at a time; the entries in
/// `models`' order. With `options.reference`, Gmsh's runs (provenance, ADR-0010) are kept under `runs_root`.
pub fn score(models: &[Model], options: &Options, exe: &Path, runs_root: &Path) -> Vec<Entry> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<Option<Entry>>> = Mutex::new(vec![None; models.len()]);
    std::thread::scope(|s| {
        for _ in 0..options.jobs.max(1).min(models.len().max(1)) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(model) = models.get(i) else { break };
                    let entry = score_child(model, options, exe, runs_root);
                    if let Ok(mut d) = done.lock() {
                        d[i] = Some(entry);
                    }
                }
            });
        }
    });
    done.into_inner()
        .unwrap_or_default()
        .into_iter()
        .zip(models)
        .map(|(e, m)| {
            e.unwrap_or_else(|| Entry {
                model: m.name(),
                size: Length::new(0.0),
                outcome: Outcome::Crashed("lost".into()),
                detail: String::new(),
                elapsed: Duration::ZERO,
                quality: None,
                reference: None,
            })
        })
        .collect()
}

fn options_json(options: &Options) -> Value {
    json!({
        "per_diagonal": options.per_diagonal.value(),
        "sizes": options.sizes.iter().map(|(m, s)| (m.clone(), json!(s.value()))).collect::<serde_json::Map<_, _>>(),
        "cpu_s": options.cpu.as_secs(),
        "reference": options.reference,
        "r6_min_dihedral_deg": R6_MIN_DIHEDRAL.radians().to_degrees(),
    })
}

/// Writes the scoreboard as `scoreboard.json` (the options, then the entries) in a run of tool `mesh-score` under
/// `runs_root`; the run's inputs are the options and the entries, so a board of the same results is the same run.
///
/// # Errors
/// `Failed` with `what` `"run"` when the run cannot be made or written.
pub fn write_board(entries: &[Entry], options: &Options, runs_root: &Path) -> Result<Run, Error> {
    let board = json!({
        "options": options_json(options),
        "entries": entries.iter().map(Entry::to_json).collect::<Vec<_>>(),
    });
    let bytes = serde_json::to_vec_pretty(&board).map_err(|e| Error::Failed {
        what: "run",
        detail: e.to_string(),
    })?;
    let fail = |e: &dyn std::fmt::Display| Error::Failed {
        what: "run",
        detail: e.to_string(),
    };
    let run = Run::start(
        runs_root,
        TOOL,
        env!("CARGO_PKG_VERSION"),
        &[("scoreboard", &bytes)],
        &[],
    )
    .map_err(|e| fail(&format!("{e:?}")))?;
    if run.hit {
        return Ok(run);
    }
    std::fs::write(run.dir.join(BOARD), &bytes).map_err(|e| fail(&e))?;
    run.finish().map_err(|e| fail(&e))
}

/// The entries of the scoreboard in `run_dir`.
///
/// # Errors
/// `Failed` with `what` `"io"` when the file cannot be read, `"scoreboard"` when it is not a board.
pub fn read_board(run_dir: &Path) -> Result<Vec<Entry>, Error> {
    let path = run_dir.join(BOARD);
    let text = std::fs::read_to_string(&path).map_err(|e| Error::Failed {
        what: "io",
        detail: format!("{}: {e}", path.display()),
    })?;
    let v: Value = serde_json::from_str(&text).map_err(|e| Error::Failed {
        what: "scoreboard",
        detail: e.to_string(),
    })?;
    v["entries"]
        .as_array()
        .ok_or(Error::Failed {
            what: "scoreboard",
            detail: "no entries".into(),
        })?
        .iter()
        .map(Entry::from_json)
        .collect()
}

/// A committed baseline: the options to score with and each model's outcome.
#[derive(Debug, Clone, PartialEq)]
pub struct Baseline {
    /// The mesh size over a STEP model's diagonal.
    pub per_diagonal: Ratio,
    /// The CPU budget of each model.
    pub cpu: Duration,
    /// Each model's outcome, by [`Model::name`].
    pub models: BTreeMap<String, Outcome>,
    /// A model's own size, in place of `per_diagonal`, each set by a stated rule (CR #3319).
    pub sizes: BTreeMap<String, Length>,
}

impl Baseline {
    /// Reads `{"per_diagonal": <ratio>, "cpu_s": <seconds>, "models": {"<model>": "<outcome kind>", ...}}`, and
    /// optionally `"sizes": {"<model>": {"mm": <size>, "rule": "<the rule that sets it>"}, ...}` (CR #3319): a model of
    /// `models` meshed at its own size, never without the rule, and no other key.
    ///
    /// # Errors
    /// `Failed` with `what` `"baseline"`, naming what is missing or wrong.
    pub fn from_json(text: &str) -> Result<Baseline, Error> {
        let fail = |detail: String| Error::Failed {
            what: "baseline",
            detail,
        };
        let v: Value = serde_json::from_str(text).map_err(|e| fail(e.to_string()))?;
        let per = v["per_diagonal"]
            .as_f64()
            .filter(|p| *p > 0.0 && p.is_finite());
        let per = per.ok_or_else(|| fail("per_diagonal is not a positive number".into()))?;
        let cpu = v["cpu_s"]
            .as_u64()
            .filter(|s| *s > 0)
            .ok_or_else(|| fail("cpu_s is not a positive whole number".into()))?;
        let mut models = BTreeMap::new();
        for (name, kind) in v["models"]
            .as_object()
            .ok_or_else(|| fail("no models".into()))?
        {
            let outcome = kind
                .as_str()
                .and_then(Outcome::parse)
                .ok_or_else(|| fail(format!("{name}: {kind}")))?;
            models.insert(name.clone(), outcome);
        }
        let mut sizes = BTreeMap::new();
        if let Some(given) = v.get("sizes") {
            let given = given
                .as_object()
                .ok_or_else(|| fail("sizes is not an object".into()))?;
            for (name, size) in given {
                if !models.contains_key(name) {
                    return Err(fail(format!(
                        "sizes: {name} is not a model of the baseline"
                    )));
                }
                let entry = size
                    .as_object()
                    .ok_or_else(|| fail(format!("sizes: {name}: not an object")))?;
                if let Some(key) = entry.keys().find(|k| *k != "mm" && *k != "rule") {
                    return Err(fail(format!("sizes: {name}: unknown key {key}")));
                }
                let mm = entry
                    .get("mm")
                    .and_then(Value::as_f64)
                    .filter(|m| *m > 0.0 && m.is_finite())
                    .ok_or_else(|| fail(format!("sizes: {name}: mm is not a positive number")))?;
                entry
                    .get("rule")
                    .and_then(Value::as_str)
                    .filter(|r| !r.trim().is_empty())
                    .ok_or_else(|| fail(format!("sizes: {name}: no rule")))?;
                sizes.insert(name.clone(), Length::new(mm));
            }
        }
        Ok(Baseline {
            per_diagonal: Ratio::new(per),
            cpu: Duration::from_secs(cpu),
            models,
            sizes,
        })
    }

    /// The default options with this baseline's size, its models' own sizes and its budget.
    pub fn options(&self) -> Options {
        Options {
            per_diagonal: self.per_diagonal,
            cpu: self.cpu,
            sizes: self.sizes.clone(),
            ..Options::default()
        }
    }
}

/// A model whose outcome is later in R11's order than its baseline's, or that has no entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Regression {
    /// The model.
    pub model: String,
    /// Its baseline outcome.
    pub was: Outcome,
    /// Its outcome now; `None` when it has no entry.
    pub now: Option<Outcome>,
}

/// Every model of `baseline` that regressed in `entries`, in model order. A model the baseline lacks is not checked.
pub fn regressions(baseline: &Baseline, entries: &[Entry]) -> Vec<Regression> {
    let now: BTreeMap<&str, &Outcome> = entries
        .iter()
        .map(|e| (e.model.as_str(), &e.outcome))
        .collect();
    baseline
        .models
        .iter()
        .filter_map(|(model, was)| match now.get(model.as_str()) {
            None => Some(Regression {
                model: model.clone(),
                was: was.clone(),
                now: None,
            }),
            Some(o) if o.rank() > was.rank() => Some(Regression {
                model: model.clone(),
                was: was.clone(),
                now: Some((*o).clone()),
            }),
            Some(_) => None,
        })
        .collect()
}
