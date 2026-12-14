//! Transient conduction as a run: implicit Euler at a fixed step, each output time stored as a steady-form
//! result (spec E5-06).

use std::collections::BTreeMap;
use std::path::Path;

use rumi_core::tolerance::TRANSIENT_STEP_REL;
use rumi_core::{Conductivity, Density, Error, HeatGeneration, SpecificHeat, Temperature, Time};
use rumi_fem::{TransientInput, solve_transient};
use rumi_jobs::{Run, RunId};
use rumi_mesh::{ExportDetail, VolumeMesh, write_export_series};
use serde_json::json;

use crate::{
    Convection, FacePlane, MeshSpec, convection_input, convective_faces, fixed_input,
    fixed_selection, region_input, tag_nodes, write_field,
};

/// The longest time key a run directory takes (spec E5-06 item 3).
const KEY_MAX_BYTES: usize = 64;

/// The most steps a run takes to its last output time: the range `TRANSIENT_STEP_REL` is justified for
/// (spec E5-06 item 3). A count, not a tolerance.
const STEP_CAP: f64 = 1e8;

/// What a transient run takes: the steady run's fixed planes, films, conductivity and source; the uniform
/// initial temperature, the step and the output times; the density and specific heat of each region.
#[derive(Debug, Clone, Copy)]
pub struct TransientRunInput<'a> {
    /// Every boundary face in each plane is held at its temperature from the first step on.
    pub fixed: &'a [(FacePlane, Temperature)],
    /// Films, as in the steady run.
    pub convection: &'a [Convection],
    /// Conductivity by region.
    pub k: &'a BTreeMap<String, Conductivity>,
    /// The uniform heat source.
    pub q: HeatGeneration,
    /// The initial temperature of every node.
    pub t0: Temperature,
    /// The step.
    pub dt: Time,
    /// The output times, strictly ascending, each a multiple of `dt`, no two on one step, the last at most 1e8 steps
    /// of `dt`.
    pub times: &'a [Time],
    /// Density by region.
    pub rho: &'a BTreeMap<String, Density>,
    /// Specific heat by region.
    pub cp: &'a BTreeMap<String, SpecificHeat>,
}

fn failed(detail: String) -> Error {
    Error::Failed {
        what: "transient",
        detail,
    }
}

/// A time's key: Rust's `{}` text of the `f64` (spec E5-06 item 5).
fn key_of(t: Time) -> String {
    format!("{}", t.value())
}

impl TransientRunInput<'_> {
    /// Checks everything that needs no mesh (spec E5-06 items 3 and 4): `dt`, `t0`, each density and specific
    /// heat finite and positive; `times` non-empty, finite, strictly ascending, each positive, each a multiple
    /// of `dt` within `TRANSIENT_STEP_REL`, no two on one step, the last at most 1e8 steps of `dt`, each with
    /// a key of at most 64 bytes; `rho` and `cp` naming the regions `k` names. The run makes this check itself;
    /// a caller makes it first to refuse a request before it meshes anything.
    ///
    /// # Errors
    ///
    /// `Error::Failed` (`transient`) naming the field and the nearest multiples of `dt` for an off-grid
    /// time, both times for two on one step, and the step count and the cap for a time over 1e8 steps;
    /// `Error::Failed` (`material`) for a missing or an extra region.
    pub fn check(&self) -> Result<(), Error> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let dt = self.dt.value();
        if !positive(dt) {
            return Err(failed(format!("dt_s = {dt} s is not positive and finite")));
        }
        let t0 = self.t0.value();
        if !positive(t0) {
            return Err(failed(format!("t0_k = {t0} K is not positive and finite")));
        }
        let densities = self.rho.iter().map(|(r, v)| (r, v.value()));
        for (what, unit, values) in [
            ("density", "kg/m^3", densities.collect::<Vec<_>>()),
            (
                "specific heat",
                "J/(kg K)",
                self.cp.iter().map(|(r, v)| (r, v.value())).collect(),
            ),
        ] {
            if let Some((region, v)) = values.iter().find(|(_, v)| !positive(*v)) {
                return Err(failed(format!(
                    "{what} of {region} = {v} {unit} is not positive and finite"
                )));
            }
        }
        let regions: [(&str, Vec<&String>); 2] = [
            ("density", self.rho.keys().collect()),
            ("specific heat", self.cp.keys().collect()),
        ];
        for (what, have) in regions {
            let missing: Vec<&str> = self
                .k
                .keys()
                .filter(|r| !have.contains(r))
                .map(String::as_str)
                .collect();
            let extra: Vec<&str> = have
                .iter()
                .filter(|r| !self.k.contains_key(**r))
                .map(|r| r.as_str())
                .collect();
            if !missing.is_empty() || !extra.is_empty() {
                let mut problems = Vec::new();
                if !missing.is_empty() {
                    problems.push(format!("regions with no {what}: {}", missing.join(", ")));
                }
                if !extra.is_empty() {
                    problems.push(format!(
                        "{what} for regions with no conductivity: {}",
                        extra.join(", ")
                    ));
                }
                return Err(Error::Failed {
                    what: "material",
                    detail: problems.join("; "),
                });
            }
        }
        if self.times.is_empty() {
            return Err(failed("output_times_s is empty".into()));
        }
        let mut last = 0.0_f64;
        let mut last_step = 0.0_f64;
        for (i, t) in self.times.iter().enumerate() {
            let t = t.value();
            if !positive(t) {
                return Err(failed(format!(
                    "output_times_s[{i}] = {t} s is not positive and finite"
                )));
            }
            if t <= last {
                return Err(failed(format!(
                    "output_times_s[{i}] = {t} s is not after the one before ({last} s): want strictly ascending"
                )));
            }
            let last_t = last;
            last = t;
            let ratio = t / dt;
            let steps = ratio.round();
            if !ratio.is_finite()
                || (ratio - steps).abs() > TRANSIENT_STEP_REL.ratio().value() * steps
            {
                let low = ratio.floor().max(1.0) * dt;
                let high = ratio.ceil().max(1.0) * dt;
                let nearest = if low == high {
                    format!("{low} s")
                } else {
                    format!("{low} s, {high} s")
                };
                return Err(failed(format!(
                    "output_times_s[{i}] = {t} s is not a multiple of dt_s = {dt} s (nearest: {nearest})"
                )));
            }
            if steps == last_step {
                return Err(failed(format!(
                    "output_times_s[{i}] = {t} s and the one before ({last_t} s) fall on one step of dt_s = {dt} s"
                )));
            }
            last_step = steps;
            if steps > STEP_CAP {
                return Err(failed(format!(
                    "output_times_s[{i}] = {t} s needs {steps} steps of dt_s = {dt} s, over the cap of {STEP_CAP}"
                )));
            }
            let key = key_of(Time::new(t));
            if key.len() > KEY_MAX_BYTES {
                return Err(failed(format!(
                    "output_times_s[{i}] = {t} s has a key of {} bytes, over {KEY_MAX_BYTES}",
                    key.len()
                )));
            }
        }
        Ok(())
    }
}

/// Meshes `step` with Gmsh as `spec` says and runs [`run_transient_on_mesh`] on it.
///
/// # Errors
///
/// `Error::Failed` (`gmsh`) when meshing fails; otherwise as [`run_transient_on_mesh`].
pub fn run_transient_meshed(
    step: &Path,
    spec: &MeshSpec,
    input: &TransientRunInput<'_>,
    runs_root: &Path,
) -> Result<RunId, Error> {
    input.check()?;
    let (mesh_run, mesh) =
        rumi_mesh_gmsh::mesh_step_spec(step, spec, runs_root).map_err(|e| Error::Failed {
            what: "gmsh",
            detail: e.to_string(),
        })?;
    run_transient_on_mesh(&mesh, &mesh_run.id, input, runs_root)
}

/// Implicit Euler (`rumi_fem::solve_transient`) from the uniform `t0` at step `dt`, stored as one run under
/// `runs_root` whose tool is `rumi-thermal-transient` and whose upstream is `[mesh_run]` (spec E5-06 item 5):
/// `t/<key>/{nodal.json, fields.json, export.json, result.vtk}` per output time, each as the steady run
/// writes them, `times.json` (`times_s` and `keys`), and `export_series.json` (`rumi_mesh::write_export_series`,
/// spec E5-06 item 7). There is no `reactions.json` and no top-level field file. The run id hashes `dt` and
/// each time as the `f64`'s `{}` text, `t0`, density, specific heat and the steady run's inputs, so the same
/// request on the same mesh is a hit.
///
/// The face rules are the steady run's (`fixed` planes, films by tag name); the fixed faces hold their
/// temperature from the first step on. A mesh with hexes or wedges is `Error::NotImplemented`.
///
/// # Errors
///
/// [`TransientRunInput::check`]'s; a region of the mesh with no conductivity, density or specific heat, or
/// one of these for no region, is `Error::Failed` (`material`); the steady run's face errors; a failed
/// solve is `Error::Failed` (`conduction solve`).
pub fn run_transient_on_mesh(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    input: &TransientRunInput<'_>,
    runs_root: &Path,
) -> Result<RunId, Error> {
    input.check()?;
    let k_tet = rumi_mesh::per_region(mesh, input.k, "conductivity")?;
    let rho_tet = rumi_mesh::per_region(mesh, input.rho, "density")?;
    let cp_tet = rumi_mesh::per_region(mesh, input.cp, "specific heat")?;
    let (fixed_t, _) = fixed_selection(mesh, input.fixed, &[])?;
    let faces = convective_faces(mesh, input.convection, &fixed_t)?;
    let tag_nodes = tag_nodes(mesh);

    let keys: Vec<String> = input.times.iter().map(|&t| key_of(t)).collect();
    let json_error = |e: serde_json::Error| Error::Failed {
        what: "json",
        detail: e.to_string(),
    };
    let fixed_bytes = fixed_input(input.fixed)?;
    let k_bytes = region_input(input.k, Conductivity::value)?;
    let q_bytes = input.q.value().to_string();
    let convection_bytes = convection_input(input.convection)?;
    let t0_bytes = input.t0.value().to_string();
    let dt_bytes = key_of(input.dt);
    let times_bytes = serde_json::to_vec(&keys).map_err(json_error)?;
    let rho_bytes = region_input(input.rho, Density::value)?;
    let cp_bytes = region_input(input.cp, SpecificHeat::value)?;
    let mut inputs: Vec<(&str, &[u8])> = vec![
        ("fixed", &fixed_bytes),
        ("k", &k_bytes),
        ("q", q_bytes.as_bytes()),
        ("t0", t0_bytes.as_bytes()),
        ("dt", dt_bytes.as_bytes()),
        ("times", &times_bytes),
        ("density", &rho_bytes),
        ("specific_heat", &cp_bytes),
    ];
    if !input.convection.is_empty() {
        inputs.push(("convection", &convection_bytes));
    }
    let run = Run::start(
        runs_root,
        "rumi-thermal-transient",
        env!("CARGO_PKG_VERSION"),
        &inputs,
        std::slice::from_ref(mesh_run),
    )
    .map_err(|e| match e {
        rumi_jobs::StartError::Io(e) => Error::from(e),
        rumi_jobs::StartError::Stale(s) => Error::Failed {
            what: "stale run",
            detail: s.to_string(),
        },
    })?;
    if run.hit {
        return Ok(run.id);
    }
    // A failed build removes its temporary directory, so no partial run is visible.
    let built = (|| {
        let source = vec![input.q; mesh.nodes.len()];
        let dt = input.dt.value();
        let steps: Vec<usize> = input
            .times
            .iter()
            .map(|t| (t.value() / dt).round() as usize)
            .collect();
        let solve = TransientInput {
            k: &k_tet,
            rho: &rho_tet,
            cp: &cp_tet,
            source: &source,
            fixed: &fixed_t,
            convection: &faces,
            t0: input.t0,
            dt: input.dt,
        };
        let solved = solve_transient(mesh, &solve, &steps).map_err(|e| match e {
            rumi_fem::Error::NotImplemented { what } => Error::NotImplemented { what },
            e => Error::Failed {
                what: "conduction solve",
                detail: e.to_string(),
            },
        })?;
        for (key, field) in keys.iter().zip(&solved.temperature) {
            let dir = run.dir.join("t").join(key);
            std::fs::create_dir_all(&dir)?;
            write_field(
                &dir,
                mesh,
                &tag_nodes,
                field,
                (&run.id, mesh_run),
                ExportDetail::Faces,
            )?;
        }
        let times = json!({
            "times_s": input.times.iter().map(|t| t.value()).collect::<Vec<_>>(),
            "keys": keys,
        });
        let text = serde_json::to_vec_pretty(&times).map_err(json_error)?;
        std::fs::write(run.dir.join("times.json"), text)?;
        let fields: Vec<&[Temperature]> = solved.temperature.iter().map(Vec::as_slice).collect();
        let series = write_export_series(
            mesh,
            run.id.as_str(),
            &[mesh_run.as_str()],
            input.times,
            &fields,
        );
        std::fs::write(run.dir.join("export_series.json"), series)?;
        Ok(())
    })();
    if let Err(e) = built {
        let _ = std::fs::remove_dir_all(&run.dir);
        return Err(e);
    }
    Ok(run.finish()?.id)
}
