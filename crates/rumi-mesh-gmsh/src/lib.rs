//! STEP to a Tet4 or Tet10 `VolumeMesh` through a Gmsh subprocess (ADR-0005; protocol
//! `agent_docs/oracles/gmsh.md`). Gmsh is GPL: it runs only as a separate process exchanging files.

mod off_part;
mod record;
mod repair;
mod script;
mod step_import;

pub use record::{Recorded, record_oracle};
pub use step_import::{StepBbox, StepMass, StepSummary, StepVolume, step_import};

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use rumi_core::tolerance::{IMPORT_BOOLEAN, PROBE, TET10_REPAIRED};
use rumi_core::{Length, Ratio};
use rumi_jobs::Run;
use rumi_mesh::VolumeMesh;
use rumi_predicates::Orientation;
use rumi_validate::{Folded, Report, SolveFor, Validate, folded};
use serde::{Deserialize, Serialize};

/// The Gmsh version rumi is pinned to (`tools/oracle-gmsh/requirements.txt`).
pub const GMSH_VERSION: &str = "4.15.2";

/// Where to get the pinned Gmsh; every "Gmsh unusable" error names it.
const REQUIREMENTS: &str = "tools/oracle-gmsh/requirements.txt";

/// Why meshing failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// `python3` is missing, cannot import `gmsh`, or `gmsh` is not [`GMSH_VERSION`].
    GmshUnavailable {
        /// What went wrong when asking `python3` for `gmsh.__version__`.
        detail: String,
    },
    /// `python3 -I mesh.py` or `step_import.py` ran and failed, or exited 0 and the face map then failed in [`open_mesh`].
    GmshFailed {
        /// Its exit status.
        status: std::process::ExitStatus,
        /// Its stderr, which carries Gmsh's error lines, or the face-map error when `status` is 0.
        stderr: String,
    },
    /// Reading the STEP file, writing the run directory, or reading a run's `mesh.msh` or `names.json`
    /// ([`open_mesh`]; the text names the file).
    Io(std::io::Error),
    /// The MSH Gmsh wrote could not be read.
    Mesh(rumi_mesh::Error),
    /// [`Error::Mesh`] for an element without volume, in a mesh with [`GmshSettings::elements_per_turn`]. `Display` adds that a larger
    /// `min_size_mm` may avoid it: such a mesh can have elements so small that their corners are merged into one.
    NoVolume(rumi_mesh::Error),
    /// The `names.json` `mesh.py` wrote could not be read.
    Names(serde_json::Error),
    /// The `summary.json` `step_import.py` wrote could not be parsed.
    Summary(serde_json::Error),
    /// The `mass.json` `step_import.py` wrote could not be parsed.
    Mass(serde_json::Error),
    /// [`open_mesh`] could not apply a face-map name from `names.json`. [`mesh_step`] reports it as
    /// [`Error::GmshFailed`].
    FaceMap {
        /// Which face name, and why.
        detail: String,
    },
    /// [`open_mesh`] found two solids with different Gmsh names whose last `/` components are equal, which
    /// would merge them into one region (one material), a named solid whose region starts with `gmsh:`
    /// (kept for unnamed volumes), which would merge with one, or a volume tag named twice with
    /// different regions.
    RegionName {
        /// The raw name or names and the region.
        detail: String,
    },
    /// The mesh [`open_mesh`] read is not a `rumi-validate` pass: a check failed, or no check ran (no tets).
    /// The report holds every violation, each naming its check and the element or face; [`mesh_step`]
    /// passes it through. `Display` shows the first 10 and then `; and <k> more`, or `no check ran`.
    InvalidMesh(Report),
    /// A [`GmshSettings`] value is out of its range ([`GmshSettings::check`]).
    Setting {
        /// The setting by its name in `params.json`, the value and the range.
        detail: String,
    },
    /// The mesh needs more than [`GmshSettings::max_nodes`].
    Nodes {
        /// The limit.
        most: u32,
    },
    /// The Tet10 mesh [`open_mesh`] read has elements folded by a curved edge, on which no displacement can be
    /// solved (ADR-0099): the mesh of a run from before the repair of ADR-0100, or one that repair cannot clear (none is
    /// known), which [`mesh_step`] passes through. `Display` starts with `invalid mesh`, says how many there are and where
    /// the first is, and what to do instead.
    Folded(Folded),
}

/// How many violations [`Error::InvalidMesh`] displays before `; and <k> more`.
const SHOWN_VIOLATIONS: usize = 10;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::GmshUnavailable { detail } => write!(
                f,
                "gmsh {GMSH_VERSION} is not usable ({detail}); install it from {REQUIREMENTS} \
                 and put the venv's bin on PATH (tools/oracle-gmsh/README.md)"
            ),
            // Exit 0 means Gmsh meshed and the client then found a face-map problem.
            Error::GmshFailed { status, stderr } if status.success() => {
                write!(f, "gmsh faces.json: {stderr}")
            }
            Error::GmshFailed { status, stderr } => write!(f, "gmsh failed ({status}): {stderr}"),
            Error::Setting { detail } => write!(f, "{detail}"),
            Error::Nodes { most } => write!(
                f,
                "max_nodes: making the mesh takes more than the {most} nodes allowed; give a larger max_nodes or a larger size_mm"
            ),
            Error::Io(e) => write!(f, "gmsh run directory: {e}"),
            Error::Mesh(e) => write!(f, "gmsh output: {e}"),
            Error::NoVolume(e) => {
                write!(f, "gmsh output: {e}; a larger min_size_mm may avoid it")
            }
            Error::Names(e) => write!(f, "gmsh names.json read: {e}"),
            Error::Summary(e) => write!(f, "gmsh summary.json read: {e}"),
            Error::Mass(e) => write!(f, "gmsh mass.json read: {e}"),
            Error::FaceMap { detail } => write!(f, "gmsh names.json: {detail}"),
            Error::RegionName { detail } => write!(f, "gmsh names.json: {detail}"),
            // Capped: one Gmsh winding change flips every boundary triangle, and the solvers copy
            // this line into `Failed { detail }`. The report keeps the full list.
            Error::InvalidMesh(report) if report.ran().is_empty() => {
                write!(f, "invalid mesh: {report}")
            }
            Error::InvalidMesh(report) => {
                let all = report.violations();
                let found: Vec<String> = all
                    .iter()
                    .take(SHOWN_VIOLATIONS)
                    .map(|v| v.to_string())
                    .collect();
                write!(f, "invalid mesh: {}", found.join("; "))?;
                if all.len() > SHOWN_VIOLATIONS {
                    write!(f, "; and {} more", all.len() - SHOWN_VIOLATIONS)?;
                }
                Ok(())
            }
            Error::Folded(folded) => write!(
                f,
                "invalid mesh: {folded}. No displacement can be solved on this mesh. If an older rumi made it, start again \
                 from the mesh step: such a mesh is now repaired. Otherwise use the in-house mesher, a smaller size, or \
                 linear elements (they give the same temperature, but a less accurate displacement)"
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Meshes the STEP file `step` with Tet4 of at most `mesh_size`, in a new `rumi-jobs` run under
/// `runs_root` (tool `gmsh`, version [`GMSH_VERSION`]) that keeps `input.step`, `params.json`, `mesh.py`,
/// `mesh.msh` and `names.json`, and `mesh_notes.json` when there is something to warn of ([`run_warnings`]).
/// `python3 -I mesh.py` (Gmsh's Python API, still a subprocess) fragments the
/// solids so bonded parts share one conformal mesh. A named solid's tets get its STEP name as region
/// (`glass`); an unnamed solid's stay `gmsh:<volume tag>`. Face tags are `gmsh:<surface id>`, except the
/// faces named by an optional `<stem>.faces.json` beside `step` (a JSON object from face name to a point
/// `[x, y, z]` on the face, mm; a hashed run input `faces.json`): each takes its map name. A name given
/// twice, a point that is not three finite numbers, a point on no surface, on more than one, or on an
/// interior surface (a bonded interface between two solids), two names on one surface, or a name equal
/// to another surface's `gmsh:<id>` tag (interior surfaces included) is [`Error::GmshFailed`] naming the
/// face (the list: "Face-map errors" in `agent_docs/oracles/gmsh.md`).
/// An optional `<stem>.heal.json` beside `step` (a hashed run input `heal.json`:
/// `{"drop": [<solid>...], "cut": [[<object>, <tool>]...]}`, a solid named by its region) is applied before
/// fragmenting: each `drop` solid is removed with every curve left with no surface, each `cut` pair's
/// object is cut by its tool (the tool stays) and the result keeps the object's name. An unknown or
/// repeated solid, or a `cut` tool or object that is also dropped, is [`Error::GmshFailed`] with a
/// `heal.json:` message naming it. A mesh that fails a
/// `rumi-validate` check, or on which no check ran, is [`Error::InvalidMesh`], from [`open_mesh`].
/// Two solids with different names whose last `/` component is equal, a named solid whose region
/// starts with `gmsh:` (kept for unnamed volumes), or a volume tag named twice with different regions,
/// are [`Error::RegionName`] naming it or them, from [`open_mesh`].
/// `python3` on `PATH` must import `gmsh` [`GMSH_VERSION`] (the venv's `bin` first, `tools/oracle-gmsh/README.md`).
pub fn mesh_step(
    step: &Path,
    mesh_size: Length,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    mesh_step_with(OsStr::new("python3"), step, mesh_size, runs_root)
}

/// The element order of a mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ElementOrder {
    /// Tet4: four corner nodes.
    Linear,
    /// Tet10: corners plus mid-edge nodes, which Gmsh places on the CAD geometry (`Mesh.ElementOrder` 2).
    Quadratic,
}

/// What to mesh: the element size, order and import boolean tolerance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshSpec {
    /// The element size, at most.
    pub size: Length,
    /// The element order.
    pub order: ElementOrder,
    /// Gmsh's `Geometry.ToleranceBoolean` for the import, normally `IMPORT_BOOLEAN`. Part of the run id.
    pub boolean_tolerance: Length,
}

/// [`mesh_step`] with a [`MeshSpec`]: `Linear` is `mesh_step(step, spec.size, runs_root)`; `Quadratic` meshes
/// the same way with `"order": 2` in `params.json` (protocol v7), so the mesh has `tet_mids` and
/// `boundary_mids` and a different run id. Gmsh puts each boundary mid-edge node on the CAD geometry, which can fold
/// an element beside a small curved feature (ADR-0099). Such a mesh is repaired once it has passed the checks: the curved
/// edges there are made straighter, which moves their mid-edge nodes off the geometry (ADR-0100). `mesh.msh` keeps what
/// Gmsh wrote; the run says how many nodes moved and which faces they left, on stderr and in [`run_warnings`]. It says there
/// too when a mesh of either order, as it is after a repair, lies far off the round faces of the part, or could not be
/// compared with it (ADR-0101).
pub fn mesh_step_spec(
    step: &Path,
    spec: &MeshSpec,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    mesh_step_ordered(
        OsStr::new("python3"),
        step,
        spec.size,
        spec.order,
        spec.boolean_tolerance,
        &GmshSettings::default(),
        runs_root,
    )
}

/// The caller's settings of a Gmsh mesh besides its [`MeshSpec`] (spec E8-01, `mesh`), each Gmsh's own default when `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GmshSettings {
    /// How many elements Gmsh aims for around a full circle, so a curved face is finer than a flat one
    /// (`Mesh.MeshSizeFromCurvature`). At least 3; `None` is off.
    pub elements_per_turn: Option<u32>,
    /// The smallest element size Gmsh may choose (`Mesh.MeshSizeMin`). Above zero and at most the mesh's size. `None` is the mesh's size over
    /// [`Self::SIZE_OVER_LEAST`] with [`Self::elements_per_turn`], and none without.
    pub min_size: Option<Length>,
    /// The most nodes at element corners in the whole mesh, at least 4. A mesh that needs more is refused, [`Error::Nodes`]; `None` is no
    /// limit. Gmsh stops soon after the limit while it fills the solids, but makes the whole surface first. A quadratic mesh's nodes on edges
    /// are not counted.
    pub max_nodes: Option<u32>,
}

impl GmshSettings {
    /// The least [`Self::elements_per_turn`] (a count): fewer do not go around a circle.
    pub const LEAST_PER_TURN: u32 = 3;
    /// The least [`Self::max_nodes`] (a count): a tet's.
    pub const LEAST_NODES: u32 = 4;
    /// The mesh's size over the default of [`Self::min_size`] with [`Self::elements_per_turn`] (a ratio, CR #3597). At a point where a face's
    /// curvature has no limit, as where a fillet ends, Gmsh would make ever smaller elements, down to 1e-6 mm, and the mesh is refused. Of 66
    /// meshes of nine NIST parts, 6 are made without a smallest size, 63 with 1/1000 of the size, 64 with 1/100, 61 with 1/30 and 65 with
    /// 1/10. 1/1000 leaves worse elements, and 1/10 no longer resolves small fillets.
    pub const SIZE_OVER_LEAST: f64 = 100.0;

    /// These settings at the mesh size `size`, with the default of [`Self::min_size`] filled in.
    fn filled(&self, size: Length) -> Self {
        let default =
            (self.elements_per_turn).map(|_| Length::new(size.value() / Self::SIZE_OVER_LEAST));
        GmshSettings {
            min_size: self.min_size.or(default),
            ..*self
        }
    }

    /// # Errors
    /// [`Error::Setting`] for a value out of its range at the mesh size `size`, naming the setting as `params.json` and the
    /// `mesh` tool do.
    pub fn check(&self, size: Length) -> Result<(), Error> {
        let bad = |detail: String| Err(Error::Setting { detail });
        if let Some(n) = self.elements_per_turn.filter(|n| *n < Self::LEAST_PER_TURN) {
            return bad(format!(
                "elements_per_turn: {n} must be at least {}",
                Self::LEAST_PER_TURN
            ));
        }
        if let Some(n) = self.max_nodes.filter(|n| *n < Self::LEAST_NODES) {
            return bad(format!(
                "max_nodes: {n} must be at least {}",
                Self::LEAST_NODES
            ));
        }
        let (h, given) = (size.value(), self.min_size.map(Length::value));
        if let Some(least) = given.filter(|m| !(*m > 0.0 && *m <= h)) {
            return bad(format!(
                "min_size_mm: {least} must be above 0 and at most the mesh's size, {h} mm"
            ));
        }
        Ok(())
    }
}

/// [`mesh_step_spec`] with the caller's `settings`. The run's `params.json` also holds each setting given (`elements_per_turn`,
/// `min_size_mm`, `max_nodes`), and its `mesh.py` the lines that read them, so a run with a setting is a run of its own, and one with none is
/// [`mesh_step_spec`]'s, script and id. The default of [`GmshSettings::min_size`] with `elements_per_turn` is written as if it was given.
///
/// # Errors
/// [`GmshSettings::check`]'s; then [`mesh_step_spec`]'s, [`Error::Nodes`] and [`Error::NoVolume`].
pub fn mesh_step_set(
    step: &Path,
    spec: &MeshSpec,
    settings: &GmshSettings,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    settings.check(spec.size)?;
    mesh_step_ordered(
        OsStr::new("python3"),
        step,
        spec.size,
        spec.order,
        spec.boolean_tolerance,
        &settings.filled(spec.size),
        runs_root,
    )
}

/// The Gmsh driver the run directory gets as `mesh.py`.
const MESH_PY: &str = include_str!("mesh.py");

/// The line of [`MESH_PY`] that sets the largest element size; the settings' lines go after it.
const SIZE_LINE: &str =
    "    gmsh.option.setNumber(\"Mesh.MeshSizeMax\", params[\"mesh_size_mm\"])\n";

/// The line of [`MESH_PY`] that meshes; the lines of [`GmshSettings::max_nodes`] go before it.
const MESH_LINE: &str = "    gmsh.model.mesh.generate(3)\n";

/// Stops Gmsh once it has tried more than `max_nodes` nodes inside the solids. Gmsh asks for the size once for each of them, and gets back
/// what it had, so the mesh is the same. It drops some of those nodes again: few on most parts, but 24,344 tries gave 5,075 on nist ctc_05 rd
/// at 18 mm with 7 elements a turn, a mesh rumi refuses anyway. The surface's nodes are counted after, on the mesh.
const COUNT_LINES: &str = "    inside = 0

    def size(dim, tag, x, y, z, lc):
        global inside
        if dim == 3:
            inside += 1
            if inside > params[\"max_nodes\"]:
                print(\"max_nodes\", file=sys.stderr, flush=True)
                os._exit(1)
        return lc

    gmsh.model.mesh.setSizeCallback(size)
";

/// [`MESH_PY`], and with a setting given the lines that read it. The script is an input of the run, so it changes only for a run that
/// has a setting.
fn script(settings: &GmshSettings) -> String {
    let mut lines = SIZE_LINE.to_string();
    for (given, option, key) in [
        (
            settings.elements_per_turn.is_some(),
            "Mesh.MeshSizeFromCurvature",
            "elements_per_turn",
        ),
        (
            settings.min_size.is_some(),
            "Mesh.MeshSizeMin",
            "min_size_mm",
        ),
    ] {
        if given {
            lines += &format!("    gmsh.option.setNumber(\"{option}\", params[\"{key}\"])\n");
        }
    }
    let script = MESH_PY.replacen(SIZE_LINE, &lines, 1);
    match settings.max_nodes {
        Some(_) => script.replacen(MESH_LINE, &format!("{COUNT_LINES}{MESH_LINE}"), 1),
        None => script,
    }
}

fn mesh_step_with(
    python: &OsStr,
    step: &Path,
    mesh_size: Length,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    mesh_step_ordered(
        python,
        step,
        mesh_size,
        ElementOrder::Linear,
        IMPORT_BOOLEAN.length(),
        &GmshSettings::default(),
        runs_root,
    )
}

fn mesh_step_ordered(
    python: &OsStr,
    step: &Path,
    mesh_size: Length,
    order: ElementOrder,
    boolean_tolerance: Length,
    settings: &GmshSettings,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    check_version(python)?;
    let step_bytes = std::fs::read(step)?;
    // The optional face map `<stem>.faces.json` beside the STEP: face name to a point on it, mm.
    let faces_path = step.with_extension("faces.json");
    let faces_bytes = faces_path
        .is_file()
        .then(|| std::fs::read(&faces_path))
        .transpose()?;
    // The optional heal map `<stem>.heal.json` beside the STEP (protocol v7): solids to drop and cut.
    let heal_bytes = step
        .with_extension("heal.json")
        .is_file()
        .then(|| std::fs::read(step.with_extension("heal.json")))
        .transpose()?;
    // A hashed input, so the mesh size is part of the run id. `mesh.py` matches map points to surfaces
    // within `PROBE` (a hand-entered point), passed here so no tolerance is inlined in the script.
    let mut params = serde_json::json!({
        "mesh_size_mm": mesh_size.value(),
        "probe_mm": PROBE.length().value(),
        "boolean_tolerance_mm": boolean_tolerance.value(),
    });
    // Absent for `Linear`, so a Tet4 run keeps its params. Protocol v7.
    if order == ElementOrder::Quadratic {
        params["order"] = 2.into();
    }
    if let Some(n) = settings.elements_per_turn {
        params["elements_per_turn"] = n.into();
    }
    if let Some(least) = settings.min_size {
        params["min_size_mm"] = least.value().into();
    }
    if let Some(most) = settings.max_nodes {
        params["max_nodes"] = most.into();
    }
    let (params, script) = (params.to_string(), script(settings));
    let mut inputs: Vec<(&str, &[u8])> = vec![
        (INPUT_STEP, &step_bytes),
        (PARAMS, params.as_bytes()),
        ("mesh.py", script.as_bytes()),
    ];
    if let Some(faces) = &faces_bytes {
        inputs.push(("faces.json", faces));
    }
    if let Some(heal) = &heal_bytes {
        inputs.push(("heal.json", heal));
    }
    let run = Run::start(runs_root, "gmsh", GMSH_VERSION, &inputs, &[]).map_err(|e| match e {
        rumi_jobs::StartError::Io(e) => Error::Io(e),
        // Gmsh passes no upstream, so this never happens; no downcast through `io::Error`.
        stale @ rumi_jobs::StartError::Stale { .. } => {
            Error::Io(std::io::Error::other(stale.to_string()))
        }
    })?;
    if run.hit {
        let mesh = open_mesh(&run.dir)?;
        warn(&run_warnings(&run.dir)?);
        return Ok((run, mesh));
    }
    // A miss builds in a temporary directory; only a mesh that opens is published, so a failed or
    // invalid run is never complete and is rebuilt.
    let part = off_part::Part::read(step_bytes.clone());
    let built = build_in(python, &run.dir, &inputs)
        .and_then(|status| open_run(&run.dir, status))
        .and_then(|(mesh, _)| {
            let mesh = within_nodes(mesh, settings.max_nodes)?;
            // The mesh the run keeps: a repair has moved nodes off the part.
            let mut note = note_of(&run.dir)?;
            note.off_part = part.warnings_at(mesh_size, &mesh, &[], settings);
            write_note(&run.dir, &note)?;
            Ok((mesh, note.texts()))
        })
        .map_err(|e| match (e, settings.max_nodes) {
            (Error::GmshFailed { stderr, .. }, Some(most))
                if stderr.lines().any(|l| l == "max_nodes") =>
            {
                Error::Nodes { most }
            }
            (e, _) => name_smallest(e, settings),
        });
    let (mesh, warnings) = match built {
        Ok(opened) => opened,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&run.dir);
            return Err(e);
        }
    };
    let run = run.finish()?;
    warn(&warnings);
    Ok((run, mesh))
}

/// `e`, or for an element without volume in a mesh with [`GmshSettings::elements_per_turn`], [`Error::NoVolume`].
fn name_smallest(e: Error, settings: &GmshSettings) -> Error {
    match e {
        Error::Mesh(
            flat @ rumi_mesh::Error::NonPositiveTet {
                orientation: Orientation::Zero,
                ..
            },
        ) if settings.elements_per_turn.is_some() => Error::NoVolume(flat),
        e => e,
    }
}

/// The STEP file in a run directory.
const INPUT_STEP: &str = "input.step";

/// The file in a run directory that holds the mesh's size, order and settings.
const PARAMS: &str = "params.json";

/// `mesh`, unless its elements have more than `most` nodes at corners.
fn within_nodes(mesh: VolumeMesh, most: Option<u32>) -> Result<VolumeMesh, Error> {
    let Some(most) = most else {
        return Ok(mesh);
    };
    let mut corner = vec![false; mesh.nodes.len()];
    for &n in mesh.tets.iter().flatten() {
        corner[n] = true;
    }
    if corner.iter().filter(|c| **c).count() > most as usize {
        return Err(Error::Nodes { most });
    }
    Ok(mesh)
}

/// The file of a run that has something to warn of. Any other run has none.
const MESH_NOTES: &str = "mesh_notes.json";

/// What [`MESH_NOTES`] holds.
#[derive(Default, Serialize, Deserialize)]
struct Note {
    /// Of the repair, and of a fold it left ([`mesh_warnings`]).
    warnings: Vec<String>,
    /// Of the comparison with the part (ADR-0101).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    off_part: Vec<String>,
    /// [`TET10_REPAIRED`] as it was when the mesh step repaired this run's mesh, which [`read_run`] repairs to again; absent
    /// when it did not (ADR-0100).
    #[serde(skip_serializing_if = "Option::is_none")]
    repaired_to: Option<f64>,
}

impl Note {
    /// Every text, the repair's first.
    fn texts(self) -> Vec<String> {
        [self.warnings, self.off_part].concat()
    }
}

/// The [`Note`] of the run directory `run_dir`, empty when it has none. An error's text names the file.
fn note_of(run_dir: &Path) -> Result<Note, Error> {
    let path = run_dir.join(MESH_NOTES);
    if !path.exists() {
        return Ok(Note::default());
    }
    read_named(&path, |p| Ok(serde_json::from_slice(&std::fs::read(p)?)?))
}

/// Writes `note` into the run directory `run_dir`, when it has something to warn of.
fn write_note(run_dir: &Path, note: &Note) -> Result<(), Error> {
    if note.warnings.is_empty() && note.off_part.is_empty() {
        return Ok(());
    }
    let text = serde_json::to_vec(note).map_err(std::io::Error::from)?;
    Ok(std::fs::write(run_dir.join(MESH_NOTES), text)?)
}

/// What the run directory `run_dir` of [`mesh_step_spec`] warns of: that a folded mesh was repaired, how many nodes that
/// moved and which faces they left (ADR-0100); and that the mesh lies far off round faces of the part, or was not compared with
/// it (ADR-0101). [`mesh_step_spec`] says it on stderr when it makes the mesh and when it reuses the run. Empty when there is
/// nothing to warn of, and for a run from before both, whose mesh [`mesh_warnings`] judges. A file that cannot be read is
/// [`Error::Io`], whose text names it.
pub fn run_warnings(run_dir: &Path) -> Result<Vec<String>, Error> {
    Ok(note_of(run_dir)?.texts())
}

/// [`run_warnings`] without those of the comparison with the part: what still holds for another mesh that is made from the run's by
/// replacing some of its solids, which [`off_part_warnings`] then compares.
pub fn repair_warnings(run_dir: &Path) -> Result<Vec<String>, Error> {
    Ok(note_of(run_dir)?.warnings)
}

/// What `mesh` is warned of when it is compared with the STEP file of the run directory `run_dir` of [`mesh_step_spec`], from whose mesh
/// it was made: as in [`run_warnings`], that it lies far off round faces of the part, or was not compared with it (ADR-0101). Its faces
/// `between` two solids are left out, which a mesh from Gmsh does not list. For a mesh with hexahedra or wedges the text names no in-house
/// mesher, which makes none.
///
/// # Errors
/// [`Error::Io`], naming the file, when the run's STEP file or the settings in its `params.json` cannot be read.
pub fn off_part_warnings(
    run_dir: &Path,
    mesh: &VolumeMesh,
    between: &[&str],
) -> Result<Vec<String>, Error> {
    let step = read_named(&run_dir.join(INPUT_STEP), |p| std::fs::read(p))?;
    let params: serde_json::Value = read_named(&run_dir.join(PARAMS), |p| {
        Ok(serde_json::from_slice(&std::fs::read(p)?)?)
    })?;
    let size = params["mesh_size_mm"].as_f64().unwrap_or(0.0);
    let whole = |name: &str| params[name].as_u64().and_then(|n| u32::try_from(n).ok());
    let settings = GmshSettings {
        elements_per_turn: whole("elements_per_turn"),
        min_size: params["min_size_mm"].as_f64().map(Length::new),
        max_nodes: whole("max_nodes"),
    };
    Ok(off_part::Part::read(step).warnings_at(Length::new(size), mesh, between, &settings))
}

/// Says `texts` on stderr.
fn warn(texts: &[String]) {
    for text in texts {
        // Not `eprintln!`, which panics when stderr is closed: the mesh is made.
        let _ = writeln!(std::io::stderr(), "warning: {text}");
    }
}

/// What a mesh that [`open_mesh`] opens is warned of, whatever its run kept: a Tet10 element folded where frequencies or
/// the stress at the nodes read it, but not where a displacement does (ADR-0099). Empty when there is nothing to warn of,
/// as on a mesh that [`mesh_step_spec`] repaired: this is for the mesh of a run from before that.
pub fn mesh_warnings(mesh: &VolumeMesh) -> Vec<String> {
    let frequency = folded(mesh, SolveFor::Frequency);
    let stress = folded(mesh, SolveFor::NodalStress);
    let (found, lost) = match (frequency, stress) {
        (None, None) => return Vec::new(),
        (Some(f), Some(s)) => (
            f.union(s),
            "neither frequencies nor the stress at the nodes",
        ),
        (None, Some(s)) => (s, "not the stress at the nodes"),
        (Some(f), None) => (f, "not frequencies"),
    };
    vec![format!(
        "{found}. A displacement can be solved on this mesh, but {lost}. Where that is needed, use a smaller size or, \
         for a Gmsh mesh, the in-house mesher. If an older rumi made the mesh with Gmsh, start again from the mesh \
         step: such a mesh is now repaired"
    )]
}

/// Writes the inputs into `dir` and runs `mesh.py` there.
fn build_in(
    python: &OsStr,
    dir: &Path,
    inputs: &[(&str, &[u8])],
) -> Result<std::process::ExitStatus, Error> {
    for (name, bytes) in inputs {
        std::fs::write(dir.join(name), bytes)?;
    }
    let out = script::run_script(python, "mesh.py", dir)?;
    if !out.status.success() {
        return Err(Error::GmshFailed {
            status: out.status,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }
    Ok(out.status)
}

/// The mesh of a run this process just built, checked and then repaired (ADR-0100), and what it is warned of, which the run
/// keeps in [`MESH_NOTES`]. A face-map problem is a failure of that Gmsh run.
fn open_run(
    dir: &Path,
    status: std::process::ExitStatus,
) -> Result<(VolumeMesh, Vec<String>), Error> {
    let mut mesh = read_run(dir).map_err(|e| match e {
        Error::FaceMap { detail } => Error::GmshFailed {
            status,
            stderr: detail,
        },
        e => e,
    })?;
    // First, so that a mesh that is wrong in another way is not made into one that solves.
    pass_checks(&mesh)?;
    let repaired = repair::straighten(&mut mesh, TET10_REPAIRED);
    if repaired.is_some() {
        pass_checks(&mesh)?;
    }
    refuse_folded(&mesh)?;
    let note = Note {
        repaired_to: repaired.is_some().then_some(TET10_REPAIRED.value()),
        warnings: repaired.into_iter().chain(mesh_warnings(&mesh)).collect(),
        off_part: Vec::new(),
    };
    write_note(dir, &note)?;
    Ok((mesh, note.warnings))
}

/// Refuses a mesh that is not a `rumi-validate` pass.
fn pass_checks(mesh: &VolumeMesh) -> Result<(), Error> {
    let report = mesh.validate();
    if report.is_pass() {
        Ok(())
    } else {
        Err(Error::InvalidMesh(report))
    }
}

/// Refuses a mesh on which no displacement can be solved (ADR-0099).
fn refuse_folded(mesh: &VolumeMesh) -> Result<(), Error> {
    folded(mesh, SolveFor::Displacement).map_or(Ok(()), |folded| Err(Error::Folded(folded)))
}

/// Runs a read of `path`, putting the path in the error text.
fn read_named<T>(path: &Path, read: impl FnOnce(&Path) -> std::io::Result<T>) -> Result<T, Error> {
    read(path).map_err(|e| {
        Error::Io(std::io::Error::new(
            e.kind(),
            format!("{}: {e}", path.display()),
        ))
    })
}

/// Reads the mesh of a [`mesh_step`] run directory: `mesh.msh` with the region and face names from
/// `names.json` applied, and repaired again when [`mesh_step_spec`] repaired it, so it equals the mesh the mesh step
/// returned for that run. A named solid's tets
/// get its STEP name as region; the faces the face map named take their map names. A map name on an
/// interior surface, on a surface another name already took, or equal to another surface's
/// `gmsh:<id>` tag is [`Error::FaceMap`]. The named mesh then runs every `rumi-validate` check; any
/// violation, or no check run (a mesh with no tets), is [`Error::InvalidMesh`]. A read that fails is
/// [`Error::Io`] whose text names the file. In a run from before the repair (ADR-0100), a Tet10 mesh with an element no
/// displacement can be solved on is [`Error::Folded`] (ADR-0099); one folded only for frequencies or the stress at the
/// nodes opens, and [`mesh_warnings`] says so. Two solids with different names whose last `/` component is
/// equal, a named solid whose region starts with `gmsh:` (kept for unnamed volumes), or a volume tag
/// named twice with different regions, are [`Error::RegionName`], naming it or them. Solids with the
/// same raw name (instances of one part, or distinct parts a flat export names alike) share one region.
/// The client-side `gmsh:<id>` checks are defence in depth for a run directory this `mesh.py` did not
/// write (#145). Nodes in no tet (an orphan surface's, after `occ.cut`), and the boundary triangles on
/// them, are dropped (#2928).
pub fn open_mesh(run_dir: &Path) -> Result<VolumeMesh, Error> {
    let mesh = read_run(run_dir)?;
    pass_checks(&mesh)?;
    refuse_folded(&mesh)?;
    Ok(mesh)
}

/// [`open_mesh`] without its validation: the same read and repair, face-map and region-name errors, and the named
/// mesh returned whatever `rumi-validate` thinks of it. For a caller that validates itself (the `inspect`
/// tool, through `rumi_validate::inspect`), so the mesh is checked once.
pub fn read_run(run_dir: &Path) -> Result<VolumeMesh, Error> {
    let msh = read_named(&run_dir.join("mesh.msh"), |p| std::fs::read_to_string(p))?;
    let mut mesh = rumi_mesh::read_msh(&msh).map_err(Error::Mesh)?;
    let names: Vec<EntityName> =
        serde_json::from_slice(&read_named(&run_dir.join("names.json"), |p| {
            std::fs::read(p)
        })?)
        .map_err(Error::Names)?;
    let regions = region_map(&names)?;
    for region in &mut mesh.regions {
        if let Some(name) = regions.get(region.as_str()) {
            *region = (*name).to_string();
        }
    }
    // Every dim-2 entry is a face the map named; its boundary triangles take the map name. A named
    // surface with no boundary triangles is interior (a bonded interface between two volumes), unless an
    // earlier map name already took its triangles.
    let mut renamed: BTreeMap<u64, &str> = BTreeMap::new();
    // The tags before any rename, so whether a map name takes another surface's tag does not depend on
    // the order of `faces.json`.
    let original: BTreeSet<String> = mesh.boundary.keys().cloned().collect();
    for face in names.iter().filter(|n| n.dim == 2) {
        if let Some(first) = renamed.get(&face.tag) {
            return Err(Error::FaceMap {
                detail: format!(
                    "faces {:?} and {:?} both lie on surface {}; the map may name a surface once",
                    first, face.name, face.tag
                ),
            });
        }
        renamed.insert(face.tag, &face.name);
        let own = format!("gmsh:{}", face.tag);
        let Some(tris) = mesh.boundary.remove(&own) else {
            return Err(Error::FaceMap {
                detail: format!(
                    "face {:?} lies on surface {}, which is not a boundary face \
                     (an interior surface between two volumes)",
                    face.name, face.tag
                ),
            });
        };
        // A map name equal to another surface's `gmsh:<id>` tag would replace that surface's triangles,
        // or, once that surface is renamed, hand its tag to this one.
        if face.name != own && original.contains(&face.name) {
            return Err(Error::FaceMap {
                detail: format!(
                    "face {:?} on surface {} has the name of boundary tag {:?}, \
                     which another surface already holds",
                    face.name, face.tag, face.name
                ),
            });
        }
        mesh.boundary.insert(face.name.clone(), tris);
        // The Tri6 mid-edge nodes follow their face's triangles to its new tag.
        if let Some(mids) = mesh.boundary_mids.remove(&own) {
            mesh.boundary_mids.insert(face.name.clone(), mids);
        }
    }
    drop_orphan_nodes(&mut mesh);
    // The mesh step repaired this mesh, and the same mesh always gives the same repair. The mesh of a run from before that
    // stays as Gmsh made it: what was solved on it was solved on that one.
    if let Some(share) = note_of(run_dir)?.repaired_to {
        repair::straighten(&mut mesh, Ratio::new(share));
    }
    Ok(mesh)
}

/// Drops every node no tet uses (corner or mid-edge), keeping the others in order, and every boundary
/// triangle (with its Tri6 mid-edge row) that has a dropped node; a tag left with no triangle goes. After
/// `occ.cut` Gmsh meshes orphan surfaces (no adjacent volume), whose nodes would be zero rows of a
/// conduction matrix (#2928).
fn drop_orphan_nodes(mesh: &mut VolumeMesh) {
    let mut used = vec![false; mesh.nodes.len()];
    for &n in mesh
        .tets
        .iter()
        .flatten()
        .chain(mesh.tet_mids.iter().flatten())
    {
        used[n] = true;
    }
    if used.iter().all(|&u| u) {
        return;
    }
    let mut new_index = vec![usize::MAX; used.len()];
    let mut kept = 0;
    for (i, &u) in used.iter().enumerate() {
        if u {
            new_index[i] = kept;
            kept += 1;
        }
    }
    let nodes = std::mem::take(&mut mesh.nodes);
    mesh.nodes = nodes
        .into_iter()
        .zip(&used)
        .filter_map(|(p, &u)| u.then_some(p))
        .collect();
    for n in mesh
        .tets
        .iter_mut()
        .flatten()
        .chain(mesh.tet_mids.iter_mut().flatten())
    {
        *n = new_index[*n];
    }
    let tags: Vec<String> = mesh.boundary.keys().cloned().collect();
    for tag in tags {
        let tris = mesh.boundary.remove(&tag).unwrap_or_default();
        let mut mids = mesh.boundary_mids.remove(&tag);
        let mut kept_tris = Vec::new();
        let mut kept_mids = Vec::new();
        for (i, tri) in tris.iter().enumerate() {
            let m = mids.as_mut().map(|m| m[i]);
            if tri.iter().chain(m.iter().flatten()).any(|&n| !used[n]) {
                continue;
            }
            kept_tris.push(tri.map(|n| new_index[n]));
            if let Some(m) = m {
                kept_mids.push(m.map(|n| new_index[n]));
            }
        }
        if !kept_tris.is_empty() {
            mesh.boundary.insert(tag.clone(), kept_tris);
            if mids.is_some() {
                mesh.boundary_mids.insert(tag, kept_mids);
            }
        }
    }
}

/// One entry of `names.json`: Gmsh's `getEntityName` for entity (`dim`, `tag`) after fragmenting.
#[derive(Deserialize)]
struct EntityName {
    dim: u8,
    tag: u64,
    name: String,
}

/// Region by `gmsh:<volume tag>` for the named solids. Two different raw names with the same region
/// would merge two parts into one material: [`Error::RegionName`], naming both. A region starting with
/// `gmsh:` is the same error, naming the solid. A volume tag named twice with different regions is the
/// same error, naming the volume and both regions.
fn region_map(names: &[EntityName]) -> Result<BTreeMap<String, &str>, Error> {
    let mut regions = BTreeMap::new();
    let mut raw_of: BTreeMap<&str, &str> = BTreeMap::new();
    for n in names.iter().filter(|n| n.dim == 3) {
        let Some(region) = region_name(&n.name) else {
            continue;
        };
        if region.starts_with("gmsh:") {
            // Unnamed volumes keep `gmsh:<tag>`; a named solid with that region would merge with one.
            return Err(Error::RegionName {
                detail: format!(
                    "solid {:?} gives region {region:?}, which rumi keeps for unnamed volumes (`gmsh:<volume tag>`); \
                     rename the part",
                    n.name
                ),
            });
        }
        if let Some(first) = raw_of.insert(region, &n.name)
            && first != n.name
        {
            return Err(Error::RegionName {
                detail: format!(
                    "solids {first:?} and {:?} both give region {region:?}; \
                     rename one part so its last `/` component differs",
                    n.name
                ),
            });
        }
        if let Some(first) = regions.insert(format!("gmsh:{}", n.tag), region)
            && first != region
        {
            return Err(Error::RegionName {
                detail: format!(
                    "volume {} is named twice, as region {first:?} and region {region:?}",
                    n.tag
                ),
            });
        }
    }
    Ok(regions)
}

/// The region a solid's Gmsh name gives, or `None` when the STEP left it unnamed. Gmsh names a solid by
/// its assembly path `Shapes/<root>/<id>/<part>`; the region is the last component. A part OCCT named
/// itself (`Open CASCADE STEP translator 7.8 1`, Gmsh 4.15.2 on `bar.step`) counts as unnamed.
fn region_name(gmsh_name: &str) -> Option<&str> {
    let last = gmsh_name.rsplit('/').next()?;
    (!last.is_empty() && !last.starts_with("Open CASCADE STEP translator")).then_some(last)
}

/// Errors unless `python` runs and imports `gmsh` at [`GMSH_VERSION`].
fn check_version(python: &OsStr) -> Result<(), Error> {
    let unavailable = |detail: String| Error::GmshUnavailable { detail };
    let mut command = Command::new(python);
    command
        .args(["-I", "-c", "import gmsh; print(gmsh.__version__)"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = rumi_jobs::spawn(&mut command)
        .and_then(std::process::Child::wait_with_output)
        .map_err(|e| unavailable(format!("{}: {e}", python.to_string_lossy())))?;
    if !out.status.success() {
        // A `python3` outside the venv lands here: `ModuleNotFoundError: gmsh` (knowledge/11-quirks.md).
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(unavailable(format!("{}: {}", out.status, stderr.trim())));
    }
    let found = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if found != GMSH_VERSION {
        return Err(unavailable(format!("found version {found:?}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::COINCIDENT;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    /// #372: the `mesh.py` docstring names the command `mesh_step_with` runs (`.args(["-I", "mesh.py"])`).
    /// Oracle: spec agent_docs/oracles/gmsh.md protocol v7 step 3.
    #[test]
    fn mesh_py_docstring_names_the_command_lib_runs() {
        let doc = MESH_PY.lines().take(3).collect::<Vec<_>>().join(" ");
        assert!(
            doc.contains("`python3 -I mesh.py`"),
            "mesh.py docstring does not name `python3 -I mesh.py`: {doc}"
        );
    }

    /// A run dir under `target/tmp` with a fixed name, removed (not created) so a rerun starts clean.
    fn fresh_dir(name: &str) -> PathBuf {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp")).join(name);
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// #36: `mesh_step_spec` with `Linear` is `mesh_step`: the same run id and the same mesh.
    /// Oracle: property `mesh_step_spec(step, Linear)` equals `mesh_step(step, size)` (plan #472, A2).
    #[test]
    fn mesh_step_spec_linear_is_mesh_step() {
        let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
        let root = fresh_dir("rumi-mesh-gmsh-spec");
        let size = Length::new(5.0);
        let (run_a, mesh_a) = mesh_step(&step, size, &root).unwrap_or_else(|e| panic!("{e}"));
        let spec = MeshSpec {
            size,
            order: ElementOrder::Linear,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        };
        let (run_b, mesh_b) = mesh_step_spec(&step, &spec, &root).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(run_a.id, run_b.id);
        assert_eq!(mesh_a, mesh_b);
    }

    /// Protocol v7: `params.json` always holds the spec's boolean tolerance, so it is part of the run id.
    /// Oracle: spec agent_docs/oracles/gmsh.md protocol v7 (the `params.json` key).
    #[test]
    fn mesh_step_spec_passes_the_boolean_tolerance() {
        let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
        let root = fresh_dir("rumi-mesh-gmsh-booltol");
        let spec = |mm: f64| MeshSpec {
            size: Length::new(5.0),
            order: ElementOrder::Linear,
            boolean_tolerance: Length::new(mm),
        };
        let (a, _) = mesh_step_spec(&step, &spec(1e-3), &root).unwrap_or_else(|e| panic!("{e}"));
        let (b, _) = mesh_step_spec(&step, &spec(2e-3), &root).unwrap_or_else(|e| panic!("{e}"));
        let params: serde_json::Value =
            serde_json::from_slice(&std::fs::read(a.dir.join("params.json")).unwrap()).unwrap();
        assert_eq!(params["boolean_tolerance_mm"], 1e-3);
        assert_ne!(a.id, b.id);
    }

    /// The fixture `step` meshed with `settings` at `size` mm: the run and its count of boundary triangles.
    fn set(step: &str, size: f64, settings: GmshSettings, root: &Path) -> (Run, usize) {
        let step = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(step);
        let spec = MeshSpec {
            size: Length::new(size),
            order: ElementOrder::Linear,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        };
        let (run, mesh) =
            mesh_step_set(&step, &spec, &settings, root).unwrap_or_else(|e| panic!("{e}"));
        let triangles = mesh.boundary.values().map(Vec::len).sum();
        (run, triangles)
    }

    /// Given a STEP with curved faces; when no setting is given; then the run's script is `mesh.py` to the byte, its `params.json`
    /// names no setting, and it is `mesh_step_spec`'s run. With 24 elements per turn there are more triangles, and with a smallest
    /// size as large as the mesh's no more than with none; each is a run of its own whose `params.json` holds it.
    /// Oracle: property spec E2-04 (a run of the same inputs is the same run); metamorphic a finer curved face has more triangles.
    #[test]
    fn a_setting_reaches_gmsh_and_none_keeps_the_run() {
        let root = fresh_dir("rumi-mesh-gmsh-settings");
        let read = |run: &Run, name: &str| std::fs::read_to_string(run.dir.join(name)).unwrap();
        let none = GmshSettings::default();
        let (plain, default) = set("sphere.step", 5.0, none, &root);
        assert_eq!(read(&plain, "mesh.py"), MESH_PY);
        let params: serde_json::Value = serde_json::from_str(&read(&plain, "params.json")).unwrap();
        assert_eq!(params.as_object().unwrap().len(), 3, "{params}");
        let step =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/sphere.step");
        let (again, _) = mesh_step(&step, Length::new(5.0), &root).unwrap();
        assert!(again.hit && again.id == plain.id);

        let turn = GmshSettings {
            elements_per_turn: Some(24),
            ..none
        };
        let (fine, more) = set("sphere.step", 5.0, turn, &root);
        assert!(more > default, "{more} against {default}");
        assert_ne!(fine.id, plain.id);
        let params: serde_json::Value = serde_json::from_str(&read(&fine, "params.json")).unwrap();
        assert_eq!(params["elements_per_turn"], 24);

        let both = GmshSettings {
            min_size: Some(Length::new(5.0)),
            ..turn
        };
        let (held, fewer) = set("sphere.step", 5.0, both, &root);
        assert!(fewer < more, "{fewer} against {more}");
        let params: serde_json::Value = serde_json::from_str(&read(&held, "params.json")).unwrap();
        assert_eq!(params["min_size_mm"], 5.0);
    }

    /// Given a ball; when it is meshed with elements around a circle and no smallest size; then the run is the one that gives a hundredth
    /// of the mesh size, and a smallest size of the caller's own is kept. Given a machined part whose fillets end in points; when it is meshed so;
    /// then there is a mesh.
    /// Oracle: spec E8-01 (`min_size_mm`); measurement CR #3597 (without a smallest size Gmsh's mesh of this part has elements without volume).
    #[test]
    fn elements_around_a_circle_have_a_smallest_size() {
        let root = fresh_dir("rumi-mesh-gmsh-smallest");
        let turn = |n, least: Option<f64>| GmshSettings {
            elements_per_turn: Some(n),
            min_size: least.map(Length::new),
            ..GmshSettings::default()
        };
        let least = |run: &Run| {
            let text = std::fs::read(run.dir.join("params.json")).unwrap();
            serde_json::from_slice::<serde_json::Value>(&text).unwrap()["min_size_mm"].clone()
        };
        let (left_out, _) = set("sphere.step", 5.0, turn(24, None), &root);
        assert_eq!(least(&left_out), 0.05);
        let (given, _) = set("sphere.step", 5.0, turn(24, Some(0.05)), &root);
        assert_eq!(given.id, left_out.id);
        let (own, _) = set("sphere.step", 5.0, turn(24, Some(0.01)), &root);
        assert_eq!(least(&own), 0.01);

        let (part, triangles) = set("nist/nist_ctc_01_asme1_rd.stp", 16.0, turn(3, None), &root);
        assert_eq!(least(&part), 0.16);
        assert!(triangles > 0);
    }

    /// Given a mesh refused for an element without volume; when it was asked for with elements around a circle; then the refusal ends with the
    /// setting that may avoid it; and it does not without them, nor for an element that is inside out, nor for a file that does not parse.
    /// Oracle: spec E8-01 (`min_size_mm`).
    #[test]
    fn a_refusal_for_no_volume_names_the_smallest_size() {
        use rumi_predicates::Orientation::{Negative, Zero};
        let refused = |orientation| {
            Error::Mesh(rumi_mesh::Error::NonPositiveTet {
                element_tag: 7,
                orientation,
            })
        };
        let parse = || {
            Error::Mesh(rumi_mesh::Error::Parse {
                what: "no nodes".into(),
            })
        };
        let turn = GmshSettings {
            elements_per_turn: Some(3),
            ..GmshSettings::default()
        };
        let none = GmshSettings::default();
        let text = |e, settings| name_smallest(e, settings).to_string();
        let plain = refused(Zero).to_string();
        assert_eq!(
            text(refused(Zero), &turn),
            format!("{plain}; a larger min_size_mm may avoid it")
        );
        assert_eq!(text(refused(Zero), &none), plain);
        assert_eq!(
            text(refused(Negative), &turn),
            refused(Negative).to_string()
        );
        assert_eq!(text(parse(), &turn), parse().to_string());
    }

    /// Given one solid and three bonded ones, linear and quadratic, also with the other settings; when they are meshed with `max_nodes` at
    /// exactly the nodes their elements have at corners; then the mesh is that of no limit, bit for bit, in a run of its own; and with
    /// one node less it is refused by the setting's name and number, with no run left.
    /// Oracle: reference the same mesh with no limit; property the count of the nodes at element corners.
    #[test]
    fn the_most_nodes_stop_a_mesh_and_change_none() {
        let root = fresh_dir("rumi-mesh-gmsh-max-nodes");
        let curved = GmshSettings {
            elements_per_turn: Some(16),
            min_size: Some(Length::new(0.5)),
            ..GmshSettings::default()
        };
        let (none, linear, quadratic) = (
            GmshSettings::default(),
            ElementOrder::Linear,
            ElementOrder::Quadratic,
        );
        for (name, size, order, settings) in [
            ("bar.step", 4.0, linear, none),
            ("bar.step", 4.0, quadratic, none),
            ("sphere.step", 5.0, linear, curved),
            ("triplet.step", 3.0, linear, none),
            ("boss.step", 4.0, quadratic, none),
        ] {
            let step = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/step")
                .join(name);
            let spec = MeshSpec {
                size: Length::new(size),
                order,
                boolean_tolerance: IMPORT_BOOLEAN.length(),
            };
            let made = |max_nodes| {
                let settings = GmshSettings {
                    max_nodes,
                    ..settings
                };
                mesh_step_set(&step, &spec, &settings, &root)
            };
            let (free_run, free) = made(None).unwrap_or_else(|e| panic!("{name}: {e}"));
            let corners: BTreeSet<usize> = free.tets.iter().flatten().copied().collect();
            let count = u32::try_from(corners.len()).unwrap();
            let (run, same) = made(Some(count)).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(same, free, "{name}");
            assert_ne!(run.id, free_run.id);
            let params = std::fs::read(run.dir.join("params.json")).unwrap();
            let params: serde_json::Value = serde_json::from_slice(&params).unwrap();
            assert_eq!(params["max_nodes"], count);

            let runs = || std::fs::read_dir(&root).unwrap().count();
            let before = runs();
            for most in [count - 1, 4] {
                let error = made(Some(most)).expect_err("over the limit").to_string();
                let text =
                    format!("max_nodes: making the mesh takes more than the {most} nodes allowed");
                assert!(error.starts_with(&text), "{name}: {error}");
            }
            assert_eq!(runs(), before, "{name}: a run is left");
        }
    }

    /// Given a limit of fewer nodes than a tet has; when it is checked; then it is refused by name, and a tet's four are not.
    /// Oracle: closed-form a tet has 4 nodes.
    #[test]
    fn a_limit_under_a_tet_s_nodes_is_refused_by_name() {
        let checked = |n| {
            let settings = GmshSettings {
                max_nodes: Some(n),
                ..GmshSettings::default()
            };
            settings.check(Length::new(5.0)).map_err(|e| e.to_string())
        };
        for n in [0, 3] {
            let text = format!("max_nodes: {n} must be at least 4");
            assert_eq!(checked(n), Err(text));
        }
        assert_eq!(checked(4), Ok(()));
    }

    /// Given a setting out of its range; when it is checked; then it is refused by name.
    /// Oracle: property each range as `GmshSettings` states it.
    #[test]
    fn a_setting_out_of_range_is_refused_by_name() {
        let none = GmshSettings::default();
        let turn = |n| GmshSettings {
            elements_per_turn: Some(n),
            ..none
        };
        let least = |v: f64| GmshSettings {
            min_size: Some(Length::new(v)),
            ..none
        };
        for (settings, name) in [
            (turn(0), "elements_per_turn"),
            (turn(2), "elements_per_turn"),
            (least(0.0), "min_size_mm"),
            (least(f64::NAN), "min_size_mm"),
            (least(5.1), "min_size_mm"),
        ] {
            let e = settings.check(Length::new(5.0)).unwrap_err().to_string();
            assert!(e.contains(name), "{e}");
        }
        assert!(turn(3).check(Length::new(5.0)).is_ok());
        assert!(least(5.0).check(Length::new(5.0)).is_ok());
    }

    #[test]
    fn bar_step_gives_six_tags_and_its_bbox() {
        let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
        let root = fresh_dir("rumi-mesh-gmsh");
        let (run, mesh) =
            mesh_step(&step, Length::new(5.0), &root).unwrap_or_else(|e| panic!("{e}"));

        assert_eq!(mesh.boundary.len(), 6, "tags: {:?}", mesh.boundary.keys());
        assert!(mesh.boundary.keys().all(|t| t.starts_with("gmsh:")));
        assert!(!mesh.tets.is_empty());
        // Box 10 x 10 x 100 mm at the origin (fixtures/README.md).
        let tol = COINCIDENT.length().value();
        let axes: [fn(&rumi_core::Point3) -> f64; 3] =
            [|p| p.x.value(), |p| p.y.value(), |p| p.z.value()];
        for (axis, want) in axes.iter().zip([10.0, 10.0, 100.0]) {
            let lo = mesh.nodes.iter().map(axis).fold(f64::INFINITY, f64::min);
            let hi = mesh
                .nodes
                .iter()
                .map(axis)
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(
                lo.abs() <= tol && (hi - want).abs() <= tol,
                "bbox [{lo}, {hi}], want [0, {want}]"
            );
        }

        assert_eq!(run.manifest.tool, "gmsh");
        assert_eq!(run.manifest.version, GMSH_VERSION);
        assert!(run.dir.join("mesh.msh").is_file());
    }

    #[test]
    fn two_slab_step_gives_metal_and_glass_bonded() {
        let root = fresh_dir("rumi-mesh-gmsh-slab");
        // A copy with no `two_slab.faces.json` beside it (#76), so every face keeps `gmsh:<id>`.
        std::fs::create_dir_all(&root).unwrap();
        let step = root.join("two_slab.step");
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step"),
            &step,
        )
        .unwrap();
        let (run, mesh) =
            mesh_step(&step, Length::new(5.0), &root).unwrap_or_else(|e| panic!("{e}"));

        let regions: std::collections::BTreeSet<&str> =
            mesh.regions.iter().map(String::as_str).collect();
        assert_eq!(regions, ["glass", "metal"].into(), "regions");
        // Two boxes have 12 faces; fragmenting merges the two interface faces into one interior surface.
        assert_eq!(mesh.boundary.len(), 10, "tags: {:?}", mesh.boundary.keys());
        assert!(mesh.boundary.keys().all(|t| t.starts_with("gmsh:")));

        // Bonded: one conformal mesh, so no two nodes coincide (sorted by z, a sweep finds any pair).
        let tol = COINCIDENT.length().value();
        let mut nodes: Vec<_> = mesh.nodes.iter().collect();
        nodes.sort_by(|a, b| a.z.value().total_cmp(&b.z.value()));
        for (i, a) in nodes.iter().enumerate() {
            for b in nodes[i + 1..]
                .iter()
                .take_while(|b| b.z.value() - a.z.value() <= tol)
            {
                let d = ((a.x.value() - b.x.value()).powi(2)
                    + (a.y.value() - b.y.value()).powi(2)
                    + (a.z.value() - b.z.value()).powi(2))
                .sqrt();
                assert!(d > tol, "nodes {a:?} and {b:?} coincide");
            }
        }
        assert!(run.dir.join("names.json").is_file());
    }

    #[test]
    fn two_slab_faces_map_names_top_and_bottom() {
        let step =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let root = fresh_dir("rumi-mesh-gmsh-faces");
        let (run, mesh) =
            mesh_step(&step, Length::new(5.0), &root).unwrap_or_else(|e| panic!("{e}"));

        let tags: Vec<&str> = mesh.boundary.keys().map(String::as_str).collect();
        assert!(tags.contains(&"glass:top"), "tags: {tags:?}");
        assert!(tags.contains(&"metal:bottom"), "tags: {tags:?}");
        assert_eq!(tags.len(), 10, "tags: {tags:?}");
        assert!(
            tags.iter()
                .filter(|t| !matches!(**t, "glass:top" | "metal:bottom"))
                .all(|t| t.starts_with("gmsh:")),
            "tags: {tags:?}"
        );
        // glass:top is the z = 50 mm face, metal:bottom the z = 0 face (fixtures/README.md).
        let tol = COINCIDENT.length().value();
        for (tag, z) in [("glass:top", 50.0), ("metal:bottom", 0.0)] {
            for tri in &mesh.boundary[tag] {
                for &n in tri {
                    let got = mesh.nodes[n].z.value();
                    assert!((got - z).abs() <= tol, "{tag} node at z = {got}, want {z}");
                }
            }
        }
        assert!(run.dir.join("faces.json").is_file());
    }

    #[test]
    fn sphere_step_gives_region_sphere_and_face_outer() {
        // oracle: fixture fixtures/step/sphere.py (an OCC sphere of R = 10 mm at the origin)
        let step =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/sphere.step");
        let root = fresh_dir("rumi-mesh-gmsh-sphere");
        let (_, mesh) = mesh_step(&step, Length::new(5.0), &root).unwrap_or_else(|e| panic!("{e}"));

        let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
        assert_eq!(regions, ["sphere"].into(), "regions");
        let tags: Vec<&str> = mesh.boundary.keys().map(String::as_str).collect();
        assert_eq!(tags, ["sphere:outer"], "tags");
        // Every node of the outer face lies on the sphere r = 10 mm (fixtures/README.md).
        let tol = COINCIDENT.length().value();
        for tri in &mesh.boundary["sphere:outer"] {
            for &n in tri {
                let p = &mesh.nodes[n];
                let r = (p.x.value().powi(2) + p.y.value().powi(2) + p.z.value().powi(2)).sqrt();
                assert!(
                    (r - 10.0).abs() <= tol,
                    "sphere:outer node {p:?} at r = {r}"
                );
            }
        }
    }

    #[test]
    fn open_mesh_reads_a_run_with_its_names() {
        let step =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let root = fresh_dir("rumi-mesh-gmsh-open");
        let (run, mesh) =
            mesh_step(&step, Length::new(5.0), &root).unwrap_or_else(|e| panic!("{e}"));

        let opened = open_mesh(&run.dir).unwrap_or_else(|e| panic!("{e}"));
        let regions: BTreeSet<&str> = opened.regions.iter().map(String::as_str).collect();
        assert_eq!(regions, ["glass", "metal"].into(), "regions");
        assert!(opened == mesh, "open_mesh differs from mesh_step's mesh");
        for tag in ["glass:top", "metal:bottom"] {
            assert!(opened.boundary.contains_key(tag), "boundary lacks {tag}");
        }
    }

    /// #2928: after `occ.cut` Gmsh keeps and meshes an orphan surface (no volume next to it), so its nodes
    /// are in no tet and their conduction rows are zero. `read_run` drops those nodes (the rest keep their
    /// order) and the triangles on them, and a tag left with no triangle.
    /// Oracle: invariant, every node of a `VolumeMesh` belongs to a tet (else the conduction matrix is singular).
    #[test]
    fn read_run_drops_nodes_in_no_tet() {
        // Nodes 1, 3, 4, 7 form the tet; 2, 5, 6 are the orphan surface's.
        let msh = "$MeshFormat\n4.1 0 8\n$EndMeshFormat\n\
$Entities\n0 0 2 1\n\
1 0 0 0 1 1 1 0 0\n\
2 5 5 5 6 6 6 0 0\n\
1 0 0 0 1 1 1 0 1 1\n\
$EndEntities\n\
$Nodes\n1 7 1 7\n3 1 0 7\n1\n2\n3\n4\n5\n6\n7\n\
0 0 0\n5 5 5\n1 0 0\n0 1 0\n6 5 5\n5 6 5\n0 0 1\n\
$EndNodes\n\
$Elements\n3 6 1 6\n\
3 1 4 1\n1 1 3 4 7\n\
2 1 2 4\n2 1 4 3\n3 1 3 7\n4 1 7 4\n5 3 4 7\n\
2 2 2 1\n6 2 5 6\n\
$EndElements\n";
        let dir = fresh_dir("rumi-mesh-gmsh-orphan-nodes");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mesh.msh"), msh).unwrap();
        std::fs::write(dir.join("names.json"), "[]").unwrap();

        let mesh = read_run(&dir).unwrap_or_else(|e| panic!("read_run: {e}"));
        let at = |x: f64, y: f64, z: f64| [x, y, z].map(Length::new);
        let got: Vec<[Length; 3]> = mesh.nodes.iter().map(|p| [p.x, p.y, p.z]).collect();
        assert_eq!(
            got,
            vec![
                at(0.0, 0.0, 0.0),
                at(1.0, 0.0, 0.0),
                at(0.0, 1.0, 0.0),
                at(0.0, 0.0, 1.0)
            ],
            "nodes"
        );
        assert_eq!(mesh.tets, vec![[0, 1, 2, 3]], "tets");
        let tags: Vec<&str> = mesh.boundary.keys().map(String::as_str).collect();
        assert_eq!(tags, ["gmsh:1"], "boundary tags");
        assert_eq!(mesh.boundary["gmsh:1"].len(), 4, "tet triangles");
    }

    /// The run directory `mesh.py` would leave with one tet of straight edges in it, so flat that only rounding gives its
    /// `det J` a sign, and its mesh. Its corners are in the plane at height `z`, but for one that is just above it.
    fn flat_tet_run(z: f64) -> (PathBuf, VolumeMesh) {
        let p = [
            [0.1, 0.0, z],
            [1.1, 0.0, z],
            [0.1, 1.0, z],
            [0.4, 0.3, z.next_up()],
        ];
        // MSH 4.1 lists a Tet10's edge 2-3 before 1-3.
        let edges = [[0, 1], [1, 2], [2, 0], [0, 3], [2, 3], [1, 3]];
        let mids = edges.map(|[a, b]| [0, 1, 2].map(|c| (p[a][c] + p[b][c]) / 2.0));
        let nodes: String = (p.iter().chain(&mids))
            .map(|[x, y, z]| format!("{x} {y} {z}\n"))
            .collect();
        let msh = format!(
            "$MeshFormat\n4.1 0 8\n$EndMeshFormat\n\
$Nodes\n1 10 1 10\n3 1 0 10\n1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n{nodes}$EndNodes\n\
$Elements\n2 5 1 5\n\
2 1 9 4\n1 1 3 2 7 6 5\n2 1 2 4 5 10 8\n3 1 4 3 8 9 7\n4 2 3 4 6 9 10\n\
3 1 11 1\n5 1 2 3 4 5 6 7 8 9 10\n$EndElements\n"
        );
        let dir = fresh_dir("rumi-mesh-gmsh-flat-tet");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mesh.msh"), msh).unwrap();
        std::fs::write(dir.join("names.json"), "[]").unwrap();
        let mesh = read_run(&dir).unwrap_or_else(|e| panic!("read_run: {e}"));
        (dir, mesh)
    }

    /// Given a mesh that Gmsh made with a folded element, but one of straight edges, which the repair cannot clear; when the
    /// run is opened; then it is refused if no displacement can be solved on it, and otherwise the run keeps what it is warned
    /// of, but no limit that it was repaired to.
    /// oracle: property the volume of an element so flat is within rounding of zero, whatever its sign
    #[test]
    fn a_new_mesh_that_stays_folded_is_refused_or_warned_of() {
        let done = std::process::ExitStatus::default;
        let runs = || (1..500).map(|k| flat_tet_run(f64::from(k) / 7.0));

        let (dir, _) = runs()
            .find(|(_, mesh)| folded(mesh, SolveFor::Displacement).is_some())
            .expect("one that rounds to a det J that is not positive");
        let e = open_run(&dir, done()).expect_err("a folded element");
        assert!(matches!(e, Error::Folded(_)), "{e:?}");
        assert!(!dir.join(MESH_NOTES).exists());

        let (dir, made) = runs()
            .find(|(_, mesh)| {
                folded(mesh, SolveFor::Displacement).is_none() && !mesh_warnings(mesh).is_empty()
            })
            .expect("one that does so only where the other solves read it");
        let (mesh, warnings) = open_run(&dir, done()).unwrap_or_else(|e| panic!("{e}"));
        assert!(mesh == made);
        assert_eq!(warnings, mesh_warnings(&made));
        let note = note_of(&dir).unwrap();
        assert_eq!((note.warnings, note.repaired_to), (warnings, None));
    }

    /// #646: `read_run` is `open_mesh` without its `validate`: a run whose `mesh.msh` holds one tet twice
    /// (every face of it then borders three tets) is `InvalidMesh` from `open_mesh` and Ok from `read_run`.
    /// oracle: property a face shared by three tets is not conforming, so `rumi-validate` refuses the copy
    #[test]
    fn read_run_skips_validation() {
        let step =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let root = fresh_dir("rumi-mesh-gmsh-read-run");
        let (run, _) = mesh_step(&step, Length::new(5.0), &root).unwrap_or_else(|e| panic!("{e}"));
        let path = run.dir.join("mesh.msh");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        let at = lines.iter().position(|l| l == "$Elements").unwrap();
        // The first block of tets (`3 <tag> 4 <count>`) takes a copy of its last tet, under a new id.
        let head = (at + 2..lines.len())
            .find(|&i| {
                let w: Vec<&str> = lines[i].split_whitespace().collect();
                w.len() == 4 && w[0] == "3" && w[2] == "4"
            })
            .expect("a tet block");
        let mut w: Vec<String> = lines[head].split_whitespace().map(String::from).collect();
        let count: usize = w[3].parse().unwrap();
        w[3] = (count + 1).to_string();
        lines[head] = w.join(" ");
        let last: Vec<String> = lines[head + count]
            .split_whitespace()
            .map(String::from)
            .collect();
        let mut copy = last.clone();
        copy[0] = "999999".into();
        lines.insert(head + count + 1, copy.join(" "));
        let mut totals: Vec<String> = lines[at + 1].split_whitespace().map(String::from).collect();
        totals[1] = (totals[1].parse::<usize>().unwrap() + 1).to_string();
        totals[3] = "999999".into();
        lines[at + 1] = totals.join(" ");
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();

        let refused = open_mesh(&run.dir).unwrap_err();
        assert!(matches!(refused, Error::InvalidMesh(_)), "{refused:?}");
        read_run(&run.dir).unwrap_or_else(|e| panic!("read_run: {e}"));
    }

    #[test]
    fn faces_map_point_on_no_face_is_an_error_naming_it() {
        let dir = fresh_dir("rumi-mesh-gmsh-badmap");
        std::fs::create_dir_all(&dir).unwrap();
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let step = dir.join("two_slab.step");
        std::fs::copy(&fixture, &step).unwrap();
        std::fs::write(
            dir.join("two_slab.faces.json"),
            r#"{"glass:top": [5, 5, 50], "glass:nowhere": [5, 5, 75]}"#,
        )
        .unwrap();
        let e = mesh_step(&step, Length::new(5.0), &dir.join("runs")).unwrap_err();
        assert!(matches!(e, Error::GmshFailed { .. }), "{e:?}");
        assert!(e.to_string().contains("glass:nowhere"), "{e}");
    }

    #[test]
    fn faces_map_point_on_the_interface_is_an_error_naming_it() {
        let dir = fresh_dir("rumi-mesh-gmsh-ifacemap");
        std::fs::create_dir_all(&dir).unwrap();
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let step = dir.join("two_slab.step");
        std::fs::copy(&fixture, &step).unwrap();
        // z = 30 mm is the bonded metal-glass interface (fixtures/README.md): an interior surface.
        std::fs::write(
            dir.join("two_slab.faces.json"),
            r#"{"glass:top": [5, 5, 50], "iface": [5, 5, 30]}"#,
        )
        .unwrap();
        let e = mesh_step(&step, Length::new(5.0), &dir.join("runs")).unwrap_err();
        assert!(matches!(e, Error::GmshFailed { .. }), "{e:?}");
        assert!(e.to_string().contains("iface"), "{e}");
    }

    #[test]
    fn faces_map_name_equal_to_a_boundary_tag_is_an_error_naming_it() {
        let dir = fresh_dir("rumi-mesh-gmsh-tagname");
        std::fs::create_dir_all(&dir).unwrap();
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let step = dir.join("two_slab.step");
        std::fs::copy(&fixture, &step).unwrap();
        // The z = 50 mm face is not surface 1, so the name would overwrite the real `gmsh:1` triangles.
        std::fs::write(dir.join("two_slab.faces.json"), r#"{"gmsh:1": [5, 5, 50]}"#).unwrap();
        let e = mesh_step(&step, Length::new(5.0), &dir.join("runs")).unwrap_err();
        assert!(matches!(e, Error::GmshFailed { .. }), "{e:?}");
        assert!(e.to_string().contains("gmsh:1"), "{e}");
    }

    #[test]
    fn faces_map_name_of_a_renamed_surface_tag_is_an_error_naming_it() {
        let dir = fresh_dir("rumi-mesh-gmsh-renamedtag");
        std::fs::create_dir_all(&dir).unwrap();
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let step = dir.join("two_slab.step");
        std::fs::copy(&fixture, &step).unwrap();
        // Surface 11 is the z = 50 mm face, surface 5 the z = 0 face (Gmsh 4.15.2). "x" renames surface
        // 11 first, so `gmsh:11` is no longer a live tag when the z = 0 face asks for it.
        std::fs::write(
            dir.join("two_slab.faces.json"),
            r#"{"x": [5, 5, 50], "gmsh:11": [5, 5, 0]}"#,
        )
        .unwrap();
        let e = mesh_step(&step, Length::new(5.0), &dir.join("runs")).unwrap_err();
        assert!(matches!(e, Error::GmshFailed { .. }), "{e:?}");
        assert!(e.to_string().contains("gmsh:11"), "{e}");
    }

    #[test]
    fn two_faces_map_names_on_one_surface_is_an_error_naming_both() {
        let dir = fresh_dir("rumi-mesh-gmsh-twonames");
        std::fs::create_dir_all(&dir).unwrap();
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let step = dir.join("two_slab.step");
        std::fs::copy(&fixture, &step).unwrap();
        // Both points lie on the z = 50 mm boundary face (fixtures/README.md).
        std::fs::write(
            dir.join("two_slab.faces.json"),
            r#"{"glass:top": [5, 5, 50], "glass:lid": [2, 2, 50]}"#,
        )
        .unwrap();
        let e = mesh_step(&step, Length::new(5.0), &dir.join("runs")).unwrap_err();
        assert!(matches!(e, Error::GmshFailed { .. }), "{e:?}");
        let text = e.to_string();
        assert!(text.contains("glass:top"), "{text}");
        assert!(text.contains("glass:lid"), "{text}");
        assert!(!text.contains("interior"), "{text}");
    }

    #[test]
    fn face_map_error_after_gmsh_exit_0_does_not_say_failed() {
        // #102: the client finds two names on one surface after Gmsh exited 0, so Gmsh did not fail.
        let text = faces_map_error(
            "rumi-mesh-gmsh-exit0",
            r#"{"glass:top": [5, 5, 50], "glass:lid": [2, 2, 50]}"#,
        )
        .to_string();
        assert!(!text.contains("exit status: 0"), "{text}");
        assert!(text.starts_with("gmsh faces.json: "), "{text}");
        assert!(text.contains("glass:lid"), "{text}");
    }

    /// Meshes a temp copy of `fixture` (a `fixtures/step` stem) with `heal` as its `<stem>.heal.json`.
    // oracle: spec agent_docs/oracles/gmsh.md protocol v7: the sidecar is a hashed input `heal.json`; the
    // solids are named by the last `/` component of their raw Gmsh name (their region).
    fn heal_run(dir_name: &str, stem: &str, heal: &str) -> Result<(Run, VolumeMesh), Error> {
        let dir = fresh_dir(dir_name);
        std::fs::create_dir_all(&dir).unwrap();
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(format!("{stem}.step"));
        let step = dir.join(format!("{stem}.step"));
        std::fs::copy(&fixture, &step).unwrap();
        std::fs::write(dir.join(format!("{stem}.heal.json")), heal).unwrap();
        mesh_step(&step, Length::new(5.0), &dir.join("runs"))
    }

    fn heal_error(dir_name: &str, stem: &str, heal: &str) -> String {
        let e = heal_run(dir_name, stem, heal).unwrap_err();
        println!("{e}");
        assert!(matches!(e, Error::GmshFailed { .. }), "{e:?}");
        let text = e.to_string();
        assert!(text.contains("heal.json: "), "{text}");
        assert!(!text.contains("Traceback"), "{text}");
        text
    }

    /// #663: `<stem>.heal.json` is copied into the run as `heal.json` and hashed, so it changes the run id;
    /// `drop` removes the solid (its region is gone).
    #[test]
    fn heal_json_is_a_hashed_input() {
        let step =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let (plain, _) = mesh_step(
            &step,
            Length::new(5.0),
            &fresh_dir("rumi-mesh-gmsh-heal-plain"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let (run, mesh) = heal_run(
            "rumi-mesh-gmsh-heal-hashed",
            "two_slab",
            r#"{"drop": ["metal"]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(run.dir.join("heal.json").is_file());
        assert_ne!(run.id, plain.id);
        assert_eq!(
            mesh.regions
                .iter()
                .map(String::as_str)
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["glass"])
        );
    }

    /// #679 (CR #672): a dropped solid's name must not return on a volume `fragment` makes later. `c`
    /// has the highest tag and is dropped; the uncut overlap of `a` and `b` makes a new volume that
    /// reuses it, which must stay unnamed (`gmsh:<id>`), not `c`.
    // oracle: spec agent_docs/oracles/gmsh.md protocol v7: `drop` removes the solid, so its region is gone.
    #[test]
    fn heal_dropped_name_does_not_return_on_a_fragment_piece() {
        let (_, mesh) = heal_run(
            "rumi-mesh-gmsh-heal-dropped-name",
            "overlap3",
            r#"{"drop": ["c"]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
        assert!(!regions.contains("c"), "{regions:?}");
    }

    /// #663: a solid name no solid has fails naming it.
    #[test]
    fn heal_unknown_solid_fails_naming_it() {
        let text = heal_error(
            "rumi-mesh-gmsh-heal-unknown",
            "two_slab",
            r#"{"drop": ["plastic"]}"#,
        );
        assert!(text.contains("plastic"), "{text}");
    }

    /// #663: a `cut` tool that is also dropped fails naming it.
    #[test]
    fn heal_dropped_cut_tool_fails_naming_it() {
        let text = heal_error(
            "rumi-mesh-gmsh-heal-tool",
            "two_slab",
            r#"{"drop": ["glass"], "cut": [["metal", "glass"]]}"#,
        );
        assert!(text.contains("glass"), "{text}");
    }

    /// #663: a cut's result keeps the object's name, so its region is the object's.
    #[test]
    fn heal_cut_renames_the_result_to_its_object() {
        let (run, mesh) = heal_run(
            "rumi-mesh-gmsh-heal-rename",
            "two_slab",
            r#"{"cut": [["metal", "glass"]]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(run.dir.join("heal.json").is_file());
        let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
        assert_eq!(regions, BTreeSet::from(["glass", "metal"]));
    }

    /// #676: a cut whose tool contains the object consumes it; the run fails naming the object, not
    /// silently dropping the region. `core` lies inside `knife`.
    // oracle: spec agent_docs/oracles/gmsh.md step 3: a cut that consumes its object, or splits it when it
    // is cut again, fails with a `heal.json:` line naming the object.
    #[test]
    fn heal_cut_that_consumes_its_object_fails_naming_it() {
        let text = heal_error(
            "rumi-mesh-gmsh-heal-consumed",
            "cutters",
            r#"{"cut": [["core", "knife"]]}"#,
        );
        assert!(text.contains("core"), "{text}");
        assert!(text.contains("consumes"), "{text}");
    }

    /// #676: a cut that splits its object into two volumes, when the object is cut again, fails naming
    /// it (the later cut would blame the map: "names 2 solids").
    // oracle: spec agent_docs/oracles/gmsh.md step 3, as above. `knife` spans `bar`'s section mid-length.
    #[test]
    fn heal_cut_that_splits_its_object_fails_naming_it_when_cut_again() {
        let text = heal_error(
            "rumi-mesh-gmsh-heal-split",
            "cutters",
            r#"{"cut": [["bar", "knife"], ["bar", "core"]]}"#,
        );
        assert!(text.contains("bar"), "{text}");
        assert!(text.contains("splits"), "{text}");
    }

    /// #681: a split solid used later as a tool fails naming the split, not "names 2 solids".
    // oracle: spec agent_docs/oracles/gmsh.md step 3: a cut that splits its object fails when a later pair uses it.
    #[test]
    fn heal_cut_that_splits_its_object_fails_naming_it_when_used_as_a_tool() {
        let text = heal_error(
            "rumi-mesh-gmsh-heal-split-tool",
            "cutters",
            r#"{"cut": [["bar", "knife"], ["core", "bar"]]}"#,
        );
        assert!(text.contains("bar"), "{text}");
        assert!(text.contains("splits"), "{text}");
    }

    /// #683: a cut that splits its object, with no later pair using it, meshes every piece in the object's
    /// region, and the object's old name leaves no stale region. `core` is dropped; `knife` is the tool.
    // oracle: spec agent_docs/oracles/gmsh.md step 3: a cut result keeps the object's name (its region).
    #[test]
    fn heal_cut_that_splits_its_object_names_every_piece() {
        let (_, mesh) = heal_run(
            "rumi-mesh-gmsh-heal-split-pieces",
            "cutters",
            r#"{"drop": ["core"], "cut": [["bar", "knife"]]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
        assert_eq!(regions, BTreeSet::from(["bar", "knife"]));
    }

    /// #677: a `heal.json` that is not JSON fails naming the cause, with no traceback.
    // oracle: spec agent_docs/oracles/gmsh.md step 3: a malformed map fails with a `heal.json:` line.
    #[test]
    fn heal_malformed_json_fails_naming_the_cause() {
        let text = heal_error("rumi-mesh-gmsh-heal-notjson", "two_slab", "{drop: [");
        assert!(text.contains("not JSON"), "{text}");
    }

    /// A whole number of more digits than Python reads ends in an answer that says so, with no traceback.
    // oracle: spec agent_docs/oracles/gmsh.md step 3: a malformed map fails with a `heal.json:` line.
    #[test]
    fn heal_number_too_long_is_an_error_saying_so() {
        let heal = format!(r#"{{"drop": [{}]}}"#, "9".repeat(5000));
        let text = heal_error("rumi-mesh-gmsh-heal-longnumber", "two_slab", &heal);
        assert!(
            text.contains("heal.json: a whole number has more than"),
            "{text}"
        );
        assert!(!text.contains("Traceback"), "{text}");
    }

    /// #677: a `heal.json` of the wrong shape (not an object, or an extra key) fails naming the shape.
    #[test]
    fn heal_wrong_shape_fails_naming_the_keys() {
        for (name, heal) in [
            ("array", r#"["metal"]"#),
            ("extra", r#"{"drop": [], "keep": ["glass"]}"#),
        ] {
            let text = heal_error(
                &format!("rumi-mesh-gmsh-heal-shape-{name}"),
                "two_slab",
                heal,
            );
            assert!(
                text.contains(r#"want an object with "drop" and "cut" only"#),
                "{name}: {text}"
            );
        }
    }

    /// #677: `drop` or `cut` of the wrong type fails naming the key.
    #[test]
    fn heal_wrong_typed_drop_or_cut_fails_naming_the_key() {
        for (name, heal, key) in [
            ("drop-str", r#"{"drop": "metal"}"#, "\"drop\""),
            ("drop-num", r#"{"drop": [1]}"#, "\"drop\""),
            ("cut-str", r#"{"cut": "metal"}"#, "\"cut\""),
            (
                "cut-triple",
                r#"{"cut": [["glass", "metal", "x"]]}"#,
                "\"cut\"",
            ),
            ("cut-flat", r#"{"cut": ["glass", "metal"]}"#, "\"cut\""),
            ("cut-num", r#"{"cut": [["glass", 2]]}"#, "\"cut\""),
        ] {
            let text = heal_error(
                &format!("rumi-mesh-gmsh-heal-type-{name}"),
                "two_slab",
                heal,
            );
            assert!(text.contains(&format!("{key} wants")), "{name}: {text}");
        }
    }

    /// #677: a solid dropped twice fails naming it.
    #[test]
    fn heal_dropped_twice_fails_naming_it() {
        let text = heal_error(
            "rumi-mesh-gmsh-heal-twice",
            "two_slab",
            r#"{"drop": ["metal", "metal"]}"#,
        );
        assert!(text.contains("'metal' dropped twice"), "{text}");
    }

    /// #677: a solid cut by itself fails naming it.
    #[test]
    fn heal_cut_by_itself_fails_naming_it() {
        let text = heal_error(
            "rumi-mesh-gmsh-heal-self",
            "two_slab",
            r#"{"cut": [["glass", "glass"]]}"#,
        );
        assert!(text.contains("'glass' is cut by itself"), "{text}");
    }

    /// Meshes a temp copy of `two_slab.step` with `faces` as its `two_slab.faces.json` and returns
    /// the error the run must fail with, printed for the milestone demo.
    // oracle: spec agent_docs/oracles/gmsh.md steps 2-5: each map entry is one name, a point of three
    // numbers, on one boundary surface whose tag no other surface holds.
    fn faces_map_run(dir_name: &str, faces: impl AsRef<[u8]>) -> Result<(Run, VolumeMesh), Error> {
        let dir = fresh_dir(dir_name);
        std::fs::create_dir_all(&dir).unwrap();
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let step = dir.join("two_slab.step");
        std::fs::copy(&fixture, &step).unwrap();
        std::fs::write(dir.join("two_slab.faces.json"), faces).unwrap();
        mesh_step(&step, Length::new(5.0), &dir.join("runs"))
    }

    fn faces_map_error(dir_name: &str, faces: impl AsRef<[u8]>) -> Error {
        let e = faces_map_run(dir_name, faces).unwrap_err();
        println!("{e}");
        assert!(matches!(e, Error::GmshFailed { .. }), "{e:?}");
        e
    }

    #[test]
    fn faces_map_repeated_name_is_an_error_naming_it() {
        // #104's reproduction: JSON keeps the last of a repeated key, so glass:top silently names z = 0.
        let text = faces_map_error(
            "rumi-mesh-gmsh-repeated",
            r#"{"glass:top": [5, 5, 50], "glass:top": [5, 5, 0]}"#,
        )
        .to_string();
        assert!(text.contains("glass:top"), "{text}");
        assert!(!text.contains("Traceback"), "{text}");
    }

    #[test]
    fn faces_map_name_repeated_with_one_point_is_an_error_naming_it() {
        // Even a harmless-looking exact repeat is refused: the map is one entry per name.
        let text = faces_map_error(
            "rumi-mesh-gmsh-repeatedsame",
            r#"{"glass:top": [5, 5, 50], "glass:top": [5, 5, 50]}"#,
        )
        .to_string();
        assert!(text.contains("'glass:top' given twice"), "{text}");
    }

    #[test]
    fn faces_map_name_of_an_interior_tag_is_an_error_naming_it() {
        // #105's reproduction: `gmsh:6` is the bonded metal/glass interface (Gmsh 4.15.2), an interior
        // surface, so the name would shadow it.
        let text =
            faces_map_error("rumi-mesh-gmsh-interiortag", r#"{"gmsh:6": [5, 5, 50]}"#).to_string();
        assert!(text.contains("gmsh:6"), "{text}");
    }

    #[test]
    fn faces_map_name_of_its_own_surface_tag_is_accepted() {
        // The collision, not the `gmsh:` prefix, is the fault: surface 11 is the z = 50 mm face
        // (Gmsh 4.15.2), so naming it `gmsh:11` shadows nothing.
        let (_, mesh) =
            faces_map_run("rumi-mesh-gmsh-owntag", r#"{"gmsh:11": [5, 5, 50]}"#).unwrap();
        assert!(mesh.boundary.contains_key("gmsh:11"));
    }

    #[test]
    fn faces_map_malformed_point_is_an_error_naming_it() {
        // #106's reproduction: a point of two coordinates.
        let text =
            faces_map_error("rumi-mesh-gmsh-badpoint", r#"{"glass:top": [5, 50]}"#).to_string();
        assert!(text.contains("glass:top"), "{text}");
        assert!(!text.contains("Traceback"), "{text}");
    }

    #[test]
    fn faces_map_point_with_a_bool_coordinate_is_an_error_naming_it() {
        // Python counts `true` as the number 1, so the check must refuse a `bool` by name.
        let text = faces_map_error("rumi-mesh-gmsh-boolpoint", r#"{"glass:top": [5, 5, true]}"#)
            .to_string();
        assert!(
            text.contains("face 'glass:top' wants [x, y, z] mm, got [5, 5, True]"),
            "{text}"
        );
    }

    #[test]
    fn faces_map_non_finite_point_is_an_error_naming_it() {
        // #147's reproduction: Python's `json` reads the non-standard `NaN` as a float.
        // oracle: spec agent_docs/oracles/gmsh.md
        let text =
            faces_map_error("rumi-mesh-gmsh-nanpoint", r#"{"glass:top": [5, 5, NaN]}"#).to_string();
        assert!(text.contains("glass:top"), "{text}");
        assert!(text.contains("wants [x, y, z] mm"), "{text}");
    }

    #[test]
    fn faces_map_infinite_point_is_an_error_naming_it() {
        // #149: the second non-finite literal Python's `json` reads as a float.
        // oracle: spec agent_docs/oracles/gmsh.md
        let text = faces_map_error(
            "rumi-mesh-gmsh-infpoint",
            r#"{"glass:top": [5, Infinity, 5]}"#,
        )
        .to_string();
        assert!(text.contains("glass:top"), "{text}");
        assert!(text.contains("wants [x, y, z] mm"), "{text}");
    }

    #[test]
    fn faces_map_oversized_integer_point_is_an_error_naming_it() {
        // #151's reproduction: Python's `json` reads a 400-digit integer as an `int` too large for a
        // float, and `math.isfinite` raised `OverflowError` naming no face.
        // oracle: spec agent_docs/oracles/gmsh.md
        let faces = format!(r#"{{"glass:top": [5, 5, {}]}}"#, "9".repeat(400));
        let text = faces_map_error("rumi-mesh-gmsh-bigintpoint", &faces).to_string();
        assert!(text.contains("glass:top"), "{text}");
        assert!(text.contains("wants [x, y, z] mm"), "{text}");
        assert!(!text.contains("Traceback"), "{text}");
    }

    #[test]
    fn faces_map_huge_finite_point_is_an_error_naming_it() {
        // #155's reproduction: `1e200` is a finite float, but squaring the gap to the closest point in
        // `on_surface` raised `OverflowError` naming no face.
        // oracle: spec agent_docs/oracles/gmsh.md
        let text = faces_map_error(
            "rumi-mesh-gmsh-hugepoint",
            r#"{"glass:top": [5, 5, 1e200]}"#,
        )
        .to_string();
        assert!(text.contains("glass:top"), "{text}");
        assert!(text.contains("lies on 0 surfaces"), "{text}");
        assert!(!text.contains("Traceback"), "{text}");
    }

    #[test]
    fn faces_map_not_an_object_is_an_error() {
        // #146's reproduction: a list of pairs is not a map from face name to point.
        let text = faces_map_error("rumi-mesh-gmsh-notobject", r#"[["glass:top", [5, 5, 50]]]"#)
            .to_string();
        assert!(text.contains("want an object"), "{text}");
        assert!(!text.contains("Traceback"), "{text}");
    }

    #[test]
    fn faces_map_not_json_is_an_error() {
        // #150's reproduction: a truncated object is a JSON syntax error, which died in a traceback.
        let text =
            faces_map_error("rumi-mesh-gmsh-notjson", r#"{"glass:top": [5, 5, 50],"#).to_string();
        assert!(text.contains("not JSON"), "{text}");
        assert!(!text.contains("Traceback"), "{text}");
    }

    #[test]
    fn faces_map_not_utf8_is_an_error() {
        // #156's reproduction: a Latin-1 `é` is not UTF-8, and the decode error died in a traceback.
        // oracle: spec agent_docs/oracles/gmsh.md
        let text = faces_map_error("rumi-mesh-gmsh-notutf8", b"{\"gl\xe9ss:top\": [5, 5, 50]}")
            .to_string();
        assert!(text.contains("not JSON"), "{text}");
        assert!(!text.contains("Traceback"), "{text}");
    }

    #[test]
    fn faces_map_number_too_long_is_an_error_saying_so() {
        // Python reads at most 4300 digits of a whole number (3.11 and later); a longer one died in a traceback.
        // oracle: spec agent_docs/oracles/gmsh.md (a malformed map is an error, naming the file)
        let faces = format!(r#"{{"glass:top": [5, 5, {}]}}"#, "9".repeat(5000));
        let text = faces_map_error("rumi-mesh-gmsh-longnumber", faces).to_string();
        assert!(
            text.contains("faces.json: a whole number has more than"),
            "{text}"
        );
        assert!(!text.contains("Traceback"), "{text}");
    }

    #[test]
    fn faces_map_deeply_nested_is_not_json() {
        // #160's reproduction: nesting past Python's recursion limit died in a RecursionError traceback.
        // oracle: spec agent_docs/oracles/gmsh.md
        let depth = 100_000;
        let faces = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let text = faces_map_error("rumi-mesh-gmsh-deepnest", faces).to_string();
        assert!(text.contains("not JSON"), "{text}");
        assert!(!text.contains("Traceback"), "{text}");
    }

    #[test]
    fn faces_map_nested_past_the_limit_is_not_json_on_every_python() {
        // Python 3.14 and later read the depth that older versions refuse, so mesh.py has a limit of its own, 100.
        // oracle: spec agent_docs/oracles/gmsh.md
        let list = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        for (name, faces) in [
            ("list", list(101)),
            ("point", format!(r#"{{"glass:top": {}}}"#, list(100))),
            (
                "deep-point",
                format!(r#"{{"glass:top": {}}}"#, list(100_000)),
            ),
        ] {
            let dir = format!("rumi-mesh-gmsh-nestlimit-{name}");
            let text = faces_map_error(&dir, faces).to_string();
            assert!(text.contains("not JSON"), "{name}: {text}");
            assert!(!text.contains("Traceback"), "{name}: {text}");
        }
        // Within the limit the file is read, and the answer says what is wrong with it.
        let text = faces_map_error("rumi-mesh-gmsh-nestlimit-within", list(100)).to_string();
        assert!(text.contains("want an object from face name"), "{text}");
    }

    #[test]
    fn faces_map_nested_duplicate_is_not_a_face() {
        // #152's reproduction: a repeated key inside a point's value was reported as a face given twice.
        // oracle: spec agent_docs/oracles/gmsh.md (a name given twice is a top-level key)
        let text = faces_map_error(
            "rumi-mesh-gmsh-nesteddup",
            r#"{"glass:top": {"x": 1, "x": 2}}"#,
        )
        .to_string();
        assert!(!text.contains("given twice"), "{text}");
        assert!(text.contains("'glass:top' wants [x, y, z] mm"), "{text}");
    }

    /// Writes `dir/python-latin1`, a `python3` wrapper that runs under `locale`. A host without the
    /// locale falls back to C (and PEP 538 to UTF-8), so the wrapper exits non-zero naming the
    /// encoding it got, rather than letting a test pass without a Latin-1 decode. `-X utf8=0` is for Python 3.15 and later,
    /// which decode as UTF-8 whatever the locale unless told not to; `-I` makes Python ignore `PYTHONUTF8`.
    fn python_in_locale(dir: &Path, locale: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let python = dir.join("python-latin1");
        std::fs::write(
            &python,
            format!(
                "#!/bin/sh\n\
                 export LC_ALL={locale} PYTHONUTF8=0\n\
                 python3 -X utf8=0 -c 'import codecs, locale, sys\n\
                 got = locale.getpreferredencoding(False)\n\
                 if codecs.lookup(got).name != \"iso8859-1\":\n    \
                 sys.exit(\"python-latin1: locale encoding is %s, not ISO8859-1\" % got)' || exit 1\n\
                 exec python3 -X utf8=0 \"$@\"\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
        python
    }

    #[test]
    fn latin1_wrapper_fails_without_the_locale() {
        let dir = fresh_dir("rumi-mesh-gmsh-nolocale");
        std::fs::create_dir_all(&dir).unwrap();
        let python = python_in_locale(&dir, "xx_XX.ISO8859-1");
        let out = Command::new(&python).args(["-c", "pass"]).output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "exit {}: {stderr}", out.status);
        assert!(stderr.contains("not ISO8859-1"), "{stderr}");
    }

    #[test]
    fn faces_map_utf8_name_under_latin1_locale() {
        // #159's reproduction: under a Latin-1 locale, Python decoded the UTF-8 `é` as `Ã©`.
        // oracle: spec agent_docs/oracles/gmsh.md (`faces.json` is UTF-8)
        let dir = fresh_dir("rumi-mesh-gmsh-latin1");
        std::fs::create_dir_all(&dir).unwrap();
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
        let step = dir.join("two_slab.step");
        std::fs::copy(&fixture, &step).unwrap();
        std::fs::write(
            dir.join("two_slab.faces.json"),
            "{\"gléss:top\": [5, 5, 50]}".as_bytes(),
        )
        .unwrap();
        // The locale goes on the subprocess only, through a wrapper: never `set_var` in this process.
        let python = python_in_locale(&dir, "en_US.ISO8859-1");

        let (_, mesh) = mesh_step_with(
            python.as_os_str(),
            &step,
            Length::new(5.0),
            &dir.join("runs"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let tags: Vec<&str> = mesh.boundary.keys().map(String::as_str).collect();
        // M1's Demo reads this line: the names as `names.json` holds them.
        println!("{}", names_line(&tags));
        assert!(tags.contains(&"gléss:top"), "tags: {tags:?}");
        // gléss:top is the z = 50 mm face (fixtures/README.md).
        let tol = COINCIDENT.length().value();
        for tri in &mesh.boundary["gléss:top"] {
            for &n in tri {
                let got = mesh.nodes[n].z.value();
                assert!((got - 50.0).abs() <= tol, "gléss:top node at z = {got}");
            }
        }
    }

    #[test]
    fn gmsh_py_beside_the_caller_does_not_shadow_the_pin() {
        // #108: `python3 -c` puts the cwd first on `sys.path`, and `PYTHONPATH` follows it, so a
        // `gmsh.py` in either would shadow the pinned Gmsh. `-I` drops both and keeps the venv.
        // oracle: spec agent_docs/oracles/gmsh.md (steps 1 and 3)
        use std::os::unix::fs::PermissionsExt;
        let dir = fresh_dir("rumi-mesh-gmsh-shadow");
        let shadow = dir.join("shadow");
        std::fs::create_dir_all(&shadow).unwrap();
        std::fs::write(shadow.join("gmsh.py"), "__version__ = '0.0.0'\n").unwrap();
        // The wrapper runs the check from the shadow directory (the run keeps its own, where
        // `mesh.py` sits) and puts it on `PYTHONPATH` for both. No cwd change in this process.
        let python = dir.join("python-shadowed");
        std::fs::write(
            &python,
            format!(
                "#!/bin/sh\nexport PYTHONPATH='{0}'\n\
                 case \"$*\" in *mesh.py*) ;; *) cd '{0}' || exit 1 ;; esac\n\
                 exec python3 \"$@\"\n",
                shadow.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
        let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");

        let result = mesh_step_with(
            python.as_os_str(),
            &step,
            Length::new(5.0),
            &dir.join("runs"),
        );
        if let Err(e) = result {
            panic!("{e}");
        }
    }

    /// The line M1's Demo reads: the boundary tag names as `names.json` holds them.
    fn names_line(tags: &[&str]) -> String {
        format!("names.json names: {tags:?}")
    }

    #[test]
    fn names_line_shows_the_name_as_names_json_holds_it() {
        // #208: M1's Demo command must show `gléss:top` on screen.
        let line = names_line(&["gléss:top"]);
        assert!(line.starts_with("names.json names:"), "{line}");
        assert!(line.contains("gléss:top"), "{line}");
    }

    #[test]
    fn mesh_py_opens_every_file_as_utf8() {
        // #207: a text-mode `open` without `encoding=` follows the locale.
        // oracle: spec agent_docs/oracles/gmsh.md (the files are UTF-8)
        for line in open_lines(MESH_PY) {
            assert!(line.contains("encoding=\"utf-8\""), "{line}");
        }
    }

    /// The lines of `src` that call `open(`; panics when there are none, so a refactor away from
    /// `open(` cannot leave `mesh_py_opens_every_file_as_utf8` passing vacuously (#210).
    fn open_lines(src: &str) -> Vec<&str> {
        let lines: Vec<&str> = src.lines().filter(|l| l.contains("open(")).collect();
        assert!(
            !lines.is_empty(),
            "no `open(` line: the UTF-8 check would pass vacuously"
        );
        lines
    }

    #[test]
    #[should_panic(expected = "no `open(` line")]
    fn open_lines_rejects_a_source_with_no_open() {
        // #210: `Path.read_text()` instead of `open(` must fail the UTF-8 check, not pass it.
        open_lines("text = Path(p).read_text()\n");
    }

    #[test]
    fn region_is_the_last_path_component_unless_occt_named_it() {
        assert_eq!(region_name("Shapes/two_slab/2/glass"), Some("glass"));
        assert_eq!(
            region_name("Shapes/Open CASCADE STEP translator 7.8 1"),
            None
        );
        assert_eq!(region_name(""), None);
    }

    #[test]
    fn region_map_rejects_two_raw_names_with_one_region() {
        let solid = |tag, name: &str| EntityName {
            dim: 3,
            tag,
            name: name.into(),
        };
        let alike = [solid(1, "Shapes/asm/1/lens"), solid(2, "Shapes/asm/2/lens")];
        let e = region_map(&alike).unwrap_err().to_string();
        assert!(
            e.contains("Shapes/asm/1/lens") && e.contains("Shapes/asm/2/lens"),
            "{e}"
        );
        // The same raw name twice is one part; distinct regions are fine.
        let ok = [
            solid(1, "Shapes/a/1/lens"),
            solid(2, "Shapes/a/1/lens"),
            solid(3, "Shapes/a/2/stop"),
        ];
        assert_eq!(region_map(&ok).unwrap().len(), 3);
    }

    #[test]
    fn region_map_rejects_a_volume_tag_named_twice_with_different_regions() {
        let solid = |tag, name: &str| EntityName {
            dim: 3,
            tag,
            name: name.into(),
        };
        let twice = [solid(1, "Shapes/a/glass"), solid(1, "Shapes/a/metal")];
        let e = region_map(&twice).unwrap_err().to_string();
        assert!(
            e.contains("volume 1") && e.contains("glass") && e.contains("metal"),
            "{e}"
        );
        // The same region twice for one tag is a repeat, not a conflict.
        let same = [solid(1, "Shapes/a/glass"), solid(1, "Shapes/a/glass")];
        assert_eq!(region_map(&same).unwrap().len(), 1);
    }

    #[test]
    fn region_map_conflicts_are_region_name_errors_and_repeats_pass() {
        let solid = |tag, name: &str| EntityName {
            dim: 3,
            tag,
            name: name.into(),
        };
        // Two solids, one region: the first collapsed branch.
        let alike = [solid(1, "Shapes/asm/1/lens"), solid(2, "Shapes/asm/2/lens")];
        assert!(matches!(region_map(&alike), Err(Error::RegionName { .. })));
        // One volume tag, two regions: the second collapsed branch.
        let twice = [solid(1, "Shapes/a/glass"), solid(1, "Shapes/a/metal")];
        assert!(matches!(region_map(&twice), Err(Error::RegionName { .. })));
        // The same pair repeated is no conflict.
        let repeat = [solid(1, "Shapes/a/glass"), solid(1, "Shapes/a/glass")];
        assert_eq!(region_map(&repeat).unwrap().len(), 1);
    }

    #[test]
    fn region_map_rejects_a_solid_named_like_an_unnamed_volume() {
        let named = [EntityName {
            dim: 3,
            tag: 1,
            name: "Shapes/x/gmsh:2".into(),
        }];
        let e = region_map(&named).unwrap_err().to_string();
        assert!(e.contains("Shapes/x/gmsh:2"), "{e}");
    }

    #[test]
    fn region_map_gmsh_error_names_who_keeps_the_name() {
        let named = [EntityName {
            dim: 3,
            tag: 1,
            name: "Shapes/x/gmsh:2".into(),
        }];
        let e = region_map(&named).unwrap_err().to_string();
        assert!(
            e.contains("rumi keeps for unnamed volumes (`gmsh:<volume tag>`)"),
            "{e}"
        );
    }

    #[test]
    fn missing_gmsh_names_the_requirements_file() {
        let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
        let root = fresh_dir("rumi-mesh-gmsh-missing");
        let e = mesh_step_with(
            OsStr::new("gmsh-not-installed"),
            &step,
            Length::new(5.0),
            &root,
        )
        .unwrap_err();
        assert!(matches!(e, Error::GmshUnavailable { .. }), "{e:?}");
        assert!(e.to_string().contains(REQUIREMENTS), "{e}");
        assert!(!root.exists(), "no run is made without gmsh");
    }

    #[test]
    fn invalid_mesh_display_names_check_and_face() {
        // oracle: property CONVENTIONS.md Meshes: boundary triangles are wound with the outward normal.
        let p = |x: f64, y: f64, z: f64| rumi_core::Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        // The unit corner tet (`0 1 2 3` is positive) and its four faces, each its own tag. `gmsh:1`
        // (z = 0, `0 1 2`, normal +z) and `gmsh:2` (y = 0, `0 3 1`, normal +y) are wound into the tet;
        // `gmsh:3` and `gmsh:4` are wound outward.
        let mesh = VolumeMesh {
            nodes: vec![p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)],
            tets: vec![[0, 1, 2, 3]],
            regions: vec!["r".to_string()],
            boundary: BTreeMap::from([
                ("gmsh:1".to_string(), vec![[0, 1, 2]]),
                ("gmsh:2".to_string(), vec![[0, 3, 1]]),
                ("gmsh:3".to_string(), vec![[0, 3, 2]]),
                ("gmsh:4".to_string(), vec![[1, 2, 3]]),
            ]),
            ..Default::default()
        };

        let e = Error::InvalidMesh(mesh.validate());
        assert!(format!("{e:?}").starts_with("InvalidMesh"), "{e:?}");
        let shown = e.to_string();
        assert!(shown.starts_with("invalid mesh: "), "{shown}");
        for face in ["gmsh:1", "gmsh:2"] {
            let want = format!("orientation: face {face:?} triangle 0 is wound inward");
            assert!(shown.contains(&want), "{want} not in: {shown}");
        }
        assert!(
            !shown.contains("gmsh:3") && !shown.contains("gmsh:4"),
            "{shown}"
        );
    }

    #[test]
    fn invalid_mesh_display_caps_at_ten() {
        // oracle: spec #269: Display shows the first 10 violations, then `; and <k> more`.
        let p = |x: f64, y: f64, z: f64| rumi_core::Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        // Twelve disjoint unit corner tets, each on its own four nodes and wound `0 2 1 3`, so each is
        // inverted. Each tet's four faces are tagged and wound outward (ADR-0021): orientation alone fails.
        let mut nodes = Vec::new();
        let mut tets = Vec::new();
        let mut skin = Vec::new();
        for k in 0..12 {
            let (x, n) = (10. * k as f64, 4 * k);
            nodes.extend([p(x, 0., 0.), p(x + 1., 0., 0.), p(x, 1., 0.), p(x, 0., 1.)]);
            tets.push([n, n + 2, n + 1, n + 3]);
            skin.extend([
                [n, n + 2, n + 1],
                [n, n + 1, n + 3],
                [n, n + 3, n + 2],
                [n + 1, n + 2, n + 3],
            ]);
        }
        let mesh = VolumeMesh {
            nodes,
            tets,
            regions: vec!["r".to_string(); 12],
            boundary: BTreeMap::from([("gmsh:3".to_string(), skin)]),
            ..Default::default()
        };
        let report = mesh.validate();
        assert_eq!(report.violations().len(), 12, "{report}");

        let shown = Error::InvalidMesh(report.clone()).to_string();
        let first: Vec<String> = report.violations()[..10]
            .iter()
            .map(|v| v.to_string())
            .collect();
        assert_eq!(
            shown,
            format!("invalid mesh: {}; and 2 more", first.join("; "))
        );
    }
}
