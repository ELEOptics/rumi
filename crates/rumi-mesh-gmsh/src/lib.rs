//! STEP to a Tet4 `VolumeMesh` through a Gmsh subprocess (ADR-0005; protocol
//! `agent_docs/oracles/gmsh.md`). Gmsh is GPL: it runs only as a separate process exchanging files.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

use rumi_core::Length;
use rumi_jobs::Run;
use rumi_mesh::VolumeMesh;

/// The Gmsh version rumi is pinned to (`tools/oracle-gmsh/requirements.txt`).
pub const GMSH_VERSION: &str = "4.15.2";

/// Where to get the pinned Gmsh; every "Gmsh unusable" error names it.
const REQUIREMENTS: &str = "tools/oracle-gmsh/requirements.txt";

/// Why meshing failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// `gmsh` is missing, broken or not [`GMSH_VERSION`].
    GmshUnavailable {
        /// What went wrong when asking `gmsh --version`.
        detail: String,
    },
    /// `gmsh` ran and failed.
    GmshFailed {
        /// Its exit status.
        status: std::process::ExitStatus,
        /// Its stderr, which carries Gmsh's error lines.
        stderr: String,
    },
    /// Reading the STEP file or writing the run directory.
    Io(std::io::Error),
    /// The MSH Gmsh wrote could not be read.
    Mesh(rumi_mesh::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::GmshUnavailable { detail } => write!(
                f,
                "gmsh {GMSH_VERSION} is not usable ({detail}); install it from {REQUIREMENTS} \
                 and put the venv's bin on PATH (tools/oracle-gmsh/README.md)"
            ),
            Error::GmshFailed { status, stderr } => write!(f, "gmsh failed ({status}): {stderr}"),
            Error::Io(e) => write!(f, "gmsh run directory: {e}"),
            Error::Mesh(e) => write!(f, "gmsh output: {e}"),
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
/// `runs_root` (tool `gmsh`, version [`GMSH_VERSION`]) that keeps `input.step`, `mesh.geo` and `mesh.msh`.
/// Face tags are `gmsh:<surface id>`. `gmsh` must be on `PATH`.
pub fn mesh_step(
    step: &Path,
    mesh_size: Length,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    mesh_step_with(OsStr::new("gmsh"), step, mesh_size, runs_root)
}

fn mesh_step_with(
    gmsh: &OsStr,
    step: &Path,
    mesh_size: Length,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    check_version(gmsh)?;
    let step_bytes = std::fs::read(step)?;
    // Relative names: the run directory is Gmsh's working directory, and the .geo hashes the same anywhere.
    let geo = format!(
        "Merge \"input.step\";\nMesh.MeshSizeMax = {};\nMesh.MshFileVersion = 4.1;\nMesh.SaveAll = 1;\n",
        mesh_size.value()
    );
    let run = Run::create(
        runs_root,
        "gmsh",
        GMSH_VERSION,
        &[("input.step", &step_bytes), ("mesh.geo", geo.as_bytes())],
        &[],
    )?;
    std::fs::write(run.dir.join("input.step"), &step_bytes)?;
    std::fs::write(run.dir.join("mesh.geo"), &geo)?;
    let out = Command::new(gmsh)
        .args(["mesh.geo", "-3", "-o", "mesh.msh"])
        .current_dir(&run.dir)
        .output()?;
    if !out.status.success() {
        return Err(Error::GmshFailed {
            status: out.status,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }
    let msh = std::fs::read_to_string(run.dir.join("mesh.msh"))?;
    let mesh = rumi_mesh::read_msh(&msh).map_err(Error::Mesh)?;
    Ok((run, mesh))
}

/// Errors unless `gmsh --version` runs and prints [`GMSH_VERSION`].
fn check_version(gmsh: &OsStr) -> Result<(), Error> {
    let unavailable = |detail: String| Error::GmshUnavailable { detail };
    let out = Command::new(gmsh)
        .arg("--version")
        .output()
        .map_err(|e| unavailable(format!("{}: {e}", gmsh.to_string_lossy())))?;
    if !out.status.success() {
        // The pip launcher run without its venv on PATH lands here (knowledge/11-quirks.md).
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
    use std::path::PathBuf;

    #[test]
    fn bar_step_gives_six_tags_and_its_bbox() {
        let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
        let root = std::env::temp_dir().join(format!("rumi-mesh-gmsh-{}", std::process::id()));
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
    fn missing_gmsh_names_the_requirements_file() {
        let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
        let root =
            std::env::temp_dir().join(format!("rumi-mesh-gmsh-missing-{}", std::process::id()));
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
}
