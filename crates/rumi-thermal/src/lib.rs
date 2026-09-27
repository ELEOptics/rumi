//! Steady heat conduction: a STEP part in, nodal temperatures on tagged faces out, as a provenance run.

use std::path::Path;

use rumi_core::{Conductivity, Error, Length, Temperature};

/// A coordinate axis of the part's right-handed frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// The plane `axis = at`. Selects every boundary face lying in it (within `rumi_core::tolerance::COINCIDENT`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacePlane {
    pub axis: Axis,
    pub at: Length,
}

/// A run's id: the name of its directory under the runs root.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RunId(String);

impl RunId {
    /// The id as the run's directory name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Meshes `step` with Gmsh at `mesh_size`, fixes the temperature on the faces in each plane of `fixed`,
/// solves steady conduction with conductivity `k`, and writes `nodal.json`, `fields.json` and
/// `reactions.json` in a run under `runs_root` whose upstream is the mesh run.
pub fn run_steady_from_step(
    step: &Path,
    mesh_size: Length,
    fixed: &[(FacePlane, Temperature)],
    k: Conductivity,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let _ = (step, mesh_size, fixed, k, runs_root);
    Err(Error::NotImplemented {
        what: "rumi_thermal::run_steady_from_step",
    })
}
