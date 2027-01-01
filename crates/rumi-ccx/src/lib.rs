//! Client of the pinned CalculiX oracle (ADR-0016, `agent_docs/oracles/calculix.md`): runs rumi's mesh,
//! loads and supports through `ccx` as a subprocess exchanging files, for the cross-check of
//! `tests/cross_check.rs`. CalculiX is GPL: its manual and binary only, never its source (ADR-0002).
//!
//! `run_thermal`, `run_static` and their variants create a `rumi-jobs` run (tool `calculix`), write `job.inp`, run
//! `ccx -i job` there and read `job.dat`.

pub mod dat;
pub mod inp;

use std::collections::BTreeMap;
use std::path::Path;

use rumi_core::{
    BodyForce, Conductivity, Density, Force, Frequency, Length, Mass, SpecificHeat, Temperature,
    Time,
};
pub use rumi_jobs::RunId;
use rumi_mesh::VolumeMesh;
pub use rumi_structural::{
    Axis, ElasticMaterial, EngineeringConstants, Expansion, ExpansionCurve, FacePlane,
    GeneralMaterial, MaterialFrame, Mount,
};
pub use rumi_thermal::{ConductivityTensor, Convection};

/// Why a CalculiX run failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// No `ccx` of the pinned version: neither `tools/oracle-calculix/.conda/bin/ccx` nor `ccx` on `PATH`.
    CcxUnavailable {
        /// What went wrong when asking for `ccx -v`.
        detail: String,
    },
    /// `ccx -i job` exited non-zero or printed an `*ERROR` line.
    CcxFailed {
        /// Its exit status.
        status: std::process::ExitStatus,
        /// The tail of its stdout.
        tail: String,
    },
    /// `job.dat` could not be read as `*NODE PRINT` blocks; the text names the node or value.
    Dat {
        /// What was wrong with it.
        detail: String,
    },
    /// The mesh or case cannot be written as a model: a node outside the mesh, a region with no material,
    /// a non-finite value, no or unsorted output times for a transient run, `0 < dt <= total` not held, a
    /// transient step of more than 1e7 increments, a pretension section CalculiX gets wrong (`inp::write_model`),
    /// or a Tet10 mesh for `run_thermal` or `run_thermal_transient`.
    Model {
        /// What was wrong with it.
        detail: String,
    },
    /// Writing the run directory or reading `job.dat`.
    Io(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::CcxUnavailable { detail } => write!(
                f,
                "ccx 2.23 is not usable ({detail}); install it as tools/oracle-calculix/README.md says"
            ),
            Error::CcxFailed { status, tail } => write!(f, "ccx failed ({status}): {tail}"),
            Error::Dat { detail } => write!(f, "ccx job.dat: {detail}"),
            Error::Model { detail } => write!(f, "ccx model: {detail}"),
            Error::Io(e) => write!(f, "ccx run directory: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// The inputs of a steady thermal run, as `rumi_thermal::run_steady_meshed` takes them.
#[derive(Debug, Clone, Default)]
pub struct ThermalCase {
    /// Fixed temperatures by plane.
    pub fixed: Vec<(FacePlane, Temperature)>,
    /// Convection by boundary tag.
    pub convection: Vec<Convection>,
    /// Conductivity by region name.
    pub k: BTreeMap<String, Conductivity>,
}

/// The inputs of a transient thermal run, as `rumi_thermal::TransientRunInput` holds them (without the
/// source, which the transient cross-check does not use), owned.
#[derive(Debug, Clone)]
pub struct TransientCase {
    /// Fixed temperatures by plane, held from the first step on.
    pub fixed: Vec<(FacePlane, Temperature)>,
    /// Convection by boundary tag.
    pub convection: Vec<Convection>,
    /// Conductivity by region name.
    pub k: BTreeMap<String, Conductivity>,
    /// Density by region name, one per region.
    pub density: BTreeMap<String, Density>,
    /// Specific heat by region name, one per region.
    pub specific_heat: BTreeMap<String, SpecificHeat>,
    /// The initial temperature of every node.
    pub t0: Temperature,
    /// The fixed increment.
    pub dt: Time,
    /// The output times, strictly ascending and not empty; the step runs to the last.
    pub times: Vec<Time>,
}

/// What [`run_thermal_transient`] returns: the run and one nodal field per output time.
#[derive(Debug, Clone)]
pub struct TransientResult {
    /// The CalculiX run.
    pub run: RunId,
    /// `(output time, nodal temperature by rumi node id)`, one per entry of `TransientCase::times`, in order.
    pub series: Vec<(Time, Vec<Temperature>)>,
}

/// The inputs of a static run, as `rumi_structural::StaticInput` holds them, owned.
#[derive(Debug, Clone)]
pub struct StaticCase {
    /// The temperature at which thermal strain is zero.
    pub t_ref: Temperature,
    /// Elastic material by region name.
    pub materials: BTreeMap<String, ElasticMaterial>,
    /// Uniform body force `[x, y, z]`, N/m^3.
    pub body_force: [BodyForce; 3],
    /// Rollers: the component `axis` is zero on the faces in `plane`.
    pub rollers: Vec<(FacePlane, Axis)>,
    /// Mounts (ADR-0019).
    pub mounts: Vec<Mount>,
}

/// The inputs of a modal run, as `rumi_structural::ModalInput` holds them, owned (roadmap row `modal`).
#[derive(Debug, Clone)]
pub struct ModalCase {
    /// Elastic material by region name (`alpha` is not used).
    pub materials: BTreeMap<String, ElasticMaterial>,
    /// Density by region name, one per region.
    pub density: BTreeMap<String, Density>,
    /// Rollers: the component `axis` is held on the faces in `plane`.
    pub rollers: Vec<(FacePlane, Axis)>,
    /// Mounts (ADR-0019); every given value must be zero.
    pub mounts: Vec<Mount>,
    /// How many of the lowest modes.
    pub modes: usize,
}

/// What [`run_modal`] returns: the `rumi-jobs` run holding `job.inp` and `job.dat`, and the lowest natural
/// frequencies, ascending.
#[derive(Debug, Clone)]
pub struct ModalResult {
    /// The CalculiX run.
    pub run: RunId,
    /// The natural frequencies CalculiX prints (seven significant digits).
    pub frequency: Vec<Frequency>,
    /// The total effective mass along x, y and z CalculiX prints: `r_fᵀ M_ff r_f` of its own mass for the
    /// unit translation `r`, the free components only (`dat::read_total_effective_mass`).
    pub total_effective_mass: [Mass; 3],
}

/// What [`run_thermal`] returns: the `rumi-jobs` run holding `job.inp` and `job.dat`, and T by node id.
#[derive(Debug, Clone)]
pub struct ThermalResult {
    /// The CalculiX run.
    pub run: RunId,
    /// Nodal temperature, indexed by rumi node id.
    pub temperature: Vec<Temperature>,
}

/// What [`run_static`] returns: the `rumi-jobs` run holding `job.inp` and `job.dat`, and u by node id.
#[derive(Debug, Clone)]
pub struct StaticResult {
    /// The CalculiX run.
    pub run: RunId,
    /// Nodal displacement `[x, y, z]` in mm, indexed by rumi node id.
    pub u: Vec<[Length; 3]>,
}

/// What [`run_static_gapped`] and [`run_static_pretensioned`] return: [`StaticResult`]'s run and u, and the
/// opening of each gap or section.
#[derive(Debug, Clone)]
pub struct GappedResult {
    /// The CalculiX run.
    pub run: RunId,
    /// Nodal displacement `[x, y, z]` in mm, indexed by rumi node id (the mesh's nodes, not the gaps).
    pub u: Vec<[Length; 3]>,
    /// Each gap's `g`, or each section's opening, in mm, in the order of the forces the run was given.
    pub gap: Vec<Length>,
}

/// The CalculiX version the oracle is pinned to (ADR-0016, `tools/oracle-calculix/README.md`).
pub const CCX_VERSION: &str = "2.23";

/// The lines of `ccx` stdout kept in `Error::CcxFailed`.
const TAIL_LINES: usize = 20;

/// The `ccx` to run: the clone's `tools/oracle-calculix/.conda/bin/ccx` when it exists, else `ccx` on
/// `PATH`. It must print `This is Version` [`CCX_VERSION`] for `-v`.
fn find_ccx() -> Result<std::path::PathBuf, Error> {
    let conda =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/oracle-calculix/.conda/bin/ccx");
    let ccx = if conda.is_file() {
        conda
    } else {
        std::path::PathBuf::from("ccx")
    };
    let unavailable = |detail: String| Error::CcxUnavailable { detail };
    let out = std::process::Command::new(&ccx)
        .arg("-v")
        .output()
        .map_err(|e| unavailable(format!("{}: {e}", ccx.display())))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let expected = format!("This is Version {CCX_VERSION}");
    if !text.lines().any(|l| l.trim() == expected) {
        return Err(unavailable(format!(
            "{}: `-v` printed {:?}",
            ccx.display(),
            text.trim()
        )));
    }
    Ok(ccx)
}

/// Writes `job.inp` (`model` and `step`) into a new `calculix` run under `runs_root`, runs `ccx -i job`
/// there and returns the run and the text of `job.dat`.
fn run_job(
    mesh: &VolumeMesh,
    model: &inp::Model,
    step: &inp::Step,
    runs_root: &Path,
) -> Result<(rumi_jobs::Run, String), Error> {
    let ccx = find_ccx()?;
    let mut job = inp::write_model(mesh, model)?;
    job.push_str(&inp::write_step(mesh, step)?);
    let run = rumi_jobs::Run::create(
        runs_root,
        "calculix",
        CCX_VERSION,
        &[("job.inp", job.as_bytes())],
        &[],
    )?;
    std::fs::write(run.dir.join("job.inp"), &job)?;
    // A stale result of an earlier run of the same id must not be read back.
    let _ = std::fs::remove_file(run.dir.join("job.dat"));
    let out = std::process::Command::new(&ccx)
        .args(["-i", "job"])
        .current_dir(&run.dir)
        .output()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() || stdout.lines().any(|l| l.contains("*ERROR")) {
        let lines: Vec<&str> = stdout.lines().collect();
        let tail = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
        return Err(Error::CcxFailed {
            status: out.status,
            tail,
        });
    }
    let dat = std::fs::read_to_string(run.dir.join("job.dat"))?;
    Ok((run, dat))
}

/// Runs CalculiX's steady heat transfer on `mesh` under `runs_root`: a `rumi-jobs` run (tool `calculix`)
/// holding `job.inp` and `job.dat`. `ccx` is the clone's `.conda` one, else the one on `PATH`; its version
/// must be [`CCX_VERSION`] or the error is `CcxUnavailable`. A non-zero exit or an `*ERROR` line is
/// `CcxFailed`; a fixed plane or case the model cannot hold is `Model`, and so is a Tet10 mesh
/// (`mesh.tet_mids` non-empty): rumi solves Tet4 conduction on the corners (ADR-0024), so the two would
/// differ in element, not round-off.
pub fn run_thermal(
    mesh: &VolumeMesh,
    case: &ThermalCase,
    runs_root: &Path,
) -> Result<ThermalResult, Error> {
    run_thermal_general(mesh, case, &BTreeMap::new(), runs_root)
}

/// [`run_thermal`] plus constraint rows as `*EQUATION` cards and ties as `*SURFACE` and `*TIE, ADJUST=NO`
/// (plan #3227; `inp::Model::equations` and `ties` say what each refuses, as `Error::Model`). With no
/// equation and no tie this is [`run_thermal`], deck and run.
pub fn run_thermal_tied(
    mesh: &VolumeMesh,
    case: &ThermalCase,
    equations: &[rumi_fem::Constraint],
    ties: &[rumi_fem::Tie],
    runs_root: &Path,
) -> Result<ThermalResult, Error> {
    thermal_job(
        mesh,
        case,
        &BTreeMap::new(),
        &BTreeMap::new(),
        equations,
        ties,
        runs_root,
    )
}

/// [`run_thermal_tied`] with the nodes of `held` at their temperatures in place of planes, for a face no
/// [`FacePlane`] selects, such as a curved one (CR #3448): conductivity `k` by region, `equations`, no tie and
/// no convection. The errors are [`run_thermal_tied`]'s; a node outside the mesh is `Error::Model`. With
/// the nodes `rumi_thermal::fixed_nodes` selects for some planes and no equation it is [`run_thermal`], deck
/// and run.
pub fn run_thermal_held(
    mesh: &VolumeMesh,
    held: &BTreeMap<usize, Temperature>,
    k: &BTreeMap<String, Conductivity>,
    equations: &[rumi_fem::Constraint],
    runs_root: &Path,
) -> Result<ThermalResult, Error> {
    let case = ThermalCase {
        k: k.clone(),
        ..ThermalCase::default()
    };
    thermal_job(
        mesh,
        &case,
        held,
        &BTreeMap::new(),
        equations,
        &[],
        runs_root,
    )
}

/// [`run_thermal`] with conductivity tensors by region name (ADR-0065), as
/// `rumi_thermal::run_steady_on_mesh_general` takes them: each is written as `*CONDUCTIVITY, TYPE=ORTHO`
/// in its frame's `*ORIENTATION`. A region is in `case.k` or in `tensors`, not both; a tensor with
/// off-diagonal terms in its frame is `Error::Model` (`inp::write_model`). With an empty map this is
/// [`run_thermal`], deck and run.
pub fn run_thermal_general(
    mesh: &VolumeMesh,
    case: &ThermalCase,
    tensors: &BTreeMap<String, ConductivityTensor>,
    runs_root: &Path,
) -> Result<ThermalResult, Error> {
    thermal_job(mesh, case, &BTreeMap::new(), tensors, &[], &[], runs_root)
}

/// The steady run: `case`'s planes and the nodes of `held`, which only a case with no plane is given.
fn thermal_job(
    mesh: &VolumeMesh,
    case: &ThermalCase,
    held: &BTreeMap<usize, Temperature>,
    tensors: &BTreeMap<String, ConductivityTensor>,
    equations: &[rumi_fem::Constraint],
    ties: &[rumi_fem::Tie],
    runs_root: &Path,
) -> Result<ThermalResult, Error> {
    if !mesh.tet_mids.is_empty() {
        return Err(Error::Model {
            detail: "Tet10 conduction is not cross-checked, ADR-0024".into(),
        });
    }
    let mut fixed = rumi_thermal::fixed_nodes(mesh, &case.fixed).map_err(|e| Error::Model {
        detail: e.to_string(),
    })?;
    fixed.extend(held);
    let model = inp::Model {
        k: case.k.clone(),
        fixed,
        tensors: tensors.clone(),
        equations: equations.to_vec(),
        ties: ties.to_vec(),
        ..inp::Model::default()
    };
    let step = inp::Step::Thermal {
        convection: &case.convection,
    };
    let (run, dat) = run_job(mesh, &model, &step, runs_root)?;
    let temperature = dat::read(&dat, mesh.nodes.len())?
        .temperature
        .ok_or_else(|| Error::Dat {
            detail: "job.dat has no temperatures block".into(),
        })?;
    Ok(ThermalResult {
        run: run.id,
        temperature,
    })
}

/// Runs CalculiX's transient heat transfer (`*HEAT TRANSFER, DIRECT`, spec E5-06) on `mesh` under
/// `runs_root`: the real density and specific heat per region, `t_ref` = `case.t0`, fixed increments of
/// `case.dt` to the last output time, a table at every increment. The tables whose time is an output time
/// within `TRANSIENT_CCX_TIME_REL`, the nearest where several are, are kept, in the order of `case.times`; any other (the floating-point
/// remainder increment) is ignored. The run and the `ccx` lookup are [`run_thermal`]'s, and so are its
/// errors, a Tet10 mesh included; `Model` also covers an empty or unsorted `times`, `0 < dt <=` the last
/// output time not held, more than 1e7 steps (`inp::write_step`), and a region with no property; an output
/// time with no table is `Dat`.
pub fn run_thermal_transient(
    mesh: &VolumeMesh,
    case: &TransientCase,
    runs_root: &Path,
) -> Result<TransientResult, Error> {
    if !mesh.tet_mids.is_empty() {
        return Err(Error::Model {
            detail: "Tet10 conduction is not cross-checked, ADR-0024".into(),
        });
    }
    let total = *case.times.last().ok_or_else(|| Error::Model {
        detail: "a transient run needs an output time".into(),
    })?;
    if case.times.windows(2).any(|w| w[0].value() >= w[1].value()) {
        return Err(Error::Model {
            detail: "the output times must be strictly ascending".into(),
        });
    }
    let fixed = rumi_thermal::fixed_nodes(mesh, &case.fixed).map_err(|e| Error::Model {
        detail: e.to_string(),
    })?;
    let model = inp::Model {
        t_ref: case.t0,
        k: case.k.clone(),
        fixed,
        density: case.density.clone(),
        specific_heat: case.specific_heat.clone(),
        ..inp::Model::default()
    };
    let step = inp::Step::Transient {
        convection: &case.convection,
        dt: case.dt,
        total,
    };
    let (run, dat) = run_job(mesh, &model, &step, runs_root)?;
    let tables = dat::read_series(&dat, mesh.nodes.len())?;
    let tol = rumi_core::tolerance::TRANSIENT_CCX_TIME_REL.ratio().value();
    let series = case
        .times
        .iter()
        .map(|t| {
            table_at(&tables, t.value(), tol)
                .map(|table| (*t, table.clone()))
                .ok_or_else(|| Error::Dat {
                    detail: format!("job.dat has no table at time {}", t.value()),
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TransientResult {
        run: run.id,
        series,
    })
}

/// The table of `tables` whose printed time is within `tol` of `t`, relative to it, and, where that holds for several, the nearest: past 6.7 million
/// steps two consecutive ones can be (issue #3182).
fn table_at<T>(tables: &[(Time, T)], t: f64, tol: f64) -> Option<&T> {
    let off = |printed: &Time| (printed.value() - t).abs();
    tables
        .iter()
        .filter(|(printed, _)| off(printed) <= tol * t.abs())
        .min_by(|(a, _), (b, _)| off(a).total_cmp(&off(b)))
        .map(|(_, table)| table)
}

/// Runs CalculiX's static analysis on `mesh` with `temperature`, the nodal T of rumi's thermal run by node
/// id (written as `*TEMPERATURE`), under `runs_root`. The run and the `ccx` lookup are [`run_thermal`]'s,
/// and so are its `CcxUnavailable`, `CcxFailed` and `Dat` errors. `Model` here is a roller or mount rumi
/// cannot resolve (`rumi_structural::constraints`), a temperature list that is not one per node, or a
/// model the `.inp` writer refuses. A Tet10 mesh is accepted, unlike [`run_thermal`]'s.
pub fn run_static(
    mesh: &VolumeMesh,
    case: &StaticCase,
    temperature: &[Temperature],
    runs_root: &Path,
) -> Result<StaticResult, Error> {
    run_static_general(mesh, case, &BTreeMap::new(), temperature, runs_root)
}

/// [`run_static`] plus constraint rows as `*EQUATION` cards and ties as `*SURFACE` and `*TIE, ADJUST=NO`
/// (plan #3227; `inp::Model::equations` and `ties` say what each refuses, as `Error::Model`). With no
/// equation and no tie this is [`run_static`], deck and run.
pub fn run_static_tied(
    mesh: &VolumeMesh,
    case: &StaticCase,
    temperature: &[Temperature],
    equations: &[rumi_fem::Constraint],
    ties: &[rumi_fem::Tie],
    runs_root: &Path,
) -> Result<StaticResult, Error> {
    let out = static_job(
        mesh,
        case,
        &BTreeMap::new(),
        temperature,
        Joined {
            equations,
            ties,
            ..Joined::default()
        },
        runs_root,
    )?;
    Ok(StaticResult {
        run: out.run,
        u: out.u,
    })
}

/// [`run_static_tied`] with the gaps of plan #3304 (ADR-0079): `equations` may name gap `k` (a row's
/// `gap`), `gap_force[k]` is the load on that gap's reference node (`inp::Model::gaps`, `Step::StaticGapped`;
/// for a tension `F` it is `-F`, `agent_docs/oracles/calculix.md`), and the result holds `g` of each gap
/// as `job.dat` prints it (`dat::read_gap`). The count of `gap_force` is the count of declared gaps: a row
/// naming a gap beyond it is `Error::Model` (not implemented), and so is a gap no row names with a `c_g` other
/// than 0, which CalculiX would print as 0 (#3388). With no gap force this is [`run_static_tied`]
/// with no tie, deck and run, and `gap` is empty. The errors are [`run_static_tied`]'s, and a `job.dat`
/// with no `NGAP` block or a gap missing from it is `Dat`.
pub fn run_static_gapped(
    mesh: &VolumeMesh,
    case: &StaticCase,
    temperature: &[Temperature],
    equations: &[rumi_fem::Constraint],
    gap_force: &[Force],
    runs_root: &Path,
) -> Result<GappedResult, Error> {
    static_job(
        mesh,
        case,
        &BTreeMap::new(),
        temperature,
        Joined {
            equations,
            gap_force,
            ..Joined::default()
        },
        runs_root,
    )
}

/// [`run_static`] with bolt pretensions as CalculiX's own `*PRE-TENSION SECTION` (plan #3304, ADR-0079):
/// `mesh` is undivided, `sections[k]` is a cut through its hexes (`inp::PretensionSection`) and `tension[k]` the
/// force across it, positive for tension. The result's `gap` holds each section's opening, positive for tension:
/// the opposite sign to the `g` of [`run_static_gapped`] and of rumi's rows. `u` at a node on a cut is that of the side the
/// normal points to. The errors are [`run_static`]'s; `Model` is also a tension list that is not one per
/// section, or a section the card gets wrong, such as a tet face (`inp::write_model`). With no section this is
/// [`run_static`], deck and run, and `gap` is empty.
pub fn run_static_pretensioned(
    mesh: &VolumeMesh,
    case: &StaticCase,
    temperature: &[Temperature],
    sections: &[inp::PretensionSection],
    tension: &[Force],
    runs_root: &Path,
) -> Result<GappedResult, Error> {
    if tension.len() != sections.len() {
        return Err(Error::Model {
            detail: format!(
                "{} tensions for {} pretension sections",
                tension.len(),
                sections.len()
            ),
        });
    }
    static_job(
        mesh,
        case,
        &BTreeMap::new(),
        temperature,
        Joined {
            sections,
            gap_force: tension,
            ..Joined::default()
        },
        runs_root,
    )
}

/// [`run_static`] with general materials by region name (ADR-0065), as
/// `rumi_structural::run_static` takes them in `StaticOptions::general`: each is written as `*ELASTIC, TYPE=ORTHO`
/// (`TYPE=ANISO` when its stiffness is not orthotropic in its frame) and `*EXPANSION, TYPE=ORTHO` in its
/// frame's `*ORIENTATION`. A region is in `case.materials` or in `general`, not both; an expansion table
/// and an expansion with shear terms in its frame are `Error::Model` (`inp::write_model` says why). With
/// an empty map this is [`run_static`], deck and run.
pub fn run_static_general(
    mesh: &VolumeMesh,
    case: &StaticCase,
    general: &BTreeMap<String, GeneralMaterial>,
    temperature: &[Temperature],
    runs_root: &Path,
) -> Result<StaticResult, Error> {
    let out = static_job(
        mesh,
        case,
        general,
        temperature,
        Joined::default(),
        runs_root,
    )?;
    Ok(StaticResult {
        run: out.run,
        u: out.u,
    })
}

/// What a static run adds to the plain deck: constraint rows, ties, pretension sections, and the force on
/// each reference node, the gaps' then the sections' (at least one per section).
#[derive(Default)]
struct Joined<'a> {
    equations: &'a [rumi_fem::Constraint],
    ties: &'a [rumi_fem::Tie],
    sections: &'a [inp::PretensionSection],
    gap_force: &'a [Force],
}

/// Refuses a gap of `0..gaps` that no row of `equations` names with a `c_g` other than 0: CalculiX runs the deck and
/// prints 0 for it, which would read as its `g`. A row naming a gap beyond them is left to `inp::write_model`'s refusal.
fn unused_gap(equations: &[rumi_fem::Constraint], gaps: usize) -> Result<(), Error> {
    let named = || equations.iter().filter_map(|row| row.gap);
    if named().any(|(k, _)| k >= gaps) {
        return Ok(());
    }
    match (0..gaps).find(|&k| !named().any(|(g, c)| g == k && c != 0.0)) {
        None => Ok(()),
        Some(k) => Err(Error::Model {
            detail: format!(
                "gap {k} has a force, but no equation row uses it: it would read back as 0"
            ),
        }),
    }
}

fn static_job(
    mesh: &VolumeMesh,
    case: &StaticCase,
    general: &BTreeMap<String, GeneralMaterial>,
    temperature: &[Temperature],
    joined: Joined,
    runs_root: &Path,
) -> Result<GappedResult, Error> {
    let Joined {
        equations,
        ties,
        sections,
        gap_force,
    } = joined;
    let gaps = gap_force.len() - sections.len();
    unused_gap(equations, gaps)?;
    let constraints =
        rumi_structural::constraints(mesh, &case.rollers, &case.mounts).map_err(|e| {
            Error::Model {
                detail: e.to_string(),
            }
        })?;
    let model = inp::Model {
        t_ref: case.t_ref,
        materials: case.materials.clone(),
        constraints,
        general: general.clone(),
        equations: equations.to_vec(),
        ties: ties.to_vec(),
        gaps,
        sections: sections.to_vec(),
        ..inp::Model::default()
    };
    // No gap force is `Static`'s deck, byte for byte.
    let step = if gap_force.is_empty() {
        inp::Step::Static {
            body_force: case.body_force,
            temperature,
        }
    } else {
        inp::Step::StaticGapped {
            body_force: case.body_force,
            temperature,
            gap_force,
        }
    };
    let (run, dat) = run_job(mesh, &model, &step, runs_root)?;
    let u = dat::read(&dat, mesh.nodes.len())?
        .u
        .ok_or_else(|| Error::Dat {
            detail: "job.dat has no displacements block".into(),
        })?;
    let gap = dat::read_gap(&dat, mesh.nodes.len(), gap_force.len())?;
    Ok(GappedResult {
        run: run.id,
        u,
        gap,
    })
}

/// Runs CalculiX's frequency analysis (`*FREQUENCY`, ADR-0066) on `mesh` under `runs_root`: the lowest
/// `case.modes` natural frequencies with `case.density` per region (`*DENSITY`) and the components
/// `case.rollers` and `case.mounts` hold (`rumi_structural::constraints`, as rumi's modal run takes them).
/// The run and the `ccx` lookup are [`run_thermal`]'s, and so are its `CcxUnavailable`, `CcxFailed` and
/// `Dat` errors. `Model` here is a support rumi cannot resolve, a mount with a non-zero value (a modal
/// run holds components, it does not move them), no mode asked, a region with no density or a density
/// that is not positive, or a model the `.inp` writer refuses. Tet4 and Tet10.
pub fn run_modal(
    mesh: &VolumeMesh,
    case: &ModalCase,
    runs_root: &Path,
) -> Result<ModalResult, Error> {
    let model_error = |detail: String| Error::Model { detail };
    let constraints = rumi_structural::constraints(mesh, &case.rollers, &case.mounts)
        .map_err(|e| model_error(e.to_string()))?;
    if let Some((node, axis, u)) = constraints.iter().find(|(_, _, u)| u.value() != 0.0) {
        return Err(model_error(format!(
            "a mount moves node {node} by {} mm along {axis:?}: a modal run only holds components",
            u.value()
        )));
    }
    if case.density.is_empty() {
        return Err(model_error("a modal run needs a density per region".into()));
    }
    let model = inp::Model {
        materials: case.materials.clone(),
        constraints,
        density: case.density.clone(),
        ..inp::Model::default()
    };
    let step = inp::Step::Frequency { modes: case.modes };
    let (run, dat) = run_job(mesh, &model, &step, runs_root)?;
    let frequency = dat::read_frequencies(&dat)?;
    if frequency.len() != case.modes {
        return Err(Error::Dat {
            detail: format!(
                "job.dat lists {} eigenfrequencies, {} were asked",
                frequency.len(),
                case.modes
            ),
        });
    }
    let total_effective_mass = dat::read_total_effective_mass(&dat)?;
    Ok(ModalResult {
        run: run.id,
        frequency,
        total_effective_mass,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{Point3, units::Conductivity as K};
    use rumi_structural::Axis;

    /// Given the tables of steps 9,000,000 to 9,000,009 of a run of 9 million steps a second, their times printed with 8 significant digits as
    /// CalculiX prints them, so that some lie nearer than the tolerance to the time of the step after; when each step's own time is looked for;
    /// then its own table is found, and for a time with no table near it none.
    /// oracle: closed-form a printed time is at most 5e-8 off, relative, and steps here are 1.1e-7 apart, so a step's own table is the nearest
    #[test]
    fn the_nearest_table_belongs_to_an_output_time() {
        let steps_per_s = 9e6;
        let tol = rumi_core::tolerance::TRANSIENT_CCX_TIME_REL.ratio().value();
        let time = |step: u32| f64::from(step) / steps_per_s;
        let tables: Vec<(Time, u32)> = (9_000_000..9_000_010)
            .map(|step| {
                let printed: f64 = format!("{:.7e}", time(step)).parse().unwrap();
                (Time::new(printed), step)
            })
            .collect();
        let near = |t: f64| {
            let off = |p: &Time| (p.value() - t).abs() <= tol * t;
            tables.iter().filter(|(p, _)| off(p)).count()
        };
        let two = tables.iter().filter(|(_, step)| near(time(*step)) > 1);
        assert!(two.count() > 0, "no time has two tables near it");
        for (_, step) in &tables {
            assert_eq!(table_at(&tables, time(*step), tol), Some(step));
        }
        assert_eq!(table_at(&tables, 2.0, tol), None);
    }

    /// Each `Error` variant's Display names its cause. The match is exhaustive on purpose: a new variant
    /// must be named here, and a variant nothing returns does not belong.
    #[test]
    fn error_display_names_each_variant() {
        let failed = std::process::Command::new("false").status().unwrap();
        let errors = [
            Error::CcxUnavailable {
                detail: "d1".into(),
            },
            Error::CcxFailed {
                status: failed,
                tail: "t1".into(),
            },
            Error::Dat {
                detail: "d2".into(),
            },
            Error::Model {
                detail: "d3".into(),
            },
            Error::Io(std::io::Error::other("io1")),
        ];
        for e in &errors {
            let (needle, cause) = match e {
                Error::CcxUnavailable { .. } => ("ccx 2.23 is not usable", "d1"),
                Error::CcxFailed { .. } => ("ccx failed", "t1"),
                Error::Dat { .. } => ("ccx job.dat", "d2"),
                Error::Model { .. } => ("ccx model", "d3"),
                Error::Io(_) => ("ccx run directory", "io1"),
            };
            let shown = e.to_string();
            assert!(shown.contains(needle), "{shown}");
            assert!(shown.contains(cause), "{shown}");
        }
    }

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A triangular prism, 10 mm legs and 100 mm along z, split into three Tet4; the z = 0 and z = 100 mm
    /// faces are tagged `bottom` and `top`.
    fn prism() -> VolumeMesh {
        VolumeMesh {
            nodes: vec![
                pt(0.0, 0.0, 0.0),
                pt(10.0, 0.0, 0.0),
                pt(0.0, 10.0, 0.0),
                pt(0.0, 0.0, 100.0),
                pt(10.0, 0.0, 100.0),
                pt(0.0, 10.0, 100.0),
            ],
            tets: vec![[0, 1, 2, 5], [0, 1, 5, 4], [0, 4, 5, 3]],
            regions: vec!["bar".to_string(); 3],
            boundary: BTreeMap::from([
                ("bottom".to_string(), vec![[0, 1, 2]]),
                ("top".to_string(), vec![[3, 4, 5]]),
            ]),
            tet_mids: Vec::new(),
            boundary_mids: BTreeMap::new(),
            ..Default::default()
        }
    }

    fn fresh_dir(name: &str) -> std::path::PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// oracle: closed-form. A linear T between two fixed faces is exact on Tet4, so every node holds
    /// T0 + (T1 - T0) z / L, to the `.dat` print resolution (`XCHECK_T`).
    #[test]
    fn one_tet4_under_fixed_temperatures() {
        let mesh = prism();
        let plane = |at| FacePlane {
            axis: Axis::Z,
            at: Length::new(at),
        };
        let case = ThermalCase {
            fixed: vec![
                (plane(0.0), Temperature::new(300.0)),
                (plane(100.0), Temperature::new(400.0)),
            ],
            convection: Vec::new(),
            k: BTreeMap::from([("bar".to_string(), K::new(100.0))]),
        };
        let root = fresh_dir("rumi-ccx-one-tet4");
        let out = run_thermal(&mesh, &case, &root).expect("run_thermal");
        assert!(root.join(out.run.as_str()).join("job.inp").is_file());
        assert!(root.join(out.run.as_str()).join("job.dat").is_file());
        assert_eq!(out.temperature.len(), mesh.nodes.len());
        for (p, t) in mesh.nodes.iter().zip(&out.temperature) {
            let want = 300.0 + p.z.value();
            assert!(
                (t.value() - want).abs() <= rumi_core::tolerance::XCHECK_T.kelvin().value(),
                "T {} want {want}",
                t.value()
            );
        }
    }

    /// oracle: ADR-0024 and the plan's Non-goals. rumi solves Tet4 conduction on the corners, so a Tet10 mesh
    /// is a difference of element, not round-off: it is rejected before any run is created.
    #[test]
    fn run_thermal_rejects_tet10_mesh() {
        let mut mesh = prism();
        mesh.tet_mids = vec![[0; 6]; mesh.tets.len()];
        let case = ThermalCase {
            fixed: Vec::new(),
            convection: Vec::new(),
            k: BTreeMap::from([("bar".to_string(), K::new(100.0))]),
        };
        let root = fresh_dir("rumi-ccx-tet10-rejected");
        let err = run_thermal(&mesh, &case, &root).expect_err("Tet10 must be rejected");
        assert!(
            matches!(&err, Error::Model { detail } if detail.contains("Tet10")),
            "{err}"
        );
        assert_eq!(
            std::fs::read_dir(&root).unwrap().count(),
            0,
            "a run was created"
        );
    }

    /// oracle: reference CalculiX 2.23, the same model written two ways. Holding the nodes a plane selects
    /// through `run_thermal_held` is `run_thermal`'s hold of that plane: the same temperatures, from the same
    /// deck (the run id is the hash of `job.inp`).
    #[test]
    fn held_plane_nodes_give_the_planes_temperatures() {
        let mesh = prism();
        let plane = |at| FacePlane {
            axis: Axis::Z,
            at: Length::new(at),
        };
        let case = ThermalCase {
            fixed: vec![
                (plane(0.0), Temperature::new(300.0)),
                (plane(100.0), Temperature::new(400.0)),
            ],
            convection: Vec::new(),
            k: BTreeMap::from([("bar".to_string(), K::new(100.0))]),
        };
        let root = fresh_dir("rumi-ccx-held");
        let planes = run_thermal(&mesh, &case, &root).expect("run_thermal");
        let held = rumi_thermal::fixed_nodes(&mesh, &case.fixed).expect("fixed_nodes");
        let nodes = run_thermal_held(&mesh, &held, &case.k, &[], &root).expect("run_thermal_held");
        assert_eq!(nodes.temperature, planes.temperature);
        assert_eq!(nodes.run, planes.run);
    }

    /// With no equation and no tie the tied entries write the deck the plain ones do: the run id is the
    /// hash of `job.inp`, so equal ids and equal texts.
    #[test]
    fn tied_entries_without_rows_write_the_plain_deck() {
        use rumi_core::{BodyForce, Cte, Ratio, Stress};
        let mesh = prism();
        let root = fresh_dir("rumi-ccx-tied-plain");
        let deck =
            |id: &RunId| std::fs::read_to_string(root.join(id.as_str()).join("job.inp")).unwrap();

        let plane = |at| FacePlane {
            axis: Axis::Z,
            at: Length::new(at),
        };
        let thermal = ThermalCase {
            fixed: vec![
                (plane(0.0), Temperature::new(300.0)),
                (plane(100.0), Temperature::new(400.0)),
            ],
            convection: Vec::new(),
            k: BTreeMap::from([("bar".to_string(), K::new(100.0))]),
        };
        let plain = run_thermal(&mesh, &thermal, &root).expect("run_thermal");
        let tied = run_thermal_tied(&mesh, &thermal, &[], &[], &root).expect("run_thermal_tied");
        assert_eq!(plain.run, tied.run);
        assert_eq!(deck(&plain.run), deck(&tied.run));

        let case = StaticCase {
            t_ref: Temperature::new(293.15),
            materials: BTreeMap::from([(
                "bar".to_string(),
                ElasticMaterial {
                    e: Stress::new(70e9),
                    nu: Ratio::new(0.3),
                    alpha: Cte::new(2e-6),
                },
            )]),
            body_force: [BodyForce::new(0.0); 3],
            rollers: vec![(plane(0.0), Axis::Z)],
            mounts: Vec::new(),
        };
        let t = vec![Temperature::new(293.15); mesh.nodes.len()];
        let plain = run_static(&mesh, &case, &t, &root).expect("run_static");
        let tied = run_static_tied(&mesh, &case, &t, &[], &[], &root).expect("run_static_tied");
        assert_eq!(plain.run, tied.run);
        assert_eq!(deck(&plain.run), deck(&tied.run));
    }

    /// oracle: spec CalculiX 2.23 manual, `*EQUATION` and `*CLOAD` on a reference node (the deck
    /// `inp::tests::declared_gap_writes_a_reference_node` writes). A row `u_z(top node) = g` with the gap
    /// node loaded by -1000 N pulls the held bar's top node down by what the gap reads: `g` of the
    /// `NGAP` block is `u_z` of the node in the `NALL` block, the same number printed twice. Without a
    /// gap force the entry is `run_static_tied`'s, deck and run; a row naming a second gap is refused.
    #[test]
    fn gapped_entry_returns_each_g() {
        use rumi_core::{Cte, Ratio, Stress};
        let mesh = prism();
        let root = fresh_dir("rumi-ccx-gapped");
        let zero = Some(Length::new(0.0));
        let case = StaticCase {
            t_ref: Temperature::new(293.15),
            materials: BTreeMap::from([(
                "bar".to_string(),
                ElasticMaterial {
                    e: Stress::new(70e9),
                    nu: Ratio::new(0.3),
                    alpha: Cte::new(2e-6),
                },
            )]),
            body_force: [BodyForce::new(0.0); 3],
            rollers: vec![(
                FacePlane {
                    axis: Axis::Z,
                    at: Length::new(0.0),
                },
                Axis::Z,
            )],
            mounts: vec![
                Mount::Point {
                    at: pt(0.0, 0.0, 0.0),
                    u: [zero, zero, None],
                },
                Mount::Point {
                    at: pt(10.0, 0.0, 0.0),
                    u: [None, zero, None],
                },
            ],
        };
        let t = vec![Temperature::new(293.15); mesh.nodes.len()];
        let row = |gap| rumi_fem::Constraint {
            slave: (3, 2),
            terms: Vec::new(),
            gap: Some(gap),
            b: 0.0,
        };

        let got = run_static_gapped(
            &mesh,
            &case,
            &t,
            &[row((0, 1.0))],
            &[Force::new(-1000.0)],
            &root,
        )
        .expect("run_static_gapped");
        assert_eq!(got.u.len(), mesh.nodes.len());
        assert_eq!(got.gap.len(), 1);
        let (g, uz) = (got.gap[0].value(), got.u[3][2].value());
        assert!(g < 0.0, "a downward load opens the gap downward: {g}");
        let tol = rumi_core::tolerance::XCHECK_U_REL.ratio().value();
        assert!((g - uz).abs() <= tol * uz.abs(), "g {g} u_z {uz}");

        let err = run_static_gapped(
            &mesh,
            &case,
            &t,
            &[row((1, 1.0))],
            &[Force::new(-1000.0)],
            &root,
        )
        .expect_err("gap 1 is not declared");
        assert!(
            matches!(&err, Error::Model { detail } if detail.contains("not implemented")),
            "{err}"
        );

        let plain = run_static_tied(&mesh, &case, &t, &[], &[], &root).expect("run_static_tied");
        let none = run_static_gapped(&mesh, &case, &t, &[], &[], &root).expect("no gap force");
        assert_eq!(plain.run, none.run);
        assert!(none.gap.is_empty());
    }

    /// Given gap forces with a gap that no row names, or that a row names with `c_g` 0; when the entry runs; then it
    /// refuses, naming the gap, before any deck is written. CalculiX runs such a deck cleanly and prints 0 for the gap
    /// (#3388): its load is on a node nothing holds.
    /// oracle: spec #3388 and `agent_docs/oracles/calculix.md` (gap reference node): `g` is what the rows read
    #[test]
    fn a_gap_no_row_uses_is_refused() {
        use rumi_core::{Cte, Ratio, Stress};
        let mesh = prism();
        let root = fresh_dir("rumi-ccx-unused-gap");
        let case = StaticCase {
            t_ref: Temperature::new(293.15),
            materials: BTreeMap::from([(
                "bar".to_string(),
                ElasticMaterial {
                    e: Stress::new(70e9),
                    nu: Ratio::new(0.3),
                    alpha: Cte::new(2e-6),
                },
            )]),
            body_force: [BodyForce::new(0.0); 3],
            rollers: vec![(
                FacePlane {
                    axis: Axis::Z,
                    at: Length::new(0.0),
                },
                Axis::Z,
            )],
            mounts: Vec::new(),
        };
        let t = vec![case.t_ref; mesh.nodes.len()];
        let row = |gap| rumi_fem::Constraint {
            slave: (3, 2),
            terms: Vec::new(),
            gap,
            b: 0.0,
        };
        for (rows, forces, unused) in [
            (vec![], 1, "gap 0"),
            (vec![row(None)], 1, "gap 0"),
            (vec![row(Some((0, 0.0)))], 1, "gap 0"),
            (vec![row(Some((0, 1.0)))], 2, "gap 1"),
        ] {
            let force = vec![Force::new(-1000.0); forces];
            let got = run_static_gapped(&mesh, &case, &t, &rows, &force, &root);
            assert!(
                matches!(&got, Err(Error::Model { detail }) if detail.contains(unused)),
                "{unused}: {got:?}"
            );
        }
        let runs = std::fs::read_dir(&root).unwrap().count();
        assert_eq!(runs, 0, "refused before any run");
    }

    /// oracle: closed-form, the pretensioned bar (ADR-0079): a 10 x 10 x 20 mm bar of 5 mm `C3D8` with both ends
    /// held axially and a tension F across a cut at z = 5 mm strains uniformly by `e = F / (E A)`, so the cut
    /// opens by `+e L` (the card's sign, #3106), `u_z` is `e z` under the cut and `e (z - L)` above it (the cut's
    /// nodes print the upper side, where the normal points), and `u_x`, `u_y` are `-nu e x`, `-nu e y`. A
    /// uniform strain is exact on `C3D8`, so the miss is the `.dat` print's (`XCHECK_U_REL`).
    #[test]
    fn pretensioned_entry_returns_the_opening() {
        use rumi_core::{Cte, Ratio, Stress};
        let node = |i: usize, j: usize, k: usize| (k * 3 + j) * 3 + i;
        let mut mesh = VolumeMesh::default();
        for k in 0..=4 {
            for j in 0..3 {
                for i in 0..3 {
                    let [x, y, z] = [i, j, k].map(|c| 5.0 * f64::from(c));
                    mesh.nodes.push(pt(x, y, z));
                }
            }
        }
        for k in 0..4 {
            for j in 0..2 {
                for i in 0..2 {
                    let layer = |k| {
                        [
                            node(i, j, k),
                            node(i + 1, j, k),
                            node(i + 1, j + 1, k),
                            node(i, j + 1, k),
                        ]
                    };
                    let ([a, b, c, d], [e, f, g, h]) = (layer(k), layer(k + 1));
                    mesh.hexes.push([a, b, c, d, e, f, g, h]);
                    if k == 0 {
                        let quads = mesh.boundary_quads.entry("bottom".into()).or_default();
                        quads.push([a, d, c, b]);
                    }
                    if k == 3 {
                        let quads = mesh.boundary_quads.entry("top".into()).or_default();
                        quads.push([e, f, g, h]);
                    }
                }
            }
        }
        mesh.regions = vec!["bar".to_string(); mesh.hexes.len()];

        let (young, nu, area, length, cut) = (200e9, 0.3, 1e-4, 20.0, 5.0);
        let zero = Some(Length::new(0.0));
        let roller = |at| {
            let plane = FacePlane {
                axis: Axis::Z,
                at: Length::new(at),
            };
            (plane, Axis::Z)
        };
        let case = StaticCase {
            t_ref: Temperature::new(293.15),
            materials: BTreeMap::from([(
                "bar".to_string(),
                ElasticMaterial {
                    e: Stress::new(young),
                    nu: Ratio::new(nu),
                    alpha: Cte::new(1.2e-5),
                },
            )]),
            body_force: [BodyForce::new(0.0); 3],
            rollers: vec![roller(0.0), roller(length)],
            mounts: vec![
                Mount::Point {
                    at: pt(0.0, 0.0, 0.0),
                    u: [zero, zero, None],
                },
                Mount::Point {
                    at: pt(10.0, 0.0, 0.0),
                    u: [None, zero, None],
                },
            ],
        };
        let t = vec![case.t_ref; mesh.nodes.len()];
        // The top faces (S2) of the four cells under the cut.
        let section = inp::PretensionSection {
            faces: (0..4).map(|c| (c, 2)).collect(),
            normal: [0.0, 0.0, 1.0].map(Ratio::new),
        };
        let root = fresh_dir("rumi-ccx-pretensioned");
        let run = |sections: &[inp::PretensionSection], tension: &[Force]| {
            run_static_pretensioned(&mesh, &case, &t, sections, tension, &root)
        };

        let tol = rumi_core::tolerance::XCHECK_U_REL.ratio().value();
        for force in [1000.0, -1000.0] {
            let got = run(std::slice::from_ref(&section), &[Force::new(force)])
                .expect("run_static_pretensioned");
            let strain = force / (young * area);
            assert_eq!(got.gap.len(), 1, "one section, one opening");
            let (opening, want) = (got.gap[0].value(), strain * length);
            let miss = (opening - want).abs() / want.abs();
            let (mut diff, mut norm) = (0.0, 0.0);
            for (p, u) in mesh.nodes.iter().zip(&got.u) {
                let [x, y, z] = [p.x, p.y, p.z].map(Length::value);
                let uz = if z < cut { z } else { z - length };
                for (u, want) in u.iter().zip([-nu * x, -nu * y, uz]) {
                    diff += (u.value() - strain * want).powi(2);
                    norm += (strain * want).powi(2);
                }
            }
            let du = (diff / norm).sqrt();
            println!(
                "F {force} N: opening {opening:e} mm, F L / (E A) {want:e} mm, miss {miss:e}; du {du:e}"
            );
            assert!(miss <= tol, "opening {opening} mm, F L / (E A) {want} mm");
            assert!(du <= tol, "relative L2 du {du}");
        }

        // One tension per section, or no run; no section is the plain deck.
        let err = run(std::slice::from_ref(&section), &[]).expect_err("no tension");
        assert!(
            matches!(&err, Error::Model { detail } if detail.contains("0 tensions for 1 pretension")),
            "{err}"
        );
        let plain = run_static(&mesh, &case, &t, &root).expect("run_static");
        let none = run(&[], &[]).expect("no section");
        assert_eq!(plain.run, none.run);
        assert!(none.gap.is_empty());
    }
}
