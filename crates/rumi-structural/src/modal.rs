//! A modal run (ADR-0066, roadmap row `modal`): a mesh run in; the lowest natural frequencies and mode
//! shapes, and on request the RMS response to a base shake, out, as a provenance run whose upstream is the
//! mesh run. In this crate because the supports (rollers, mounts) are this crate's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rumi_core::tolerance::{MODAL_MAX_MODES, MODAL_RESIDUAL};
use rumi_core::{Density, Error, Length, Ratio};
use rumi_fem::{BaseShake, Modes, ShakeResponse, Spectrum};
use rumi_jobs::{Run, RunId};
use rumi_mesh::{Axis, FacePlane, ModalFields, ShakeFields, VolumeMesh};
use rumi_validate::SolveFor;
use serde_json::{Value, json};

use crate::{ElasticMaterial, Mount, failed, mount, owned_constraints, refuse_folded, tag_nodes};

/// The inputs of [`run_modal`]: a material and a density per region (keyed as
/// [`crate::StaticInput::materials`]), the supports as a static run takes them, how many modes, and an
/// optional base shake.
#[derive(Debug, Clone, Copy)]
pub struct ModalInput<'a> {
    /// Region name to its isotropic material (`alpha` is not used).
    pub materials: &'a BTreeMap<String, ElasticMaterial>,
    /// Region name to its density.
    pub density: &'a BTreeMap<String, Density>,
    /// Rollers, as [`crate::run_static`] takes them: each holds one component on the faces in a plane.
    pub rollers: &'a [(FacePlane, Axis)],
    /// Mounts (ADR-0019). Only which components they hold matters: every given value must be zero.
    pub mounts: &'a [Mount],
    /// How many modes, the lowest first.
    pub modes: usize,
    /// The supports' motion, if any: the run then also writes the RMS response.
    pub base_shake: Option<&'a BaseShake>,
}

/// [`run_modal_on_mesh`] after it opens `mesh_run`'s mesh with `rumi_mesh_gmsh::open_mesh`, whose refusal is
/// `Error::Failed` (`mesh run`).
pub fn run_modal(mesh_run: &RunId, input: &ModalInput, runs_root: &Path) -> Result<RunId, Error> {
    let mesh = rumi_mesh_gmsh::open_mesh(&runs_root.join(mesh_run.as_str()))
        .map_err(|e| failed("mesh run", e.to_string()))?;
    run_modal_on_mesh(&mesh, mesh_run, input, runs_root)
}

/// The weights of a face's area mean: per node, a third of each triangle's area at its corners on a Tet4
/// mesh, and at its mid-edge nodes on a Tet10 mesh (the rule exact for the quadratic field on a straight
/// Tri6, whose corners then weigh nothing). Areas are the corners' flat triangles, in mm². Ascending by
/// node.
/// Every node a boundary tag holds, mid-edge nodes included, ascending: the nodes `fields.json` and the
/// export read a nodal RMS at.
fn tagged_nodes(mesh: &VolumeMesh) -> Vec<usize> {
    let nodes: std::collections::BTreeSet<usize> = mesh
        .boundary
        .keys()
        .flat_map(|tag| mesh.face_nodes(tag, true))
        .collect();
    nodes.into_iter().collect()
}

fn face_mean_weights(mesh: &VolumeMesh, tag: &str) -> BTreeMap<usize, f64> {
    let mut weights = BTreeMap::new();
    let tris = mesh.boundary.get(tag).map_or(&[][..], Vec::as_slice);
    let mids = mesh
        .boundary_mids
        .get(tag)
        .filter(|m| m.len() == tris.len());
    for (t, tri) in tris.iter().enumerate() {
        let p = tri.map(|n| {
            let q = mesh.nodes[n];
            [q.x.value(), q.y.value(), q.z.value()]
        });
        let (a, b) = (
            [0, 1, 2].map(|c| p[1][c] - p[0][c]),
            [0, 1, 2].map(|c| p[2][c] - p[0][c]),
        );
        let cross = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let area = 0.5 * cross.iter().map(|v| v * v).sum::<f64>().sqrt();
        let at = mids.map_or(*tri, |m| m[t]);
        for n in at {
            *weights.entry(n).or_insert(0.0) += area / 3.0;
        }
    }
    weights
}

/// The modes' shapes at a node, one entry per mode, as [`ShakeResponse::rms`] takes them.
fn shapes_at(modes: &Modes, node: usize) -> Vec<[Ratio; 3]> {
    modes.shape.iter().map(|s| s[node]).collect()
}

/// The run input of the supports, as a static run writes them (`rollers`, `mounts`).
fn supports_bytes(
    rollers: &[(FacePlane, Axis)],
    mounts: &[Mount],
) -> Result<(Vec<u8>, Vec<u8>), Error> {
    let json_err = |e: serde_json::Error| failed("json", e.to_string());
    let rollers_json: Vec<Value> = rollers
        .iter()
        .map(|(p, a)| json!({"plane_axis": format!("{:?}", p.axis), "at_mm": p.at.value(), "fixes": format!("{a:?}")}))
        .collect();
    Ok((
        serde_json::to_vec(&rollers_json).map_err(json_err)?,
        serde_json::to_vec(&mount::inputs_json(mounts)).map_err(json_err)?,
    ))
}

/// The run input of a base shake.
fn shake_json(shake: &BaseShake) -> Value {
    let spectrum = match &shake.spectrum {
        Spectrum::Flat { from, to, level } => json!({
            "flat": {"from_Hz": from.value(), "to_Hz": to.value(), "level_m2_s4_Hz": level.value()}
        }),
        Spectrum::Table(table) => json!({
            "table": table.iter().map(|(f, s)| [f.value(), s.value()]).collect::<Vec<_>>()
        }),
    };
    json!({
        "direction": shake.direction.map(Ratio::value),
        "damping_ratio": shake.damping.value(),
        "spectrum": spectrum,
    })
}

/// A modal run on `mesh`, the mesh of `mesh_run` (the caller's contract; it is not compared): the lowest
/// `input.modes` natural frequencies and shapes of the body with `input.materials` and `input.density` per
/// region, the components the rollers and mounts hold removed from the stiffness and the mass
/// (`rumi_fem::solve_modes`, ADR-0066), and with `input.base_shake` the RMS displacement relative to the
/// base of every face node and of every face's area mean (`rumi_fem::base_shake`). A run of tool
/// `rumi-modal` under `runs_root` whose upstream is `mesh_run`; it writes
///
/// - `modes.json`: `total_mass_kg`, `rigid_modes`, `iterations`, `modes` (per mode `frequency_Hz`,
///   `participation` and `effective_mass_kg` along `[x, y, z]`, and `effective_mass_fraction`, the
///   cumulative effective mass over the total mass) and, with a shake, `base_shake` (`direction`,
///   `damping_ratio`, `band_Hz`, `input_rms_m_s2`);
/// - `fields.json`: per boundary tag `nodes` (mid-edge nodes included), `xyz_mm`, `mode_shapes` (per mode,
///   per node) and, with a shake, `u_rms_mm` and `u_mean_rms_mm`;
/// - `export.json`: ADR-0018's version 1 with ADR-0066's keys (`rumi_mesh::write_export_modal`).
///
/// Refused before the run starts: a region with no material or no density, or a key naming no region
/// (`material`); a density that is not positive and finite (`material`); no mode (`modes`); a mount with
/// a non-zero value, or the cases [`crate::run_static`] refuses for a support (`mount`, `face
/// selection`); a shake [`BaseShake::check`] refuses (`base shake`); a Tet10 mesh with an element that a curved
/// edge folds where the stiffness or the mass matrix reads it (`invalid mesh`, ADR-0099). Refused with no run left: a solve
/// that fails or more modes than free components (`modal solve`), and a shake of a body with a
/// rigid-body mode (`base shake`). Run inputs `material`, `density`, `rollers`, `mounts`, `modes` and,
/// when given, `base_shake`; a repeated request reuses the run.
pub fn run_modal_on_mesh(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    input: &ModalInput,
    runs_root: &Path,
) -> Result<RunId, Error> {
    run_modal_at_most(mesh, mesh_run, input, None, runs_root)
}

/// [`run_modal_on_mesh`] with the caller's largest `input.modes`: `max_modes`, or `MODAL_MAX_MODES` when `None`. Given, it is a run input,
/// `max_modes`. The time and the memory of a solve grow with the modes; a model has at most as many as free components.
pub fn run_modal_at_most(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    input: &ModalInput,
    max_modes: Option<u32>,
    runs_root: &Path,
) -> Result<RunId, Error> {
    run_modal_to(mesh, mesh_run, input, max_modes, None, runs_root)
}

/// [`run_modal_at_most`] with modes as accurate as `mode_residual` asks ([`rumi_fem::solve_modes_to`]), or `MODAL_RESIDUAL` when `None`. Given,
/// it is a run input, `mode_residual`. One that is not above 0 and below 1 is refused before the run starts (`modes`).
pub fn run_modal_to(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    input: &ModalInput,
    max_modes: Option<u32>,
    mode_residual: Option<Ratio>,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let &ModalInput {
        materials,
        density,
        rollers,
        mounts,
        modes: count,
        base_shake,
    } = input;
    let json_err = |e: serde_json::Error| failed("json", e.to_string());

    let tet_material = rumi_mesh::per_region(mesh, materials, "elastic material")?;
    let tet_density = rumi_mesh::per_region(mesh, density, "density")?;
    if let Some((region, rho)) = density
        .iter()
        .find(|(_, rho)| !(rho.value().is_finite() && rho.value() > 0.0))
    {
        return Err(failed(
            "material",
            format!(
                "region {region}: the density {} kg/m³ is not positive and finite",
                rho.value()
            ),
        ));
    }
    if count == 0 {
        return Err(failed(
            "modes",
            "no mode asked: modes must be at least 1".into(),
        ));
    }
    if let Some(most) = max_modes.filter(|most| count > *most as usize) {
        return Err(failed(
            "modes",
            format!("{count} modes asked: at most {most}, the max_modes given"),
        ));
    }
    if max_modes.is_none() && count > MODAL_MAX_MODES {
        return Err(failed(
            "modes",
            format!(
                "{count} modes asked: a modal run computes at most {MODAL_MAX_MODES} \
                 (rumi_core::tolerance::MODAL_MAX_MODES)"
            ),
        ));
    }
    if let Some(r) = mode_residual.filter(|r| !(r.value() > 0.0 && r.value() < 1.0)) {
        let r = r.value();
        return Err(failed(
            "modes",
            format!("mode_residual: {r:e} must be a number above 0 and below 1"),
        ));
    }
    if let Some(shake) = base_shake {
        shake
            .check()
            .map_err(|e| failed("base shake", e.to_string()))?;
    }
    let owned = owned_constraints(mesh, rollers, mounts)?;
    if let Some(((node, axis, u), _)) = owned.iter().find(|((_, _, u), _)| u.value() != 0.0) {
        return Err(failed(
            "mount",
            format!(
                "a mount moves node {node} by {} mm along {axis:?}: a modal run holds components, it \
                 does not move them (give 0, or leave the component free)",
                u.value()
            ),
        ));
    }
    let held: Vec<(usize, Axis)> = owned.iter().map(|((n, a, _), _)| (*n, *a)).collect();

    let (rollers_bytes, mounts_bytes) = supports_bytes(rollers, mounts)?;
    let material: String = materials
        .iter()
        .map(|(region, m)| format!("{region}: e={} nu={}\n", m.e.value(), m.nu.value()))
        .collect();
    let density_json: BTreeMap<&str, f64> = density
        .iter()
        .map(|(region, rho)| (region.as_str(), rho.value()))
        .collect();
    let density_bytes = serde_json::to_vec(&density_json).map_err(json_err)?;
    let modes_bytes = serde_json::to_vec(&count).map_err(json_err)?;
    let shake_bytes = base_shake
        .map(|s| serde_json::to_vec(&shake_json(s)))
        .transpose()
        .map_err(json_err)?;
    let mut inputs: Vec<(&str, &[u8])> = vec![
        ("material", material.as_bytes()),
        ("density", &density_bytes),
        ("rollers", &rollers_bytes),
        ("mounts", &mounts_bytes),
        ("modes", &modes_bytes),
    ];
    inputs.extend(shake_bytes.as_deref().map(|b| ("base_shake", b)));
    let most_bytes = max_modes.map(|most| most.to_string());
    inputs.extend(most_bytes.as_deref().map(|b| ("max_modes", b.as_bytes())));
    let residual_bytes = mode_residual
        .map(|r| serde_json::to_vec(&r.value()))
        .transpose()
        .map_err(json_err)?;
    inputs.extend(residual_bytes.as_deref().map(|b| ("mode_residual", b)));
    refuse_folded(
        mesh,
        SolveFor::Frequency,
        "No frequencies can be solved on this mesh: use linear elements, a smaller size or, for a Gmsh mesh, the \
         in-house mesher. If an older rumi made the mesh with Gmsh, start again from the mesh step: such a mesh is \
         now repaired",
    )?;
    let run = Run::start(
        runs_root,
        "rumi-modal",
        env!("CARGO_PKG_VERSION"),
        &inputs,
        std::slice::from_ref(mesh_run),
    )
    .map_err(|e| match e {
        rumi_jobs::StartError::Io(e) => Error::from(e),
        rumi_jobs::StartError::Stale(s) => failed("stale run", s.to_string()),
    })?;
    if run.hit {
        return Ok(run.id);
    }
    // A failed build removes its temporary directory, so no partial run is visible.
    let built = (|| {
        let most = max_modes.map_or(MODAL_MAX_MODES, |most| most as usize);
        let residual = mode_residual.unwrap_or(MODAL_RESIDUAL.ratio());
        let (material, density) = (&tet_material, &tet_density);
        let modes = rumi_fem::solve_modes_to(mesh, material, density, &held, count, most, residual)
            .map_err(|e| failed("modal solve", e.to_string()))?;
        let finite = modes.frequency.iter().all(|f| f.value().is_finite())
            && modes
                .shape
                .iter()
                .flatten()
                .flatten()
                .all(|c| c.value().is_finite());
        if !finite {
            return Err(failed(
                "modal solve",
                "a frequency or a shape is not finite".into(),
            ));
        }
        let response: Option<ShakeResponse> = base_shake
            .map(|s| rumi_fem::base_shake(&modes, s))
            .transpose()
            .map_err(|e| failed("base shake", e.to_string()))?;
        let rms = |shape: &[[Ratio; 3]]| -> Result<[Length; 3], Error> {
            let r = response.as_ref().expect("called with a response");
            r.rms(shape)
                .map_err(|e| failed("base shake", e.to_string()))
        };
        // The RMS at every tagged node, the only ones fields.json and the export read (indexed like
        // `mesh.nodes`, which the export takes; a node no tag holds keeps 0 and is never written), and
        // each face's mean.
        let mut u_rms: Vec<[Length; 3]> = Vec::new();
        if response.is_some() {
            u_rms = vec![[Length::new(0.0); 3]; mesh.nodes.len()];
            for n in tagged_nodes(mesh) {
                u_rms[n] = rms(&shapes_at(&modes, n))?;
            }
        }
        let mut u_mean_rms: BTreeMap<String, [Length; 3]> = BTreeMap::new();
        if response.is_some() {
            for tag in mesh.boundary.keys() {
                let weights = face_mean_weights(mesh, tag);
                let total: f64 = weights.values().sum();
                let mean: Vec<[Ratio; 3]> = (0..count)
                    .map(|i| {
                        std::array::from_fn(|c| {
                            let sum: f64 = weights
                                .iter()
                                .map(|(&n, w)| w * modes.shape[i][n][c].value())
                                .sum();
                            Ratio::new(sum / total)
                        })
                    })
                    .collect();
                u_mean_rms.insert(tag.clone(), rms(&mean)?);
            }
        }

        let total_mass = modes.total_mass.value();
        let mut cumulative = [0.0; 3];
        let modes_list: Vec<Value> = (0..count)
            .map(|i| {
                let m = modes.effective_mass[i].map(|m| m.value());
                for c in 0..3 {
                    cumulative[c] += m[c];
                }
                json!({
                    "frequency_Hz": modes.frequency[i].value(),
                    "participation": modes.participation[i].map(Ratio::value),
                    "effective_mass_kg": m,
                    "effective_mass_fraction": cumulative.map(|s| s / total_mass),
                })
            })
            .collect();
        let shake_record = response.as_ref().map(|r| {
            json!({
                "direction": r.direction().map(Ratio::value),
                "damping_ratio": base_shake.map(|s| s.damping.value()),
                "band_Hz": r.band().map(|f| f.value()),
                "input_rms_m_s2": r.input_rms().value(),
            })
        });
        let mut modes_json = json!({
            "total_mass_kg": total_mass,
            "rigid_modes": modes.rigid,
            "iterations": modes.iterations,
            "modes": modes_list,
        });
        if let Some(record) = shake_record {
            modes_json["base_shake"] = record;
        }

        let xyz = |n: usize| {
            let p = mesh.nodes[n];
            [p.x.value(), p.y.value(), p.z.value()]
        };
        let fields: serde_json::Map<String, Value> = tag_nodes(mesh)
            .iter()
            .map(|(tag, nodes): (&&str, &BTreeSet<usize>)| {
                let mut field = json!({
                    "nodes": nodes,
                    "xyz_mm": nodes.iter().map(|&n| xyz(n)).collect::<Vec<_>>(),
                    "mode_shapes": modes.shape.iter().map(|s| {
                        nodes.iter().map(|&n| s[n].map(Ratio::value)).collect::<Vec<_>>()
                    }).collect::<Vec<_>>(),
                });
                if response.is_some() {
                    field["u_rms_mm"] = json!(
                        nodes
                            .iter()
                            .map(|&n| u_rms[n].map(Length::value))
                            .collect::<Vec<_>>()
                    );
                    field["u_mean_rms_mm"] = json!(u_mean_rms[*tag].map(Length::value));
                }
                (tag.to_string(), field)
            })
            .collect();

        let files = [
            ("modes.json", Some(modes_json)),
            ("fields.json", Some(Value::from(fields))),
            (mount::MOUNTS, mount::near_json(mesh, mounts)),
        ];
        for (name, value) in files.into_iter().filter_map(|(n, v)| Some((n, v?))) {
            let text = serde_json::to_vec_pretty(&value).map_err(json_err)?;
            std::fs::write(run.dir.join(name), text)?;
        }
        let shake_fields = match (&response, base_shake) {
            (Some(r), Some(s)) => Some(ShakeFields {
                direction: r.direction(),
                damping: s.damping,
                band: r.band(),
                input_rms: r.input_rms(),
                u_rms: &u_rms,
                u_mean_rms: &u_mean_rms,
            }),
            _ => None,
        };
        let text = rumi_mesh::write_export_modal(
            mesh,
            run.id.as_str(),
            &[mesh_run.as_str()],
            &ModalFields {
                frequency: &modes.frequency,
                participation: &modes.participation,
                effective_mass: &modes.effective_mass,
                shapes: &modes.shape,
                shake: shake_fields,
            },
        );
        std::fs::write(run.dir.join("export.json"), text)?;
        Ok(())
    })();
    if let Err(e) = built {
        let _ = std::fs::remove_dir_all(&run.dir);
        return Err(e);
    }
    Ok(run.finish()?.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Point3;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// Given two tets sharing a face, with one boundary tag on three of the five nodes and one on a
    /// triangle that adds a fourth; when the tagged nodes are listed; then they are those four, ascending,
    /// and the node no tag holds is not among them (review of row `modal`: the RMS is computed only where
    /// a file reads it).
    /// oracle: spec ADR-0066 (output per tagged face)
    #[test]
    fn tagged_nodes_are_the_union_of_the_tags_nodes() {
        let mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
                p(1.0, 1.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3], [1, 2, 3, 4]],
            regions: vec!["block".into(), "block".into()],
            boundary: BTreeMap::from([
                ("a".to_string(), vec![[0, 2, 1]]),
                ("b".to_string(), vec![[1, 2, 4]]),
            ]),
            ..Default::default()
        };
        assert_eq!(tagged_nodes(&mesh), vec![0, 1, 2, 4]);
    }

    /// oracle: closed-form the area mean of a field over a face: a linear field's is its value at the
    /// centroid (the corner rule, a third of each triangle's area at its corners, is exact for it), and a
    /// quadratic field's over a straight Tri6 is the mean of its values at the mid-edge nodes (the
    /// mid-edge rule, exact to degree 2). Two triangles of a 3 × 2 rectangle in z = 0, area 3 each, so
    /// every weight and mean is exact in binary.
    #[test]
    fn a_face_mean_is_exact_for_the_element_s_field() {
        let mut mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(3.0, 0.0, 0.0),
                p(3.0, 2.0, 0.0),
                p(0.0, 2.0, 0.0),
            ],
            boundary: BTreeMap::from([("f".to_string(), vec![[0, 1, 2], [0, 2, 3]])]),
            ..Default::default()
        };
        let mean = |mesh: &VolumeMesh, field: &dyn Fn(&Point3) -> f64| {
            let w = face_mean_weights(mesh, "f");
            let total: f64 = w.values().sum();
            assert_eq!(total, 6.0, "the weights sum to the area");
            w.iter()
                .map(|(&n, w)| w * field(&mesh.nodes[n]))
                .sum::<f64>()
                / total
        };
        // Linear: 2 + 3x − y, mean over the rectangle 2 + 4.5 − 1 = 5.5.
        let linear = |q: &Point3| 2.0 + 3.0 * q.x.value() - q.y.value();
        assert_eq!(mean(&mesh, &linear), 5.5);
        // Tet10: mid-edge nodes 4 (0-1), 5 (1-2), 6 (2-0), 7 (2-3), 8 (3-0).
        for q in [
            p(1.5, 0.0, 0.0),
            p(3.0, 1.0, 0.0),
            p(1.5, 1.0, 0.0),
            p(1.5, 2.0, 0.0),
            p(0.0, 1.0, 0.0),
        ] {
            mesh.nodes.push(q);
        }
        mesh.boundary_mids = BTreeMap::from([("f".to_string(), vec![[4, 5, 6], [6, 7, 8]])]);
        // Quadratic: x² + x y, mean over the rectangle 3 + 1.5 = 4.5; the corners weigh nothing.
        let quadratic = |q: &Point3| q.x.value().powi(2) + q.x.value() * q.y.value();
        assert_eq!(mean(&mesh, &quadratic), 4.5);
        assert!(!face_mean_weights(&mesh, "f").contains_key(&0));
    }
}
