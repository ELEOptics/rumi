//! Steady heat conduction: a STEP part in, nodal temperatures on tagged faces out, as a provenance run.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rumi_core::{
    Conductivity, Error, HeatFlow, HeatFlux, HeatGeneration, HeatTransferCoeff, Length, Point3,
    Temperature,
};
pub use rumi_fem::{ConductivityTensor, MaterialFrame, Tie};
use rumi_jobs::Run;
pub use rumi_jobs::RunId;
use rumi_mesh::VolumeMesh;
pub use rumi_mesh::{Axis, ExportDetail, FacePlane};
pub use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use serde_json::{Map, Value, json};

mod transient;
pub use transient::{TransientRunInput, run_transient_meshed, run_transient_on_mesh};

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

/// A heat flux on one boundary face: the heat flow `q` per unit area enters the body through it.
#[derive(Debug, Clone, PartialEq)]
pub struct Flux {
    /// The boundary tag it applies to, as in `fields.json`.
    pub face: String,
    /// The flux into the body; negative takes heat out.
    pub q: HeatFlux,
}

/// A power on one boundary face: the heat flow `p` enters the body through it, spread uniformly over
/// the face's mesh area (the flux `p / A`).
#[derive(Debug, Clone, PartialEq)]
pub struct Power {
    /// The boundary tag it applies to, as in `fields.json`.
    pub face: String,
    /// The heat flow into the body; negative takes heat out.
    pub p: HeatFlow,
}

/// A heat source given as a field on a regular grid (absorbed power per volume, from the optical side):
/// the value at grid point `(i, j, k)` is `values[i + counts[0] * (j + counts[1] * k)]` (x fastest), at
/// `origin + (i, j, k) * spacing` in the frame of the geometry. A steady run samples it at each mesh node
/// by trilinear interpolation and adds it to the uniform source.
#[derive(Debug, Clone, PartialEq)]
pub struct HeatField {
    /// The grid point `(0, 0, 0)`.
    pub origin: Point3,
    /// The distance between grid planes along x, y and z; each positive.
    pub spacing: [Length; 3],
    /// How many grid points along x, y and z; each at least 2.
    pub counts: [usize; 3],
    /// The source at every grid point, x fastest: `counts[0] * counts[1] * counts[2]` values.
    pub values: Vec<HeatGeneration>,
}

impl HeatField {
    /// Checks the grid: each count at least 2, each spacing positive and finite, a finite origin, one
    /// finite value per grid point. `Error::Failed` (`heat source`) says which fails. The run makes this
    /// check itself; a caller makes it first to refuse a request before it meshes anything.
    ///
    /// # Errors
    ///
    /// `Error::Failed` (`heat source`) naming the count, spacing, origin, value count or value at fault.
    pub fn check(&self) -> Result<(), Error> {
        let bad = |detail: String| Error::Failed {
            what: "heat source",
            detail,
        };
        if let Some(c) = self.counts.iter().find(|&&c| c < 2) {
            let detail = format!(
                "counts {:?}: {c} points along an axis, want 2 or more",
                self.counts
            );
            return Err(bad(detail));
        }
        let spacing = self.spacing.map(|d| d.value());
        if spacing.iter().any(|d| !d.is_finite() || *d <= 0.0) {
            return Err(bad(format!(
                "spacing {spacing:?} mm: want finite and positive"
            )));
        }
        let origin = [self.origin.x, self.origin.y, self.origin.z].map(|c| c.value());
        if origin.iter().any(|c| !c.is_finite()) {
            return Err(bad(format!("origin {origin:?} mm is not finite")));
        }
        let points = self
            .counts
            .iter()
            .try_fold(1_usize, |n, &c| n.checked_mul(c))
            .ok_or_else(|| bad(format!("counts {:?} overflow", self.counts)))?;
        if self.values.len() != points {
            let detail = format!(
                "{} values for {:?} grid points ({points})",
                self.values.len(),
                self.counts
            );
            return Err(bad(detail));
        }
        if let Some(i) = self.values.iter().position(|v| !v.value().is_finite()) {
            return Err(bad(format!("value {i} is not finite")));
        }
        Ok(())
    }

    /// The source at `p` by trilinear interpolation between the eight grid points around it, on a grid
    /// that passed [`HeatField::check`]. `None` when `p` is outside the grid's box by more than
    /// `rumi_core::tolerance::COINCIDENT` along an axis; within it, `p` takes the box's nearest point (a
    /// node on the part's bounding plane is on the grid's last plane up to round-off, the case that
    /// constant is for).
    fn sample(&self, p: Point3) -> Option<HeatGeneration> {
        let slack = rumi_core::tolerance::COINCIDENT.length().value();
        let (p, origin) = (
            [p.x, p.y, p.z].map(|c| c.value()),
            [self.origin.x, self.origin.y, self.origin.z].map(|c| c.value()),
        );
        // Per axis: the lower grid index and the fraction of the way to the next.
        let mut cell = [(0_usize, 0.0_f64); 3];
        for c in 0..3 {
            let (d, last) = (self.spacing[c].value(), (self.counts[c] - 1) as f64);
            let along = p[c] - origin[c];
            if along < -slack || along > last * d + slack {
                return None;
            }
            let t = (along / d).clamp(0.0, last);
            let i = (t.floor() as usize).min(self.counts[c] - 2);
            cell[c] = (i, t - i as f64);
        }
        let [nx, ny, _] = self.counts;
        let mut q = 0.0;
        for corner in 0..8_usize {
            let mut weight = 1.0;
            let mut index = [0; 3];
            for c in 0..3 {
                let (i, f) = cell[c];
                let up = (corner >> c) & 1;
                weight *= if up == 1 { f } else { 1.0 - f };
                index[c] = i + up;
            }
            q += weight * self.values[index[0] + nx * (index[1] + ny * index[2])].value();
        }
        Some(HeatGeneration::new(q))
    }
}

/// The loads of a steady run, as [`run_steady_on_mesh`] takes them one by one, and the loads by face
/// name of roadmap row `loads-by-face`. Each of `fixed_faces`, `flux`, `power` and `source` is a run
/// input only when given, so a run without them keeps the id [`run_steady_meshed`] gives.
///
/// A name no boundary tag has is `Error::Failed` (`face selection`) listing the known tags. A face with
/// a flux twice, or a power twice, and a flux or power on a face whose every node is fixed (it would
/// never enter the solve) are `Error::Failed` (`face selection`); a flux, a power and a film may share a
/// face. A non-finite flux or power is `Error::Failed` (`flux`, `power`).
///
/// `reactions.json` maps each tag to the heat flow into the body through it, in W: a fixed tag the flow
/// that holds its temperature, a convective tag its convective flow, a flux or power tag the heat it
/// puts in (`q` times the tag's mesh area, or `p`); a tag that is convective and has a flux or a power
/// holds their sum. The file's values sum to minus the heat generated.
#[derive(Debug, Clone, Copy)]
pub struct SteadyLoads<'a> {
    /// Every boundary face in each plane is held at its temperature.
    pub fixed: &'a [(FacePlane, Temperature)],
    /// Every node of each named boundary face (a tag, of any shape) is held at its temperature. A node
    /// given two different temperatures, by names or by a name and a plane, is `Error::Failed`
    /// (`face selection`).
    pub fixed_faces: &'a [(String, Temperature)],
    /// Convective faces.
    pub convection: &'a [Convection],
    /// Flux faces. On a curved face the flux acts on the mesh's flat triangles, so the heat it puts in
    /// is `q` times their area, a little under `q` times the true area.
    pub flux: &'a [Flux],
    /// Power faces: each puts in exactly its `p`, as the uniform flux `p / A` over the tag's mesh area.
    pub power: &'a [Power],
    /// Region name to conductivity.
    pub k: &'a BTreeMap<String, Conductivity>,
    /// The uniform heat source.
    pub q: HeatGeneration,
    /// A heat source given as a field, added to `q` at every mesh node. A mesh node outside the grid
    /// is `Error::Failed` (`heat source`) naming it: a silent zero would hide a frame error.
    pub source: Option<&'a HeatField>,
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

/// [`run_steady_meshed_exporting`] with conductivity tensors (roadmap row `materials-2`, R14;
/// ADR-0065): `tensors` maps a region name to its [`ConductivityTensor`], a symmetric conductivity in a
/// material frame (heat flux `q = −K ∇T`). A region is isotropic unless it is there: every region of
/// the mesh is in exactly one of `loads.k` and `tensors`. A region in neither, or a key
/// of either naming no region, is `Error::Failed` (`material`) naming it. A region in both is
/// `Error::Failed` (`conductivity tensor`), and so
/// is a tensor that fails [`ConductivityTensor::check`] (not symmetric, not positive definite, a frame
/// that is not orthonormal and right-handed), naming the region, before the run starts.
///
/// The tensors are a run input (`conductivity_tensor`) only when the map is not empty, so with an empty
/// map this is [`run_steady_meshed_exporting`]'s run, id and files. With a tensor every region is
/// solved through `rumi_fem::solve_conduction_general` (an isotropic region as `k` times the identity).
pub fn run_steady_meshed_general(
    step: &Path,
    spec: &MeshSpec,
    loads: &SteadyLoads,
    export: ExportDetail,
    tensors: &BTreeMap<String, ConductivityTensor>,
    runs_root: &Path,
) -> Result<RunId, Error> {
    run_steady_meshed_joined(step, spec, loads, export, tensors, &[], runs_root)
}

/// [`run_steady_meshed_general`] on a mesh already made by any mesher, as [`run_steady_on_mesh`] is to
/// [`run_steady_meshed`].
pub fn run_steady_on_mesh_general(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    loads: &SteadyLoads,
    export: ExportDetail,
    tensors: &BTreeMap<String, ConductivityTensor>,
    runs_root: &Path,
) -> Result<RunId, Error> {
    run_steady_on_mesh_joined(mesh, mesh_run, loads, export, tensors, &[], runs_root)
}

/// A thermal joint between two regions of a bonded mesh (roadmap row `interface-layers`, ADR-0067): the
/// conductance `h` across their interface, the heat flow per unit area `h (T_a − T_b)` from `between[0]`
/// (side a) to `between[1]` (side b).
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// The two regions, a then b: b's side of the interface gets the new node ids.
    pub between: [String; 2],
    /// The joint's conductance, W/(m²·K), positive and finite.
    pub h: HeatTransferCoeff,
}

/// [`run_steady_meshed_general`] with joints (roadmap row `interface-layers`, ADR-0067): the mesh is split
/// along each joint's interface in the order listed (`rumi_mesh::split_interfaces`; region b of each gets
/// its own copy of the interface's nodes, appended), solved with each joint's conductance
/// (`rumi_fem::solve_conduction_joined`), and every file is written on the split mesh: the original node
/// ids keep their meaning and the copies follow them, so `nodal.json`, `result.vtk` and `export.json`
/// hold more nodes and a face or region on a joint's side b names b's copies. `interfaces.json` lists
/// each split (`rumi_mesh::SplitRecord`: `a`, `b`, `first`, `copied`) with `h_W_m2K` and `heat_flow_W`
/// (through the joint from a to b). `joints` is the run input `joints` only when not empty, so with none
/// this is [`run_steady_meshed_general`]'s run, id and files. A joint with an `h` that is not positive
/// and finite, or whose interface cannot be split (an unknown region, two regions that do not touch, a
/// third region on its rim, regions that also touch outside the interface, a pair listed twice), is
/// `Error::Failed` (`joint`) before the run starts. Joints on a mesh with hexes or wedges are
/// `Error::NotImplemented`, before the split.
pub fn run_steady_meshed_joined(
    step: &Path,
    spec: &MeshSpec,
    loads: &SteadyLoads,
    export: ExportDetail,
    tensors: &BTreeMap<String, ConductivityTensor>,
    joints: &[Joint],
    runs_root: &Path,
) -> Result<RunId, Error> {
    let (mesh_run, mesh) =
        rumi_mesh_gmsh::mesh_step_spec(step, spec, runs_root).map_err(|e| Error::Failed {
            what: "gmsh",
            detail: e.to_string(),
        })?;
    steady_run_general(
        &mesh,
        &mesh_run.id,
        loads,
        export,
        tensors,
        joints,
        &[],
        runs_root,
    )
}

/// [`run_steady_meshed_joined`] on a mesh already made by any mesher, as [`run_steady_on_mesh`] is to
/// [`run_steady_meshed`].
pub fn run_steady_on_mesh_joined(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    loads: &SteadyLoads,
    export: ExportDetail,
    tensors: &BTreeMap<String, ConductivityTensor>,
    joints: &[Joint],
    runs_root: &Path,
) -> Result<RunId, Error> {
    steady_run_general(
        mesh,
        mesh_run,
        loads,
        export,
        tensors,
        joints,
        &[],
        runs_root,
    )
}

/// [`run_steady_on_mesh_joined`] plus ties (plan 3227, ADR-0079): each [`Tie`] becomes
/// `rumi_fem::tie_rows` (one component, `Tri3`: conduction solves on the corner nodes, a Tet10 mesh's
/// included), so each node of a tie's slave tag takes the temperature interpolated on the master tag's
/// faces (triangles and quads) and carries no reaction of its own: its heat residual moves to the masters that hold a
/// reaction (`rumi_fem::solve_conduction_constrained`). The ties are looked up on the mesh as split by
/// `joints`. `ties` is the run input `ties` (slave and master names, in order) only when not empty, so
/// with none this is [`run_steady_on_mesh_joined`]'s run, id and files.
///
/// Refused as `Error::Failed` (`tie`) before the run starts, with no run left: a slave node a fixed face or
/// plane also holds (`slave node <i> of tie <slave>→<master> is also held by fixed face <tag>`), a node
/// the slave of two ties (naming both), and what `rumi_fem::tie_rows` refuses (a slave off every master
/// face's plane by more than `COINCIDENT` or beside every master face by more than the tie's reach, `TIE_REACH`
/// times the nearest edge; a tag the mesh lacks; a node on both tags); a row clash the solve finds names the ties of both
/// rows. A master quad is interpolated bilinearly. `Error::NotImplemented`: ties with `tensors`, and a master
/// quad off its plane by more than `COINCIDENT` (row AY).
#[allow(clippy::too_many_arguments)] // the issue's signature: the joined run's arguments plus `ties`
pub fn run_steady_on_mesh_tied(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    loads: &SteadyLoads,
    export: ExportDetail,
    tensors: &BTreeMap<String, ConductivityTensor>,
    joints: &[Joint],
    ties: &[Tie],
    runs_root: &Path,
) -> Result<RunId, Error> {
    steady_run_general(
        mesh, mesh_run, loads, export, tensors, joints, ties, runs_root,
    )
}

/// Every region's conductivity as a tensor, and the run input `tensors` makes: the isotropic regions of
/// `k` as `k` times the identity beside the regions of `tensors`. The refusals are
/// [`run_steady_meshed_general`]'s. Called only with a non-empty `tensors`.
fn tensors_by_region(
    mesh: &VolumeMesh,
    k: &BTreeMap<String, Conductivity>,
    tensors: &BTreeMap<String, ConductivityTensor>,
) -> Result<(BTreeMap<String, ConductivityTensor>, Vec<u8>), Error> {
    let failed = |detail: String| Error::Failed {
        what: "conductivity tensor",
        detail,
    };
    let both: Vec<&str> = tensors
        .keys()
        .filter(|region| k.contains_key(*region))
        .map(String::as_str)
        .collect();
    if !both.is_empty() {
        return Err(failed(format!(
            "regions with both a conductivity and a conductivity tensor: {}",
            both.join(", ")
        )));
    }
    let mut by_region: BTreeMap<String, ConductivityTensor> = k
        .iter()
        .map(|(region, k)| (region.clone(), ConductivityTensor::isotropic(*k)))
        .collect();
    by_region.extend(tensors.iter().map(|(region, t)| (region.clone(), *t)));
    // One error naming every region with no conductivity and every key naming no region.
    rumi_mesh::per_region(mesh, &by_region, "conductivity or conductivity tensor")?;
    let mut input = Map::new();
    for (region, t) in tensors {
        t.check().map_err(|e| failed(format!("{region}: {e}")))?;
        let frame = [t.frame.x, t.frame.y, t.frame.z].map(|axis| axis.map(|c| c.value()));
        input.insert(
            region.clone(),
            json!({"k_W_mK": t.k.map(|row| row.map(|c| c.value())), "frame": frame}),
        );
    }
    let bytes = serde_json::to_vec(&input).map_err(|e| Error::Failed {
        what: "json",
        detail: e.to_string(),
    })?;
    Ok((by_region, bytes))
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
/// (`face selection`). A tag's quads count with its triangles (ADR-0088). This is the
/// selection the steady runs solve with.
pub fn fixed_nodes(
    mesh: &VolumeMesh,
    fixed: &[(FacePlane, Temperature)],
) -> Result<BTreeMap<usize, Temperature>, Error> {
    fixed_selection(mesh, fixed, &[]).map(|(nodes, _)| nodes)
}

/// The known boundary tags, for an error that names a face no tag has.
fn known_tags(mesh: &VolumeMesh) -> String {
    let tags: Vec<&str> = mesh.boundary.keys().map(String::as_str).collect();
    tags.join(", ")
}

/// Each boundary tag's distinct corner nodes, its triangles' and its quads' (ADR-0088).
fn tag_nodes(mesh: &VolumeMesh) -> BTreeMap<&str, BTreeSet<usize>> {
    mesh.face_tags()
        .into_iter()
        .map(|tag| (tag, mesh.face_nodes(tag, false).into_iter().collect()))
        .collect()
}

/// A film, flux or power on a tag with quads: its quads would be silently missing from the load.
fn refuse_quad_load(mesh: &VolumeMesh, tag: &str, load: &'static str) -> Result<(), Error> {
    if mesh.boundary_quads.get(tag).is_some_and(|q| !q.is_empty()) {
        return Err(Error::NotImplemented { what: load });
    }
    Ok(())
}

/// [`fixed_nodes`] and the tags it selected, in plane order, then the tags `fixed_faces` names (each
/// once, in order): every node of each named tag is held at its temperature too.
fn fixed_selection<'a>(
    mesh: &'a VolumeMesh,
    fixed: &[(FacePlane, Temperature)],
    fixed_faces: &[(String, Temperature)],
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
    for (name, t) in fixed_faces {
        let Some((&tag, nodes)) = tag_nodes.get_key_value(name.as_str()) else {
            let detail = format!(
                "fixed temperature on {name}, which no boundary face has; known: {}",
                known_tags(mesh)
            );
            return Err(failed("face selection", detail));
        };
        if !fixed_tags.contains(&tag) {
            fixed_tags.push(tag);
        }
        for &n in nodes {
            if fixed_t.insert(n, *t).is_some_and(|old| old != *t) {
                let detail = format!("node {n} is fixed at two temperatures (face {name})");
                return Err(failed("face selection", detail));
            }
        }
    }
    Ok((fixed_t, fixed_tags))
}

/// The films of `convection` as solver faces: each tag must exist, appear once, have a finite non-negative
/// `h` and a node `fixed_t` does not hold. Shared by the steady and the transient run, so a face is checked
/// exactly the same in both.
fn convective_faces(
    mesh: &VolumeMesh,
    convection: &[Convection],
    fixed_t: &BTreeMap<usize, Temperature>,
) -> Result<Vec<rumi_fem::ConvectiveFace>, Error> {
    let failed = |what, detail: String| Error::Failed { what, detail };
    let mut faces = Vec::with_capacity(convection.len());
    let mut convective: BTreeSet<&str> = BTreeSet::new();
    for c in convection {
        if !convective.insert(c.face.as_str()) {
            return Err(failed(
                "face selection",
                format!("{} is convective twice", c.face),
            ));
        }
        refuse_quad_load(mesh, &c.face, "convection on a face with quads (plan 3390)")?;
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
    Ok(faces)
}

/// The `fixed` planes as the run hashes them.
fn fixed_input(fixed: &[(FacePlane, Temperature)]) -> Result<Vec<u8>, Error> {
    let list: Vec<Value> = fixed
        .iter()
        .map(|(p, t)| json!({"axis": format!("{:?}", p.axis), "at_mm": p.at.value(), "T_K": t.value()}))
        .collect();
    serde_json::to_vec(&list).map_err(|e| Error::Failed {
        what: "json",
        detail: e.to_string(),
    })
}

/// A per-region property (conductivity, density, specific heat) as the run hashes it.
fn region_input<T: Copy>(m: &BTreeMap<String, T>, value: fn(T) -> f64) -> Result<Vec<u8>, Error> {
    let map: Map<String, Value> = m
        .iter()
        .map(|(r, &c)| (r.clone(), json!(value(c))))
        .collect();
    serde_json::to_vec(&map).map_err(|e| Error::Failed {
        what: "json",
        detail: e.to_string(),
    })
}

/// The films as the run hashes them: in face order, so the order a caller lists them in does not change the
/// run id (names are distinct, so the order is total; one convection hashes as before).
fn convection_input(convection: &[Convection]) -> Result<Vec<u8>, Error> {
    let mut by_face: Vec<&Convection> = convection.iter().collect();
    by_face.sort_by(|a, b| a.face.cmp(&b.face));
    let list: Vec<Value> = by_face
        .iter()
        .map(|c| json!({"face": c.face, "h_W_m2K": c.h.value(), "ambient_K": c.ambient.value()}))
        .collect();
    serde_json::to_vec(&list).map_err(|e| Error::Failed {
        what: "json",
        detail: e.to_string(),
    })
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
        fixed_faces: &[],
        convection,
        flux: &[],
        power: &[],
        k,
        q,
        source: None,
    };
    steady_run_exporting(mesh, mesh_run, &loads, ExportDetail::Faces, runs_root)
}

/// Everything after meshing, every region isotropic.
fn steady_run_exporting(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    loads: &SteadyLoads,
    export: ExportDetail,
    runs_root: &Path,
) -> Result<RunId, Error> {
    steady_run_general(
        mesh,
        mesh_run,
        loads,
        export,
        &BTreeMap::new(),
        &[],
        &[],
        runs_root,
    )
}

/// Everything after meshing: select, solve, write the run. `tensors` empty is the isotropic run, to the
/// bit; otherwise every region is solved as a tensor (ADR-0065).
#[allow(clippy::too_many_arguments)]
fn steady_run_general(
    mesh: &VolumeMesh,
    mesh_run: &RunId,
    loads: &SteadyLoads,
    export: ExportDetail,
    tensors: &BTreeMap<String, ConductivityTensor>,
    joints: &[Joint],
    ties: &[Tie],
    runs_root: &Path,
) -> Result<RunId, Error> {
    let failed = |what, detail: String| Error::Failed { what, detail };
    if !ties.is_empty() && !tensors.is_empty() {
        return Err(Error::NotImplemented {
            what: "a tie with a conductivity tensor (plan 3227: the tensor hub carries no rows)",
        });
    }
    // Joints (ADR-0067): the mesh split along each in request order, and everything below on the split
    // mesh. With none, the mesh as given: the run as before, to the bit.
    let split_mesh;
    let mut interfaces = Vec::new();
    let mut joints_bytes = Vec::new();
    let mesh = if joints.is_empty() {
        mesh
    } else {
        // `split_interfaces` reads tets only, and would fail with a text about them.
        if !mesh.pyramids.is_empty() {
            return Err(Error::NotImplemented {
                what: "a joint on a mesh with pyramids",
            });
        }
        if !mesh.is_all_tets() {
            return Err(Error::NotImplemented {
                what: "a joint on a mesh with hexes or wedges",
            });
        }
        for j in joints {
            let h = j.h.value();
            if !h.is_finite() || h <= 0.0 {
                let [a, b] = &j.between;
                let detail = format!("joint {a}|{b}: h = {h} W/(m²·K) is not positive and finite");
                return Err(failed("joint", detail));
            }
        }
        let pairs: Vec<[&str; 2]> = joints
            .iter()
            .map(|j| [j.between[0].as_str(), j.between[1].as_str()])
            .collect();
        let (split, split_interfaces) = rumi_mesh::split_interfaces(mesh, &pairs)
            .map_err(|e| failed("joint", e.to_string()))?;
        check_split(&split, &split_interfaces)?;
        split_mesh = split;
        interfaces = split_interfaces;
        let listed: Vec<Value> = joints
            .iter()
            .map(|j| json!({"between": j.between, "h_W_m2K": j.h.value()}))
            .collect();
        joints_bytes = serde_json::to_vec(&listed).map_err(|e| failed("json", e.to_string()))?;
        &split_mesh
    };
    let &SteadyLoads {
        fixed,
        fixed_faces,
        convection,
        flux,
        power,
        k,
        q,
        source,
    } = loads;
    let by_region;
    let (k_tet, tensor_tet, tensor_bytes) = if tensors.is_empty() {
        let k_tet = rumi_mesh::per_region(mesh, k, "conductivity")?;
        (k_tet, Vec::new(), None)
    } else {
        let (all, bytes) = tensors_by_region(mesh, k, tensors)?;
        by_region = all;
        let per_tet: Vec<&ConductivityTensor> =
            mesh.regions.iter().map(|r| &by_region[r]).collect();
        (Vec::new(), per_tet, Some(bytes))
    };
    let tag_nodes = tag_nodes(mesh);
    let (fixed_t, fixed_tags) = fixed_selection(mesh, fixed, fixed_faces)?;

    let tie_rows = tie_constraints(mesh, ties, &fixed_t, &fixed_tags, &tag_nodes)?;

    let faces = convective_faces(mesh, convection, &fixed_t)?;

    // Flux faces, then power faces as the uniform flux p / A: `Conduction::flux` is in this order.
    let mut flux_faces = Vec::with_capacity(flux.len() + power.len());
    let loaded = flux
        .iter()
        .map(|f| ("flux", &f.face, f.q.value()))
        .chain(power.iter().map(|p| ("power", &p.face, p.p.value())));
    let mut seen: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (what, face, value) in loaded {
        if !seen.insert((what, face.as_str())) {
            let detail = format!("{face} has a {what} twice");
            return Err(failed("face selection", detail));
        }
        let what_quads = if what == "flux" {
            "flux on a face with quads (plan 3390)"
        } else {
            "power on a face with quads (plan 3390)"
        };
        refuse_quad_load(mesh, face, what_quads)?;
        let Some(triangles) = mesh.boundary.get(face) else {
            let detail = format!(
                "{what} on {face}, which no boundary face has; known: {}",
                known_tags(mesh)
            );
            return Err(failed("face selection", detail));
        };
        if !value.is_finite() {
            let unit = if what == "flux" { "W/m²" } else { "W" };
            let detail = format!("face {face}: {value} {unit} is not finite");
            return Err(failed(what, detail));
        }
        // As for convection: on a tag whose every node is fixed the load never enters the solve.
        if triangles.iter().flatten().all(|n| fixed_t.contains_key(n)) {
            let detail = format!("{face} is both fixed and has a {what}");
            return Err(failed("face selection", detail));
        }
        let q = if what == "flux" {
            value
        } else {
            // mm² to m².
            let area = rumi_fem::face_area(mesh, triangles).value() * 1e-6;
            if area.is_nan() || area <= 0.0 {
                let detail = format!("power on {face}, whose mesh area is {area} m²");
                return Err(failed("face selection", detail));
            }
            value / area
        };
        flux_faces.push(rumi_fem::FluxFace {
            triangles: triangles.clone(),
            q: HeatFlux::new(q),
        });
    }
    // The source at every node: the uniform q plus the field there.
    let mut source_at = vec![q; mesh.nodes.len()];
    if let Some(field) = source {
        field.check()?;
        for (n, (at, p)) in source_at.iter_mut().zip(&mesh.nodes).enumerate() {
            let Some(more) = field.sample(*p) else {
                let last: [f64; 3] = std::array::from_fn(|c| {
                    (field.counts[c] - 1) as f64 * field.spacing[c].value()
                });
                let detail = format!(
                    "node {n} at ({}, {}, {}) mm is outside the source grid, which spans \
                     ({}, {}, {}) mm from its origin ({}, {}, {}) mm; is the grid in the geometry's frame?",
                    p.x.value(),
                    p.y.value(),
                    p.z.value(),
                    last[0],
                    last[1],
                    last[2],
                    field.origin.x.value(),
                    field.origin.y.value(),
                    field.origin.z.value(),
                );
                return Err(failed("heat source", detail));
            };
            *at = HeatGeneration::new(at.value() + more.value());
        }
    }

    let fixed_bytes = fixed_input(fixed)?;
    let k_bytes = region_input(k, Conductivity::value)?;
    let q_bytes = q.value().to_string();
    let convection_bytes = convection_input(convection)?;
    let mut inputs: Vec<(&str, &[u8])> = vec![
        ("fixed", &fixed_bytes),
        ("k", &k_bytes),
        ("q", q_bytes.as_bytes()),
    ];
    // Only when given, so a run with no convection keeps the id it had before convection existed.
    if !convection.is_empty() {
        inputs.push(("convection", &convection_bytes));
    }
    // The loads by face name and the source field (row `loads-by-face`), each only when given and each
    // list hashed in face order, as convection is.
    let by_name = |items: Vec<(&str, f64)>, key: &str| -> Result<Vec<u8>, Error> {
        let mut items = items;
        items.sort_by(|a, b| a.0.cmp(b.0).then(a.1.total_cmp(&b.1)));
        let list: Vec<Value> = items
            .iter()
            .map(|(face, value)| json!({"face": face, key: value}))
            .collect();
        serde_json::to_vec(&list).map_err(|e| failed("json", e.to_string()))
    };
    let fixed_faces_bytes = by_name(
        fixed_faces
            .iter()
            .map(|(face, t)| (face.as_str(), t.value()))
            .collect(),
        "T_K",
    )?;
    let flux_bytes = by_name(
        flux.iter()
            .map(|f| (f.face.as_str(), f.q.value()))
            .collect(),
        "q_W_m2",
    )?;
    let power_bytes = by_name(
        power
            .iter()
            .map(|p| (p.face.as_str(), p.p.value()))
            .collect(),
        "p_W",
    )?;
    let source_bytes = match source {
        Some(field) => {
            let value = json!({
                "origin_mm": [field.origin.x.value(), field.origin.y.value(), field.origin.z.value()],
                "spacing_mm": field.spacing.map(|d| d.value()),
                "counts": field.counts,
                "q_W_m3": field.values.iter().map(|v| v.value()).collect::<Vec<_>>(),
            });
            serde_json::to_vec(&value).map_err(|e| failed("json", e.to_string()))?
        }
        None => Vec::new(),
    };
    for (name, bytes, given) in [
        ("fixed_faces", &fixed_faces_bytes, !fixed_faces.is_empty()),
        ("flux", &flux_bytes, !flux.is_empty()),
        ("power", &power_bytes, !power.is_empty()),
        ("source", &source_bytes, source.is_some()),
    ] {
        if given {
            inputs.push((name, bytes));
        }
    }
    // The conductivity tensors, only when given: a run without them keeps the id it had before
    // `materials-2`.
    if let Some(bytes) = &tensor_bytes {
        inputs.push(("conductivity_tensor", bytes));
    }
    // The joints, only when given (in request order: it numbers the copies), so a run without them keeps
    // the id it had before `interface-layers`.
    if !joints.is_empty() {
        inputs.push(("joints", &joints_bytes));
    }
    // The ties, only when given (in order), so a run without them keeps its id.
    let ties_list: Vec<Value> = ties
        .iter()
        .map(|t| json!({"slave": t.slave, "master": t.master}))
        .collect();
    let ties_bytes = serde_json::to_vec(&ties_list).map_err(|e| failed("json", e.to_string()))?;
    if !ties.is_empty() {
        inputs.push(("ties", &ties_bytes));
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
        let fem_joints: Vec<rumi_fem::Joint> = joints
            .iter()
            .zip(&interfaces)
            .map(|(j, pairs)| rumi_fem::Joint { pairs, h: j.h })
            .collect();
        // With no joints and no ties the joined solves are `solve_conduction_loaded` and
        // `solve_conduction_general`.
        let sol = if tensor_tet.is_empty() {
            rumi_fem::solve_conduction_constrained(
                mesh,
                &k_tet,
                &source_at,
                &fixed_t,
                &faces,
                &flux_faces,
                &fem_joints,
                &tie_rows.rows,
            )
            .map_err(|e| tie_rows.refusal(e))?
        } else {
            rumi_fem::solve_conduction_general_joined(
                mesh,
                &tensor_tet,
                &source_at,
                &fixed_t,
                &faces,
                &flux_faces,
                &fem_joints,
            )
            .map_err(|e| failed("conduction solve", e.to_string()))?
        };

        // A convective tag's flow is its own convective flow (`Conduction::convective`, in `convection`'s
        // order). A fixed node's fixed flow is its reaction less the convective flows there, split equally
        // among the fixed tags it lies on (an edge).
        let mut fixed_flow: BTreeMap<usize, f64> = fixed_t
            .keys()
            .map(|n| (*n, sol.reaction[n].value()))
            .collect();
        for per_node in sol.convective.iter().chain(&sol.flux) {
            for (n, q) in per_node {
                if let Some(f) = fixed_flow.get_mut(n) {
                    *f -= q.value();
                }
            }
        }
        // The hub moved each slave's whole residual onto its masters, its convective and flux parts too, and
        // `Conduction` still reports those at the slave: the masters' share of them is not fixed flow.
        for row in &tie_rows.rows {
            let at_slave: f64 = sol
                .convective
                .iter()
                .chain(&sol.flux)
                .filter_map(|per_node| per_node.get(&row.slave.0))
                .map(|q| q.value())
                .sum();
            for &((master, _), c) in &row.terms {
                if let Some(f) = fixed_flow.get_mut(&master) {
                    *f -= c * at_slave;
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
        let mut reactions: Map<String, Value> =
            fixed_reactions.chain(convective_reactions).collect();
        // A flux or power tag: the heat it puts in, added to the tag's convective flow when it has one.
        let loaded = flux
            .iter()
            .map(|f| &f.face)
            .chain(power.iter().map(|p| &p.face));
        for (face, per_node) in loaded.zip(&sol.flux) {
            let q: f64 = per_node.values().map(|q| q.value()).sum();
            let so_far = reactions.get(face).and_then(Value::as_f64).unwrap_or(0.0);
            reactions.insert(face.clone(), json!(so_far + q));
        }

        let text = serde_json::to_vec_pretty(&Value::from(reactions))
            .map_err(|e| failed("json", e.to_string()))?;
        std::fs::write(run.dir.join("reactions.json"), text)?;
        // `interfaces.json` (ADR-0067), only with joints: each split's regions, its copies, h and the heat
        // flow through the joint from a to b.
        if !joints.is_empty() {
            let records = rumi_mesh::split_records(&interfaces);
            let mut listed = Vec::with_capacity(records.len());
            for (record, joint) in records.iter().zip(&fem_joints) {
                let flow = rumi_fem::joint_heat_flow(mesh, joint, &sol.temperature)
                    .map_err(|e| failed("conduction solve", e.to_string()))?;
                let mut value =
                    serde_json::to_value(record).map_err(|e| failed("json", e.to_string()))?;
                value["h_W_m2K"] = json!(joint.h.value());
                value["heat_flow_W"] = json!(flow.value());
                listed.push(value);
            }
            let text = serde_json::to_vec_pretty(&Value::from(listed))
                .map_err(|e| failed("json", e.to_string()))?;
            std::fs::write(run.dir.join("interfaces.json"), text)?;
        }
        write_field(
            &run.dir,
            mesh,
            &tag_nodes,
            &sol.temperature,
            (&run.id, mesh_run),
            export,
        )?;
        Ok(())
    })();
    if let Err(e) = built {
        let _ = std::fs::remove_dir_all(&run.dir);
        return Err(e);
    }
    Ok(run.finish()?.id)
}

/// The rows of a run's ties, and which tie each came from, to name ties in a refusal.
struct TieRows<'a> {
    rows: Vec<rumi_fem::Constraint>,
    /// The tie of each row, as an index of `ties`.
    tie_of: Vec<usize>,
    ties: &'a [Tie],
}

impl TieRows<'_> {
    fn arrow(&self, tie: usize) -> String {
        format!("{}→{}", self.ties[tie].slave, self.ties[tie].master)
    }

    /// `e` from the solve: a row clash is `Error::Failed` (`tie`) naming the ties of its rows, any other
    /// error `conduction solve`.
    fn refusal(&self, e: rumi_fem::Error) -> Error {
        match e {
            rumi_fem::Error::Constraint {
                first,
                second,
                detail,
            } if first < self.tie_of.len() => {
                let names: Vec<String> = [Some(first), second]
                    .into_iter()
                    .flatten()
                    .filter_map(|r| self.tie_of.get(r))
                    .map(|&t| format!("tie {}", self.arrow(t)))
                    .collect();
                Error::Failed {
                    what: "tie",
                    detail: format!("{}: {detail}", names.join(" and ")),
                }
            }
            e => Error::Failed {
                what: "conduction solve",
                detail: e.to_string(),
            },
        }
    }
}

/// The rows of `ties` on `mesh` (one component, `Tri3`), refused before the solve when a slave node is
/// also held by a fixed face in `fixed_tags` or is the slave of two ties.
fn tie_constraints<'a>(
    mesh: &VolumeMesh,
    ties: &'a [Tie],
    fixed_t: &BTreeMap<usize, Temperature>,
    fixed_tags: &[&str],
    tag_nodes: &BTreeMap<&str, BTreeSet<usize>>,
) -> Result<TieRows<'a>, Error> {
    let failed = |detail: String| Error::Failed {
        what: "tie",
        detail,
    };
    let mut out = TieRows {
        rows: Vec::new(),
        tie_of: Vec::new(),
        ties,
    };
    let mut slave_of: BTreeMap<usize, usize> = BTreeMap::new();
    for (t, tie) in ties.iter().enumerate() {
        let rows =
            rumi_fem::tie_rows(mesh, tie, rumi_fem::Interp::Tri3, 1).map_err(|e| match e {
                rumi_fem::Error::NotImplemented { what } => Error::NotImplemented { what },
                // `tie_rows` puts the tie's name in `detail`; its `first` is no row the user gave.
                rumi_fem::Error::Constraint { detail, .. } => failed(detail),
                e => failed(e.to_string()),
            })?;
        for row in rows {
            let node = row.slave.0;
            if let Some(&other) = slave_of.get(&node)
                && other != t
            {
                return Err(failed(format!(
                    "slave node {node} is the slave of tie {} and of tie {}",
                    out.arrow(other),
                    out.arrow(t)
                )));
            }
            slave_of.insert(node, t);
            if fixed_t.contains_key(&node) {
                let holder = fixed_tags
                    .iter()
                    .find(|tag| tag_nodes[*tag].contains(&node))
                    .map_or_else(|| format!("node {node}"), |tag| format!("face {tag}"));
                return Err(failed(format!(
                    "slave node {node} of tie {} is also held by fixed {holder}",
                    out.arrow(t)
                )));
            }
            out.rows.push(row);
            out.tie_of.push(t);
        }
    }
    Ok(out)
}

/// Writes one temperature field in the steady form into `dir`: `nodal.json`, `fields.json` (each boundary
/// tag's nodes), `export.json` (ADR-0018, whose `run` is `ids.0` and `upstream` `[ids.1]`) and `result.vtk`.
/// The steady run writes it at its top level, the transient run in each `t/<key>/`.
fn write_field(
    dir: &Path,
    mesh: &VolumeMesh,
    tag_nodes: &BTreeMap<&str, BTreeSet<usize>>,
    temperature: &[Temperature],
    ids: (&RunId, &RunId),
    export: ExportDetail,
) -> Result<(), Error> {
    let failed = |what, detail: String| Error::Failed { what, detail };
    let xyz = |n: usize| {
        let p = mesh.nodes[n];
        [p.x.value(), p.y.value(), p.z.value()]
    };
    let nodal: Vec<Value> = (0..mesh.nodes.len())
        .map(|n| json!({"id": n, "xyz_mm": xyz(n), "T_K": temperature[n].value()}))
        .collect();
    let fields: Map<String, Value> = tag_nodes
        .iter()
        .map(|(tag, nodes)| {
            let field = json!({
                "nodes": nodes,
                "xyz_mm": nodes.iter().map(|&n| xyz(n)).collect::<Vec<_>>(),
                "T_K": nodes.iter().map(|&n| temperature[n].value()).collect::<Vec<_>>(),
            });
            (tag.to_string(), field)
        })
        .collect();
    for (name, value) in [
        ("nodal.json", Value::from(nodal)),
        ("fields.json", Value::from(fields)),
    ] {
        let text = serde_json::to_vec_pretty(&value).map_err(|e| failed("json", e.to_string()))?;
        std::fs::write(dir.join(name), text)?;
    }
    let text = rumi_mesh::write_export_fields(
        mesh,
        ids.0.as_str(),
        &[ids.1.as_str()],
        &rumi_mesh::ExportFields {
            temperature: Some(temperature),
            displacement: None,
            stress: None,
            peak_tensile: None,
            reactions: &[],
            detail: export,
        },
    );
    std::fs::write(dir.join("export.json"), text)?;
    std::fs::write(
        dir.join("result.vtk"),
        rumi_mesh::write_vtk(mesh, Some(temperature), None),
    )?;
    Ok(())
}

/// Debug builds: each region of a split mesh, with its side of each of `interfaces` as a face, passes every
/// `rumi-validate` mesh check on its own (`rumi_validate::failing_region`; ADR-0067: the whole split mesh has
/// coincident nodes by design). The first region that fails is `Error::Failed` (`what: "split mesh"`) naming the
/// region and the report. Release builds check nothing.
fn check_split(split: &VolumeMesh, interfaces: &[rumi_mesh::Interface]) -> Result<(), Error> {
    if !cfg!(debug_assertions) {
        return Ok(());
    }
    match rumi_validate::failing_region(split, interfaces) {
        Some((region, report)) => Err(Error::Failed {
            what: "split mesh",
            detail: format!("region {region:?} of the split mesh: {report}"),
        }),
        None => Ok(()),
    }
}

#[cfg(test)]
#[path = "../tests/tolerances.rs"]
mod tolerances;

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Point3;
    use rumi_predicates::{Orientation, orient3d};

    /// Given a mesh whose one tet names a node it does not have; when it is checked as a split mesh; then it
    /// is `Error::Failed` `split mesh` naming the region `""` (an index out of range cuts no region) and the
    /// index check (in a debug build; a release build checks nothing). The regions themselves are
    /// `rumi_validate::failing_region`'s tests.
    /// oracle: property ADR-0067's split passes the mesh checks region by region (CLAUDE.md: debug builds run
    /// the `rumi-validate` checkers after every mutating operation)
    #[test]
    fn a_split_region_that_fails_a_mesh_check_is_a_named_error() {
        let mesh = VolumeMesh {
            tets: vec![[0, 1, 2, 3]],
            regions: vec!["a".into()],
            ..VolumeMesh::default()
        };
        let result = check_split(&mesh, &[]);
        if cfg!(debug_assertions) {
            match result {
                Err(Error::Failed {
                    what: "split mesh",
                    detail,
                }) => {
                    assert!(detail.contains("region \"\""), "{detail}");
                    assert!(detail.contains("index"), "{detail}");
                }
                other => panic!("expected split mesh, got {other:?}"),
            }
        } else {
            assert!(result.is_ok());
        }
    }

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
    fn fixed_nodes_refuses_quad_faces() {
        // oracle: property: a quad face is part of the selection, not left out: the plane z = 0 holds the
        // quad's four nodes beside the triangles' (ADR-0088).
        let mut mesh = cube();
        mesh.boundary.remove("t:z0a");
        mesh.boundary.remove("t:z0b");
        mesh.boundary_quads
            .insert("q:z0".to_string(), vec![[0, 1, 3, 2]]);
        let fixed = [(
            FacePlane {
                axis: Axis::Z,
                at: Length::new(0.0),
            },
            Temperature::new(300.0),
        )];
        let got = fixed_nodes(&mesh, &fixed).unwrap();
        assert_eq!(got.keys().copied().collect::<Vec<_>>(), vec![0, 1, 2, 3]);
    }

    /// A 1 x 1 x 3 mm bar of three hexes along z, one region `t`; its two ends are the quad tags `q:z0`
    /// and `q:z1`, and the sides `q:side` (all quads, no triangles).
    fn hex_bar() -> VolumeMesh {
        let nodes: Vec<Point3> = (0..4)
            .flat_map(|k| {
                [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| p(x, y, k as f64))
            })
            .collect();
        let hexes: Vec<[usize; 8]> = (0..3)
            .map(|k| std::array::from_fn(|i| 4 * (k + i / 4) + i % 4))
            .collect();
        let side =
            |k: usize, a: usize, b: usize| [4 * k + a, 4 * k + b, 4 * (k + 1) + b, 4 * (k + 1) + a];
        let sides = (0..3)
            .flat_map(|k| [side(k, 0, 1), side(k, 1, 2), side(k, 2, 3), side(k, 3, 0)])
            .collect();
        VolumeMesh {
            nodes,
            regions: vec!["t".to_string(); hexes.len()],
            hexes,
            boundary_quads: BTreeMap::from([
                ("q:z0".to_string(), vec![[0, 3, 2, 1]]),
                ("q:z1".to_string(), vec![[12, 13, 14, 15]]),
                ("q:side".to_string(), sides),
            ]),
            ..Default::default()
        }
    }

    #[test]
    fn a_hex_bar_held_on_two_quad_ends_is_linear() {
        // oracle: closed form: k A dT / L: T = 300 + 100 z / 3 (z in mm) at every node of the bar.
        let root = fresh_dir("rumi-thermal-hexbar");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"hexbar")], &[]).unwrap();
        let plane = |z| FacePlane {
            axis: Axis::Z,
            at: Length::new(z),
        };
        let fixed = [
            (plane(0.0), Temperature::new(300.0)),
            (plane(3.0), Temperature::new(400.0)),
        ];
        let id = steady_run(
            &hex_bar(),
            &mesh_run.id,
            &fixed,
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        )
        .expect("thermal run");
        let nodal = read(&root.join(id.as_str()).join("nodal.json"));
        let nodal = nodal.as_array().unwrap();
        assert_eq!(nodal.len(), 16);
        for n in nodal {
            let (z, t) = (n["xyz_mm"][2].as_f64().unwrap(), n["T_K"].as_f64().unwrap());
            let want = 300.0 + 100.0 * z / 3.0;
            assert!(
                (t - want).abs() <= rumi_core::tolerance::XCHECK_T.kelvin().value(),
                "z {z}: {t}"
            );
        }
    }

    #[test]
    fn convection_on_a_quad_tag_is_not_implemented() {
        // oracle: property: a film on a tag with quads is refused by name, not dropped from the solve.
        let root = fresh_dir("rumi-thermal-hexconv");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"hexbar")], &[]).unwrap();
        let fixed = [(
            FacePlane {
                axis: Axis::Z,
                at: Length::new(0.0),
            },
            Temperature::new(300.0),
        )];
        let film = [Convection {
            face: "q:side".to_string(),
            h: HeatTransferCoeff::new(10.0),
            ambient: Temperature::new(293.15),
        }];
        let r = steady_run_with(
            &hex_bar(),
            &mesh_run.id,
            &fixed,
            &film,
            &k_t(1.0),
            HeatGeneration::default(),
            &root,
        );
        assert!(
            matches!(r, Err(Error::NotImplemented { what }) if what.contains("convection")),
            "{r:?}"
        );
    }

    #[test]
    fn a_joint_on_a_hex_mesh_is_not_implemented() {
        // oracle: spec plan 3390, Non-goals: joints on a mesh with hexes or wedges are `NotImplemented` by
        // name, and no run is made.
        let mut hexes = hex_bar();
        hexes.regions = ["a", "b", "b"].map(String::from).to_vec();
        let wedges = VolumeMesh {
            nodes: hexes.nodes.clone(),
            wedges: vec![[0, 1, 2, 4, 5, 6], [4, 5, 6, 8, 9, 10]],
            regions: vec!["a".to_string(), "b".to_string()],
            ..Default::default()
        };
        let fixed = [(z_plane(0.0), Temperature::new(300.0))];
        let k = BTreeMap::from(["a", "b"].map(|r| (r.to_string(), Conductivity::new(1.0))));
        let joints = [Joint {
            between: ["a", "b"].map(String::from),
            h: HeatTransferCoeff::new(500.0),
        }];
        for (name, mesh) in [("hex", hexes), ("wedge", wedges)] {
            let root = fresh_dir(&format!("rumi-thermal-{name}joint"));
            let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"joint")], &[]).unwrap();
            let r = run_steady_on_mesh_joined(
                &mesh,
                &mesh_run.id,
                &loads(&fixed, &k),
                ExportDetail::Faces,
                &BTreeMap::new(),
                &joints,
                &root,
            );
            assert!(
                matches!(r, Err(Error::NotImplemented { what })
                    if what == "a joint on a mesh with hexes or wedges"),
                "{name}: {r:?}"
            );
            assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1, "{name}");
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

    /// The cube's loads with nothing but `fixed` and a conductivity of 1 W/(m·K): each test sets the rest.
    fn loads<'a>(
        fixed: &'a [(FacePlane, Temperature)],
        k: &'a BTreeMap<String, Conductivity>,
    ) -> SteadyLoads<'a> {
        SteadyLoads {
            fixed,
            fixed_faces: &[],
            convection: &[],
            flux: &[],
            power: &[],
            k,
            q: HeatGeneration::default(),
            source: None,
        }
    }

    fn z_plane(z: f64) -> FacePlane {
        FacePlane {
            axis: Axis::Z,
            at: Length::new(z),
        }
    }

    /// Runs `loads` on the cube under a fresh root named `name`; returns the root and the result.
    fn run_cube(name: &str, loads: &SteadyLoads) -> (std::path::PathBuf, Result<RunId, Error>) {
        let root = fresh_dir(name);
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let id = steady_run_exporting(&cube(), &mesh_run.id, loads, ExportDetail::Faces, &root);
        (root, id)
    }

    /// The `face selection` (or `what`) failure's detail.
    fn refused(what: &str, r: Result<RunId, Error>) -> String {
        match r {
            Err(Error::Failed { what: got, detail }) if got == what => detail,
            other => panic!("want Error::Failed {{ what: {what:?} }}, got {other:?}"),
        }
    }

    /// The cube with a master tag `m` of one big triangle in the z = 0 plane, on three nodes of its own
    /// that no tet uses, and the tie of `t:z0a` (nodes 0, 1, 3) to it.
    fn tied_cube() -> (VolumeMesh, [Tie; 1]) {
        let mut mesh = cube();
        mesh.nodes
            .extend([p(-1.0, -1.0, 0.0), p(3.0, -1.0, 0.0), p(-1.0, 3.0, 0.0)]);
        mesh.boundary.insert("m".to_string(), vec![[8, 9, 10]]);
        let tie = Tie {
            slave: "t:z0a".to_string(),
            master: "m".to_string(),
        };
        (mesh, [tie])
    }

    #[test]
    fn no_ties_is_the_joined_run_with_no_ties_input() {
        // oracle: property ADR-0010: a run id is the hash of its inputs, and `ties` is an input only when
        // not empty, so a tied run with none is the joined run.
        let root = fresh_dir("rumi-thermal-tied-empty");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let fixed = [(z_plane(1.0), Temperature::new(400.0))];
        let k = k_t(1.0);
        let l = loads(&fixed, &k);
        let no = BTreeMap::new();
        let faces = ExportDetail::Faces;
        let joined =
            run_steady_on_mesh_joined(&cube(), &mesh_run.id, &l, faces, &no, &[], &root).unwrap();
        let tied = run_steady_on_mesh_tied(&cube(), &mesh_run.id, &l, faces, &no, &[], &[], &root)
            .unwrap();
        assert_eq!(tied, joined);
        assert!(
            !Run::open(&root, &tied)
                .unwrap()
                .manifest
                .inputs
                .contains_key("ties")
        );
    }

    #[test]
    fn a_tie_is_a_run_input_and_ties_refuse_tensors() {
        // oracle: property ADR-0010: a tie changes the run id; ADR-0079 plan 3227: ties with conductivity
        // tensors are not implemented, not silently dropped.
        let root = fresh_dir("rumi-thermal-tied-input");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let fixed = [(z_plane(1.0), Temperature::new(400.0))];
        let k = k_t(1.0);
        // The master's own nodes are held, so no node is left free.
        let master = [("m".to_string(), Temperature::new(300.0))];
        let l = SteadyLoads {
            fixed_faces: &master,
            ..loads(&fixed, &k)
        };
        let (mesh, ties) = tied_cube();
        let faces = ExportDetail::Faces;
        let no = BTreeMap::new();
        let plain =
            run_steady_on_mesh_joined(&mesh, &mesh_run.id, &l, faces, &no, &[], &root).unwrap();
        let tied = run_steady_on_mesh_tied(&mesh, &mesh_run.id, &l, faces, &no, &[], &ties, &root)
            .unwrap();
        assert_ne!(tied, plain);
        let m = Run::open(&root, &tied).unwrap().manifest;
        assert!(m.inputs.contains_key("ties"));
        let tensors = BTreeMap::from([(
            "t".to_string(),
            ConductivityTensor::isotropic(Conductivity::new(1.0)),
        )]);
        let none = BTreeMap::new();
        let l = SteadyLoads {
            fixed_faces: &master,
            ..loads(&fixed, &none)
        };
        let r =
            run_steady_on_mesh_tied(&mesh, &mesh_run.id, &l, faces, &tensors, &[], &ties, &root);
        assert!(matches!(r, Err(Error::NotImplemented { .. })), "{r:?}");
    }

    #[test]
    fn a_fixed_slave_names_the_tie_and_the_face() {
        // oracle: property ADR-0079, Decision: a node two constraints would fix is refused naming both.
        let root = fresh_dir("rumi-thermal-tied-fixed");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let k = k_t(1.0);
        let named = [("t:z0a".to_string(), Temperature::new(350.0))];
        let l = SteadyLoads {
            fixed_faces: &named,
            ..loads(&[], &k)
        };
        let (mesh, ties) = tied_cube();
        let r = run_steady_on_mesh_tied(
            &mesh,
            &mesh_run.id,
            &l,
            ExportDetail::Faces,
            &BTreeMap::new(),
            &[],
            &ties,
            &root,
        );
        let detail = refused("tie", r);
        assert!(
            detail.contains("of tie t:z0a→m")
                && detail.contains("is also held by fixed face t:z0a"),
            "{detail}"
        );
        assert!(!root.join("rumi-thermal").exists(), "no run left");
    }

    #[test]
    fn a_convective_slave_next_to_a_fixed_master_balances() {
        // oracle: property ADR-0079, Decision: the tied run's flows are the shared-node run's. The slave
        // t:z0a (held at 300 K through the fixed master m) shares nodes 0 and 3 with the convective t:z0b;
        // the shared-node run fixes t:z0a itself. The master's flow is t:z0a's, the tags sum to zero.
        let root = fresh_dir("rumi-thermal-tied-convective");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let k = k_t(1.0);
        let fixed = [(z_plane(1.0), Temperature::new(400.0))];
        let conv = [Convection {
            ambient: Temperature::new(200.0),
            ..convect("t:z0b")
        }];
        let (mesh, ties) = tied_cube();
        let flows = |named: &[(String, Temperature)], ties: &[Tie]| {
            let l = SteadyLoads {
                fixed_faces: named,
                convection: &conv,
                ..loads(&fixed, &k)
            };
            let id = run_steady_on_mesh_tied(
                &mesh,
                &mesh_run.id,
                &l,
                ExportDetail::Faces,
                &BTreeMap::new(),
                &[],
                ties,
                &root,
            )
            .expect("thermal run");
            let r = read(&root.join(id.as_str()).join("reactions.json"));
            r.as_object()
                .unwrap()
                .iter()
                .map(|(t, q)| (t.clone(), q.as_f64().unwrap()))
                .collect::<BTreeMap<String, f64>>()
        };
        // The master's nodes belong to no tet, so the shared-node run holds them too (no flow).
        let held = |t: &str| (t.to_string(), Temperature::new(300.0));
        let tied = flows(&[held("m")], &ties);
        let shared = flows(&[held("t:z0a"), held("m")], &[]);
        let scale = shared.values().fold(0.0_f64, |m, q| m.max(q.abs()));
        let tol = rumi_core::tolerance::MPC_ROUND_OFF_REL.ratio().value() * scale;
        for (tied_tag, shared_tag) in [("m", "t:z0a"), ("t:z1", "t:z1"), ("t:z0b", "t:z0b")] {
            let (a, b) = (tied[tied_tag], shared[shared_tag]);
            assert!((a - b).abs() <= tol, "{tied_tag}: {a} W, shared {b} W");
        }
        let sum: f64 = tied.values().sum();
        assert!(sum.abs() <= tol, "tags sum to {sum} W: {tied:?}");
    }

    #[test]
    fn loads_by_face_left_empty_give_the_run_as_before() {
        // oracle: property ADR-0010: a run id is the hash of its inputs, and each new load is an input
        // only when given, so `SteadyLoads` with none of them is the run `run_steady_on_mesh` gives.
        let root = fresh_dir("rumi-thermal-loads-empty");
        let mesh_run = Run::create(&root, "gmsh", "test", &[("mesh", b"cube")], &[]).unwrap();
        let fixed = [(z_plane(1.0), Temperature::new(400.0))];
        let conv = [convect("t:z0a"), convect("t:z0b")];
        let k = k_t(1.0);
        let q0 = HeatGeneration::default();
        let before = run_steady_on_mesh(&cube(), &mesh_run.id, &fixed, &conv, &k, q0, &root)
            .expect("thermal run");
        let with = SteadyLoads {
            convection: &conv,
            ..loads(&fixed, &k)
        };
        let after = steady_run_exporting(&cube(), &mesh_run.id, &with, ExportDetail::Faces, &root)
            .expect("thermal run");
        assert_eq!(after, before);
        let m = Run::open(&root, &after).unwrap().manifest;
        for input in ["fixed_faces", "flux", "power", "source"] {
            assert!(!m.inputs.contains_key(input), "{input} is not an input");
        }
    }

    #[test]
    fn a_face_fixed_by_name_holds_every_node_of_its_tag() {
        // oracle: closed-form the linear profile 300 K + 100 K · z between the ends, as
        // `cube_linear_profile_reactions_and_provenance`, with the ends named instead of given as planes.
        let k = k_t(1.0);
        let named = [
            ("t:z0a".to_string(), Temperature::new(300.0)),
            ("t:z0b".to_string(), Temperature::new(300.0)),
            ("t:z1".to_string(), Temperature::new(400.0)),
        ];
        let by_name = SteadyLoads {
            fixed_faces: &named,
            ..loads(&[], &k)
        };
        let (root, id) = run_cube("rumi-thermal-fixed-face", &by_name);
        let id = id.expect("thermal run");
        let dir = root.join(id.as_str());
        for n in read(&dir.join("nodal.json")).as_array().unwrap() {
            let (z, t) = (n["xyz_mm"][2].as_f64().unwrap(), n["T_K"].as_f64().unwrap());
            assert!((t - (300.0 + 100.0 * z)).abs() <= tolerances::TEMPERATURE_K);
        }
        let r = read(&dir.join("reactions.json"));
        let r = r.as_object().unwrap();
        assert_eq!(r.len(), 3, "the three named tags: {r:?}");
        let q = |t: &str| r[t].as_f64().unwrap();
        assert!((q("t:z0a") + q("t:z0b") + 0.1).abs() <= tolerances::HEAT_FLOW_REL * 0.1);
        assert!((q("t:z1") - 0.1).abs() <= tolerances::HEAT_FLOW_REL * 0.1);
        let m = Run::open(&root, &id).unwrap().manifest;
        assert!(m.inputs.contains_key("fixed_faces"));

        // The same faces by plane are another run (other inputs) with the same field; a face named and
        // in a plane, at one temperature, is counted once.
        let planes = [
            (z_plane(0.0), Temperature::new(300.0)),
            (z_plane(1.0), Temperature::new(400.0)),
        ];
        let both = SteadyLoads {
            fixed_faces: &named[2..],
            ..loads(&planes, &k)
        };
        let mesh_run = Run::open(&root, &id).unwrap().manifest.upstream[0].clone();
        let id = steady_run_exporting(&cube(), &mesh_run, &both, ExportDetail::Faces, &root)
            .expect("thermal run");
        let r = read(&root.join(id.as_str()).join("reactions.json"));
        assert!((r["t:z1"].as_f64().unwrap() - 0.1).abs() <= tolerances::HEAT_FLOW_REL * 0.1);
    }

    #[test]
    fn a_fixed_face_no_tag_has_or_two_temperatures_at_a_node_are_errors() {
        let k = k_t(1.0);
        let unknown = [("t:z2".to_string(), Temperature::new(300.0))];
        let (_, r) = run_cube(
            "rumi-thermal-fixed-face-unknown",
            &SteadyLoads {
                fixed_faces: &unknown,
                ..loads(&[], &k)
            },
        );
        let detail = refused("face selection", r);
        assert!(detail.contains("t:z2"), "{detail}");
        assert!(detail.contains("known: t:x0, t:x1"), "{detail}");
        // t:z1 and t:x0 share the nodes 4 and 6.
        let clash = [
            ("t:z1".to_string(), Temperature::new(400.0)),
            ("t:x0".to_string(), Temperature::new(300.0)),
        ];
        let (_, r) = run_cube(
            "rumi-thermal-fixed-face-clash",
            &SteadyLoads {
                fixed_faces: &clash,
                ..loads(&[], &k)
            },
        );
        let detail = refused("face selection", r);
        assert!(
            detail.contains("fixed at two temperatures") && detail.contains("t:x0"),
            "{detail}"
        );
        // A plane and a name that disagree are the same error.
        let plane = [(z_plane(1.0), Temperature::new(400.0))];
        let (_, r) = run_cube(
            "rumi-thermal-fixed-face-plane-clash",
            &SteadyLoads {
                fixed_faces: &clash[1..],
                ..loads(&plane, &k)
            },
        );
        refused("face selection", r);
    }

    #[test]
    fn a_flux_and_a_power_put_their_heat_in() {
        // oracle: closed-form a wall held at T0 on z = 0 with the flux q″ into z = L: T = T0 + q″ z / k,
        // and the held face gives −q″ A back. k = 2 W/(m·K), q″ = 4e4 W/m², A = 1e-6 m², L = 1 mm: a 20 K
        // rise and 0.04 W. A power of 0.04 W on the same face is the same flux.
        let k = k_t(2.0);
        let fixed = [(z_plane(0.0), Temperature::new(300.0))];
        let (q_flux, area_m2) = (4.0e4, 1.0e-6);
        let heat = q_flux * area_m2;
        let flux = [Flux {
            face: "t:z1".to_string(),
            q: HeatFlux::new(q_flux),
        }];
        let power = [Power {
            face: "t:z1".to_string(),
            p: HeatFlow::new(heat),
        }];
        let by_flux = SteadyLoads {
            flux: &flux,
            ..loads(&fixed, &k)
        };
        let by_power = SteadyLoads {
            power: &power,
            ..loads(&fixed, &k)
        };
        let mut ids = Vec::new();
        for (name, loads, input) in [
            ("rumi-thermal-flux", &by_flux, "flux"),
            ("rumi-thermal-power", &by_power, "power"),
        ] {
            let (root, id) = run_cube(name, loads);
            let id = id.expect("thermal run");
            let dir = root.join(id.as_str());
            for n in read(&dir.join("nodal.json")).as_array().unwrap() {
                let (z, t) = (n["xyz_mm"][2].as_f64().unwrap(), n["T_K"].as_f64().unwrap());
                let want = 300.0 + q_flux * Length::new(z).m() / 2.0;
                assert!(
                    (t - want).abs() <= tolerances::TEMPERATURE_K,
                    "{input}: T = {t} K at z = {z} mm, want {want} K"
                );
            }
            let r = read(&dir.join("reactions.json"));
            let r = r.as_object().unwrap();
            assert_eq!(
                r.len(),
                3,
                "{input}: the two fixed tags and the loaded one: {r:?}"
            );
            let q = |t: &str| r[t].as_f64().unwrap();
            assert!((q("t:z1") - heat).abs() <= tolerances::HEAT_FLOW_REL * heat);
            assert!((q("t:z0a") + q("t:z0b") + heat).abs() <= tolerances::HEAT_FLOW_REL * heat);
            let m = Run::open(&root, &id).unwrap().manifest;
            assert!(m.inputs.contains_key(input), "{input} is a run input");
            ids.push(id);
        }
        assert_ne!(ids[0], ids[1], "a flux and a power are different inputs");
    }

    #[test]
    fn a_film_a_flux_and_a_power_on_one_face_sum_in_its_reaction() {
        // oracle: property the steady energy balance: with no source the tags' flows in `reactions.json`
        // sum to zero, and the loaded tag's entry is its convective flow plus the flux's q″ A plus P.
        let k = k_t(1.0);
        let fixed = [(z_plane(0.0), Temperature::new(300.0))];
        let (q_flux, p, area_m2) = (2.0e4, 0.03, 1.0e-6);
        let conv = [convect("t:z1")];
        let flux = [Flux {
            face: "t:z1".to_string(),
            q: HeatFlux::new(q_flux),
        }];
        let power = [Power {
            face: "t:z1".to_string(),
            p: HeatFlow::new(p),
        }];
        let all = SteadyLoads {
            convection: &conv,
            flux: &flux,
            power: &power,
            ..loads(&fixed, &k)
        };
        let (root, id) = run_cube("rumi-thermal-film-flux-power", &all);
        let dir = root.join(id.expect("thermal run").as_str());
        let r = read(&dir.join("reactions.json"));
        let r = r.as_object().unwrap();
        assert_eq!(r.len(), 3, "{r:?}");
        let put_in = q_flux * area_m2 + p;
        let total: f64 = r.values().map(|v| v.as_f64().unwrap()).sum();
        assert!(total.abs() <= tolerances::HEAT_FLOW_REL * put_in, "{r:?}");
        // The film takes h A (T̄ − T∞) out, T̄ the mean of t:z1's nodal temperatures (h = 10, T∞ = 300 K).
        let nodal = read(&dir.join("nodal.json"));
        let mean: f64 = (4..8)
            .map(|n| nodal[n]["T_K"].as_f64().unwrap())
            .sum::<f64>()
            / 4.0;
        let want = put_in - 10.0 * area_m2 * (mean - 300.0);
        let got = r["t:z1"].as_f64().unwrap();
        assert!(
            (got - want).abs() <= tolerances::HEAT_FLOW_REL * put_in,
            "t:z1 carries {got} W, want {want} W"
        );
    }

    #[test]
    fn bad_flux_and_power_faces_are_errors_naming_them() {
        let k = k_t(1.0);
        let fixed = [(z_plane(0.0), Temperature::new(300.0))];
        let flux = |face: &str, q: f64| Flux {
            face: face.to_string(),
            q: HeatFlux::new(q),
        };
        let power = |face: &str, p: f64| Power {
            face: face.to_string(),
            p: HeatFlow::new(p),
        };
        let with_flux = |name: &str, flux: &[Flux]| {
            run_cube(
                name,
                &SteadyLoads {
                    flux,
                    ..loads(&fixed, &k)
                },
            )
            .1
        };
        let detail = refused(
            "face selection",
            with_flux("rumi-thermal-flux-unknown", &[flux("t:z2", 1.0)]),
        );
        assert!(
            detail.contains("flux on t:z2") && detail.contains("known: t:x0"),
            "{detail}"
        );
        let detail = refused(
            "face selection",
            with_flux(
                "rumi-thermal-flux-twice",
                &[flux("t:z1", 1.0), flux("t:z1", 2.0)],
            ),
        );
        assert!(detail.contains("t:z1 has a flux twice"), "{detail}");
        let detail = refused(
            "face selection",
            with_flux("rumi-thermal-flux-fixed", &[flux("t:z0a", 1.0)]),
        );
        assert!(
            detail.contains("t:z0a is both fixed and has a flux"),
            "{detail}"
        );
        let detail = refused(
            "flux",
            with_flux("rumi-thermal-flux-nan", &[flux("t:z1", f64::NAN)]),
        );
        assert!(detail.contains("t:z1"), "{detail}");
        let (_, r) = run_cube(
            "rumi-thermal-power-unknown",
            &SteadyLoads {
                power: &[power("t:z2", 1.0)],
                ..loads(&fixed, &k)
            },
        );
        let detail = refused("face selection", r);
        assert!(detail.contains("power on t:z2"), "{detail}");
        let (_, r) = run_cube(
            "rumi-thermal-power-inf",
            &SteadyLoads {
                power: &[power("t:z1", f64::INFINITY)],
                ..loads(&fixed, &k)
            },
        );
        refused("power", r);
    }

    /// A grid of `counts` points from the origin, `spacing` mm apart, with the value `f(x, y, z)` (mm) at
    /// each point.
    fn grid(counts: [usize; 3], spacing: [f64; 3], f: impl Fn(f64, f64, f64) -> f64) -> HeatField {
        let mut values = Vec::new();
        for k in 0..counts[2] {
            for j in 0..counts[1] {
                for i in 0..counts[0] {
                    let at = [i, j, k];
                    let [x, y, z]: [f64; 3] = std::array::from_fn(|c| at[c] as f64 * spacing[c]);
                    values.push(HeatGeneration::new(f(x, y, z)));
                }
            }
        }
        HeatField {
            origin: p(0.0, 0.0, 0.0),
            spacing: spacing.map(Length::new),
            counts,
            values,
        }
    }

    #[test]
    fn heat_field_interpolates_trilinearly() {
        // oracle: property trilinear interpolation reproduces a function that is linear in each of x, y
        // and z (products xy, yz, zx and xyz included) at every point of the grid's box. The grid's
        // spacings and the sample points are dyadic, so the arithmetic is exact and the values compare
        // exactly; the values are stored x fastest.
        let f = |x: f64, y: f64, z: f64| {
            1.0 + 2.0 * x
                + 3.0 * y
                + 4.0 * z
                + 0.5 * x * y
                + 0.25 * y * z
                + 2.0 * z * x
                + 0.125 * x * y * z
        };
        let field = grid([3, 2, 4], [2.0, 4.0, 0.5], f);
        field.check().expect("a good grid");
        assert_eq!(field.values[1].value(), f(2.0, 0.0, 0.0), "x runs fastest");
        assert_eq!(field.values[3].value(), f(0.0, 4.0, 0.0));
        assert_eq!(field.values[6].value(), f(0.0, 0.0, 0.5));
        for at in [
            [0.0, 0.0, 0.0],
            [4.0, 4.0, 1.5],
            [0.5, 1.0, 0.25],
            [2.0, 3.0, 1.0],
            [3.25, 0.5, 1.375],
        ] {
            let got = field.sample(p(at[0], at[1], at[2])).map(|q| q.value());
            assert_eq!(got, Some(f(at[0], at[1], at[2])), "at {at:?}");
        }
        // Outside the box: no value, on either side of each axis; within COINCIDENT of it, the box's.
        let tol = rumi_core::tolerance::COINCIDENT.length().value();
        for at in [
            [-0.1, 0.0, 0.0],
            [4.1, 0.0, 0.0],
            [0.0, 4.5, 0.0],
            [0.0, 0.0, 1.6],
        ] {
            assert_eq!(field.sample(p(at[0], at[1], at[2])), None, "at {at:?}");
        }
        let just_out = field.sample(p(4.0 + 0.5 * tol, 0.0, -0.5 * tol));
        assert_eq!(just_out.map(|q| q.value()), Some(f(4.0, 0.0, 0.0)));
        assert_eq!(field.sample(p(4.0 + 2.0 * tol, 0.0, 0.0)), None);
    }

    #[test]
    fn a_bad_heat_field_is_an_error_saying_why() {
        let good = grid([2, 2, 2], [1.0; 3], |_, _, _| 1.0);
        let k = k_t(1.0);
        let fixed = [(z_plane(0.0), Temperature::new(300.0))];
        let refuse = |name: &str, field: &HeatField| {
            let with = SteadyLoads {
                source: Some(field),
                ..loads(&fixed, &k)
            };
            refused("heat source", run_cube(name, &with).1)
        };
        let mut one_plane = good.clone();
        one_plane.counts = [2, 1, 2];
        one_plane.values.truncate(4);
        let detail = refuse("rumi-thermal-field-counts", &one_plane);
        assert!(detail.contains("want 2 or more"), "{detail}");
        let mut short = good.clone();
        short.values.pop();
        let detail = refuse("rumi-thermal-field-short", &short);
        assert!(detail.contains("7 values"), "{detail}");
        let mut flat = good.clone();
        flat.spacing[1] = Length::new(0.0);
        refuse("rumi-thermal-field-spacing", &flat);
        let mut nan = good.clone();
        nan.values[5] = HeatGeneration::new(f64::NAN);
        let detail = refuse("rumi-thermal-field-nan", &nan);
        assert!(detail.contains("value 5"), "{detail}");
        // A grid that stops at z = 0.5 mm leaves the cube's upper nodes outside: node 4 is the first.
        let low = grid([2, 2, 2], [1.0, 1.0, 0.5], |_, _, _| 1.0);
        let detail = refuse("rumi-thermal-field-outside", &low);
        assert!(
            detail.contains("node 4 at (0, 0, 1) mm is outside the source grid"),
            "{detail}"
        );
    }

    #[test]
    fn a_source_field_adds_to_the_uniform_source() {
        // oracle: closed-form as `uniform_source_splits_between_the_fixed_ends`: both ends at 300 K, so each
        // end's reaction is minus half the heat generated. A uniform 1e8 W/m³ from `q` plus a uniform
        // 0.5e8 W/m³ from the field in V = 1e-9 m³ is 0.15 W.
        let k = k_t(1.0);
        let t0 = Temperature::new(300.0);
        let fixed = [(z_plane(0.0), t0), (z_plane(1.0), t0)];
        let field = grid([2, 3, 2], [1.0, 0.5, 1.0], |_, _, _| 0.5e8);
        let with = SteadyLoads {
            q: HeatGeneration::new(1e8),
            source: Some(&field),
            ..loads(&fixed, &k)
        };
        let (root, id) = run_cube("rumi-thermal-field-adds", &with);
        let id = id.expect("thermal run");
        let r = read(&root.join(id.as_str()).join("reactions.json"));
        let flow = |t: &str| r[t].as_f64().unwrap();
        let half = -0.075;
        assert!((flow("t:z0a") + flow("t:z0b") - half).abs() <= tolerances::HEAT_FLOW_REL * 0.075);
        assert!((flow("t:z1") - half).abs() <= tolerances::HEAT_FLOW_REL * 0.075);
        let m = Run::open(&root, &id).unwrap().manifest;
        assert!(m.inputs.contains_key("source"), "the field is a run input");
        // Another field is another run.
        let other = grid([2, 3, 2], [1.0, 0.5, 1.0], |_, _, _| 0.6e8);
        let again = SteadyLoads {
            source: Some(&other),
            ..with
        };
        let mesh_run = m.upstream[0].clone();
        let other_id = steady_run_exporting(&cube(), &mesh_run, &again, ExportDetail::Faces, &root)
            .expect("thermal run");
        assert_ne!(other_id, id);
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

    /// Given two regions' conductivities; when `region_input` writes them; then the bytes are the JSON object
    /// the old `k_input` wrote, regions in name order, each value serde_json's `f64` form.
    /// oracle: property the hash input bytes are unchanged by the `region_input` refactor, so no run id
    /// changes (#3156)
    #[test]
    fn region_input_writes_each_region_as_a_json_number() {
        let k = BTreeMap::from([
            ("gmsh:2".to_string(), Conductivity::new(0.5)),
            ("gmsh:1".to_string(), Conductivity::new(167.0)),
        ]);
        let bytes = region_input(&k, Conductivity::value).expect("json");
        assert_eq!(
            String::from_utf8(bytes).expect("utf8"),
            r#"{"gmsh:1":167.0,"gmsh:2":0.5}"#
        );
    }
}
