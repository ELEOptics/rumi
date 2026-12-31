//! Linear static thermo-elasticity: a thermal run's temperatures in, nodal displacements on tagged faces
//! and per-cell stresses out (and, on request, `nodal_stress: true`, the per-region nodal stress in
//! `stress_nodal.json`), as a provenance run whose upstream is the thermal run. Never depends on
//! `rumi-thermal`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rumi_core::tolerance::DistTol;
use rumi_core::{
    Acceleration, BodyForce, Density, Error, Force, Length, Point3, Stress, Temperature, Time,
};
pub use rumi_fem::ElasticMaterial;
pub use rumi_fem::Tie;
// Row `interface-layers` (ADR-0067).
pub use rumi_fem::{
    BondLayer, Compressibility, UNFILLED_BETA, apparent_modulus, apparent_modulus_with,
};
pub use rumi_fem::{
    EngineeringConstants, Expansion, ExpansionCurve, GeneralMaterial, MaterialFrame,
};
use rumi_jobs::Run;
pub use rumi_jobs::RunId;
pub use rumi_mesh::{Axis, ExportDetail, FacePlane};
use rumi_mesh::{SupportForce, SupportKind, VolumeMesh};
use rumi_validate::{SolveFor, folded};
use serde_json::{Map, Value, json};

mod modal;
mod mount;

pub use modal::{ModalInput, run_modal, run_modal_on_mesh};
pub use rumi_fem::{
    BaseShake, MassQuadrature, Modes, Spectrum, inertia_force_with, solve_modes_with,
};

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
    /// The mesh node nearest `at`, the lowest-numbered of equals, when it is within `within`: above zero and at most the mesh's longest
    /// edge. Refused when another node is at the same place, as on a split interface. The run's `mounts.json` names the node and its
    /// distance.
    NearPoint {
        at: Point3,
        within: DistTol,
        u: [Option<Length>; 3],
    },
}

/// The inputs every [`run_static`] takes: `t_ref`, `materials`, `body_force`, `rollers`, the `mounts` (ADR-0019), and
/// whether to write nodal stresses.
#[derive(Debug, Clone, Copy)]
pub struct StaticInput<'a> {
    pub t_ref: Temperature,
    pub materials: &'a BTreeMap<String, ElasticMaterial>,
    pub body_force: [BodyForce; 3],
    pub rollers: &'a [(FacePlane, Axis)],
    pub mounts: &'a [Mount],
    pub nodal_stress: bool,
}

/// A pressure on one boundary face (roadmap row `loads-by-face`): `p` acts on every triangle of the
/// tag, along the inward normal.
#[derive(Debug, Clone, PartialEq)]
pub struct Pressure {
    /// The boundary tag it acts on, as in `fields.json` (e.g. `mirror:back`).
    pub face: String,
    /// The pressure, positive pushing into the body; negative pulls outward.
    pub p: Stress,
}

/// Gravity with a density per region: every tet of a region carries the body force `density × g`, added
/// to [`StaticInput::body_force`].
#[derive(Debug, Clone, Copy)]
pub struct Gravity<'a> {
    /// The acceleration `[x, y, z]` in the mesh's frame (e.g. `(0, 0, −9.80665)` m/s²).
    pub g: [Acceleration; 3],
    /// Region name to density, as [`StaticInput::materials`] is keyed: a region with no density, or a
    /// density for no region, is `Error::Failed` (`material`; `rumi_mesh::per_region`).
    pub density: &'a BTreeMap<String, Density>,
}

/// What [`run_static`] takes beside a [`StaticInput`], every field optional (ADR-0074): the export's detail, the loads
/// of roadmap row `loads-by-face`, general materials, bonds, and the mesh when the caller has opened it. The default
/// is the plain run: no pressure, no gravity, every region isotropic, no bond, [`ExportDetail::Faces`], the mesh read
/// from the thermal run's upstream.
#[derive(Debug, Clone, Copy, Default)]
pub struct StaticOptions<'a> {
    /// How much `export.json` carries (ADR-0062).
    pub export: ExportDetail,
    /// Pressures on named boundary faces.
    pub pressure: &'a [Pressure],
    /// Gravity with a density per region.
    pub gravity: Option<Gravity<'a>>,
    /// General materials by region (ADR-0065); `None` or an empty map: every region isotropic.
    pub general: Option<&'a BTreeMap<String, GeneralMaterial>>,
    /// Bonds between regions (ADR-0067).
    pub bonds: &'a [Bond],
    /// Bolt pretensions (ADR-0079): each a cut between two regions held to a tension `F`. Empty is the run
    /// without them.
    pub pretension: &'a [Pretension],
    /// Ties of two boundary face tags of the run's mesh (ADR-0079): each node of a tie's slave tag is held to the
    /// master tag's faces (a quad by Quad4; a triangle by Tri6 on a Tet10 mesh, Tri3 on Tet4). The same
    /// `rumi_fem::Tie` (owned tag names), not a borrowed twin: the rows are built from it here. Empty is the run
    /// without ties.
    pub ties: &'a [Tie],
    /// The mesh of the thermal run's one upstream mesh run, when the caller has opened it by its mesher (the
    /// caller's contract; it is not compared); `None` reads it with `rumi_mesh_gmsh::open_mesh`.
    pub mesh: Option<&'a VolumeMesh>,
    /// The output time to read, for a `rumi-thermal-transient` run (required there, refused on any other run;
    /// spec E5-06 item 6): the run reads `t/<key>/nodal.json`. See [`stored_time`].
    pub time: Option<Time>,
}

/// Each boundary tag's distinct nodes, mid-edge nodes of a Tet10 mesh included.
fn tag_nodes(mesh: &VolumeMesh) -> BTreeMap<&str, BTreeSet<usize>> {
    mesh.face_tags()
        .into_iter()
        .map(|tag| (tag, mesh.face_nodes(tag, true).into_iter().collect()))
        .collect()
}

/// The displacement constraints `rollers` and `mounts` eliminate on `mesh`, as `(node, axis, u)` in mm,
/// rollers first (every node of every face tag in `plane`, mid-edge nodes of a Tet10 mesh included, with
/// `u` zero), then mounts in order, each component once (`mount::resolve_owned`). This is the list
/// [`run_static`] solves with. A roller plane with no face is `Error::Failed` (`face selection`);
/// a bad or conflicting mount is `Error::Failed` (`mount`), as [`run_static`] lists.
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
/// from `thermal_run` under `runs_root` and its mesh from the thermal run's upstream mesh run (or
/// `options.mesh`). The one static entry point (ADR-0074): every optional input is in `options`, and a run's
/// inputs, id and files depend on the values given, not on how they were given.
///
/// `input.materials` maps each region name of the mesh (`names.json`'s, or `gmsh:<tag>` for an unnamed volume)
/// to its material; a region with no material, or a material for no region, is `Error::Failed`
/// (`rumi_mesh::per_region`: one error naming every one). Each `(plane, axis)` of `input.rollers` fixes the
/// `axis` component of u to zero on the faces in `plane`. Writes `nodal.json`, `fields.json`,
/// `stress.json` (per cell, in ADR-0058's order: tets, then hexes, then wedges, then pyramids: `id` (the position in that order),
/// `region`, `sigma_Pa` Voigt `[xx, yy, zz, xy, yz, zx]`, `von_mises_Pa`, `principal_Pa` ascending;
/// `rumi_fem::element_stress`, at the cell's centroid), `export.json` (ADR-0018,
/// `u_mm` per face) and `result.vtk` (legacy VTK, point data `T_K` and `u_mm`) in a run under
/// `runs_root` whose upstream is `thermal_run`. A non-finite u component is `Error::Failed`
/// (`elastic solve`, naming its node and component); a non-finite stress value is `Error::Failed`
/// (`element stress`). A face tag is in a plane when all its boundary triangle and quad nodes are.
///
/// **Hexes and wedges** (ADR-0058, plan 3390): a mesh with them runs, with every file covering them, and with
/// rollers, mounts, ties and the uniform body force. `options.pressure` (on any tag), `options.gravity`,
/// `options.bonds`, `options.pretension` and a non-empty `options.general` are tet-only there and are
/// `Error::NotImplemented` naming the load, before any run is opened.
///
/// **Pyramids** (ADR-0106): a mesh with them runs as one with hexes and wedges does. Where a Tet10 shares an edge
/// with a hex, wedge or pyramid, the run holds the edge's mid-edge node to the mean of its ends
/// (`rumi_fem::shared_edge_rows`), in the solve and the reactions. The rows follow from the mesh, so they are no run
/// input. A roller or mount on such a node is `Error::Failed` (`mount`) naming it, before the run starts.
///
/// `input.body_force` is a uniform body force `[x, y, z]` in N/m³ (ρg for gravity), applied at every node as a
/// consistent load (`rumi_fem::solve_elastic`); it is a run input, so a different body force is a different run.
///
/// **Mounts** (ADR-0019): `input.rollers` and `input.mounts` become displacement constraints (rollers first, then
/// mounts in order; `mount::resolve_owned`). A mount naming no face tag (the error lists the known ones), a face
/// mount whose tag has no node (the error names the mount), a point mount on no mesh node within
/// `rumi_core::tolerance::COINCIDENT`, a point mount with a non-finite coordinate (the error names the mount), a
/// point mount within `COINCIDENT` of more than one node, or nearest to such a place (the error names the node ids), a mount whose `u` gives
/// none of x, y, z ("no component given"), a mount whose `u` gives a non-finite value (the error names the mount,
/// the axis and the value), or a component two constraints give different values is `Error::Failed` (`mount`).
/// Constraints that leave a rigid-body motion, none at all included, are `Error::Failed` (`elastic solve`).
/// `mounts` and `nodal_stress` are run inputs beside `rollers`, `material` and `body_force`. `nodal_stress: true`
/// also writes `stress_nodal.json` beside `stress.json`: per region, `nodes` ascending and, in the same order,
/// `sigma_Pa`, `von_mises_Pa` and `principal_Pa` as `stress.json` has them, each the volume-weighted mean of that
/// region's cells (tets, hexes, wedges, pyramids; any but a tet with its centroid stress) at the node
/// (`rumi_fem::nodal_stress`), so an interface node has one value per region; a non-finite value is
/// `Error::Failed` (`nodal stress`).
///
/// **Export** (`options.export`, ADR-0062): [`ExportDetail::Faces`] is the plain export; from
/// [`ExportDetail::Stress`] up each face also carries its `region`, the `T_K` the run was solved with and
/// `sigma_Pa` at its nodes (each tet's stress evaluated at the node itself and each other cell's centroid
/// stress, the volume-weighted mean over the region's cells there, `rumi_fem::stress_at_nodes`: on a face of tets,
/// the stress on the face; `stress_nodal.json` keeps the mean of centroid stresses), and each region its
/// `peak_tensile_Pa` (the largest principal stress of
/// that stress over its nodes) and `peak_tensile_node`, and `reactions` holds the force each roller and each mount
/// applies to the body (`rumi_fem::reactions` summed over the components it holds; a component two supports hold
/// is the first one's); [`ExportDetail::Regions`] adds each region's `nodes`, `xyz_mm`, `cells`, `T_K`, `u_mm` and
/// `sigma_Pa`. `export` is a run input when it is not `Faces`. A non-finite nodal stress is `Error::Failed`
/// (`nodal stress`).
///
/// **Folded elements** (ADR-0099): a Tet10 mesh with an element that a curved edge folds where the solve reads it is
/// `Error::Failed` (`invalid mesh`) naming the element, before the run starts; one folded only at a node is refused
/// so by the exports that hold the stress at the nodes, and solved with `ExportDetail::Faces`. Without `options.mesh`
/// the first kind is refused as the mesh run is opened: `Error::Failed` (`mesh run`), with `rumi_mesh_gmsh`'s text.
///
/// **Loads by face** (roadmap row `loads-by-face`, R14):
///
/// - `options.pressure`: each [`Pressure`] acts on every boundary triangle of its tag as a consistent load
///   (`rumi_fem::pressure_load`: on a Tet10 mesh the curved Tri6, so a curved face is loaded on its
///   quadratic surface). A name no boundary tag has (the error lists the known ones) or a tag listed
///   twice is `Error::Failed` (`face selection`); a non-finite `p`, or a tag with a triangle that is not
///   a face of exactly one tet (a face between two elements has no outward side), is `Error::Failed`
///   (`pressure`) naming the tag. Each is refused before the run starts.
/// - `options.gravity`: each tet carries its region's `density × g` as a body force uniform in the tet
///   (`rumi_fem::ExtraLoads::tet_body_force`), on top of `input.body_force`. A region with no density, or
///   a density for no region, is `Error::Failed` (`material`); a non-finite `g` or a negative or
///   non-finite density is `Error::Failed` (`gravity`).
///
/// Each is a run input (`pressure`, `gravity`) only when given. The stress and the export's `reactions` are those
/// of the solve with the loads: a support's reaction balances the pressure and the weight it carries
/// (`rumi_fem::reactions_with`).
///
/// **General materials** (`options.general`, roadmap row `materials-2`, R14; ADR-0065) map a region name to its
/// [`GeneralMaterial`], a 6 × 6 stiffness and an expansion tensor (a constant or a curve over temperature) in a
/// material frame. A region is isotropic unless it is in `general`: every region of the mesh is in exactly one of
/// `input.materials` and `general`. A region in neither, or a key of either naming no region, is `Error::Failed`
/// (`material`) naming it. A region in both is `Error::Failed` (`general material`), and so is a material that
/// fails [`GeneralMaterial::check`] (an asymmetric or indefinite stiffness, a frame that is not orthonormal and
/// right-handed, a table not increasing in temperature) and an expansion table that does not hold `input.t_ref`,
/// each naming the region and refused before the run starts. A nodal temperature outside a region's expansion
/// table is `Error::Failed` (`elastic solve`) naming the temperature and the node: nothing is extrapolated.
/// `general` is a run input (`general_material`) only when it is not empty. With a general material every region
/// is solved through `rumi_fem::solve_elastic_general` (an isotropic region as its isotropic stiffness), and the
/// stress files and the export's `sigma_Pa` stay in the part's frame (ADR-0062); `MaterialFrame::stress_in_frame`
/// reads a stress along a material's axes.
///
/// **Bonds** (`options.bonds`, roadmap row `interface-layers`, ADR-0067). The mesh is split first along the thermal
/// run's joints, in its order (its `interfaces.json`; each joint must be a bond's `between`, same order of regions,
/// or the run is refused as `bond` naming it, since a temperature that jumps across an interface held bonded has
/// no one value at the shared node), then along the other bonds in request order (`rumi_mesh::split_interfaces`),
/// and solved with each bond's layer (`rumi_fem::solve_elastic_bonded`). A copy the thermal run did not make takes
/// the temperature of the node it copies. Every file is written on the split mesh, as the thermal run's are:
/// original ids first, the copies after; `interfaces.json` lists each split (`rumi_mesh::SplitRecord`) with its
/// `bond`. `bonds` is the run input `bonds` only when not empty. A thermal run with joints and no bond there is
/// refused. Refused as `bond` before the run starts: a `k_n` not positive and finite, a `k_s`, thickness not zero
/// or positive and finite, an `alpha` not finite. Refused as `bond` on a miss, after the stale check (the thermal
/// run's `interfaces.json` is read, and the mesh split, only then; spec E8-01), with no run written: a joint of the
/// thermal run that no bond names, an interface that cannot be split (unknown region, regions that do not touch, a
/// third region on its rim, regions that also touch outside the interface, a pair listed twice), or a split that
/// does not give the thermal run's node ids.
///
/// **Ties** (`options.ties`, plan 3227, ADR-0079): each [`Tie`] becomes `rumi_fem::tie_rows` (3 components; `Tri6`
/// on a Tet10 mesh, `Tri3` on Tet4) on the run's mesh (the split mesh with bonds), solved with
/// `rumi_fem::solve_elastic_constrained`, so a slave node follows its master face and carries no reaction. `ties`
/// is the run input `ties` (slave and master names, in order) only when not empty, so with none the run keeps its
/// id. Refused as `Error::Failed` (`tie`), after the run starts and with no run left: a slave node component a
/// roller or mount also holds (`slave node <i> of tie <slave>→<master> is also held by mount <name or index> or
/// roller <index> (component <c>)`), a slave node
/// two ties share (naming both ties), a row clash the solve finds (naming the ties of both rows), and what
/// `tie_rows` refuses (a slave off every master face's plane by more than `COINCIDENT` or beside every master face
/// by more than the tie's reach, `TIE_REACH` times the nearest edge; a tag the mesh lacks; a node on both tags).
/// A master quad is interpolated bilinearly. `Error::NotImplemented`: a tie with `options.general`, and a master
/// quad off its plane by more than `COINCIDENT` (row AY).
///
/// **Pretension** (`options.pretension`, plan 3304, ADR-0079): each [`Pretension`] splits its cut after the bonds,
/// holds the copies to their originals (`rumi_fem::pretension_rows`) with the gap force -F, and writes
/// `pretension.json` (`between`, `force_n`, `normal`, `area_mm2`, `g_mm`); `interfaces.json` lists the split with
/// its `pretension` index and no `bond`. A run input only when not empty. `Error::Failed` (`pretension`, naming
/// `pretension[i]` and the pair): a force not positive and finite, a pair a bond or joint names, a failed split, a
/// support holding a copy. `Error::NotImplemented`: with `options.general`.
pub fn run_static(
    thermal_run: &RunId,
    input: &StaticInput,
    options: &StaticOptions,
    runs_root: &Path,
) -> Result<RunId, Error> {
    let none = BTreeMap::new();
    let general = options.general.unwrap_or(&none);
    match options.mesh {
        Some(mesh) => static_run(
            mesh,
            thermal_run,
            input,
            options,
            general,
            options.bonds,
            runs_root,
        ),
        None => {
            let mesh_run = mesh_run_of(&open_thermal(runs_root, thermal_run, options.time)?)?;
            let mesh = rumi_mesh_gmsh::open_mesh(&runs_root.join(mesh_run.as_str()))
                .map_err(|e| failed("mesh run", e.to_string()))?;
            static_run(
                &mesh,
                thermal_run,
                input,
                options,
                general,
                options.bonds,
                runs_root,
            )
        }
    }
}

/// Refuses a Tet10 `mesh` with an element that a curved edge folds where a solve for `solve_for` reads it
/// (ADR-0099), as `invalid mesh`: which element, where, and `advice`. Called before a run starts, so nothing is
/// solved first and no run is left.
fn refuse_folded(mesh: &VolumeMesh, solve_for: SolveFor, advice: &str) -> Result<(), Error> {
    match folded(mesh, solve_for) {
        Some(folded) => Err(failed("invalid mesh", format!("{folded}. {advice}"))),
        None => Ok(()),
    }
}

fn failed(what: &'static str, detail: String) -> Error {
    Error::Failed { what, detail }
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

/// Opens the thermal run, refusing a bad `time` ([`stored_time`]) and then, as `Error::Failed` (`stale run`), a
/// run when a file of its mesh run that it read has changed since (`rumi_jobs::check_upstream`), because its
/// recorded mesh hashes are what the structural run is about to read.
fn open_thermal(runs_root: &Path, thermal_run: &RunId, time: Option<Time>) -> Result<Run, Error> {
    let thermal = Run::open(runs_root, thermal_run)?;
    stored_time(&thermal, time)?;
    rumi_jobs::check_upstream(runs_root, &thermal)
        .map_err(|s| failed("stale run", s.to_string()))?;
    Ok(thermal)
}

/// The key (`{}` text of the `f64`, spec E5-06 item 5) of the output time `time` of a `rumi-thermal-transient`
/// run, found in its `times.json` `keys`, or `None` for a steady run with no time. A transient run with no
/// time, a time it did not store, or a steady run with a time is `Error::Failed` (`time`), with the texts of
/// spec E5-06 item 6 (`stored: ...` lists the stored keys); a `times.json` that does not read or parse is
/// `Error::Failed` (`io`).
///
/// # Errors
///
/// As above.
pub fn stored_time(thermal: &Run, time: Option<Time>) -> Result<Option<String>, Error> {
    if thermal.manifest.tool != "rumi-thermal-transient" {
        return match time {
            None => Ok(None),
            Some(_) => Err(failed(
                "time",
                "time_s given to a steady thermal run".to_string(),
            )),
        };
    }
    let io = |e: String| {
        failed(
            "io",
            format!("times.json of run {}: {e}", thermal.id.as_str()),
        )
    };
    let bytes = std::fs::read(thermal.dir.join("times.json")).map_err(|e| io(e.to_string()))?;
    let times: Value = serde_json::from_slice(&bytes).map_err(|e| io(e.to_string()))?;
    let keys: Vec<&str> = times["keys"]
        .as_array()
        .ok_or_else(|| io("no keys array".to_string()))?
        .iter()
        .map(|k| k.as_str().ok_or_else(|| io(format!("bad key {k}"))))
        .collect::<Result<_, _>>()?;
    let stored = keys.join(", ");
    let id = thermal.id.as_str();
    let Some(time) = time else {
        return Err(failed(
            "time",
            format!("thermal run {id} is transient: time_s is required; stored: {stored}"),
        ));
    };
    let key = format!("{}", time.value());
    if keys.contains(&key.as_str()) {
        Ok(Some(key))
    } else {
        Err(failed(
            "time",
            format!("time_s {key} is not stored; stored: {stored}"),
        ))
    }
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

/// The pressures as `rumi_fem` takes them, in the order given, and the run input they make (sorted by
/// face, so the order given does not change the run); `None` when there is none. The refusals are
/// [`run_static`]'s.
fn pressure_faces(
    mesh: &VolumeMesh,
    pressure: &[Pressure],
) -> Result<(Vec<rumi_fem::PressureFace>, Option<Vec<u8>>), Error> {
    let mut seen = BTreeSet::new();
    let mut faces = Vec::new();
    for Pressure { face, p } in pressure {
        let Some(triangles) = mesh.boundary.get(face) else {
            let known: Vec<&str> = mesh.boundary.keys().map(String::as_str).collect();
            let detail = format!(
                "pressure on {face}, which no boundary face has; known: {}",
                known.join(", ")
            );
            return Err(failed("face selection", detail));
        };
        if !seen.insert(face.as_str()) {
            return Err(failed(
                "face selection",
                format!("{face} has a pressure twice"),
            ));
        }
        if !p.value().is_finite() {
            return Err(failed(
                "pressure",
                format!("{face} has the pressure {} Pa", p.value()),
            ));
        }
        faces.push(rumi_fem::PressureFace {
            triangles: triangles.clone(),
            p: *p,
        });
    }
    if pressure.is_empty() {
        return Ok((faces, None));
    }
    let mut sorted: Vec<&Pressure> = pressure.iter().collect();
    sorted.sort_by(|a, b| a.face.cmp(&b.face));
    let json: Vec<Value> = sorted
        .iter()
        .map(|l| json!({"face": l.face, "p_Pa": l.p.value()}))
        .collect();
    let bytes = serde_json::to_vec(&json).map_err(|e| failed("json", e.to_string()))?;
    Ok((faces, Some(bytes)))
}

/// Each tet's body force `density × g` in N/m³, parallel to `mesh.tets`, and the run input gravity
/// makes. The refusals are [`run_static`]'s.
fn gravity_load(
    mesh: &VolumeMesh,
    gravity: &Gravity,
) -> Result<(Vec<[BodyForce; 3]>, Vec<u8>), Error> {
    let Gravity { g, density } = *gravity;
    if let Some(c) = g.iter().find(|c| !c.value().is_finite()) {
        return Err(failed("gravity", format!("g has the component {c:?}")));
    }
    if let Some((region, rho)) = density
        .iter()
        .find(|(_, rho)| rho.value().is_nan() || rho.value() < 0.0 || rho.value().is_infinite())
    {
        let detail = format!("{region} has the density {} kg/m³", rho.value());
        return Err(failed("gravity", detail));
    }
    let rho_tet = rumi_mesh::per_region(mesh, density, "density")?;
    let load = rho_tet
        .iter()
        .map(|rho| g.map(|c| BodyForce::new(rho.value() * c.value())))
        .collect();
    let json = json!({
        "g_m_s2": g.map(|c| c.value()),
        "density_kg_m3": density
            .iter()
            .map(|(region, rho)| (region.clone(), json!(rho.value())))
            .collect::<Map<String, Value>>(),
    });
    let bytes = serde_json::to_vec(&json).map_err(|e| failed("json", e.to_string()))?;
    Ok((load, bytes))
}

/// A bond between two regions of a bonded mesh (roadmap row `interface-layers`, ADR-0067): the layer
/// `layer` across their interface, its normal from `between[0]` (side a) to `between[1]` (side b).
#[derive(Debug, Clone, PartialEq)]
pub struct Bond {
    /// The two regions, a then b: b's side of the interface gets the new node ids.
    pub between: [String; 2],
    /// The layer's stiffness per area, thickness and expansion (`BondLayer::disc` gives a bonded disc's).
    pub layer: BondLayer,
}

/// A bolt pretension (ADR-0079): the cut between two regions, split as a bond's interface is, held with a tension
/// `force` through it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pretension {
    /// The two regions, a then b: b's side of the cut gets the copies, so a support on b's side of the cut fixes
    /// them (hold side a, or swap the pair).
    pub between: [String; 2],
    /// The tension through the cut, positive and finite.
    pub force: Force,
}

/// The layer an interface of a split carries: a bond (its index in `bonds`) or a pretension (its index).
#[derive(Debug, Clone, Copy)]
enum Layer {
    Bond(usize),
    Pretension(usize),
}

/// A pretension as its run input gives it.
fn pretension_json(p: &Pretension) -> Value {
    json!({"between": p.between, "force_n": p.force.value()})
}

/// Each pretension's request values checked, refused as `pretension` naming `pretension[i]` and its pair: a
/// force not positive and finite, a pair a bond names (either order), naming `bonds[j]`, a pair of one region, a pair an earlier pretension names. Request values alone, so before the run
/// starts.
fn check_pretension(pretension: &[Pretension], bonds: &[Bond]) -> Result<(), Error> {
    for (i, p) in pretension.iter().enumerate() {
        let [a, b] = &p.between;
        let force = p.force.value();
        if !(force.is_finite() && force > 0.0) {
            let detail = format!("pretension[{i}] {a}|{b}: force_n must be positive and finite");
            return Err(failed("pretension", detail));
        }
        if a == b {
            let detail = format!("pretension[{i}] {a}|{b}: a pretension needs two regions");
            return Err(failed("pretension", detail));
        }
        if let Some(k) = pretension[..i]
            .iter()
            .position(|q| q.between.contains(a) && q.between.contains(b))
        {
            let detail = format!("pretension[{i}] {a}|{b}: pretension[{k}] also names this pair");
            return Err(failed("pretension", detail));
        }
        if let Some(j) = bonds
            .iter()
            .position(|bond| bond.between.contains(a) && bond.between.contains(b))
        {
            let detail = format!("pretension[{i}] {a}|{b}: bonds[{j}] also names this pair");
            return Err(failed("pretension", detail));
        }
    }
    Ok(())
}

/// A bond as its run input and `interfaces.json` give it.
fn bond_json(bond: &Bond) -> Value {
    let l = &bond.layer;
    json!({
        "between": bond.between,
        "k_n_Pa_m": l.k_n.value(),
        "k_s_Pa_m": l.k_s.value(),
        "thickness_mm": l.thickness.value(),
        "alpha_1_K": l.alpha.value(),
    })
}

/// The thermal run's joints, from its `interfaces.json`; none when it has no such file.
fn thermal_joints(thermal: &Run) -> Result<Vec<rumi_mesh::SplitRecord>, Error> {
    let path = thermal.dir.join("interfaces.json");
    if !path.exists() {
        return Ok(Vec::new());
    }
    serde_json::from_slice(&std::fs::read(&path)?)
        .map_err(|e| failed("thermal interfaces.json", e.to_string()))
}

/// Each bond's layer checked ([`BondLayer::check`]), refused as `bond` naming it: the request's values alone,
/// so before the run starts.
fn check_bonds(bonds: &[Bond]) -> Result<(), Error> {
    for b in bonds {
        let [a, bb] = &b.between;
        b.layer.check().map_err(|e| {
            let why = match e {
                rumi_fem::Error::Material { detail } => detail,
                e => e.to_string(),
            };
            failed("bond", format!("bond {a}|{bb}: {why}"))
        })?;
    }
    Ok(())
}

/// The mesh split for `bonds` after the thermal run's `joints`, then along each pretension ([`run_static`]): the
/// split mesh, its interfaces in split order, and the layer of each interface.
fn split_for_bonds(
    mesh: &VolumeMesh,
    joints: &[rumi_mesh::SplitRecord],
    bonds: &[Bond],
    pretension: &[Pretension],
) -> Result<(VolumeMesh, Vec<rumi_mesh::Interface>, Vec<Layer>), Error> {
    for (i, p) in pretension.iter().enumerate() {
        let [a, b] = &p.between;
        if joints
            .iter()
            .any(|j| [&j.a, &j.b].contains(&a) && [&j.a, &j.b].contains(&b))
        {
            let detail =
                format!("pretension[{i}] {a}|{b}: the thermal run has a joint on this pair");
            return Err(failed("pretension", detail));
        }
    }
    let mut order = Vec::with_capacity(bonds.len());
    for j in joints {
        let Some(b) = bonds
            .iter()
            .position(|b| b.between == [j.a.clone(), j.b.clone()])
        else {
            let detail = format!(
                "the thermal run has a joint between {} and {}; name a bond between them, in that order (a temperature that jumps across a bonded interface has no one value at the shared node)",
                j.a, j.b
            );
            return Err(failed("bond", detail));
        };
        order.push(b);
    }
    let rest: Vec<usize> = (0..bonds.len()).filter(|b| !order.contains(b)).collect();
    order.extend(rest);
    let pairs: Vec<[&str; 2]> = order
        .iter()
        .map(|&b| [bonds[b].between[0].as_str(), bonds[b].between[1].as_str()])
        .collect();
    let (mut split, mut interfaces) =
        rumi_mesh::split_interfaces(mesh, &pairs).map_err(|e| failed("bond", e.to_string()))?;
    let records = rumi_mesh::split_records(&interfaces);
    if let Some((got, want)) = records.iter().zip(joints).find(|(got, want)| got != want) {
        let detail = format!(
            "splitting {}|{} gives copies from node {} ({} of them), the thermal run's from {} ({}): is this the thermal run's mesh?",
            got.a,
            got.b,
            got.first,
            got.copied.len(),
            want.first,
            want.copied.len()
        );
        return Err(failed("bond", detail));
    }
    let mut layers: Vec<Layer> = order.into_iter().map(Layer::Bond).collect();
    for (i, p) in pretension.iter().enumerate() {
        let [a, b] = &p.between;
        let (next, interface) = rumi_mesh::split_interface(&split, a, b).map_err(|e| {
            let apart = if share_a_face(&split, a, b) {
                ""
            } else {
                "the regions share no face: "
            };
            failed("pretension", format!("pretension[{i}] {a}|{b}: {apart}{e}"))
        })?;
        split = next;
        interfaces.push(interface);
        layers.push(Layer::Pretension(i));
    }
    check_split(&split, &interfaces)?;
    Ok((split, interfaces, layers))
}

/// Whether a tet of region `a` and a tet of region `b` have a face in common. True when either region is
/// not in the mesh or the mesh has no region per tet: `split_interface` then names the refusal.
fn share_a_face(mesh: &VolumeMesh, a: &str, b: &str) -> bool {
    use std::collections::HashSet;
    const FACES: [[usize; 3]; 4] = [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]];
    if mesh.regions.len() != mesh.tets.len()
        || !mesh.regions.iter().any(|r| r == a)
        || !mesh.regions.iter().any(|r| r == b)
    {
        return true;
    }
    let faces_of = |region: &str| -> HashSet<[usize; 3]> {
        mesh.tets
            .iter()
            .zip(&mesh.regions)
            .filter(|(_, r)| r.as_str() == region)
            .flat_map(|(t, _)| {
                FACES.map(|f| {
                    let mut key = f.map(|i| t[i]);
                    key.sort_unstable();
                    key
                })
            })
            .collect()
    };
    let in_a = faces_of(a);
    faces_of(b).iter().any(|f| in_a.contains(f))
}

/// The area of an interface's cut, mm^2: a's triangles as Tri6 faces (corners `a_side`, mid-edge nodes
/// `a_mids`; the edge midpoints on Tet4), integrated with a 3-point degree-2 rule on |J|, exact for a planar cut.
fn cut_area(mesh: &VolumeMesh, interface: &rumi_mesh::Interface) -> f64 {
    let xyz = |n: usize| {
        let p = &mesh.nodes[n];
        [p.x.value(), p.y.value(), p.z.value()]
    };
    // Gauss points (L1, L2) of the degree-2 rule on the reference triangle, each of weight 1/6.
    const GAUSS: [(f64, f64); 3] = [
        (1.0 / 6.0, 1.0 / 6.0),
        (2.0 / 3.0, 1.0 / 6.0),
        (1.0 / 6.0, 2.0 / 3.0),
    ];
    interface
        .a_side
        .iter()
        .enumerate()
        .map(|(i, &[p, q, r])| {
            let c = [xyz(p), xyz(q), xyz(r)];
            let mids: [[f64; 3]; 3] = match interface.a_mids.get(i) {
                Some(m) => m.map(xyz),
                None => [[0, 1], [1, 2], [2, 0]]
                    .map(|[i, j]| std::array::from_fn(|k| 0.5 * (c[i][k] + c[j][k]))),
            };
            let x = [c[0], c[1], c[2], mids[0], mids[1], mids[2]];
            GAUSS
                .iter()
                .map(|&(l1, l2)| {
                    let l0 = 1.0 - l1 - l2;
                    let d_xi = [
                        -(4.0 * l0 - 1.0),
                        4.0 * l1 - 1.0,
                        0.0,
                        4.0 * (l0 - l1),
                        4.0 * l2,
                        -4.0 * l2,
                    ];
                    let d_eta = [
                        -(4.0 * l0 - 1.0),
                        0.0,
                        4.0 * l2 - 1.0,
                        -4.0 * l1,
                        4.0 * l1,
                        4.0 * (l0 - l2),
                    ];
                    let u: [f64; 3] =
                        std::array::from_fn(|k| (0..6).map(|n| d_xi[n] * x[n][k]).sum());
                    let v: [f64; 3] =
                        std::array::from_fn(|k| (0..6).map(|n| d_eta[n] * x[n][k]).sum());
                    let w = [
                        u[1] * v[2] - u[2] * v[1],
                        u[2] * v[0] - u[0] * v[2],
                        u[0] * v[1] - u[1] * v[0],
                    ];
                    w.iter().map(|c| c * c).sum::<f64>().sqrt() / 6.0
                })
                .sum::<f64>()
        })
        .sum()
}

/// A support's name in a refusal: `mount <name>`, `mount <index>` or `roller <index>`.
fn holder_name(kind: SupportKind, index: usize, mounts: &[Mount]) -> String {
    match (kind, mounts.get(index)) {
        (SupportKind::Mount, Some(Mount::Face { name, .. })) => format!("mount {name}"),
        (SupportKind::Mount, _) => format!("mount {index}"),
        (SupportKind::Roller, _) => format!("roller {index}"),
    }
}

/// Refuses a support on a mid-edge node that `rows` (`rumi_fem::shared_edge_rows`) holds to its edge's ends,
/// as `mount`, naming the support: the solve would only name a dof.
fn refuse_held_shared_nodes(
    rows: &[rumi_fem::Constraint],
    owned: &[Owned],
    mounts: &[Mount],
) -> Result<(), Error> {
    let ends: BTreeMap<usize, [usize; 2]> = rows
        .iter()
        .map(|r| (r.slave.0, [r.terms[0].0.0, r.terms[1].0.0]))
        .collect();
    for &((node, axis, _), (kind, index)) in owned {
        if let Some([a, b]) = ends.get(&node) {
            let holder = holder_name(kind, index, mounts);
            let detail = format!(
                "shared mid-edge node {node} is held by {holder} (component {}): it is on an edge a hex, wedge or \
                 pyramid shares and follows that edge's ends, nodes {a} and {b}, so hold those instead",
                axis as usize
            );
            return Err(failed("mount", detail));
        }
    }
    Ok(())
}

/// A 3 × 3 tensor's values, for a run input.
fn tensor_json<T: Copy>(t: &[[T; 3]; 3], value: impl Fn(T) -> f64) -> Value {
    json!(t.map(|row| row.map(&value)))
}

/// Every region's material as a general one, and the run input `general` makes: the isotropic regions
/// of `materials` as their isotropic stiffness beside the regions of `general`. The refusals are
/// [`run_static`]'s. Called only with a non-empty `general`.
fn general_by_region(
    mesh: &VolumeMesh,
    materials: &BTreeMap<String, ElasticMaterial>,
    general: &BTreeMap<String, GeneralMaterial>,
    t_ref: Temperature,
) -> Result<(BTreeMap<String, GeneralMaterial>, Vec<u8>), Error> {
    let both: Vec<&str> = general
        .keys()
        .filter(|region| materials.contains_key(*region))
        .map(String::as_str)
        .collect();
    if !both.is_empty() {
        let detail = format!(
            "regions with both an elastic material and a general material: {}",
            both.join(", ")
        );
        return Err(failed("general material", detail));
    }
    let mut by_region: BTreeMap<String, GeneralMaterial> = materials
        .iter()
        .map(|(region, m)| (region.clone(), GeneralMaterial::isotropic(*m)))
        .collect();
    by_region.extend(
        general
            .iter()
            .map(|(region, m)| (region.clone(), m.clone())),
    );
    // One error naming every region with no material and every key naming no region.
    rumi_mesh::per_region(mesh, &by_region, "elastic or general material")?;
    let mut input = Map::new();
    for (region, m) in general {
        let named = |e: rumi_fem::Error| failed("general material", format!("{region}: {e}"));
        m.check().map_err(named)?;
        let expansion = match &m.expansion {
            Expansion::Constant(alpha) => ("expansion_per_K", tensor_json(alpha, |a| a.value())),
            Expansion::Curve(curve) => {
                // The table holds the stress-free temperature, or the run is refused before it starts.
                curve.strain(t_ref, t_ref).map_err(named)?;
                let table: Vec<Value> = curve
                    .points
                    .iter()
                    .map(|(t, alpha)| {
                        json!({"T_K": t.value(), "alpha_per_K": tensor_json(alpha, |a| a.value())})
                    })
                    .collect();
                ("expansion_table", Value::from(table))
            }
        };
        let frame = [m.frame.x, m.frame.y, m.frame.z].map(|axis| axis.map(|c| c.value()));
        input.insert(
            region.clone(),
            json!({
                "stiffness_Pa": m.stiffness.map(|row| row.map(|c| c.value())),
                expansion.0: expansion.1,
                "frame": frame,
            }),
        );
    }
    let bytes = serde_json::to_vec(&input).map_err(|e| failed("json", e.to_string()))?;
    Ok((by_region, bytes))
}

/// The material of every tet, for the isotropic functions of `rumi-fem` or for the general ones.
enum TetMaterials<'a> {
    Isotropic(Vec<ElasticMaterial>),
    General(Vec<&'a GeneralMaterial>),
}

/// On a mesh with hexes or wedges, the loads built on tets alone are `Error::NotImplemented` by name (plan 3390's
/// Non-goals): a load that skipped those cells or faces would be silently partial. Checked on the request alone,
/// before any run is opened.
fn refuse_tet_only_loads(
    options: &StaticOptions,
    general: &BTreeMap<String, GeneralMaterial>,
) -> Result<(), Error> {
    let refused = [
        (
            !options.pressure.is_empty(),
            "a pressure on a mesh with hexes or wedges",
        ),
        (
            options.gravity.is_some(),
            "gravity (a per-tet body force) on a mesh with hexes or wedges",
        ),
        (
            !options.bonds.is_empty(),
            "a bond on a mesh with hexes or wedges",
        ),
        (
            !options.pretension.is_empty(),
            "a pretension on a mesh with hexes or wedges",
        ),
        (
            !general.is_empty(),
            "a general material on a mesh with hexes or wedges",
        ),
    ];
    match refused.into_iter().find(|(given, _)| *given) {
        Some((_, what)) => Err(Error::NotImplemented { what }),
        None => Ok(()),
    }
}

/// Every static run ([`run_static`]), on its mesh, with `general` empty for every region isotropic.
fn static_run(
    mesh: &VolumeMesh,
    thermal_run: &RunId,
    input: &StaticInput,
    options: &StaticOptions,
    general: &BTreeMap<String, GeneralMaterial>,
    bonds: &[Bond],
    runs_root: &Path,
) -> Result<RunId, Error> {
    let &StaticOptions {
        export,
        pressure,
        gravity,
        ties,
        pretension,
        time,
        ..
    } = options;
    let &StaticInput {
        t_ref,
        materials,
        body_force,
        rollers,
        mounts,
        nodal_stress,
    } = input;
    let json_err = |e: serde_json::Error| failed("json", e.to_string());

    if !mesh.is_all_tets() {
        refuse_tet_only_loads(options, general)?;
    }

    if !options.pretension.is_empty() && !general.is_empty() {
        return Err(Error::NotImplemented {
            what: "a pretension with a general material (plan 3304: bonds and ties entered this way)",
        });
    }
    if !options.ties.is_empty() && !general.is_empty() {
        return Err(Error::NotImplemented {
            what: "a tie with a general material (plan 3227: the hubs carry the rows, one wiring item)",
        });
    }

    let thermal = open_thermal(runs_root, thermal_run, time)?;
    let time_key = stored_time(&thermal, time)?;
    let mesh_run = mesh_run_of(&thermal)?;

    // Bonds (ADR-0067): their values checked and their run input made from the request alone. The thermal
    // run's joints and the split are on a miss only, after `Run::start` (below).
    check_bonds(bonds)?;
    let listed: Vec<Value> = bonds.iter().map(bond_json).collect();
    let bonds_bytes = serde_json::to_vec(&listed).map_err(json_err)?;
    check_pretension(pretension, bonds)?;
    let pretension_listed: Vec<Value> = pretension.iter().map(pretension_json).collect();
    let pretension_bytes = serde_json::to_vec(&pretension_listed).map_err(json_err)?;

    // With no general material this is the isotropic run, to the bit; with one, every region goes
    // through the general functions (ADR-0065).
    let by_region;
    let (tet_material, general_bytes) = if general.is_empty() {
        let per_tet = rumi_mesh::per_region(mesh, materials, "elastic material")?;
        (TetMaterials::Isotropic(per_tet), None)
    } else {
        let (all, bytes) = general_by_region(mesh, materials, general, t_ref)?;
        by_region = all;
        let per_tet = mesh.regions.iter().map(|r| &by_region[r]).collect();
        (TetMaterials::General(per_tet), Some(bytes))
    };

    let owned = owned_constraints(mesh, rollers, mounts)?;
    // The rows that follow from the mesh, not from the request (ADR-0106), so they are no run input. A mesh
    // that has any cannot be split (bonds and pretension are refused on it), so these hold for the solve.
    let shared = rumi_fem::shared_edge_rows(mesh);
    refuse_held_shared_nodes(&shared, &owned, mounts)?;
    let (pressure_faces, pressure_bytes) = pressure_faces(mesh, pressure)?;
    // The pressure's load, before the run starts: a tag whose triangle is not a face of exactly one tet
    // is the request's fault, refused with the tag's name and no run. With no pressure the list stays
    // empty, which is no extra load (`rumi_fem::ExtraLoads`).
    let pushed = if pressure_faces.is_empty() {
        Vec::new()
    } else {
        rumi_fem::pressure_load(mesh, &pressure_faces).map_err(|e| {
            let on = match &e {
                rumi_fem::Error::NotBoundaryFace { triangle, .. } => pressure
                    .iter()
                    .zip(&pressure_faces)
                    .find(|(_, face)| face.triangles.contains(triangle))
                    .map(|(named, _)| format!("{}: ", named.face)),
                _ => None,
            };
            failed("pressure", format!("{}{e}", on.unwrap_or_default()))
        })?
    };
    let (weight, gravity_bytes) = match &gravity {
        Some(gravity) => {
            let (load, bytes) = gravity_load(mesh, gravity)?;
            (load, Some(bytes))
        }
        None => (Vec::new(), None),
    };

    let rollers_json: Vec<Value> = rollers
        .iter()
        .map(|(p, a)| json!({"plane_axis": format!("{:?}", p.axis), "at_mm": p.at.value(), "fixes": format!("{a:?}")}))
        .collect();
    let rollers_bytes = serde_json::to_vec(&rollers_json).map_err(json_err)?;
    let mounts_bytes = serde_json::to_vec(&mount::inputs_json(mounts)).map_err(json_err)?;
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
    let ties_json: Vec<Value> = ties
        .iter()
        .map(|t| json!({"slave": t.slave, "master": t.master}))
        .collect();
    let ties_bytes = serde_json::to_vec(&ties_json).map_err(json_err)?;
    let mut inputs: Vec<(&str, &[u8])> = vec![
        ("rollers", &rollers_bytes),
        ("material", material.as_bytes()),
        ("body_force", &body_force_bytes),
        ("mounts", &mounts_bytes),
        ("nodal_stress", &nodal_stress_bytes),
    ];
    inputs.extend(export_input(export).map(|detail| ("export", detail)));
    // Run inputs only when given, so a run without them keeps the id it had before `loads-by-face`.
    inputs.extend(pressure_bytes.as_deref().map(|bytes| ("pressure", bytes)));
    inputs.extend(gravity_bytes.as_deref().map(|bytes| ("gravity", bytes)));
    // And so for the general materials: a run without them keeps the id it had before `materials-2`.
    inputs.extend(
        general_bytes
            .as_deref()
            .map(|bytes| ("general_material", bytes)),
    );
    // And so for a transient run's output time (plan 3194): the key, so a different time is a different run.
    inputs.extend(time_key.as_deref().map(|key| ("time", key.as_bytes())));
    // And so for the bonds (row `interface-layers`), in request order: a run without them keeps its id.
    if !bonds.is_empty() {
        inputs.push(("bonds", &bonds_bytes));
    }
    // And so for the pretensions (plan 3304): a run without them keeps its id.
    if !pretension.is_empty() {
        inputs.push(("pretension", &pretension_bytes));
    }
    // And so for the ties (plan 3227): a run without them keeps its id.
    if !ties.is_empty() {
        inputs.push(("ties", &ties_bytes));
    }
    // A mesh of more than tets is refused by the in-house mesher and with linear elements.
    let (displacement, smaller) = if mesh.is_all_tets() {
        (
            "use the in-house mesher, a smaller size, or linear elements",
            "a smaller size or, for a Gmsh mesh, the in-house mesher",
        )
    } else {
        ("use a smaller size", "a smaller size")
    };
    refuse_folded(
        mesh,
        SolveFor::Displacement,
        &format!("No displacement can be solved on this mesh: {displacement}"),
    )?;
    if export != ExportDetail::Faces {
        refuse_folded(
            mesh,
            SolveFor::NodalStress,
            &format!(
                "The stress at the nodes, which the exports `stress` and `regions` hold, cannot be read on this mesh: \
                 export `faces`, or use {smaller}. If an older rumi made the mesh with Gmsh, start again from the mesh \
                 step: such a mesh is now repaired"
            ),
        )?;
    }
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
        // Bonds and the thermal run's joints (ADR-0067): the mesh split as the thermal run split it, then
        // along the other bonds, and everything below on the split mesh, whose node ids the supports and
        // the pressure's load are taken again on. Only on a miss, after `Run::start` has checked the
        // thermal run's files, so a hit never splits and a stale `interfaces.json` is `stale run` (spec
        // E8-01). With neither, the mesh as given: the run as before, to the bit.
        let joints = thermal_joints(&thermal)?;
        let split_mesh;
        let (mut interfaces, mut layer_of) = (Vec::new(), Vec::new());
        let (mesh, owned, pushed) =
            if joints.is_empty() && bonds.is_empty() && pretension.is_empty() {
                (mesh, owned, pushed)
            } else {
                let (split, split_interfaces, order) =
                    split_for_bonds(mesh, &joints, bonds, pretension)?;
                split_mesh = split;
                interfaces = split_interfaces;
                layer_of = order;
                let owned = owned_constraints(&split_mesh, rollers, mounts)?;
                let pushed = if pressure_faces.is_empty() {
                    Vec::new()
                } else {
                    let (faces, _) = self::pressure_faces(&split_mesh, pressure)?;
                    rumi_fem::pressure_load(&split_mesh, &faces)
                        .map_err(|e| failed("pressure", e.to_string()))?
                };
                (&split_mesh, owned, pushed)
            };
        let fixed: Vec<(usize, Axis, Length)> = owned.iter().map(|(c, _)| *c).collect();
        let mut rows = tie_constraints(mesh, ties, &owned, mounts)?;
        // The pretensions (plan 3304): after the bonds' interfaces in the split list, each cut's copies held
        // to their originals with its own gap dof.
        let mut cuts = Vec::new();
        for (interface, layer) in interfaces.iter().zip(&layer_of) {
            let &Layer::Pretension(i) = layer else {
                continue;
            };
            let [a, b] = &pretension[i].between;
            let pairs: Vec<(usize, usize)> = interface
                .copied
                .iter()
                .enumerate()
                .map(|(k, &original)| (interface.first + k, original))
                .collect();
            for &(copy, _) in &pairs {
                if let Some(&((_, axis, _), (kind, index))) =
                    owned.iter().find(|((n, ..), _)| *n == copy)
                {
                    let holder = holder_name(kind, index, mounts);
                    let detail = format!(
                        "pretension[{i}] {a}|{b}: copy node {copy} is also held by {holder} (component {}); the copies are on {b}'s side of the cut: hold {a}'s side or swap the pair",
                        axis as usize
                    );
                    return Err(failed("pretension", detail));
                }
            }
            let normal = rumi_fem::cut_normal(mesh, interface)
                .map_err(|e| failed("pretension", format!("pretension[{i}] {a}|{b}: {e}")))?;
            rows.rows
                .extend(rumi_fem::pretension_rows(&pairs, normal, cuts.len()));
            cuts.push((i, normal, cut_area(mesh, interface)));
        }
        // After the ties' and pretensions' rows, whose indexes a refusal names them by.
        rows.rows.extend(shared);
        let gap_force: Vec<Force> = cuts
            .iter()
            .map(|&(i, ..)| Force::new(-pretension[i].force.value()))
            .collect();
        let tag_nodes = tag_nodes(mesh);
        // Nodal temperatures, by node id. Read only on a miss, after `Run::start` has checked the thermal
        // run's files, so a hit and a stale run never open them (spec E8-01).
        let nodal_path = match &time_key {
            Some(key) => thermal.dir.join("t").join(key).join("nodal.json"),
            None => thermal.dir.join("nodal.json"),
        };
        let nodal_t: Value =
            serde_json::from_slice(&std::fs::read(nodal_path)?).map_err(json_err)?;
        let mut temperature = vec![None; mesh.nodes.len()];
        for n in nodal_t.as_array().into_iter().flatten() {
            let (Some(id), Some(t)) = (n["id"].as_u64(), n["T_K"].as_f64()) else {
                return Err(failed("thermal nodal.json", format!("bad entry {n}")));
            };
            if let Some(slot) = temperature.get_mut(id as usize) {
                *slot = Some(Temperature::new(t));
            }
        }
        // On a split mesh (ADR-0067): the thermal run's nodes are the first ones, a copy it did not make
        // takes the temperature of the node it copies, and a node it has beyond the mesh is an error.
        let records = rumi_mesh::split_records(&interfaces);
        if !records.is_empty() {
            if let Some(n) = nodal_t
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|n| n["id"].as_u64())
                .find(|&id| id as usize >= mesh.nodes.len())
            {
                let detail = format!(
                    "node {n} is beyond the split mesh's {} nodes",
                    mesh.nodes.len()
                );
                return Err(failed("thermal nodal.json", detail));
            }
            for record in &records[joints.len()..] {
                for (i, &c) in record.copied.iter().enumerate() {
                    if temperature[record.first + i].is_none() {
                        temperature[record.first + i] = temperature[c];
                    }
                }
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
        let extra = rumi_fem::ExtraLoads {
            nodal_force: &pushed,
            tet_body_force: &weight,
        };
        let fem_bonds: Vec<rumi_fem::Bond> = interfaces
            .iter()
            .zip(&layer_of)
            .filter_map(|(pairs, layer)| match *layer {
                Layer::Bond(b) => Some(rumi_fem::Bond {
                    pairs,
                    layer: bonds[b].layer,
                }),
                Layer::Pretension(_) => None,
            })
            .collect();
        // With no bonds the bonded solves are `solve_elastic_general` and the isotropic solve with the
        // extra loads alone; the default options are Hex8's full integration, which a tet mesh never reads.
        let (u, gap) = match &tet_material {
            TetMaterials::Isotropic(m) => rumi_fem::solve_elastic_constrained(
                mesh,
                m,
                &loads,
                &extra,
                &fem_bonds,
                &fixed,
                &rows.rows,
                &gap_force,
                &rumi_fem::ElasticOptions::default(),
            )
            .map(|c| (c.u, c.gap)),
            TetMaterials::General(m) => {
                rumi_fem::solve_elastic_general_bonded(mesh, m, &loads, &extra, &fem_bonds, &fixed)
                    .map(|u| (u, Vec::new()))
            }
        }
        .map_err(|e| rows.refusal(e, "elastic solve"))?;
        finite_displacement(&u)?;
        // One entry per cell, in ADR-0058's order (tets, hexes, wedges, pyramids): Tet4 stress is constant per
        // tet; a Tet10's (ADR-0024) and any other cell's is the stress at its centroid.
        let sigma = match &tet_material {
            TetMaterials::Isotropic(m) => rumi_fem::element_stress(mesh, m, &loads, &u),
            TetMaterials::General(m) => rumi_fem::element_stress_general(mesh, m, &loads, &u),
        }
        .map_err(|e| failed("element stress", e.to_string()))?;
        let stress = stress_entries(&sigma, &mesh.regions)?;
        // `stress_nodal.json`: the mean, at each node, of its cells' centroid stresses.
        let stress_nodal = if nodal_stress {
            let nodal = rumi_fem::nodal_stress(mesh, &sigma)
                .map_err(|e| failed("nodal stress", e.to_string()))?;
            Some(nodal_stress_entries(&nodal)?)
        } else {
            None
        };
        // The export's stress (ADR-0062): each tet's stress at the node itself, so a stress that varies
        // across a tet (bending) is followed to the face; any other cell gives its centroid stress. The
        // peak is taken from it, which also checks it is finite.
        let export_sigma = if export == ExportDetail::Faces {
            None
        } else {
            let at_nodes = match &tet_material {
                TetMaterials::Isotropic(m) => rumi_fem::stress_at_nodes(mesh, m, &loads, &u),
                TetMaterials::General(m) => rumi_fem::stress_at_nodes_general(mesh, m, &loads, &u),
            }
            .map_err(|e| failed("nodal stress", e.to_string()))?;
            Some(at_nodes)
        };
        let peaks = export_sigma.as_ref().map(peak_tensile).transpose()?;
        let supports = if export == ExportDetail::Faces {
            Vec::new()
        } else {
            let reaction = match &tet_material {
                TetMaterials::Isotropic(m) => rumi_fem::reactions_constrained(
                    mesh, m, &loads, &extra, &fem_bonds, &rows.rows, &u,
                ),
                TetMaterials::General(m) => {
                    rumi_fem::reactions_general_bonded(mesh, m, &loads, &extra, &fem_bonds, &u)
                }
            }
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

        // `interfaces.json` (ADR-0067), only on a split mesh: each split's regions and copies, and its
        // bond's constants.
        let interfaces_json = (!records.is_empty())
            .then(|| -> Result<Value, Error> {
                let mut listed = Vec::with_capacity(records.len());
                for (n, record) in records.iter().enumerate() {
                    let mut value = serde_json::to_value(record).map_err(json_err)?;
                    // A thermal joint with no layer entry is not possible: every joint is a bond's.
                    match layer_of[n] {
                        Layer::Bond(b) => value["bond"] = bond_json(&bonds[b]),
                        Layer::Pretension(i) => value["pretension"] = json!(i),
                    }
                    listed.push(value);
                }
                Ok(Value::from(listed))
            })
            .transpose()?;
        // `pretension.json`: each cut's force, its normal (from a to b), its area and the opening `g`.
        let pretension_json = (!cuts.is_empty()).then(|| {
            Value::from(
                cuts.iter()
                    .zip(&gap)
                    .map(|(&(i, normal, area), g)| {
                        json!({
                            "between": pretension[i].between,
                            "force_n": pretension[i].force.value(),
                            "normal": normal.map(|c| c.value()),
                            "area_mm2": area,
                            "g_mm": g.value(),
                        })
                    })
                    .collect::<Vec<_>>(),
            )
        });
        let files = [
            ("interfaces.json", interfaces_json),
            ("pretension.json", pretension_json),
            (mount::MOUNTS, mount::near_json(mesh, mounts)),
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
                stress: export_sigma.as_ref(),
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
    /// error `what`.
    fn refusal(&self, e: rumi_fem::Error, what: &'static str) -> Error {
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
                failed("tie", format!("{}: {detail}", names.join(" and ")))
            }
            e => failed(what, e.to_string()),
        }
    }
}

/// The rows of `ties` on `mesh` (3 components; `Tri6` on a Tet10 mesh, `Tri3` on Tet4), refused before the solve
/// when a slave component is also held by a roller or mount in `owned`, or is the slave of two ties.
fn tie_constraints<'a>(
    mesh: &VolumeMesh,
    ties: &'a [Tie],
    owned: &[Owned],
    mounts: &[Mount],
) -> Result<TieRows<'a>, Error> {
    let interp = if mesh.tet_mids.is_empty() {
        rumi_fem::Interp::Tri3
    } else {
        rumi_fem::Interp::Tri6
    };
    let mut out = TieRows {
        rows: Vec::new(),
        tie_of: Vec::new(),
        ties,
    };
    let mut slave_of: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (t, tie) in ties.iter().enumerate() {
        let rows = rumi_fem::tie_rows(mesh, tie, interp, 3).map_err(|e| match e {
            rumi_fem::Error::NotImplemented { what } => Error::NotImplemented { what },
            // `tie_rows` puts the tie's name in `detail`; its `first` is no row the user gave.
            rumi_fem::Error::Constraint { detail, .. } => failed("tie", detail),
            e => failed("tie", e.to_string()),
        })?;
        for row in rows {
            let (node, c) = row.slave;
            if let Some(&other) = slave_of.get(&row.slave)
                && other != t
            {
                return Err(failed(
                    "tie",
                    format!(
                        "slave node {node} is the slave of tie {} and of tie {}",
                        out.arrow(other),
                        out.arrow(t)
                    ),
                ));
            }
            slave_of.insert(row.slave, t);
            if let Some(&(_, (kind, index))) = owned
                .iter()
                .find(|((n, axis, _), _)| (*n, *axis as usize) == (node, c))
            {
                let holder = holder_name(kind, index, mounts);
                return Err(failed(
                    "tie",
                    format!(
                        "slave node {node} of tie {} is also held by {holder} (component {c})",
                        out.arrow(t)
                    ),
                ));
            }
            out.rows.push(row);
            out.tie_of.push(t);
        }
    }
    Ok(out)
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

/// `stress.json`'s entries: per cell, in ADR-0058's order (tets, hexes, wedges, pyramids), `id`, `region`, `sigma_Pa`,
/// `von_mises_Pa` and `principal_Pa`. A non-finite value, or a stress count other than the region count, is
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
                    detail: format!("cell {t} ({region}) has a non-finite stress value {v}"),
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
#[path = "../tests/tolerances.rs"]
mod test_tolerances;

#[cfg(test)]
mod tests {
    use super::*;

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

    /// Given a pretension whose split fails, once on the same region named twice and once on
    /// two that share none; when `split_for_bonds` refuses it; then only the second says "share no face".
    /// oracle: property the refusal text is unchanged by running `share_a_face` only on failure (#3350)
    #[test]
    fn only_a_split_of_regions_sharing_no_face_says_so() {
        let refuse = |tets: Vec<[usize; 4]>, between: [&str; 2]| {
            let mesh = VolumeMesh {
                tets,
                regions: vec!["a".into(), "b".into()],
                ..VolumeMesh::default()
            };
            let p = Pretension {
                between: between.map(String::from),
                force: Force::new(1.0),
            };
            match split_for_bonds(&mesh, &[], &[], &[p]) {
                Err(Error::Failed {
                    what: "pretension",
                    detail,
                }) => detail,
                other => panic!("expected pretension refusal, got {other:?}"),
            }
        };
        let sharing = refuse(vec![[0, 1, 2, 3], [0, 1, 2, 4]], ["a", "a"]);
        assert!(!sharing.contains("share no face"), "{sharing}");
        let apart = refuse(vec![[0, 1, 2, 3], [4, 5, 6, 7]], ["a", "b"]);
        assert!(apart.contains("the regions share no face: "), "{apart}");
    }

    /// Given one Tri6 cut face, corners (0,0,0), (2,0,0), (0,2,0), whose edge 0-1 mid node is moved outward by
    /// d = 0.3 in the plane; when `cut_area` integrates it; then it is the straight triangle's 2 plus
    /// (2/3) d (edge length 2) within `MPC_ROUND_OFF_REL`.
    /// oracle: closed-form area between a chord and a parabolic arc, (2/3) * chord * sagitta
    #[test]
    fn cut_area_counts_curved_edges() {
        let p = |x, y| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(0.0),
        };
        let d = 0.3;
        let mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0),
                p(2.0, 0.0),
                p(0.0, 2.0),
                p(1.0, -d),
                p(1.0, 1.0),
                p(0.0, 1.0),
            ],
            ..Default::default()
        };
        let interface = rumi_mesh::Interface {
            a_side: vec![[0, 1, 2]],
            a_mids: vec![[3, 4, 5]],
            ..Default::default()
        };
        let want = 2.0 + 2.0 / 3.0 * d * 2.0;
        let got = cut_area(&mesh, &interface);
        assert!(
            (got - want).abs() <= rumi_core::tolerance::MPC_ROUND_OFF_REL.ratio().value() * want,
            "{got} against {want}"
        );
    }

    /// Two tets: A (nodes 0..4) under z = 0 with its top face `m`, B (nodes 4..8) above it with its z = 0 face
    /// `s` (nodes 4, 5, 6) lying inside `m`.
    fn tied_pair() -> VolumeMesh {
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(2.0, 0.0, 0.0),
                p(0.0, 2.0, 0.0),
                p(0.0, 0.0, -2.0),
                p(0.25, 0.25, 0.0),
                p(1.0, 0.25, 0.0),
                p(0.25, 1.0, 0.0),
                p(0.25, 0.25, 2.0),
            ],
            tets: vec![[0, 1, 2, 3], [4, 5, 6, 7]],
            regions: vec!["metal".into(); 2],
            boundary: BTreeMap::from([
                ("m".to_string(), vec![[0, 1, 2]]),
                ("s".to_string(), vec![[4, 5, 6]]),
            ]),
            ..Default::default()
        }
    }

    /// A hand-made thermal run (no Gmsh): one upstream mesh run and a `nodal.json` at `t` K for `nodes`.
    fn thermal_for(name: &str, nodes: usize, t: f64) -> (std::path::PathBuf, RunId) {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp")).join(name);
        let _ = std::fs::remove_dir_all(&root);
        let mesh = Run::create(&root, "gmsh", "0", &[], &[]).expect("mesh run");
        let thermal = Run::create(&root, "rumi-thermal", "0", &[], &[mesh.id]).expect("thermal");
        let nodal: Vec<Value> = (0..nodes).map(|id| json!({"id": id, "T_K": t})).collect();
        std::fs::write(
            thermal.dir.join("nodal.json"),
            serde_json::to_vec(&nodal).unwrap(),
        )
        .expect("nodal.json");
        (root, thermal.id)
    }

    fn fix_nodes(mesh: &VolumeMesh, nodes: &[usize]) -> Vec<Mount> {
        let zero = Some(Length::new(0.0));
        nodes
            .iter()
            .map(|&n| Mount::Point {
                at: mesh.nodes[n],
                u: [zero, zero, zero],
            })
            .collect()
    }

    fn run_with(
        name: &str,
        mounts: &[Mount],
        mesh: &VolumeMesh,
        ties: &[Tie],
        general: Option<&BTreeMap<String, GeneralMaterial>>,
    ) -> (std::path::PathBuf, Result<RunId, Error>) {
        use rumi_core::{Cte, Ratio};
        let (root, thermal) = thermal_for(name, mesh.nodes.len(), 300.0);
        let materials = BTreeMap::from([(
            "metal".to_string(),
            ElasticMaterial {
                e: Stress::new(70e9),
                nu: Ratio::new(0.3),
                alpha: Cte::new(23e-6),
            },
        )]);
        let input = StaticInput {
            t_ref: Temperature::new(300.0),
            materials: &materials,
            body_force: [BodyForce::new(0.0); 3],
            rollers: &[],
            mounts,
            nodal_stress: false,
        };
        let r = run_static(
            &thermal,
            &input,
            &StaticOptions {
                mesh: Some(mesh),
                ties,
                general,
                ..Default::default()
            },
            &root,
        );
        (root, r)
    }

    fn tie(slave: &str, master: &str) -> Tie {
        Tie {
            slave: slave.into(),
            master: master.into(),
        }
    }

    /// Given a mesh with no ties; when `ties` is `&[]` and when it is left to default; then both are the
    /// same run and neither writes a `ties` input; and with a tie the run has a different id and the input.
    /// oracle: property ADR-0074: a run input is written only when given, so existing run ids hold
    #[test]
    fn no_ties_keeps_the_run_id_and_writes_no_input() {
        let mesh = tied_pair();
        let all = fix_nodes(&mesh, &[0, 1, 2, 3, 4, 5, 6, 7]);
        let (root, a) = run_with("ties_none_a", &all, &mesh, &[], None);
        let a = a.expect("run");
        let manifest = Run::open(&root, &a).expect("open").manifest;
        assert!(
            !manifest.inputs.contains_key("ties"),
            "{:?}",
            manifest.inputs
        );
        let (root, b) = run_with("ties_none_b", &all, &mesh, &[], None);
        assert_eq!(a, b.expect("run"));
        let _ = root;

        // A is held, B is free but for its slave face tied to it.
        let held = fix_nodes(&mesh, &[0, 1, 2, 3]);
        let (root, c) = run_with("ties_one", &held, &mesh, &[tie("s", "m")], None);
        let c = c.expect("tied run");
        let manifest = Run::open(&root, &c).expect("open").manifest;
        assert!(
            manifest.inputs.contains_key("ties"),
            "{:?}",
            manifest.inputs
        );
        assert_ne!(a, c);
    }

    fn tie_refusal(r: Result<RunId, Error>) -> String {
        match r {
            Err(Error::Failed {
                what: "tie",
                detail,
            }) => detail,
            other => panic!("want Error::Failed {{ what: \"tie\" }}, got {other:?}"),
        }
    }

    /// Given a tie whose master no slave node lies on; when it is run; then `tie` is refused with the tie's
    /// own text (`tie m→s: ...`), without the `constraint row N` prefix of an index no user gave.
    /// oracle: property ADR-0079: a refusal names the tie and the node, never an internal row index
    #[test]
    fn a_tie_refusal_has_no_row_prefix() {
        let mesh = tied_pair();
        let held = fix_nodes(&mesh, &[4, 5, 6, 7]);
        let (_, r) = run_with("ties_off", &held, &mesh, &[tie("m", "s")], None);
        let d = tie_refusal(r);
        assert!(d.starts_with("tie "), "{d}");
        assert!(!d.contains("constraint row"), "{d}");
    }

    /// Given a mount on a slave node; then `tie` names the node, the tie and the mount; given two ties with
    /// one slave tag, it names both; given a tie to a tag the mesh lacks, it is `tie`.
    /// oracle: spec ADR-0079, Decision: a dof two constraints would fix is refused naming both
    #[test]
    fn a_clashing_tie_is_refused_naming_both() {
        let mesh = tied_pair();
        let all = fix_nodes(&mesh, &[0, 1, 2, 3, 4, 5, 6, 7]);
        let (_, r) = run_with("ties_mount", &all, &mesh, &[tie("s", "m")], None);
        let d = tie_refusal(r);
        assert!(
            d.contains("slave node 4 of tie s→m is also held by mount"),
            "{d}"
        );

        let held = fix_nodes(&mesh, &[0, 1, 2, 3]);
        let (_, r) = run_with(
            "ties_two",
            &held,
            &mesh,
            &[tie("s", "m"), tie("s", "m")],
            None,
        );
        let d = tie_refusal(r);
        assert!(
            d.contains("slave node 4 is the slave of tie s→m and of tie s→m"),
            "{d}"
        );

        let (_, r) = run_with("ties_missing", &held, &mesh, &[tie("s", "nope")], None);
        let d = tie_refusal(r);
        assert!(d.contains("tie s→nope"), "{d}");
    }

    /// Given a tie and a general material; then `NotImplemented`.
    /// oracle: spec plan 3227, Out of scope: ties with general materials are refused
    #[test]
    fn a_tie_with_a_general_material_is_not_implemented() {
        let mesh = tied_pair();
        let held = fix_nodes(&mesh, &[0, 1, 2, 3]);
        let general = BTreeMap::new();
        let (_, r) = run_with(
            "ties_general_empty",
            &held,
            &mesh,
            &[tie("s", "m")],
            Some(&general),
        );
        assert!(
            r.is_ok(),
            "an empty general map is no general material: {r:?}"
        );
        let mut general = BTreeMap::new();
        let m = ElasticMaterial {
            e: Stress::new(70e9),
            nu: rumi_core::Ratio::new(0.3),
            alpha: rumi_core::Cte::new(23e-6),
        };
        general.insert("metal".to_string(), GeneralMaterial::isotropic(m));
        let (_, r) = run_with(
            "ties_general",
            &held,
            &mesh,
            &[tie("s", "m")],
            Some(&general),
        );
        assert!(matches!(r, Err(Error::NotImplemented { .. })), "{r:?}");
    }

    /// A transient-tool run with a `times.json` holding `text`, in a fresh directory.
    fn transient_run(name: &str, text: &str) -> Run {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp")).join(name);
        let _ = std::fs::remove_dir_all(&root);
        let run = Run::create(&root, "rumi-thermal-transient", "0", &[], &[]).expect("run");
        std::fs::write(run.dir.join("times.json"), text).expect("times.json");
        run
    }

    /// Given a transient run that stored 0.5 s and 2 s; when `stored_time` gets 0.5 s; then the key is `0.5`.
    /// oracle: spec E5-06 item 5 (the key is Rust's `{}` text of the `f64`) and item 6
    #[test]
    fn stored_time_keys_a_half_second() {
        let run = transient_run(
            "stored_time_half",
            r#"{"times_s":[0.5,2.0],"keys":["0.5","2"]}"#,
        );
        assert_eq!(
            stored_time(&run, Some(Time::new(0.5))).expect("stored"),
            Some("0.5".to_string())
        );
        assert_eq!(
            stored_time(&run, Some(Time::new(2.0))).expect("stored"),
            Some("2".to_string())
        );
    }

    /// Given a transient run whose `times.json` is missing or is not JSON; when `stored_time` reads it; then
    /// the error is `io`, not `time`.
    /// oracle: spec E5-06 item 6 (the stored times come from `times.json`); property: a file that does not read is `io`
    #[test]
    fn a_bad_times_json_is_io() {
        let run = transient_run("stored_time_bad", "not json");
        assert!(matches!(
            stored_time(&run, Some(Time::new(1.0))),
            Err(Error::Failed { what: "io", .. })
        ));
        std::fs::remove_file(run.dir.join("times.json")).expect("remove");
        assert!(matches!(
            stored_time(&run, None),
            Err(Error::Failed { what: "io", .. })
        ));
    }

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

    /// A bar of one hex (x in 0..1 mm) beside two wedges (x in 1..2 mm), y and z in 0..1 mm, meeting on the
    /// plane x = 1; the end, side and top tags hold the hex's quads and the wedges' quads or triangles.
    fn hex_bar() -> VolumeMesh {
        let nodes = [0.0, 1.0]
            .into_iter()
            .flat_map(|z| [0.0, 1.0].map(|y| [0.0, 1.0, 2.0].map(|x| (x, y, z))))
            .flatten()
            .map(|(x, y, z)| Point3 {
                x: Length::new(x),
                y: Length::new(y),
                z: Length::new(z),
            })
            .collect();
        let tags = |name: &str, faces: Vec<[usize; 4]>| (name.to_string(), faces);
        VolumeMesh {
            nodes,
            hexes: vec![[0, 1, 4, 3, 6, 7, 10, 9]],
            wedges: vec![[1, 2, 5, 7, 8, 11], [1, 5, 4, 7, 11, 10]],
            regions: ["hex", "wedge", "wedge"].map(String::from).to_vec(),
            boundary: BTreeMap::from([
                ("z0".to_string(), vec![[1, 5, 2], [1, 4, 5]]),
                ("z1".to_string(), vec![[7, 8, 11], [7, 11, 10]]),
            ]),
            boundary_quads: BTreeMap::from([
                tags("z0", vec![[0, 3, 4, 1]]),
                tags("z1", vec![[6, 7, 10, 9]]),
                tags("x0", vec![[0, 6, 9, 3]]),
                tags("y0", vec![[0, 1, 7, 6], [1, 2, 8, 7]]),
                tags("x2", vec![[2, 5, 11, 8]]),
            ]),
            ..Default::default()
        }
    }

    const E_PA: f64 = 70e9;
    const NU: f64 = 0.3;
    const ALPHA: f64 = 23e-6;

    fn metal() -> ElasticMaterial {
        use rumi_core::{Cte, Ratio};
        ElasticMaterial {
            e: Stress::new(E_PA),
            nu: Ratio::new(NU),
            alpha: Cte::new(ALPHA),
        }
    }

    /// Given a bar of a hex beside two wedges, heated by 100 K, held in z at both ends and on rollers at
    /// x = 0 and y = 0; then `run_static` gives the uniaxially constrained field in every file.
    /// oracle: closed-form: σ_zz = -EαΔT and every other component zero; u = (1+ν)αΔT (x, y, 0), linear, so
    /// trilinear and wedge elements hold it exactly; each end's support carries EαΔT times its area. The
    /// shared face x = 1 carries no traction, so the two cell kinds meet without a patch error.
    #[test]
    fn a_static_run_on_a_hex_bar_hits_the_closed_form() {
        use test_tolerances::{DISPLACEMENT_MM, REACTION_REL, STRESS_REL};
        let (dt, t_ref) = (100.0, 300.0);
        let mesh = hex_bar();
        let (root, thermal) = thermal_for("hex_bar", mesh.nodes.len(), t_ref + dt);
        let materials = BTreeMap::from(["hex", "wedge"].map(|r| (r.to_string(), metal())));
        let rollers = [
            (Axis::Z, 0.0),
            (Axis::Z, 1.0),
            (Axis::X, 0.0),
            (Axis::Y, 0.0),
        ]
        .map(|(axis, at)| {
            let plane = FacePlane {
                axis,
                at: Length::new(at),
            };
            (plane, axis)
        });
        let input = StaticInput {
            t_ref: Temperature::new(t_ref),
            materials: &materials,
            body_force: [BodyForce::new(0.0); 3],
            rollers: &rollers,
            mounts: &[],
            nodal_stress: true,
        };
        let options = StaticOptions {
            mesh: Some(&mesh),
            export: ExportDetail::Regions,
            ..Default::default()
        };
        let id = run_static(&thermal, &input, &options, &root).expect("run");
        let dir = Run::open(&root, &id).expect("open").dir;
        let read = |name: &str| -> Value {
            serde_json::from_slice(&std::fs::read(dir.join(name)).expect(name)).expect(name)
        };
        let sigma_zz = -E_PA * ALPHA * dt;
        let lateral = (1.0 + NU) * ALPHA * dt;
        let close = |sigma: &Value| {
            let want = [0.0, 0.0, sigma_zz, 0.0, 0.0, 0.0];
            for (c, want) in want.into_iter().enumerate() {
                let got = sigma[c].as_f64().expect("number");
                assert!(
                    (got - want).abs() <= STRESS_REL * sigma_zz.abs(),
                    "component {c}: {sigma}"
                );
            }
        };

        let nodal = read("nodal.json");
        assert_eq!(nodal.as_array().expect("array").len(), mesh.nodes.len());
        for (n, p) in mesh.nodes.iter().enumerate() {
            let want = [lateral * p.x.value(), lateral * p.y.value(), 0.0];
            for (c, want) in want.into_iter().enumerate() {
                let got = nodal[n]["u_mm"][c].as_f64().expect("u");
                assert!((got - want).abs() <= DISPLACEMENT_MM, "node {n} {c}: {got}");
            }
        }
        let stress = read("stress.json");
        let stress = stress.as_array().expect("array");
        assert_eq!(stress.len(), 3);
        for (k, (entry, region)) in stress.iter().zip(&mesh.regions).enumerate() {
            assert_eq!(entry["id"], k);
            assert_eq!(entry["region"], region.as_str());
            close(&entry["sigma_Pa"]);
        }
        let export = read("export.json");
        for (region, kind, cells, nodes) in [("hex", "hex8", 1, 8), ("wedge", "wedge6", 2, 8)] {
            let nodal = &read("stress_nodal.json")[region];
            assert_eq!(nodal["nodes"].as_array().expect("nodes").len(), nodes);
            for sigma in nodal["sigma_Pa"].as_array().expect("sigma") {
                close(sigma);
            }
            let field = &export["regions"][region];
            assert_eq!(field["cells"][kind].as_array().expect("cells").len(), cells);
            for sigma in field["sigma_Pa"].as_array().expect("sigma") {
                close(sigma);
            }
        }
        // Rollers z = 0, z = 1 (each 2 mm² of end), then x = 0 and y = 0, which carry nothing.
        let force = -sigma_zz * 2e-6;
        let reactions = export["reactions"].as_array().expect("reactions");
        assert_eq!(reactions.len(), 4);
        for (k, want) in [force, -force, 0.0, 0.0].into_iter().enumerate() {
            let c = if k < 2 { 2 } else { k - 2 };
            let got = reactions[k]["force_N"][c].as_f64().expect("force");
            assert!(
                (got - want).abs() <= REACTION_REL * force,
                "reaction {k}: {got}"
            );
        }
        let fields = read("fields.json");
        assert_eq!(fields["x2"]["nodes"], json!([2, 5, 8, 11]));
        assert!(dir.join("result.vtk").exists());
    }

    /// The refusal of `options` on `mesh`, before the runs root is touched: the thermal run named does not
    /// exist, so a refusal that came later would be a different error.
    fn hex_refusal(mesh: &VolumeMesh, options: StaticOptions) -> &'static str {
        let materials = BTreeMap::from(["hex", "wedge"].map(|r| (r.to_string(), metal())));
        let input = StaticInput {
            t_ref: Temperature::new(293.15),
            materials: &materials,
            body_force: [BodyForce::new(0.0); 3],
            rollers: &[],
            mounts: &[],
            nodal_stress: false,
        };
        let thermal: RunId = serde_json::from_str("\"no-such-run\"").unwrap();
        // Never created.
        let runs_root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp/rumi-structural-no-runs");
        let options = StaticOptions {
            mesh: Some(mesh),
            ..options
        };
        match run_static(&thermal, &input, &options, &runs_root) {
            Err(Error::NotImplemented { what }) => what,
            other => panic!("want NotImplemented, got {other:?}"),
        }
    }

    #[test]
    fn static_run_refuses_hexes_and_wedges() {
        // oracle: property, ADR-0058 and plan 3390's Non-goals: a load built on tets alone (the per-tet
        // body force of gravity, a bond, a pretension, a general material) on a mesh with hexes or wedges
        // is refused by name before any run is opened, never silently partial.
        let bar = hex_bar();
        let wedges = VolumeMesh {
            hexes: Vec::new(),
            regions: vec!["wedge".into(); 2],
            ..bar.clone()
        };
        let density = BTreeMap::new();
        let gravity = Gravity {
            g: [Acceleration::new(0.0); 3],
            density: &density,
        };
        let between = ["hex".to_string(), "wedge".to_string()];
        let bonds = [Bond {
            between: between.clone(),
            layer: BondLayer {
                k_n: rumi_core::StiffnessPerArea::new(1e12),
                k_s: rumi_core::StiffnessPerArea::new(1e12),
                thickness: Length::new(0.0),
                alpha: rumi_core::Cte::new(0.0),
            },
        }];
        let pretension = [Pretension {
            between,
            force: Force::new(1.0),
        }];
        let general = BTreeMap::from([("hex".to_string(), GeneralMaterial::isotropic(metal()))]);
        for mesh in [bar, wedges] {
            let what = hex_refusal(
                &mesh,
                StaticOptions {
                    gravity: Some(gravity),
                    ..Default::default()
                },
            );
            assert!(what.contains("body force"), "{what}");
            let what = hex_refusal(
                &mesh,
                StaticOptions {
                    bonds: &bonds,
                    ..Default::default()
                },
            );
            assert!(what.contains("bond"), "{what}");
            let what = hex_refusal(
                &mesh,
                StaticOptions {
                    pretension: &pretension,
                    ..Default::default()
                },
            );
            assert!(what.contains("pretension"), "{what}");
            let what = hex_refusal(
                &mesh,
                StaticOptions {
                    general: Some(&general),
                    ..Default::default()
                },
            );
            assert!(what.contains("general material"), "{what}");
        }
    }

    #[test]
    fn hex_and_wedge_refusals_name_the_cell_and_the_pressure() {
        // oracle: spec, `stress_entries`' rustdoc (one entry per cell, a non-finite value is `element stress`)
        // and #3499: the detail names the cell by its index and region, not as a tet, and a pressure on a
        // mesh with hexes or wedges is refused in those words.
        let ok = [Stress::new(1.0e6); 6];
        let mut bad = ok;
        bad[0] = Stress::new(f64::NAN);
        let regions = ["hex", "wedge", "wedge"].map(String::from);
        for (cell, region) in regions.iter().enumerate() {
            let mut sigma = [ok; 3];
            sigma[cell] = bad;
            let e = stress_entries(&sigma, &regions).unwrap_err();
            let want = format!("cell {cell} ({region})");
            assert!(
                matches!(e, Error::Failed { what: "element stress", ref detail }
                    if detail.starts_with(&want)),
                "{e:?}"
            );
        }
        let pressure = [Pressure {
            face: "x0".to_string(),
            p: Stress::new(1e5),
        }];
        let what = hex_refusal(
            &hex_bar(),
            StaticOptions {
                pressure: &pressure,
                ..Default::default()
            },
        );
        assert_eq!(what, "a pressure on a mesh with hexes or wedges");
    }

    #[test]
    fn pressure_on_a_quad_tag_is_not_implemented() {
        // oracle: property, plan 3390's Non-goals: pressure faces are tet-only, so a pressure on a tag
        // with quads, or on a triangle tag of a mesh with hexes or wedges, is refused by name before any
        // run is opened.
        let mut mesh = hex_bar();
        mesh.boundary
            .insert("tris".to_string(), vec![[7, 8, 11], [7, 11, 10]]);
        for face in ["x0", "z1", "tris"] {
            let pressure = [Pressure {
                face: face.to_string(),
                p: Stress::new(1e5),
            }];
            let what = hex_refusal(
                &mesh,
                StaticOptions {
                    pressure: &pressure,
                    ..Default::default()
                },
            );
            assert!(what.contains("pressure"), "{face}: {what}");
        }
    }

    #[test]
    fn rollers_select_quad_faces() {
        // oracle: closed-form, ADR-0058: one hex's z = 0 face is a quad-only tag `bottom`; a z roller on
        // z = 0 lists its four corners with axis z and value 0, as it would for a triangle face.
        let p = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(1.0, 1.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
                p(1.0, 0.0, 1.0),
                p(1.0, 1.0, 1.0),
                p(0.0, 1.0, 1.0),
            ],
            hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7]],
            regions: vec!["metal".into()],
            boundary_quads: BTreeMap::from([("bottom".to_string(), vec![[0, 3, 2, 1]])]),
            ..Default::default()
        };
        let roller = FacePlane {
            axis: Axis::Z,
            at: Length::new(0.0),
        };
        let got = constraints(&mesh, &[(roller, Axis::Z)], &[]).unwrap();
        let zero = Length::new(0.0);
        let want: Vec<_> = (0..4).map(|n| (n, Axis::Z, zero)).collect();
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
        // oracle: spec, `stress_entries`' rustdoc: one entry per cell, so two stresses and one region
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
