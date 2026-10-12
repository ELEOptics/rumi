//! Client of the pinned CalculiX oracle (ADR-0016, `agent_docs/oracles/calculix.md`): runs rumi's mesh,
//! loads and supports through `ccx` as a subprocess exchanging files, for the cross-check of
//! `tests/cross_check.rs`. CalculiX is GPL: its manual and binary only, never its source (ADR-0002).
//!
//! `run_thermal` and `run_static` are `Error::NotImplemented` until plan #472's C7 (#494).

pub mod dat;
pub mod inp;

use std::collections::BTreeMap;
use std::path::Path;

use rumi_core::{BodyForce, Conductivity, Length, Temperature};
pub use rumi_jobs::RunId;
use rumi_mesh::VolumeMesh;
pub use rumi_structural::{Axis, ElasticMaterial, FacePlane, Mount};
pub use rumi_thermal::Convection;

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
    /// The mesh or case cannot be written as a model: a node outside the mesh, a region with no material.
    Model {
        /// What was wrong with it.
        detail: String,
    },
    /// Writing the run directory or reading `job.dat`.
    Io(std::io::Error),
    /// The path is not built yet.
    NotImplemented {
        /// What is missing.
        what: &'static str,
    },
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
            Error::NotImplemented { what } => write!(f, "not implemented: {what}"),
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

/// Runs CalculiX's steady heat transfer on `mesh` (written as the `.inp`) under `runs_root`.
/// `Error::NotImplemented` until plan #472's C7 (#494).
pub fn run_thermal(
    _mesh: &VolumeMesh,
    _case: &ThermalCase,
    _runs_root: &Path,
) -> Result<ThermalResult, Error> {
    Err(Error::NotImplemented {
        what: "run_thermal",
    })
}

/// Runs CalculiX's static analysis on `mesh` with `temperature`, the nodal T of rumi's thermal run by node
/// id (written as `*TEMPERATURE`), under `runs_root`. `Error::NotImplemented` until plan #472's C7 (#494).
pub fn run_static(
    _mesh: &VolumeMesh,
    _case: &StaticCase,
    _temperature: &[Temperature],
    _runs_root: &Path,
) -> Result<StaticResult, Error> {
    Err(Error::NotImplemented { what: "run_static" })
}
