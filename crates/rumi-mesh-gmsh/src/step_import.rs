//! `step_import`: what Gmsh's `occ` kernel (OCCT) reads from a STEP file, as the reference for `rumi-step`
//! (plan #834; protocol `agent_docs/oracles/gmsh.md`, "step_import").

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Area, Length, Point3, Volume};
use rumi_jobs::Run;
use serde::Deserialize;

use crate::{Error, GMSH_VERSION, check_version};

/// The driver the run directory gets as `step_import.py`.
const STEP_IMPORT_PY: &str = include_str!("step_import.py");

/// An axis-aligned bounding box, mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepBbox {
    /// The corner with the smallest coordinates.
    pub min: Point3,
    /// The corner with the largest coordinates.
    pub max: Point3,
}

/// OCCT's mass properties of one volume (`occ.getMass`, `occ.getCenterOfMass`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepMass {
    /// Surface area: the sum over the volume's faces.
    pub area: Area,
    /// Enclosed volume.
    pub volume: Volume,
    /// Centre of mass at uniform density.
    pub centroid: Point3,
}

/// One volume (solid) of the import.
#[derive(Debug, Clone, PartialEq)]
pub struct StepVolume {
    /// Gmsh's volume tag.
    pub tag: i32,
    /// Faces bounding the volume.
    pub faces: usize,
    /// Distinct edges of those faces, degenerate ones included.
    pub edges: usize,
    /// Edges among them no longer than `COINCIDENT` (a sphere pole).
    pub degenerate_edges: usize,
    /// Gmsh's default OCC bounding box (loose on B-splines).
    pub bbox: StepBbox,
    /// The bounding box with `Geometry.OCCBoundsUseStl` on: that of the tessellation.
    pub tessellation_bbox: StepBbox,
    /// OCCT's mass properties: `Some` when read from a `mass.json` (`step_import`, `with_masses_json`).
    pub mass: Option<StepMass>,
}

/// What `step_import` read: the content of a run's `summary.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct StepSummary {
    /// The Gmsh version that wrote it.
    pub gmsh_version: String,
    /// The OCCT version Gmsh was built with.
    pub occt_version: String,
    /// Curves bounding no surface.
    pub free_curves: usize,
    /// The volumes, ascending by tag.
    pub volumes: Vec<StepVolume>,
}

#[derive(Deserialize)]
struct RawBbox {
    min: [f64; 3],
    max: [f64; 3],
}

#[derive(Deserialize)]
struct RawVolume {
    tag: i32,
    faces: usize,
    edges: usize,
    degenerate_edges: usize,
    bbox: RawBbox,
    tessellation_bbox: RawBbox,
}

#[derive(Deserialize)]
struct RawSummary {
    gmsh_version: String,
    occt_version: String,
    free_curves: usize,
    volumes: Vec<RawVolume>,
}

#[derive(Deserialize)]
struct RawMass {
    tag: i32,
    area: f64,
    volume: f64,
    centroid: [f64; 3],
}

#[derive(Deserialize)]
struct RawMasses {
    volumes: Vec<RawMass>,
}

fn bbox(b: &RawBbox) -> StepBbox {
    let p = |c: [f64; 3]| Point3 {
        x: Length::new(c[0]),
        y: Length::new(c[1]),
        z: Length::new(c[2]),
    };
    StepBbox {
        min: p(b.min),
        max: p(b.max),
    }
}

impl StepSummary {
    /// Parses a `summary.json` (also the form of `fixtures/step/<stem>.oracle.json`).
    pub fn from_json(text: &str) -> Result<StepSummary, serde_json::Error> {
        let raw: RawSummary = serde_json::from_str(text)?;
        Ok(StepSummary {
            gmsh_version: raw.gmsh_version,
            occt_version: raw.occt_version,
            free_curves: raw.free_curves,
            volumes: raw
                .volumes
                .iter()
                .map(|v| StepVolume {
                    tag: v.tag,
                    faces: v.faces,
                    edges: v.edges,
                    degenerate_edges: v.degenerate_edges,
                    bbox: bbox(&v.bbox),
                    tessellation_bbox: bbox(&v.tessellation_bbox),
                    mass: None,
                })
                .collect(),
        })
    }

    /// Sets each volume's `mass` from a `mass.json` (also the form of `fixtures/step/<stem>.mass.json`),
    /// matching volumes by tag. A volume the file lacks keeps `None`; a tag the summary lacks is ignored.
    pub fn with_masses_json(mut self, text: &str) -> Result<StepSummary, serde_json::Error> {
        let raw: RawMasses = serde_json::from_str(text)?;
        for m in raw.volumes {
            if let Some(v) = self.volumes.iter_mut().find(|v| v.tag == m.tag) {
                v.mass = Some(StepMass {
                    area: Area::new(m.area),
                    volume: Volume::new(m.volume),
                    centroid: bbox(&RawBbox {
                        min: m.centroid,
                        max: m.centroid,
                    })
                    .min,
                });
            }
        }
        Ok(self)
    }
}

/// Imports the STEP file `step` with Gmsh's `occ` kernel in a new `rumi-jobs` run under `runs_root` (tool
/// `gmsh-step-import`, version [`GMSH_VERSION`]) that keeps `input.step`, `params.json`, `step_import.py`
/// `summary.json` and `mass.json`, and returns the run with the parsed summary. `python3` on `PATH` must import `gmsh`
/// [`GMSH_VERSION`] (the venv's `bin` first, `tools/oracle-gmsh/README.md`). A failed Gmsh run is
/// [`Error::GmshFailed`]; a `summary.json` that does not parse is [`Error::Summary`], a `mass.json` that does not parse
/// is [`Error::Mass`].
pub fn step_import(step: &Path, runs_root: &Path) -> Result<(Run, StepSummary), Error> {
    let python = OsStr::new("python3");
    check_version(python)?;
    let step_bytes = std::fs::read(step)?;
    let params = serde_json::json!({ "degenerate_mm": COINCIDENT.length().value() }).to_string();
    let inputs: Vec<(&str, &[u8])> = vec![
        ("input.step", &step_bytes),
        ("params.json", params.as_bytes()),
        ("step_import.py", STEP_IMPORT_PY.as_bytes()),
    ];
    let run = Run::create(runs_root, "gmsh-step-import", GMSH_VERSION, &inputs, &[])?;
    for (name, bytes) in &inputs {
        std::fs::write(run.dir.join(name), bytes)?;
    }
    let out = Command::new(python)
        .args(["-I", "step_import.py"])
        .current_dir(&run.dir)
        .output()?;
    if !out.status.success() {
        return Err(Error::GmshFailed {
            status: out.status,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }
    let summary = read_summary(&run.dir)?;
    let masses = crate::read_named(&run.dir.join("mass.json"), |p| std::fs::read_to_string(p))?;
    let summary = apply_masses(summary, &masses)?;
    Ok((run, summary))
}

/// Applies the text of a run's `mass.json` to `summary`.
fn apply_masses(summary: StepSummary, text: &str) -> Result<StepSummary, Error> {
    summary.with_masses_json(text).map_err(Error::Mass)
}

/// Reads and parses `summary.json` of a run directory; a failed read is [`Error::Io`] naming the file.
fn read_summary(dir: &Path) -> Result<StepSummary, Error> {
    let text = crate::read_named(&dir.join("summary.json"), |p| std::fs::read_to_string(p))?;
    StepSummary::from_json(&text).map_err(Error::Summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run dir under `target/tmp` with a fixed name, removed (not created) so a rerun starts clean.
    fn fresh_dir(name: &str) -> std::path::PathBuf {
        let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_bad_mass_json_names_mass_json() {
        let summary = StepSummary::from_json(
            r#"{"gmsh_version": "g", "occt_version": "o", "free_curves": 0, "volumes": []}"#,
        );
        let summary = summary.unwrap_or_else(|e| panic!("summary fixture: {e}"));
        let e = apply_masses(summary, "{ not json").unwrap_err();
        assert!(e.to_string().contains("mass.json"), "{e}");
    }

    #[test]
    fn missing_summary_error_names_its_path() {
        let dir = fresh_dir("rumi-missing-summary-no-such-run");
        match read_summary(&dir) {
            Err(Error::Io(e)) => assert!(e.to_string().contains("summary.json"), "{e}"),
            other => panic!("expected Error::Io, got {other:?}"),
        }
    }

    #[test]
    fn malformed_summary_names_summary_json() {
        let dir = fresh_dir("rumi-malformed-summary-run");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("summary.json"), "{ not json").unwrap();
        match read_summary(&dir) {
            Err(e @ Error::Summary(_)) => assert!(e.to_string().contains("summary.json"), "{e}"),
            other => panic!("expected Error::Summary, got {other:?}"),
        }
    }
}
