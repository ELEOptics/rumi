//! Steady heat conduction: a STEP part in, nodal temperatures on tagged faces out, as a provenance run.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rumi_core::{Conductivity, Error, HeatGeneration, HeatTransferCoeff, Length, Temperature};
use rumi_jobs::Run;
pub use rumi_jobs::RunId;
use rumi_mesh::VolumeMesh;
pub use rumi_mesh::{Axis, ExportDetail, FacePlane};
pub use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use serde_json::{Map, Value, json};

/// Meshes `step` with Gmsh at `mesh_size`, fixes the temperature on the faces in each plane of `fixed`,
/// solves steady conduction with the conductivity `k[region]` in each region's tets and the uniform heat
/// source `q`, and writes `nodal.json`, `fields.json`, `export.json` (ADR-0018, `T_K` per face),
/// `reactions.json` and `result.vtk` (legacy VTK, point data `T_K`) in a run under `runs_root` whose
/// upstream is the mesh run.
///
/// `k` is keyed by region name (`VolumeMesh::regions`: a part's STEP name, else `gmsh:<volume tag>`). A
/// region with no entry, or an entry naming no region (a typo), is `Error::Failed` (`rumi_mesh::per_region`:
/// one error naming every one); there is no default material.
///
/// A face tag is fixed when all its boundary triangle nodes lie in a plane of `fixed`. `reactions.json`
/// maps each fixed tag to the heat flow into the body through it, in W; a node shared by several fixed
/// tags (an edge) splits its reaction equally among them, so the tags' reactions still sum to the total.
///
/// `q` is applied at every node (consistent load, `rumi_fem::solve_conduction`), so the reactions include
/// the heat generated; it is a run input, so a different `q` is a different run.
pub fn run_steady_from_step(
    step: &Path,
    mesh_size: Length,
    fixed: &[(FacePlane, Temperature)],
    k: &BTreeMap<String, Conductivity>,
    q: HeatGeneration,
    runs_root: &Path,
) -> Result<RunId, Error> {
    run_steady_with_convection(step, mesh_size, fixed, &[], k, q, runs_root)
}

/// Convection on one boundary face: heat leaves through it at `h` × (T − `ambient`) per unit area.
#[derive(Debug, Clone, PartialEq)]
pub struct Convection {
    /// The boundary tag it applies to, as in `fields.json` (e.g. `sphere:outer`).
    pub face: String,
    /// The heat transfer coefficient.
    pub h: HeatTransferCoeff,
    /// The ambient (free-stream) temperature T∞.
    pub ambient: Temperature,
}

/// `run_steady_from_step` with convection on the boundary tags `convection` names (`rumi_fem::solve_conduction_with`).
///
/// A name no boundary tag has, a tag also fixed (or whose every node other tags fix), or a name listed twice
/// is `Error::Failed` naming it; a tag partly fixed (an edge on a fixed tag) is allowed. A negative or
/// non-finite `h` is `Error::Failed` (`what: "convection"`) naming the tag.
/// `convection` is a run input only when given, so with no convection this is `run_steady_from_step`, the
/// same run id.
/// `reactions.json` also maps each convective tag to its heat flow into the body, in W (negative where the
/// body loses heat): its own convective flow (`rumi_fem::Conduction::convective`), also at the nodes it
/// shares with a fixed tag. A fixed tag gets only the fixed part of its nodes' reactions (the solver's
/// reaction less the convective flows there), a node on several fixed tags split equally among them, so
/// the tags' flows still sum to the total, `-∫ q dV` in steady state.
pub fn run_steady_with_convection(
    step: &Path,
    mesh_size: Length,
    fixed: &[(FacePlane, Temperature)],
    convection: &[Convection],
    k: &BTreeMap<String, Conductivity>,
    q: HeatGeneration,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let spec = MeshSpec {
        size: mesh_size,
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    run_steady_meshed(step, &spec, fixed, convection, k, q, runs_root)
}

/// `run_steady_with_convection` with the mesh given as a [`MeshSpec`] (size and element order); `Linear` is
/// `run_steady_with_convection` (the same run). `Quadratic` meshes a Tet10 mesh with Gmsh;
/// conduction solves on the corner nodes and each mid-edge node takes the mean of its edge's two corner
/// temperatures (ADR-0024).
pub fn run_steady_meshed(
    step: &Path,
    spec: &MeshSpec,
    fixed: &[(FacePlane, Temperature)],
    convection: &[Convection],
    k: &BTreeMap<String, Conductivity>,
    q: HeatGeneration,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let (mesh_run, mesh) =
        rumi_mesh_gmsh::mesh_step_spec(step, spec, runs_root).map_err(|e| Error::Failed {
            what: "gmsh",
            detail: e.to_string(),
        })?;
    run_steady_on_mesh(&mesh, &mesh_run.id, fixed, convection, k, q, runs_root)
}

/// The post-mesh half of [`run_steady_meshed`]: select, solve and write the run on a mesh already made by any
/// mesher. `mesh_run` is the mesh's run id, recorded as the thermal run's upstream; the same mesh, run id and
/// inputs give the run `run_steady_meshed` writes.
pub fn run_steady_on_mesh(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    fixed: &[(FacePlane, Temperature)],
    convection: &[Convection],
    k: &BTreeMap<String, Conductivity>,
    q: HeatGeneration,
    runs_root: &Path,
) -> Result<RunId, Error> {
    steady_run_with(mesh, mesh_run, fixed, convection, k, q, runs_root)
}

/// The loads of a steady run, as [`run_steady_on_mesh`] takes them one by one.
#[derive(Debug, Clone, Copy)]
pub struct SteadyLoads<'a> {
    /// Every boundary face in each plane is held at its temperature.
    pub fixed: &'a [(FacePlane, Temperature)],
    /// Convective faces.
    pub convection: &'a [Convection],
    /// Region name to conductivity.
    pub k: &'a BTreeMap<String, Conductivity>,
    /// The uniform heat source.
    pub q: HeatGeneration,
}

/// [`run_steady_meshed`], with `export.json` carrying as much as `export` asks (ADR-0062):
/// [`ExportDetail::Faces`] is [`run_steady_meshed`]'s run, id and files; from [`ExportDetail::Stress`] up
/// each face also carries its `region` (a thermal run has no stress to add); [`ExportDetail::Regions`] adds
/// each region's `nodes`, `xyz_mm`, `cells` and `T_K`. `export` is a run input when it is not `Faces`.
pub fn run_steady_meshed_exporting(
    step: &Path,
    spec: &MeshSpec,
    loads: &SteadyLoads,
    export: ExportDetail,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let (mesh_run, mesh) =
        rumi_mesh_gmsh::mesh_step_spec(step, spec, runs_root).map_err(|e| Error::Failed {
            what: "gmsh",
            detail: e.to_string(),
        })?;
    steady_run_exporting(&mesh, &mesh_run.id, loads, export, runs_root)
}

/// [`run_steady_meshed_exporting`] on a mesh already made by any mesher, as [`run_steady_on_mesh`] is to
/// [`run_steady_meshed`].
pub fn run_steady_on_mesh_exporting(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    loads: &SteadyLoads,
    export: ExportDetail,
    runs_root: &Path,
) -> Result<RunId, Error> {
    steady_run_exporting(mesh, mesh_run, loads, export, runs_root)
}

/// Everything after meshing, with no convection.
#[cfg(test)]
fn steady_run(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    fixed: &[(FacePlane, Temperature)],
    k: &BTreeMap<String, Conductivity>,
    q: HeatGeneration,
    runs_root: &Path,
) -> Result<RunId, Error> {
    steady_run_with(mesh, mesh_run, fixed, &[], k, q, runs_root)
}

/// The nodes `fixed` holds at a temperature: for each `(plane, t)`, every corner node of every boundary face
/// tag whose nodes all lie in `plane`, by node id (a Tet10 mesh's mid-edge nodes take their edge's mean,
/// ADR-0024). A plane with no such face, or a node given two temperatures, is `Error::Failed`
/// (`face selection`). This is the selection the steady runs solve with.
pub fn fixed_nodes(
    mesh: &VolumeMesh,
    fixed: &[(FacePlane, Temperature)],
) -> Result<BTreeMap<usize, Temperature>, Error> {
    fixed_selection(mesh, fixed).map(|(nodes, _)| nodes)
}

/// Each boundary tag's distinct nodes.
fn tag_nodes(mesh: &VolumeMesh) -> BTreeMap<&str, BTreeSet<usize>> {
    mesh.boundary
        .iter()
        .map(|(tag, tris)| (tag.as_str(), tris.iter().flatten().copied().collect()))
        .collect()
}

/// [`fixed_nodes`] and the tags it selected, in plane order.
fn fixed_selection<'a>(
    mesh: &'a VolumeMesh,
    fixed: &[(FacePlane, Temperature)],
) -> Result<(BTreeMap<usize, Temperature>, Vec<&'a str>), Error> {
    let failed = |what, detail: String| Error::Failed { what, detail };
    let tag_nodes = tag_nodes(mesh);

    let mut fixed_t: BTreeMap<usize, Temperature> = BTreeMap::new();
    let mut fixed_tags: Vec<&str> = Vec::new();
    for (plane, t) in fixed {
        let before = fixed_tags.len();
        for (tag, nodes) in &tag_nodes {
            if !nodes.iter().all(|&n| plane.contains(&mesh.nodes[n])) {
                continue;
            }
            fixed_tags.push(tag);
            for &n in nodes {
                if fixed_t.insert(n, *t).is_some_and(|old| old != *t) {
                    let detail = format!("node {n} is fixed at two temperatures ({plane:?})");
                    return Err(failed("face selection", detail));
                }
            }
        }
        if fixed_tags.len() == before {
            return Err(failed(
                "face selection",
                format!("no face lies in {plane:?}"),
            ));
        }
    }
    Ok((fixed_t, fixed_tags))
}

/// Everything after meshing, with ADR-0018's export.
fn steady_run_with(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    fixed: &[(FacePlane, Temperature)],
    convection: &[Convection],
    k: &BTreeMap<String, Conductivity>,
    q: HeatGeneration,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let loads = SteadyLoads {
        fixed,
        convection,
        k,
        q,
    };
    steady_run_exporting(mesh, mesh_run, &loads, ExportDetail::Faces, runs_root)
}

/// Everything after meshing: select, solve, write the run.
fn steady_run_exporting(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    loads: &SteadyLoads,
    export: ExportDetail,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let &SteadyLoads {
        fixed,
        convection,
        k,
        q,
    } = loads;
    let failed = |what, detail: String| Error::Failed { what, detail };
    let k_tet = rumi_mesh::per_region(mesh, k, "conductivity")?;
    let tag_nodes = tag_nodes(mesh);
    let (fixed_t, fixed_tags) = fixed_selection(mesh, fixed)?;

    let mut faces = Vec::with_capacity(convection.len());
    let mut convective: BTreeSet<&str> = BTreeSet::new();
    for c in convection {
        if !convective.insert(c.face.as_str()) {
            return Err(failed(
                "face selection",
                format!("{} is convective twice", c.face),
            ));
        }
        let Some(triangles) = mesh.boundary.get(&c.face) else {
            let detail = format!("convection on {}, which no boundary face has", c.face);
            return Err(failed("face selection", detail));
        };
        // A negative h moves heat from cold to hot; rumi-fem would solve it (or fail as Singular).
        let h = c.h.value();
        let bad_h = if !h.is_finite() {
            Some("is not finite")
        } else if h < 0.0 {
            Some("is negative")
        } else {
            None
        };
        if let Some(why) = bad_h {
            let detail = format!("face {}: h = {h} W/(m²·K) {why}", c.face);
            return Err(failed("convection", detail));
        }
        // A tag whose every node is fixed (by name or by other tags' planes): h and T∞ never enter the
        // solve.
        if triangles.iter().flatten().all(|n| fixed_t.contains_key(n)) {
            let detail = format!("{} is both fixed and convective", c.face);
            return Err(failed("face selection", detail));
        }
        faces.push(rumi_fem::ConvectiveFace {
            triangles: triangles.clone(),
            h: c.h,
            t_inf: c.ambient,
        });
    }

    let fixed_json: Vec<Value> = fixed
        .iter()
        .map(|(p, t)| json!({"axis": format!("{:?}", p.axis), "at_mm": p.at.value(), "T_K": t.value()}))
        .collect();
    let fixed_bytes = serde_json::to_vec(&fixed_json).map_err(|e| failed("json", e.to_string()))?;
    let k_json: Map<String, Value> = k
        .iter()
        .map(|(r, c)| (r.clone(), json!(c.value())))
        .collect();
    let k_bytes = serde_json::to_vec(&k_json).map_err(|e| failed("json", e.to_string()))?;
    let q_bytes = q.value().to_string();
    // Hashed in face order, so the order a caller lists them in does not change the run id (names are
    // distinct, so the order is total; one convection hashes as before).
    let mut by_face: Vec<&Convection> = convection.iter().collect();
    by_face.sort_by(|a, b| a.face.cmp(&b.face));
    let convection_json: Vec<Value> = by_face
        .iter()
        .map(|c| json!({"face": c.face, "h_W_m2K": c.h.value(), "ambient_K": c.ambient.value()}))
        .collect();
    let convection_bytes =
        serde_json::to_vec(&convection_json).map_err(|e| failed("json", e.to_string()))?;
    let mut inputs: Vec<(&str, &[u8])> = vec![
        ("fixed", &fixed_bytes),
        ("k", &k_bytes),
        ("q", q_bytes.as_bytes()),
    ];
    // Only when given, so a run with no convection keeps the id it had before convection existed.
    if !convection.is_empty() {
        inputs.push(("convection", &convection_bytes));
    }
    // Only when asked for more than ADR-0018's faces, so such a run keeps the id it had before ADR-0062.
    match export {
        ExportDetail::Faces => {}
        ExportDetail::Stress => inputs.push(("export", b"stress")),
        ExportDetail::Regions => inputs.push(("export", b"regions")),
    }
    let run = Run::start(
        runs_root,
        "rumi-thermal",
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
        let source = vec![q; mesh.nodes.len()];
        let sol = rumi_fem::solve_conduction_with(mesh, &k_tet, &source, &fixed_t, &faces)
            .map_err(|e| failed("conduction solve", e.to_string()))?;

        let xyz = |n: usize| {
            let p = mesh.nodes[n];
            [p.x.value(), p.y.value(), p.z.value()]
        };
        let nodal: Vec<Value> = (0..mesh.nodes.len())
            .map(|n| json!({"id": n, "xyz_mm": xyz(n), "T_K": sol.temperature[n].value()}))
            .collect();
        let fields: Map<String, Value> = tag_nodes
            .iter()
            .map(|(tag, nodes)| {
                let field = json!({
                    "nodes": nodes,
                    "xyz_mm": nodes.iter().map(|&n| xyz(n)).collect::<Vec<_>>(),
                    "T_K": nodes.iter().map(|&n| sol.temperature[n].value()).collect::<Vec<_>>(),
                });
                (tag.to_string(), field)
            })
            .collect();
        // A convective tag's flow is its own convective flow (`Conduction::convective`, in `convection`'s
        // order). A fixed node's fixed flow is its reaction less the convective flows there, split equally
        // among the fixed tags it lies on (an edge).
        let mut fixed_flow: BTreeMap<usize, f64> = fixed_t
            .keys()
            .map(|n| (*n, sol.reaction[n].value()))
            .collect();
        for per_node in &sol.convective {
            for (n, q) in per_node {
                if let Some(f) = fixed_flow.get_mut(n) {
                    *f -= q.value();
                }
            }
        }
        let mut shares: BTreeMap<usize, f64> = BTreeMap::new();
        for tag in &fixed_tags {
            for &n in &tag_nodes[tag] {
                *shares.entry(n).or_default() += 1.0;
            }
        }
        let fixed_reactions = fixed_tags.iter().map(|tag| {
            let q: f64 = tag_nodes[tag]
                .iter()
                .map(|n| fixed_flow[n] / shares[n])
                .sum();
            (tag.to_string(), json!(q))
        });
        let convective_reactions = convection.iter().zip(&sol.convective).map(|(c, per_node)| {
            let q: f64 = per_node.values().map(|q| q.value()).sum();
            (c.face.clone(), json!(q))
        });
        let reactions: Map<String, Value> = fixed_reactions.chain(convective_reactions).collect();

        for (name, value) in [
            ("nodal.json", Value::from(nodal)),
            ("fields.json", Value::from(fields)),
            ("reactions.json", Value::from(reactions)),
        ] {
            let text =
                serde_json::to_vec_pretty(&value).map_err(|e| failed("json", e.to_string()))?;
            std::fs::write(run.dir.join(name), text)?;
        }
        let text = rumi_mesh::write_export_fields(
            mesh,
            run.id.as_str(),
            &[mesh_run.as_str()],
            &rumi_mesh::ExportFields {
                temperature: Some(&sol.temperature),
                displacement: None,
                stress: None,
                peak_tensile: None,
                reactions: &[],
                detail: export,
            },
        );
        std::fs::write(run.dir.join("export.json"), text)?;
        let vtk = rumi_mesh::write_vtk(mesh, Some(&sol.temperature), None);
        std::fs::write(run.dir.join("result.vtk"), vtk)?;
        Ok(())
    })();
    if let Err(e) = built {
        let _ = std::fs::remove_dir_all(&run.dir);
        return Err(e);
    }
    Ok(run.finish()?.id)
}

#[cfg(test)]
#[path = "../tests/tolerances.rs"]
mod tolerances;

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Point3;
    use rumi_predicates::{Orientation, orient3d};

    /// A run dir under `target/tmp` with a fixed name, removed (not created) so a rerun starts clean.
    fn fresh_dir(name: &str) -> std::path::PathBuf {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp")).join(name);
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A 1 mm cube in six positive Kuhn tets. Node `i` is the corner with bits (x, y, z) of `i`. Every face
    /// is one tag of two triangles, except z = 0, which is two tags of one triangle each sharing an edge.
    fn cube() -> VolumeMesh {
        let nodes: Vec<Point3> = (0..8)
            .map(|i| p((i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64))
            .collect();
        let mut tets = Vec::new();
        for perm in [
            [1, 2, 4],
            [1, 4, 2],
            [2, 1, 4],
            [2, 4, 1],
            [4, 1, 2],
            [4, 2, 1],
        ] {
            let a = perm[0];
            let mut t = [0, a, a + perm[1], 7];
            let o = |t: [usize; 4]| orient3d(nodes[t[0]], nodes[t[1]], nodes[t[2]], nodes[t[3]]);
            if o(t) == Orientation::Negative {
                t.swap(1, 2);
            }
            assert_eq!(o(t), Orientation::Positive);
            tets.push(t);
        }
        let quad = |q: [usize; 4]| vec![[q[0], q[1], q[2]], [q[0], q[2], q[3]]];
        let boundary = BTreeMap::from([
            ("t:z0a".to_string(), vec![[0, 1, 3]]),
            ("t:z0b".to_string(), vec![[0, 3, 2]]),
            ("t:z1".to_string(), quad([4, 5, 7, 6])),
            ("t:x0".to_string(), quad([0, 2, 6, 4])),
            ("t:x1".to_string(), quad([1, 3, 7, 5])),
            ("t:y0".to_string(), quad([0, 1, 5, 4])),
            ("t:y1".to_string(), quad([2, 3, 7, 6])),
        ]);
        VolumeMesh {
            nodes,
            regions: vec!["t".to_string(); tets.len()],
            tets,
            boundary,
            ..Default::default()
        }
    }

    #[test]
    fn fixed_nodes_on_bar_end_planes() {
        // oracle: property: every returned node lies on its plane and no node on a plane is left out;
        // the cube's z = 0 plane is the two tags z0a and z0b, nodes 0..4, and z = 1 is nodes 4..8.
        let mesh = cube();
        let plane = |z| FacePlane {
            axis: Axis::Z,
            at: Length::new(z),
        };
        let fixed = [
            (plane(0.0), Temperature::new(300.0)),
            (plane(1.0), Temperature::new(400.0)),
        ];
        let got = fixed_nodes(&mesh, &fixed).unwrap();
        assert_eq!(got.len(), 8);
        for (plane, t) in &fixed {
            for (n, node) in mesh.nodes.iter().enumerate() {
                assert_eq!(
                    got.get(&n) == Some(t),
                    plane.contains(node),
                    "node {n} at {node:?}"
                );
            }
        }
        let r = fixed_nodes(&mesh, &[(plane(0.5), Temperature::new(300.0))]);
        assert!(
            matches!(
                r,
                Err(Error::Failed {
                    what: "face selection",
                    ..
                })
            ),
            "{r:?}"
        );
    }

    /// One conductivity for the cube's one region `t`.
    fn k_t(k: f64) -> BTreeMap<String, Conductivity> {
        BTreeMap::from([("t".to_string(), Conductivity::new(k))])
    }

    fn read(path: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    #[test]
    fn cube_linear_profile_reactions_and_provenance() {
        let root = fresh_dir("rumi-thermal");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let plane = |z| FacePlane {
            axis: Axis::Z,
            at: Length::new(z),
        };
        let fixed = [
            (plane(0.0), Temperature::new(300.0)),
            (plane(1.0), Temperature::new(400.0)),
        ];
        let id = steady_run(
            &cube(),
            &mesh_run.id,
            &fixed,
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        )
        .expect("thermal run");
        let dir = root.join(id.as_str());

        for n in read(&dir.join("nodal.json")).as_array().unwrap() {
            let (z, t) = (n["xyz_mm"][2].as_f64().unwrap(), n["T_K"].as_f64().unwrap());
            assert!((t - (300.0 + 100.0 * z)).abs() <= tolerances::TEMPERATURE_K);
        }
        let fields = read(&dir.join("fields.json"));
        assert_eq!(fields.as_object().unwrap().len(), 7);
        assert_eq!(fields["t:z1"]["nodes"], json!([4, 5, 6, 7]));

        // Q = k A dT / L = 1 W/(m K) * 1e-6 m^2 * 100 K / 1e-3 m = 0.1 W, out at z = 0, in at z = 1.
        let r = read(&dir.join("reactions.json"));
        let r = r.as_object().unwrap();
        assert_eq!(r.len(), 3, "fixed tags only: {r:?}");
        let q = |t: &str| r[t].as_f64().unwrap();
        assert!((q("t:z0a") + q("t:z0b") + 0.1).abs() <= tolerances::HEAT_FLOW_REL * 0.1);
        assert!((q("t:z1") - 0.1).abs() <= tolerances::HEAT_FLOW_REL * 0.1);

        let m = Run::open(&root, &id).unwrap().manifest;
        assert_eq!(m.tool, "rumi-thermal");
        assert_eq!(m.upstream, vec![mesh_run.id]);
        assert!(m.inputs.contains_key("fixed") && m.inputs.contains_key("k"));

        // A different BC is a different run.
        let hotter = [fixed[0], (plane(1.0), Temperature::new(500.0))];
        let other = steady_run(
            &cube(),
            &m.upstream[0],
            &hotter,
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        );
        assert_ne!(other.unwrap(), id);
    }

    #[test]
    fn plane_that_selects_no_face_is_an_error() {
        let root = fresh_dir("rumi-thermal-none");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let off = FacePlane {
            axis: Axis::X,
            at: Length::new(0.5),
        };
        let fixed = [(off, Temperature::new(300.0))];
        let e = steady_run(
            &cube(),
            &mesh_run.id,
            &fixed,
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        );
        assert!(
            matches!(
                e,
                Err(Error::Failed {
                    what: "face selection",
                    ..
                })
            ),
            "{e:?}"
        );
    }

    #[test]
    fn uniform_source_splits_between_the_fixed_ends() {
        // Both ends at 300 K: every cube node is on an end, so T stays 300 K and each end's reaction is minus
        // the consistent load on its nodes, -q·V/2 by the cube's symmetry. q = 1e8 W/m³ in V = 1e-9 m³: 0.1 W.
        let root = fresh_dir("rumi-thermal-source");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let plane = |z| FacePlane {
            axis: Axis::Z,
            at: Length::new(z),
        };
        let t0 = Temperature::new(300.0);
        let fixed = [(plane(0.0), t0), (plane(1.0), t0)];
        let k = k_t(1.0);
        let q = HeatGeneration::new(1e8);
        let id = steady_run(&cube(), &mesh_run.id, &fixed, &k, q, &root).expect("thermal run");
        let dir = root.join(id.as_str());

        let r = read(&dir.join("reactions.json"));
        let r = r.as_object().unwrap();
        let flow = |t: &str| r[t].as_f64().unwrap();
        let half = -0.05;
        assert!((flow("t:z0a") + flow("t:z0b") - half).abs() <= tolerances::HEAT_FLOW_REL * 0.05);
        assert!((flow("t:z1") - half).abs() <= tolerances::HEAT_FLOW_REL * 0.05);

        // q is a run input: no source is a different run.
        let m = Run::open(&root, &id).unwrap().manifest;
        assert!(m.inputs.contains_key("q"));
        let none = steady_run(
            &cube(),
            &mesh_run.id,
            &fixed,
            &k,
            HeatGeneration::default(),
            &root,
        );
        assert_ne!(none.unwrap(), id);
    }

    #[test]
    fn region_without_a_material_is_an_error_naming_it() {
        let root = fresh_dir("rumi-thermal-nomat");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let mut mesh = cube();
        mesh.regions[0] = "glass".to_string();
        let plane = |z| FacePlane {
            axis: Axis::Z,
            at: Length::new(z),
        };
        let fixed = [
            (plane(0.0), Temperature::new(300.0)),
            (plane(1.0), Temperature::new(400.0)),
        ];
        let e = steady_run(
            &mesh,
            &mesh_run.id,
            &fixed,
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        );
        match e {
            Err(Error::Failed { detail, .. }) => assert!(detail.contains("glass"), "{detail}"),
            other => panic!("want Error::Failed naming glass, got {other:?}"),
        }
    }

    #[test]
    fn material_for_no_region_is_an_error_naming_it() {
        let root = fresh_dir("rumi-thermal-extramat");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let plane = |z| FacePlane {
            axis: Axis::Z,
            at: Length::new(z),
        };
        let fixed = [
            (plane(0.0), Temperature::new(300.0)),
            (plane(1.0), Temperature::new(400.0)),
        ];
        let mut k = k_t(1.0);
        k.insert("glas".to_string(), Conductivity::new(1.0));
        let e = steady_run(
            &cube(),
            &mesh_run.id,
            &fixed,
            &k,
            HeatGeneration::default(),
            &root,
        );
        match e {
            Err(Error::Failed { detail, .. }) => assert!(detail.contains("glas"), "{detail}"),
            other => panic!("want Error::Failed naming glas, got {other:?}"),
        }
    }

    fn convect(face: &str) -> Convection {
        Convection {
            face: face.to_string(),
            h: HeatTransferCoeff::new(10.0),
            ambient: Temperature::new(300.0),
        }
    }

    #[test]
    fn convection_on_an_unknown_face_is_an_error_naming_it() {
        let root = fresh_dir("rumi-thermal-conv");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let e = steady_run_with(
            &cube(),
            &mesh_run.id,
            &[],
            &[convect("t:z2")],
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        );
        match e {
            Err(Error::Failed { detail, .. }) => assert!(detail.contains("t:z2"), "{detail}"),
            other => panic!("want Error::Failed naming t:z2, got {other:?}"),
        }
    }

    #[test]
    fn convection_on_a_fixed_face_is_an_error_naming_it() {
        let root = fresh_dir("rumi-thermal-convfix");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let fixed = [(
            FacePlane {
                axis: Axis::Z,
                at: Length::new(1.0),
            },
            Temperature::new(400.0),
        )];
        let e = steady_run_with(
            &cube(),
            &mesh_run.id,
            &fixed,
            &[convect("t:z1")],
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        );
        match e {
            Err(Error::Failed { detail, .. }) => assert!(detail.contains("t:z1"), "{detail}"),
            other => panic!("want Error::Failed naming t:z1, got {other:?}"),
        }
    }

    #[test]
    fn convection_on_a_face_twice_is_an_error_naming_it() {
        // The rustdoc's invariant (the tags' flows sum to -∫ q dV) needs each tag counted once.
        let root = fresh_dir("rumi-thermal-convtwice");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let e = steady_run_with(
            &cube(),
            &mesh_run.id,
            &[],
            &[convect("t:z1"), convect("t:z1")],
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        );
        match e {
            Err(Error::Failed { detail, .. }) => assert!(detail.contains("t:z1"), "{detail}"),
            other => panic!("want Error::Failed naming t:z1, got {other:?}"),
        }
    }

    #[test]
    fn convection_on_a_wholly_fixed_face_is_an_error_naming_it() {
        // z = 0 and z = 1 fix all 8 nodes, so t:x0 lies in no fixed plane yet every node of it is fixed:
        // its h and T∞ would never enter the solve.
        let root = fresh_dir("rumi-thermal-convallfixed");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let fixed = [0.0, 1.0].map(|z| {
            (
                FacePlane {
                    axis: Axis::Z,
                    at: Length::new(z),
                },
                Temperature::new(400.0),
            )
        });
        let e = steady_run_with(
            &cube(),
            &mesh_run.id,
            &fixed,
            &[convect("t:x0")],
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        );
        match e {
            Err(Error::Failed { detail, .. }) => assert!(detail.contains("t:x0"), "{detail}"),
            other => panic!("want Error::Failed naming t:x0, got {other:?}"),
        }
    }

    #[test]
    fn convection_on_a_partly_fixed_face_is_allowed() {
        // The rustdoc: a tag partly fixed (an edge on a fixed tag) is allowed. t:x0 shares its z = 1 edge
        // (nodes 4, 6) with the fixed t:z1; its nodes 0 and 2 stay free.
        let root = fresh_dir("rumi-thermal-convedge");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let fixed = [(
            FacePlane {
                axis: Axis::Z,
                at: Length::new(1.0),
            },
            Temperature::new(400.0),
        )];
        let id = steady_run_with(
            &cube(),
            &mesh_run.id,
            &fixed,
            &[convect("t:x0")],
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        );
        assert!(id.is_ok(), "want Ok, got {id:?}");
    }

    #[test]
    fn convective_and_fixed_flows_balance_and_convection_is_a_run_input() {
        // Fixed at 400 K on z = 1, convection to 300 K on z = 0 (both its tags), no source: in steady state
        // the heat in through z = 1 leaves through z = 0, and the reactions of all three tags sum to zero.
        let root = fresh_dir("rumi-thermal-convbal");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let fixed = [(
            FacePlane {
                axis: Axis::Z,
                at: Length::new(1.0),
            },
            Temperature::new(400.0),
        )];
        let conv = [convect("t:z0a"), convect("t:z0b")];
        let q0 = HeatGeneration::default();
        let id = steady_run_with(&cube(), &mesh_run.id, &fixed, &conv, &k_t(1.0), q0, &root)
            .expect("thermal run");
        let dir = root.join(id.as_str());
        let r = read(&dir.join("reactions.json"));
        let r = r.as_object().unwrap();
        assert_eq!(r.len(), 3, "fixed and convective tags: {r:?}");
        let flow = |t: &str| r[t].as_f64().unwrap();
        let (into, out) = (flow("t:z1"), flow("t:z0a") + flow("t:z0b"));
        assert!(into > 0.0 && out < 0.0, "{r:?}");
        assert!(
            (into + out).abs() <= tolerances::HEAT_FLOW_REL * into,
            "{r:?}"
        );

        let m = Run::open(&root, &id).unwrap().manifest;
        assert!(m.inputs.contains_key("convection"));
        // No convection: the run's inputs are those of `steady_run`, so existing run ids stay.
        let plain = steady_run_with(&cube(), &mesh_run.id, &fixed, &[], &k_t(1.0), q0, &root)
            .expect("thermal run");
        assert_eq!(
            plain,
            steady_run(&cube(), &mesh_run.id, &fixed, &k_t(1.0), q0, &root).unwrap()
        );
        let m = Run::open(&root, &plain).unwrap().manifest;
        assert!(!m.inputs.contains_key("convection"));
    }

    #[test]
    fn on_mesh_is_the_meshed_run() {
        // The post-mesh half of `run_steady_meshed`, public: the same run id on the same mesh.
        // oracle: property: the run id is the ADR-0010 hash of the inputs, and the manifest's upstream is
        // the mesh run it was made on.
        let root = fresh_dir("rumi-thermal-onmesh");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let fixed = [(
            FacePlane {
                axis: Axis::Z,
                at: Length::new(1.0),
            },
            Temperature::new(400.0),
        )];
        let conv = [convect("t:z0a"), convect("t:z0b")];
        let q0 = HeatGeneration::default();
        let on_mesh =
            run_steady_on_mesh(&cube(), &mesh_run.id, &fixed, &conv, &k_t(1.0), q0, &root)
                .expect("thermal run");
        let inner = steady_run_with(&cube(), &mesh_run.id, &fixed, &conv, &k_t(1.0), q0, &root)
            .expect("thermal run");
        assert_eq!(on_mesh, inner);
        let m = Run::open(&root, &on_mesh).unwrap().manifest;
        assert_eq!(m.upstream, vec![mesh_run.id]);
    }

    #[test]
    fn a_repeated_steady_run_is_a_hit() {
        // oracle: property: the inputs alone fix the id, so a second call with the same inputs is the
        // complete run, unsolved, and the manifest records the mesh run's output hashes (spec E2-04).
        let root = fresh_dir("rumi-thermal-hit");
        let up = Run::start(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        std::fs::write(up.dir.join("mesh.msh"), b"cube").unwrap();
        let mesh_run = up.finish().unwrap();
        let fixed = [(
            FacePlane {
                axis: Axis::Z,
                at: Length::new(1.0),
            },
            Temperature::new(400.0),
        )];
        let q0 = HeatGeneration::default();
        let first = steady_run(&cube(), &mesh_run.id, &fixed, &k_t(1.0), q0, &root).unwrap();
        let dir = root.join(first.as_str());
        let m = Run::open(&root, &first).unwrap().manifest;
        assert!(m.outputs.contains_key("nodal.json"), "{:?}", m.outputs);
        assert_eq!(
            m.upstream_outputs[mesh_run.id.as_str()],
            mesh_run.manifest.outputs
        );
        let before = std::fs::read(dir.join("nodal.json")).unwrap();
        // A mesh that would solve to other temperatures: a hit does not solve, so the files stay.
        let mut moved = cube();
        moved.nodes[0].x = Length::new(0.25);
        let again = steady_run(&moved, &mesh_run.id, &fixed, &k_t(1.0), q0, &root).unwrap();
        assert_eq!(again, first);
        assert_eq!(std::fs::read(dir.join("nodal.json")).unwrap(), before);
    }

    #[test]
    fn convection_order_does_not_change_the_run_id() {
        // ADR-0010: a run id is the hash of its inputs, and the same convections in either order are the
        // same inputs.
        let root = fresh_dir("rumi-thermal-convorder");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let q0 = HeatGeneration::default();
        let run = |conv: &[Convection]| {
            steady_run_with(&cube(), &mesh_run.id, &[], conv, &k_t(1.0), q0, &root)
                .expect("thermal run")
        };
        assert_eq!(
            run(&[convect("t:z0a"), convect("t:z1")]),
            run(&[convect("t:z1"), convect("t:z0a")])
        );
    }

    #[test]
    fn two_materials_for_no_region_are_one_error_naming_both() {
        let root = fresh_dir("rumi-thermal-extramat2");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let plane = |z| FacePlane {
            axis: Axis::Z,
            at: Length::new(z),
        };
        let fixed = [
            (plane(0.0), Temperature::new(300.0)),
            (plane(1.0), Temperature::new(400.0)),
        ];
        let mut k = k_t(1.0);
        k.insert("glas".to_string(), Conductivity::new(1.0));
        k.insert("metl".to_string(), Conductivity::new(1.0));
        let e = steady_run(
            &cube(),
            &mesh_run.id,
            &fixed,
            &k,
            HeatGeneration::default(),
            &root,
        );
        match e {
            Err(Error::Failed { what, detail }) => {
                assert_eq!(what, "material");
                assert!(detail.contains("glas, metl"), "{detail}");
            }
            other => panic!("want one Error::Failed naming glas and metl, got {other:?}"),
        }
    }

    #[test]
    fn negative_h_is_an_error_naming_the_face() {
        // A negative h moves heat from cold to hot (a small |h| still factors; a large one fails as
        // Singular, naming the wrong cause). A non-finite h is rejected the same way.
        let root = fresh_dir("rumi-thermal-negh");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let fixed = [(
            FacePlane {
                axis: Axis::Z,
                at: Length::new(1.0),
            },
            Temperature::new(400.0),
        )];
        for (h, why) in [(-1.0, "is negative"), (f64::NAN, "is not finite")] {
            let c = Convection {
                h: HeatTransferCoeff::new(h),
                ..convect("t:x0")
            };
            let e = steady_run_with(
                &cube(),
                &mesh_run.id,
                &fixed,
                &[c],
                &k_t(1.0),
                HeatGeneration::default(),
                &root,
            );
            match e {
                Err(Error::Failed { what, detail }) => {
                    assert_eq!(what, "convection");
                    let want = format!("face t:x0: h = {h} W/(m²·K) {why}");
                    assert_eq!(detail, want);
                }
                other => panic!("want Error::Failed on convection naming t:x0, got {other:?}"),
            }
        }
    }
}
