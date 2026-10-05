//! Linear static thermo-elasticity: a thermal run's temperatures in, nodal displacements on tagged faces
//! out, as a provenance run whose upstream is the thermal run. Never depends on `rumi-thermal`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rumi_core::{BodyForce, Cte, Error, Length, Ratio, Stress, Temperature};
use rumi_jobs::Run;
pub use rumi_jobs::RunId;
pub use rumi_mesh::{Axis, FacePlane};
use serde_json::{Map, Value, json};

/// Solves `K u = f_th` for the thermal strain `alpha (T - t_ref)`, with `T` read from `thermal_run` under
/// `runs_root` and its mesh from the thermal run's upstream mesh run. Each `(plane, axis)` of `rollers` fixes
/// the `axis` component of u to zero on the faces in `plane`. Writes `nodal.json`, `fields.json` and
/// `result.vtk` (legacy VTK, point data `T_K` and `u_mm`) in a run under `runs_root` whose upstream is
/// `thermal_run`.
///
/// A face tag is in a plane when all its boundary triangle nodes are. The thermal run's upstream must be a
/// run holding `mesh.msh` (a Gmsh mesh run).
///
/// `body_force` is a uniform body force `[x, y, z]` in N/m³ (ρg for gravity). A non-zero one returns
/// [`Error::NotImplemented`] (plan #25, #33 wires it), before any run is read.
#[allow(clippy::too_many_arguments)]
pub fn run_static(
    thermal_run: &RunId,
    t_ref: Temperature,
    e: Stress,
    nu: Ratio,
    alpha: Cte,
    body_force: [BodyForce; 3],
    rollers: &[(FacePlane, Axis)],
    runs_root: &Path,
) -> Result<RunId, Error> {
    if body_force != [BodyForce::default(); 3] {
        return Err(Error::NotImplemented {
            what: "rumi_structural::run_static: a non-zero body force",
        });
    }
    let failed = |what, detail: String| Error::Failed { what, detail };
    let json_err = |e: serde_json::Error| failed("json", e.to_string());

    // The mesh, through the thermal run's upstream.
    let thermal = Run::open(runs_root, thermal_run)?;
    let [mesh_run] = thermal.manifest.upstream.as_slice() else {
        let detail = format!(
            "want one upstream mesh run, got {:?}",
            thermal.manifest.upstream
        );
        return Err(failed("thermal run", detail));
    };
    let msh = std::fs::read_to_string(runs_root.join(mesh_run.as_str()).join("mesh.msh"))?;
    let mesh = rumi_mesh::read_msh(&msh).map_err(|e| failed("mesh run", e.to_string()))?;

    // Nodal temperatures, by node id.
    let nodal_t: Value = serde_json::from_slice(&std::fs::read(thermal.dir.join("nodal.json"))?)
        .map_err(json_err)?;
    let mut temperature = vec![None; mesh.nodes.len()];
    for n in nodal_t.as_array().into_iter().flatten() {
        let (Some(id), Some(t)) = (n["id"].as_u64(), n["T_K"].as_f64()) else {
            return Err(failed("thermal nodal.json", format!("bad entry {n}")));
        };
        if let Some(slot) = temperature.get_mut(id as usize) {
            *slot = Some(Temperature::new(t));
        }
    }
    let temperature: Vec<Temperature> = temperature
        .into_iter()
        .enumerate()
        .map(|(n, t)| t.ok_or_else(|| failed("thermal nodal.json", format!("no T_K for node {n}"))))
        .collect::<Result<_, _>>()?;

    // Each boundary tag's distinct nodes; rollers fix one component on the tags in their plane.
    let tag_nodes: BTreeMap<&str, BTreeSet<usize>> = mesh
        .boundary
        .iter()
        .map(|(tag, tris)| (tag.as_str(), tris.iter().flatten().copied().collect()))
        .collect();
    let mut fixed = Vec::new();
    for (plane, axis) in rollers {
        let before = fixed.len();
        for nodes in tag_nodes.values() {
            if nodes.iter().all(|&n| plane.contains(&mesh.nodes[n])) {
                fixed.extend(nodes.iter().map(|&n| (n, *axis, Length::new(0.0))));
            }
        }
        if fixed.len() == before {
            return Err(failed(
                "face selection",
                format!("no face lies in {plane:?}"),
            ));
        }
    }

    let no_body_force = vec![[BodyForce::default(); 3]; mesh.nodes.len()];
    let u = rumi_fem::solve_elastic(
        &mesh,
        e,
        nu,
        alpha,
        &temperature,
        t_ref,
        &no_body_force,
        &fixed,
    )
    .map_err(|e| failed("elastic solve", e.to_string()))?;

    let xyz = |n: usize| {
        let p = mesh.nodes[n];
        [p.x.value(), p.y.value(), p.z.value()]
    };
    let u_mm = |n: usize| u[n].map(|c| c.value());
    let nodal: Vec<Value> = (0..mesh.nodes.len())
        .map(|n| json!({"id": n, "xyz_mm": xyz(n), "u_mm": u_mm(n)}))
        .collect();
    let fields: Map<String, Value> = tag_nodes
        .iter()
        .map(|(tag, nodes)| {
            let field = json!({
                "nodes": nodes,
                "xyz_mm": nodes.iter().map(|&n| xyz(n)).collect::<Vec<_>>(),
                "u_mm": nodes.iter().map(|&n| u_mm(n)).collect::<Vec<_>>(),
            });
            (tag.to_string(), field)
        })
        .collect();

    let rollers_json: Vec<Value> = rollers
        .iter()
        .map(|(p, a)| json!({"plane_axis": format!("{:?}", p.axis), "at_mm": p.at.value(), "fixes": format!("{a:?}")}))
        .collect();
    let rollers_bytes = serde_json::to_vec(&rollers_json).map_err(json_err)?;
    let material = format!(
        "e={} nu={} alpha={} t_ref={}",
        e.value(),
        nu.value(),
        alpha.value(),
        t_ref.value()
    );
    let run = Run::create(
        runs_root,
        "rumi-structural",
        env!("CARGO_PKG_VERSION"),
        &[
            ("rollers", &rollers_bytes),
            ("material", material.as_bytes()),
        ],
        std::slice::from_ref(thermal_run),
    )?;
    for (name, value) in [
        ("nodal.json", Value::from(nodal)),
        ("fields.json", Value::from(fields)),
    ] {
        let text = serde_json::to_vec_pretty(&value).map_err(json_err)?;
        std::fs::write(run.dir.join(name), text)?;
    }
    let vtk = rumi_mesh::write_vtk(&mesh, Some(&temperature), Some(&u));
    std::fs::write(run.dir.join("result.vtk"), vtk)?;
    Ok(run.id)
}
