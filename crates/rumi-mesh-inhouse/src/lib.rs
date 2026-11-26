//! STEP to a Tet4 `VolumeMesh` with the in-house mesher (plan 2470). Scaffold: `mesh_step` reads the
//! file and returns `Error::NotImplemented`.

use std::path::Path;

use rumi_core::{Error, Length};
use rumi_jobs::Run;
use rumi_mesh::VolumeMesh;
use rumi_step::StepModel;

/// What to mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    /// The target edge length `h`, at most.
    pub max_edge: Length,
    /// The STEP import tolerance.
    pub import_tolerance: Length,
}

/// Meshes the solids of `model` into one `VolumeMesh`. Scaffold: `Error::NotImplemented`.
pub fn mesh_solids(model: &StepModel, spec: &Spec) -> Result<VolumeMesh, Error> {
    let _ = (model, spec);
    Err(Error::NotImplemented {
        what: "rumi_mesh_inhouse::mesh_solids",
    })
}

/// Meshes the STEP file `step` into a new run under `runs_root`. Scaffold: reads `step` (a missing or
/// unreadable file is `Error::Failed` with `what` `"io"`, naming the path), then returns
/// `Error::NotImplemented`.
pub fn mesh_step(step: &Path, spec: &Spec, runs_root: &Path) -> Result<(Run, VolumeMesh), Error> {
    let _ = (spec, runs_root);
    std::fs::read(step).map_err(|e| Error::Failed {
        what: "io",
        detail: format!("{}: {e}", step.display()),
    })?;
    Err(Error::NotImplemented {
        what: "rumi_mesh_inhouse::mesh_step",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_step_is_io() {
        let spec = Spec {
            max_edge: rumi_core::Length::new(1.0),
            import_tolerance: rumi_core::Length::new(1.0e-3),
        };
        let path = std::path::Path::new("/nonexistent/rumi-inhouse/missing.step");
        let err = mesh_step(path, &spec, std::path::Path::new("/nonexistent/runs"))
            .map(|_| ())
            .unwrap_err();
        match err {
            rumi_core::Error::Failed { what: "io", detail } => {
                assert!(detail.contains("missing.step"), "{detail}")
            }
            other => panic!("expected io, got {other:?}"),
        }
    }
}
