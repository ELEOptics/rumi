//! Linear static thermo-elasticity: a thermal run's temperatures in, nodal displacements on tagged faces
//! and per-tet stresses out (and, on request, `nodal_stress: true`, the per-region nodal stress in
//! `stress_nodal.json`), as a provenance run whose upstream is the thermal run. Never depends on
//! `rumi-thermal`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rumi_core::{BodyForce, Error, Force, Length, Point3, Stress, Temperature};
pub use rumi_fem::ElasticMaterial;
use rumi_jobs::Run;
pub use rumi_jobs::RunId;
pub use rumi_mesh::{Axis, ExportDetail, FacePlane};
use rumi_mesh::{SupportForce, SupportKind, VolumeMesh};
use serde_json::{Map, Value, json};

mod mount;

/// A mount (ADR-0019): global displacement components, in mm, given at mesh nodes. `u` is `[x, y, z]`;
/// `None` leaves that component free. Fixed is a `Face` with all three zero; kinematic 3-2-1 is three
/// `Point`s.
#[derive(Debug, Clone, PartialEq)]
pub enum Mount {
    /// Every node of the boundary face tag `name` (Gmsh: `names.json`'s name, or `gmsh:<id>`; in-house: `brep:<i>`, `brep:<k>:<i>` or a face's own tag).
    Face {
        name: String,
        u: [Option<Length>; 3],
    },
    /// The mesh node at `at`, within `rumi_core::tolerance::COINCIDENT`.
    Point { at: Point3, u: [Option<Length>; 3] },
}

/// The inputs of [`run_static_with`]: `t_ref`, `materials`, `body_force` and `rollers` as
/// [`run_static`] takes them, the `mounts` (ADR-0019), and whether to write nodal stresses.
#[derive(Debug, Clone, Copy)]
pub struct StaticInput<'a> {
    pub t_ref: Temperature,
    pub materials: &'a BTreeMap<String, ElasticMaterial>,
    pub body_force: [BodyForce; 3],
    pub rollers: &'a [(FacePlane, Axis)],
    pub mounts: &'a [Mount],
    pub nodal_stress: bool,
}

/// Each boundary tag's distinct nodes, mid-edge nodes of a Tet10 mesh included.
fn tag_nodes(mesh: &VolumeMesh) -> BTreeMap<&str, BTreeSet<usize>> {
    mesh.boundary
        .keys()
        .map(|tag| {
            (
                tag.as_str(),
                mesh.face_nodes(tag, true).into_iter().collect(),
            )
        })
        .collect()
}

/// The displacement constraints `rollers` and `mounts` eliminate on `mesh`, as `(node, axis, u)` in mm,
/// rollers first (every node of every face tag in `plane`, mid-edge nodes of a Tet10 mesh included, with
/// `u` zero), then mounts in order, each component once (`mount::resolve_owned`). This is the list
/// [`run_static_with`] solves with. A roller plane with no face is `Error::Failed` (`face selection`);
/// a bad or conflicting mount is `Error::Failed` (`mount`), as [`run_static_with`] lists.
pub fn constraints(
    mesh: &VolumeMesh,
    rollers: &[(FacePlane, Axis)],
    mounts: &[Mount],
) -> Result<Vec<(usize, Axis, Length)>, Error> {
    Ok(owned_constraints(mesh, rollers, mounts)?
        .into_iter()
        .map(|(constraint, _)| constraint)
        .collect())
}

/// A constraint of [`constraints`] with the roller or mount that set it: the first to give that component.
type Owned = ((usize, Axis, Length), (SupportKind, usize));

/// [`constraints`], each with its support.
fn owned_constraints(
    mesh: &VolumeMesh,
    rollers: &[(FacePlane, Axis)],
    mounts: &[Mount],
) -> Result<Vec<Owned>, Error> {
    let failed = |what, detail: String| Error::Failed { what, detail };
    // Rollers fix one component on the tags in their plane. `roller_of[i]` is the roller of `fixed[i]`.
    let tag_nodes = tag_nodes(mesh);
    let mut fixed = Vec::new();
    let mut roller_of = Vec::new();
    for (k, (plane, axis)) in rollers.iter().enumerate() {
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
        roller_of.resize(fixed.len(), k);
    }
    Ok(mount::resolve_owned(mesh, &fixed, mounts)?
        .into_iter()
        .map(|(constraint, owner)| {
            let support = match owner {
                mount::Owner::Roller(i) => (SupportKind::Roller, roller_of[i]),
                mount::Owner::Mount(i) => (SupportKind::Mount, i),
            };
            (constraint, support)
        })
        .collect())
}

/// The force each roller and each mount applies to the body, the `rollers` rollers first, then the `mounts`
/// mounts, each list in order: the sum of `reaction` (`rumi_fem::reactions`) over the displacement
/// components that support holds. A support whose every component an earlier one already holds carries zero.
fn support_forces(
    owned: &[Owned],
    rollers: usize,
    mounts: usize,
    reaction: &[[Force; 3]],
) -> Vec<SupportForce> {
    let list = |kind, count: usize| {
        (0..count).map(move |index| SupportForce {
            kind,
            index,
            force: [Force::default(); 3],
        })
    };
    let mut forces: Vec<SupportForce> = list(SupportKind::Roller, rollers)
        .chain(list(SupportKind::Mount, mounts))
        .collect();
    for &((node, axis, _), (kind, index)) in owned {
        let at = match kind {
            SupportKind::Roller => index,
            SupportKind::Mount => rollers + index,
        };
        let c = axis as usize;
        let sum = forces[at].force[c].value() + reaction[node][c].value();
        forces[at].force[c] = Force::new(sum);
    }
    forces
}

/// Solves `K u = f` for the thermal strain `alpha (T - t_ref)` and the uniform body force, with `T` read
/// from `thermal_run` under `runs_root` and its mesh from the thermal run's upstream mesh run.
/// `materials` maps each region name of the mesh (`names.json`'s, or `gmsh:<tag>` for an unnamed volume)
/// to its material; a region with no material, or a material for no region, is `Error::Failed`
/// (`rumi_mesh::per_region`: one error naming every one). Each `(plane, axis)` of `rollers` fixes the
/// `axis` component of u to zero on the faces in `plane`. Writes `nodal.json`, `fields.json`,
/// `stress.json` (per tet, in tet id order: `id`, `region`, `sigma_Pa` Voigt `[xx, yy, zz, xy, yz, zx]`,
/// `von_mises_Pa`, `principal_Pa` ascending; `rumi_fem::element_stress`), `export.json` (ADR-0018,
/// `u_mm` per face) and `result.vtk` (legacy VTK, point data `T_K` and `u_mm`) in a run under
/// `runs_root` whose upstream is `thermal_run`. A non-finite u component is `Error::Failed`
/// (`elastic solve`, naming its node and component); a non-finite stress value is `Error::Failed`
/// (`element stress`).
///
/// A face tag is in a plane when all its boundary triangle nodes are. The thermal run's upstream must be a
/// Gmsh mesh run, read with `rumi_mesh_gmsh::open_mesh`.
///
/// `body_force` is a uniform body force `[x, y, z]` in N/m³ (ρg for gravity), applied at every node as a
/// consistent load (`rumi_fem::solve_elastic`); it is a run input, so a different body force is a different run.
pub fn run_static(
    thermal_run: &RunId,
    t_ref: Temperature,
    materials: &BTreeMap<String, ElasticMaterial>,
    body_force: [BodyForce; 3],
    rollers: &[(FacePlane, Axis)],
    runs_root: &Path,
) -> Result<RunId, Error> {
    let input = StaticInput {
        t_ref,
        materials,
        body_force,
        rollers,
        mounts: &[],
        nodal_stress: false,
    };
    run_static_with(thermal_run, &input, runs_root)
}

/// [`run_static`] with mounts (ADR-0019): `input.rollers` and `input.mounts` become displacement
/// constraints (rollers first, then mounts in order; `mount::resolve_owned`), then the run solves and writes as
/// [`run_static`] does. A mount naming no face tag (the error lists the known ones), a face mount whose tag
/// has no node (the error names the mount), a point mount on no mesh node within
/// `rumi_core::tolerance::COINCIDENT`, a point mount with a non-finite coordinate (the error names the
/// mount), a point mount within `COINCIDENT` of more than one node (the error
/// names the node ids), a mount whose `u` gives none of x, y, z ("no component given"), a mount whose `u`
/// gives a non-finite value (the error names the mount, the axis and the value), or a component two
/// constraints give different values is `Error::Failed` (`mount`). Constraints that leave a rigid-body
/// motion, none at all included, are `Error::Failed` (`elastic solve`). `mounts` and `nodal_stress` are run
/// inputs beside `rollers`, `material` and `body_force`. `nodal_stress: true` also writes
/// `stress_nodal.json` beside `stress.json`: per region, `nodes` ascending and, in the same order,
/// `sigma_Pa`, `von_mises_Pa` and `principal_Pa` as `stress.json` has them, each the volume-weighted mean of
/// that region's tets at the node (`rumi_fem::nodal_stress`), so an interface node has one value per region;
/// a non-finite value is `Error::Failed` (`nodal stress`). `export.json` is unchanged (ADR-0018).
pub fn run_static_with(
    thermal_run: &RunId,
    input: &StaticInput,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let mesh_run = mesh_run_of(&open_thermal(runs_root, thermal_run)?)?;
    let mesh = rumi_mesh_gmsh::open_mesh(&runs_root.join(mesh_run.as_str()))
        .map_err(|e| failed("mesh run", e.to_string()))?;
    run_static_on_mesh(&mesh, thermal_run, input, runs_root)
}

/// [`run_static_with`], with `export.json` carrying as much as `export` asks (ADR-0062):
/// [`ExportDetail::Faces`] is [`run_static_with`]'s run, id and files; from [`ExportDetail::Stress`] up each
/// face also carries its `region`, the `T_K` the run was solved with and `sigma_Pa` at its nodes, and each
/// region its `peak_tensile_Pa` (the largest principal stress of its nodal stress,
/// `rumi_fem::nodal_stress`) and `peak_tensile_node`, and `reactions` holds the force each roller and each
/// mount applies to the body (`rumi_fem::reactions` summed over the components it holds; a component two
/// supports hold is the first one's); [`ExportDetail::Regions`] adds each region's `nodes`,
/// `xyz_mm`, `cells`, `T_K`, `u_mm` and `sigma_Pa`. `export` is a run input when it is not `Faces`. A
/// non-finite nodal stress is `Error::Failed` (`nodal stress`).
pub fn run_static_exporting(
    thermal_run: &RunId,
    input: &StaticInput,
    export: ExportDetail,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let mesh_run = mesh_run_of(&open_thermal(runs_root, thermal_run)?)?;
    let mesh = rumi_mesh_gmsh::open_mesh(&runs_root.join(mesh_run.as_str()))
        .map_err(|e| failed("mesh run", e.to_string()))?;
    run_static_on_mesh_exporting(&mesh, thermal_run, input, export, runs_root)
}

fn failed(what: &'static str, detail: String) -> Error {
    Error::Failed { what, detail }
}

/// Opens the thermal run, refusing it as `Error::Failed` (`stale run`) when a file of its mesh run that it
/// read has changed since (`rumi_jobs::check_upstream`), because its recorded mesh hashes are what the
/// structural run is about to read.
fn open_thermal(runs_root: &Path, thermal_run: &RunId) -> Result<Run, Error> {
    let thermal = Run::open(runs_root, thermal_run)?;
    rumi_jobs::check_upstream(runs_root, &thermal)
        .map_err(|s| failed("stale run", s.to_string()))?;
    Ok(thermal)
}

/// The one mesh run upstream of a thermal run, or `Error::Failed` (`thermal run`).
fn mesh_run_of(thermal: &Run) -> Result<RunId, Error> {
    match thermal.manifest.upstream.as_slice() {
        [mesh_run] => Ok(mesh_run.clone()),
        other => Err(failed(
            "thermal run",
            format!("want one upstream mesh run, got {other:?}"),
        )),
    }
}

/// [`run_static_with`] on a mesh the caller has opened by its mesher: `mesh` is the mesh of
/// `thermal_run`'s one upstream mesh run (the caller's contract; it is not compared). Every run,
/// refusal and file is [`run_static_with`]'s, which calls this after it opens the mesh.
pub fn run_static_on_mesh(
    mesh: &VolumeMesh,
    thermal_run: &RunId,
    input: &StaticInput,
    runs_root: &Path,
) -> Result<RunId, Error> {
    run_static_on_mesh_exporting(mesh, thermal_run, input, ExportDetail::Faces, runs_root)
}

/// The run input `export` adds: none for [`ExportDetail::Faces`], so a run that asks nothing more keeps the
/// id it had before ADR-0062.
fn export_input(export: ExportDetail) -> Option<&'static [u8]> {
    match export {
        ExportDetail::Faces => None,
        ExportDetail::Stress => Some(b"stress"),
        ExportDetail::Regions => Some(b"regions"),
    }
}

/// Each region's node of largest principal stress and that stress, from its nodal stress; the first such
/// node when several tie. A non-finite stress value is `Error::Failed` (`nodal stress`).
fn peak_tensile(nodal: &rumi_fem::NodalStress) -> Result<BTreeMap<String, (usize, Stress)>, Error> {
    let mut peaks = BTreeMap::new();
    for (region, entries) in nodal {
        let mut peak: Option<(usize, f64)> = None;
        for &(n, s) in entries {
            let (_, _, principal) = stress_values(s).map_err(|v| Error::Failed {
                what: "nodal stress",
                detail: format!("node {n} ({region}) has a non-finite stress value {v}"),
            })?;
            if peak.is_none_or(|(_, p)| principal[2] > p) {
                peak = Some((n, principal[2]));
            }
        }
        if let Some((n, p)) = peak {
            peaks.insert(region.clone(), (n, Stress::new(p)));
        }
    }
    Ok(peaks)
}

/// [`run_static_exporting`] on a mesh the caller has opened by its mesher, as [`run_static_on_mesh`] is to
/// [`run_static_with`].
pub fn run_static_on_mesh_exporting(
    mesh: &VolumeMesh,
    thermal_run: &RunId,
    input: &StaticInput,
    export: ExportDetail,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let &StaticInput {
        t_ref,
        materials,
        body_force,
        rollers,
        mounts,
        nodal_stress,
    } = input;
    let json_err = |e: serde_json::Error| failed("json", e.to_string());

    let thermal = open_thermal(runs_root, thermal_run)?;
    let mesh_run = mesh_run_of(&thermal)?;

    let material_tet = rumi_mesh::per_region(mesh, materials, "elastic material")?;

    let owned = owned_constraints(mesh, rollers, mounts)?;
    let fixed: Vec<(usize, Axis, Length)> = owned.iter().map(|(c, _)| *c).collect();
    let tag_nodes = tag_nodes(mesh);

    let rollers_json: Vec<Value> = rollers
        .iter()
        .map(|(p, a)| json!({"plane_axis": format!("{:?}", p.axis), "at_mm": p.at.value(), "fixes": format!("{a:?}")}))
        .collect();
    let rollers_bytes = serde_json::to_vec(&rollers_json).map_err(json_err)?;
    let mm = |u: &[Option<Length>; 3]| u.map(|c| c.map(|c| c.value()));
    let mounts_json: Vec<Value> = mounts
        .iter()
        .map(|m| match m {
            Mount::Face { name, u } => json!({"face": name, "u_mm": mm(u)}),
            Mount::Point { at, u } => {
                json!({"point_mm": [at.x.value(), at.y.value(), at.z.value()], "u_mm": mm(u)})
            }
        })
        .collect();
    let mounts_bytes = serde_json::to_vec(&mounts_json).map_err(json_err)?;
    let nodal_stress_bytes = serde_json::to_vec(&nodal_stress).map_err(json_err)?;
    let mut material: String = materials
        .iter()
        .map(|(region, m)| {
            format!(
                "{region}: e={} nu={} alpha={}\n",
                m.e.value(),
                m.nu.value(),
                m.alpha.value()
            )
        })
        .collect();
    material.push_str(&format!("t_ref={}", t_ref.value()));
    let body_force_bytes = serde_json::to_vec(&body_force.map(|b| b.value())).map_err(json_err)?;
    let mut inputs: Vec<(&str, &[u8])> = vec![
        ("rollers", &rollers_bytes),
        ("material", material.as_bytes()),
        ("body_force", &body_force_bytes),
        ("mounts", &mounts_bytes),
        ("nodal_stress", &nodal_stress_bytes),
    ];
    inputs.extend(export_input(export).map(|detail| ("export", detail)));
    let run = Run::start(
        runs_root,
        "rumi-structural",
        env!("CARGO_PKG_VERSION"),
        &inputs,
        std::slice::from_ref(thermal_run),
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
        // Nodal temperatures, by node id. Read only on a miss, after `Run::start` has checked the thermal
        // run's files, so a hit and a stale run never open them (spec E8-01).
        let nodal_t: Value =
            serde_json::from_slice(&std::fs::read(thermal.dir.join("nodal.json"))?)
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
            .map(|(n, t)| {
                t.ok_or_else(|| failed("thermal nodal.json", format!("no T_K for node {n}")))
            })
            .collect::<Result<_, _>>()?;

        let loads = rumi_fem::Loads {
            temperature: &temperature,
            t_ref,
            body_force: &vec![body_force; mesh.nodes.len()],
        };
        let u = rumi_fem::solve_elastic(mesh, &material_tet, &loads, &fixed)
            .map_err(|e| failed("elastic solve", e.to_string()))?;
        finite_displacement(&u)?;
        // One entry per tet, in tet id order: Tet4 stress is constant per tet; on a Tet10 mesh it is
        // the stress at the tet's centroid (ADR-0024).
        let sigma = rumi_fem::element_stress(mesh, &material_tet, &loads, &u)
            .map_err(|e| failed("element stress", e.to_string()))?;
        let stress = stress_entries(&sigma, &mesh.regions)?;
        // The nodal stress, when `stress_nodal.json` or the export needs it.
        let nodal_sigma = if nodal_stress || export != ExportDetail::Faces {
            let nodal = rumi_fem::nodal_stress(mesh, &sigma)
                .map_err(|e| failed("nodal stress", e.to_string()))?;
            Some(nodal)
        } else {
            None
        };
        let stress_nodal = match &nodal_sigma {
            Some(nodal) if nodal_stress => Some(nodal_stress_entries(nodal)?),
            _ => None,
        };
        let peaks = match &nodal_sigma {
            Some(nodal) if export != ExportDetail::Faces => Some(peak_tensile(nodal)?),
            _ => None,
        };
        let supports = if export == ExportDetail::Faces {
            Vec::new()
        } else {
            let reaction = rumi_fem::reactions(mesh, &material_tet, &loads, &u)
                .map_err(|e| failed("reactions", e.to_string()))?;
            let forces = support_forces(&owned, rollers.len(), mounts.len(), &reaction);
            let finite = |s: &&SupportForce| s.force.iter().any(|c| !c.value().is_finite());
            if let Some(s) = forces.iter().find(finite) {
                let detail = format!("{:?} {} carries a non-finite force", s.kind, s.index);
                return Err(failed("reactions", detail));
            }
            forces
        };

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

        let files = [
            ("nodal.json", Some(Value::from(nodal))),
            ("fields.json", Some(Value::from(fields))),
            ("stress.json", Some(Value::from(stress))),
            ("stress_nodal.json", stress_nodal.map(Value::from)),
        ];
        for (name, value) in files.into_iter().filter_map(|(n, v)| Some((n, v?))) {
            let text = serde_json::to_vec_pretty(&value).map_err(json_err)?;
            std::fs::write(run.dir.join(name), text)?;
        }
        // ADR-0018's faces carry `u_mm` alone; an export asked for more also carries the temperature the
        // run was solved with, so one file holds the state (ADR-0062).
        let more = export != ExportDetail::Faces;
        let text = rumi_mesh::write_export_fields(
            mesh,
            run.id.as_str(),
            &[thermal_run.as_str(), mesh_run.as_str()],
            &rumi_mesh::ExportFields {
                temperature: more.then_some(temperature.as_slice()),
                displacement: Some(&u),
                stress: nodal_sigma.as_ref().filter(|_| more),
                peak_tensile: peaks.as_ref(),
                reactions: &supports,
                detail: export,
            },
        );
        std::fs::write(run.dir.join("export.json"), text)?;
        let vtk = rumi_mesh::write_vtk(mesh, Some(&temperature), Some(&u));
        std::fs::write(run.dir.join("result.vtk"), vtk)?;
        Ok(())
    })();
    if let Err(e) = built {
        let _ = std::fs::remove_dir_all(&run.dir);
        return Err(e);
    }
    Ok(run.finish()?.id)
}

/// Checks the solved displacement: a non-finite component is `Error::Failed` (`elastic solve`) naming
/// its node and component, so a NaN load is not reported as a later stage's failure.
fn finite_displacement(u: &[[Length; 3]]) -> Result<(), Error> {
    for (n, un) in u.iter().enumerate() {
        for (c, name) in un.iter().zip(["x", "y", "z"]) {
            if !c.value().is_finite() {
                return Err(Error::Failed {
                    what: "elastic solve",
                    detail: format!("non-finite u at node {n} component {name}"),
                });
            }
        }
    }
    Ok(())
}

/// One stress's written values, in Pa: the Voigt components `[xx, yy, zz, xy, yz, zx]`, the von Mises
/// stress and the principal stresses ascending. The `Err` is the first non-finite value, in that order,
/// so each caller names its own stage and id.
fn stress_values(s: [Stress; 6]) -> Result<([f64; 6], f64, [f64; 3]), f64> {
    let sigma_pa = s.map(|c| c.value());
    let von_mises_pa = rumi_fem::von_mises(s).value();
    let principal_pa = rumi_fem::principal_stresses(s).map(|c| c.value());
    let values = sigma_pa.iter().chain([&von_mises_pa]).chain(&principal_pa);
    match values.copied().find(|v| !v.is_finite()) {
        Some(v) => Err(v),
        None => Ok((sigma_pa, von_mises_pa, principal_pa)),
    }
}

/// `stress.json`'s entries: per tet, in tet id order, `id`, `region`, `sigma_Pa`, `von_mises_Pa` and
/// `principal_Pa`. A non-finite value, or a stress count other than the region count, is
/// `Error::Failed` (`element stress`), not a `null` in the file or a truncated file.
fn stress_entries(sigma: &[[Stress; 6]], regions: &[String]) -> Result<Vec<Value>, Error> {
    if sigma.len() != regions.len() {
        return Err(Error::Failed {
            what: "element stress",
            detail: format!("{} stresses for {} regions", sigma.len(), regions.len()),
        });
    }
    sigma
        .iter()
        .zip(regions)
        .enumerate()
        .map(|(t, (&s, region))| {
            let (sigma_pa, von_mises_pa, principal_pa) =
                stress_values(s).map_err(|v| Error::Failed {
                    what: "element stress",
                    detail: format!("tet {t} ({region}) has a non-finite stress value {v}"),
                })?;
            Ok(json!({
                "id": t,
                "region": region,
                "sigma_Pa": sigma_pa,
                "von_mises_Pa": von_mises_pa,
                "principal_Pa": principal_pa,
            }))
        })
        .collect()
}

/// `stress_nodal.json`'s entries: per region, `nodes` ascending and, in the same order, `sigma_Pa` (Voigt
/// `[xx, yy, zz, xy, yz, zx]`), `von_mises_Pa` and `principal_Pa` ascending (`rumi_fem::nodal_stress`). A
/// non-finite value is `Error::Failed` (`nodal stress`), not a `null` in the file.
fn nodal_stress_entries(nodal: &rumi_fem::NodalStress) -> Result<Map<String, Value>, Error> {
    nodal
        .iter()
        .map(|(region, entries)| {
            let (mut nodes, mut sigma, mut vm, mut principal) =
                (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for &(n, s) in entries {
                let (sigma_pa, von_mises_pa, principal_pa) =
                    stress_values(s).map_err(|v| Error::Failed {
                        what: "nodal stress",
                        detail: format!("node {n} ({region}) has a non-finite stress value {v}"),
                    })?;
                nodes.push(n);
                sigma.push(sigma_pa);
                vm.push(von_mises_pa);
                principal.push(principal_pa);
            }
            let entry = json!({
                "nodes": nodes,
                "sigma_Pa": sigma,
                "von_mises_Pa": vm,
                "principal_Pa": principal,
            });
            Ok((region.clone(), entry))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constraints_list_roller_and_point_nodes() {
        // oracle: spec ADR-0019: a z roller on z = 0 lists every node on that plane with axis z and
        // value 0, and a point mount its one coincident node.
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
                p(1.0, 1.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3], [1, 2, 3, 4]],
            regions: vec!["metal".into(); 2],
            boundary: BTreeMap::from([
                ("bottom".to_string(), vec![[0, 1, 2]]),
                ("side".to_string(), vec![[0, 1, 3]]),
            ]),
            ..Default::default()
        };
        let roller = FacePlane {
            axis: Axis::Z,
            at: Length::new(0.0),
        };
        let mounts = [Mount::Point {
            at: p(1.0, 1.0, 1.0),
            u: [Some(Length::new(0.0)), None, None],
        }];
        let got = constraints(&mesh, &[(roller, Axis::Z)], &mounts).unwrap();
        let zero = Length::new(0.0);
        // `side` (nodes 0, 1, 3) is not in z = 0: only `bottom` is.
        let want = vec![
            (0, Axis::Z, zero),
            (1, Axis::Z, zero),
            (2, Axis::Z, zero),
            (4, Axis::X, zero),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn nodal_stress_entries_reject_non_finite() {
        // oracle: spec, roadmap row D's run-output invariant (#131) and #196: a non-finite nodal stress
        // fails the run as `nodal stress`, naming its region and node, instead of a `null` in the file.
        let ok = [Stress::new(1.0e6); 6];
        let mut bad = ok;
        bad[2] = Stress::new(f64::INFINITY);
        let nodal: rumi_fem::NodalStress = [
            ("glass".to_string(), vec![(0, ok), (1, ok)]),
            ("metal".to_string(), vec![(1, ok), (4, bad)]),
        ]
        .into_iter()
        .collect();
        let r = nodal_stress_entries(&nodal);
        assert!(
            matches!(r, Err(Error::Failed { what: "nodal stress", ref detail })
                if detail.contains("node 4") && detail.contains("metal") && detail.contains("inf")),
            "{r:?}"
        );
    }

    #[test]
    fn stress_values_returns_the_first_non_finite() {
        // oracle: spec, `stress_values`' rustdoc (#228): the Voigt components come back as given, and the
        // first non-finite value in Voigt, von Mises, principal order is the `Err`.
        let ok = [Stress::new(1.0e6); 6];
        let (sigma_pa, _, _) = stress_values(ok).unwrap();
        assert_eq!(sigma_pa, [1.0e6; 6]);
        let mut bad = ok;
        bad[4] = Stress::new(f64::NAN);
        bad[2] = Stress::new(f64::INFINITY);
        assert_eq!(stress_values(bad), Err(f64::INFINITY));
    }

    #[test]
    fn non_finite_stress_is_an_error() {
        // oracle: spec, roadmap row D's run-output invariant (#131): a non-finite field value fails the
        // run instead of reaching a written file (serde_json writes NaN as null).
        let mut s = [Stress::new(1.0e6); 6];
        s[3] = Stress::new(f64::NAN);
        let e = stress_entries(&[s], &["glass".to_string()]).unwrap_err();
        assert!(
            matches!(e, Error::Failed { what: "element stress", ref detail } if detail.contains("NaN")),
            "{e:?}"
        );
    }

    #[test]
    fn non_finite_u_is_an_elastic_solve_failure() {
        // oracle: spec, #184: a NaN in node 1's y fails as `elastic solve` naming node 1 and `y`,
        // not as a later `element stress` failure.
        let mut u = vec![[Length::new(0.0); 3]; 3];
        u[1][1] = Length::new(f64::NAN);
        let r = finite_displacement(&u);
        assert!(
            matches!(r, Err(Error::Failed { what: "elastic solve", ref detail })
                if detail == "non-finite u at node 1 component y"),
            "{r:?}"
        );
    }

    #[test]
    fn stress_region_count_mismatch_is_an_error() {
        // oracle: spec, `stress_entries`' rustdoc: one entry per tet, so two stresses and one region
        // fail instead of `zip` truncating stress.json to one entry.
        let s = [Stress::new(1.0e6); 6];
        let r = stress_entries(&[s, s], &["glass".to_string()]);
        assert!(
            matches!(r, Err(Error::Failed { what: "element stress", ref detail })
                if detail.contains("2 stresses") && detail.contains("1 regions")),
            "{r:?}"
        );
    }

    #[test]
    fn material_missing_names_every_region() {
        // oracle: spec, #116 and #107: every region with no material and every material for no region
        // are named in one `material` error, not just the first.
        let mesh = rumi_mesh::VolumeMesh {
            regions: ["metal", "glass", "metal", "foam"]
                .map(String::from)
                .to_vec(),
            ..rumi_mesh::VolumeMesh::default()
        };
        let m = ElasticMaterial {
            e: Stress::new(70.0e9),
            nu: rumi_core::Ratio::new(0.3),
            alpha: rumi_core::Cte::new(23.0e-6),
        };
        let materials = BTreeMap::from([("metal".to_string(), m), ("glas".to_string(), m)]);
        let r: Result<Vec<ElasticMaterial>, Error> =
            rumi_mesh::per_region(&mesh, &materials, "elastic material");
        assert!(
            matches!(r, Err(Error::Failed { what: "material", ref detail })
                if detail.contains("regions with no elastic material: foam, glass")
                    && detail.contains("for no region of the mesh: glas")),
            "{r:?}"
        );
    }

    #[test]
    fn a_component_two_supports_hold_is_the_first_ones() {
        // oracle: spec ADR-0062 (Consequences) and ADR-0019: a component a roller and a mount both hold
        // counts for the roller, so a face mount on the roller's own plane and axis carries nothing and the
        // roller carries the sum of the reactions there; the mount's other component is its own.
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3]],
            regions: vec!["metal".into()],
            boundary: BTreeMap::from([("bottom".to_string(), vec![[0, 1, 2]])]),
            ..Default::default()
        };
        let roller = FacePlane {
            axis: Axis::Z,
            at: Length::new(0.0),
        };
        let zero = Some(Length::new(0.0));
        let mounts = [Mount::Face {
            name: "bottom".into(),
            u: [zero, None, zero],
        }];
        let owned = owned_constraints(&mesh, &[(roller, Axis::Z)], &mounts).unwrap();
        // Reactions in N at nodes 0 to 3: sums a binary float holds exactly.
        let n = |x, y, z| [Force::new(x), Force::new(y), Force::new(z)];
        let reaction = [
            n(1.0, 8.0, 0.5),
            n(2.0, 8.0, 0.25),
            n(4.0, 8.0, 0.125),
            n(64.0, 8.0, 32.0),
        ];
        let got = support_forces(&owned, 1, 1, &reaction);
        let want = vec![
            SupportForce {
                kind: SupportKind::Roller,
                index: 0,
                force: n(0.0, 0.0, 0.875),
            },
            SupportForce {
                kind: SupportKind::Mount,
                index: 0,
                force: n(7.0, 0.0, 0.0),
            },
        ];
        assert_eq!(got, want);
    }
}
