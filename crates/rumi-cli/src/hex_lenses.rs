//! Hex lenses in a tet barrel, as hexahedra and wedges of `rumi_mesh_inhouse`, two ways. A lens given by its
//! dimensions replaces its solid in a tet mesh and is tied to the face it left there ([`write_run`]; plan #3390,
//! ADR-0088). A lens read from its STEP solid shares nodes with the part around it through a layer of pyramids
//! ([`joined_mesh`]; plan #3571, ADR-0106).
//!
//! Either mixed mesh is stored as a `hex-lenses` run, upstream the Gmsh run it was made from ([`read_run`]):
//! `mesh.vtk` holds the nodes and cells, `tags.json` the regions, the boundary faces and the mid-edge nodes, and
//! `ties.json` the ties, `[{"slave": "<tag>", "master": "<tag>"}, ...]`, none for a joined mesh.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rumi_core::tolerance::DistTol;
use rumi_core::units::{Length, Point3};
use rumi_fem::{Interp, Tie, tie_rows};
use rumi_jobs::{Run, RunId};
use rumi_mesh::merge::drop_regions;
use rumi_mesh::merge::weld;
use rumi_mesh::vtk::read_vtk;
use rumi_mesh::{VolumeMesh, merge, write_vtk};
use rumi_mesh_gmsh::{GmshSettings, MeshSpec, QuadRim, mesh_step_rims};
use rumi_mesh_inhouse::axi::{Sizes, mesh_capped_disc};
use rumi_mesh_inhouse::axi_step::{StepLens, mesh_step_lens};
use rumi_parts::{CapFace, CappedDisc, Profile};
use rumi_validate::{BrepChecks, Validate, validate_cells};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The tool of a mixed mesh run's manifest.
pub(crate) const TOOL: &str = "hex-lenses";

/// `mesh` (all tets) with each solid a lens of `lenses` names replaced by that lens's structured mesh at `size`
/// (region the lens's name), and one tie per lens, in their order: the slave is `barrel:<lens>`, the face the
/// dropped solid left in the region `barrel`, and the master is whichever of `<lens>:seat0` and `<lens>:seat1`
/// [`tie_rows`] places every slave node on.
///
/// # Errors
/// [`rumi_core::Error::Failed`] `"hex_lenses"`, naming the lens: its solid shares a tet face with a region other
/// than `barrel` (both are named; another lens of `lenses` is such a region), its largest node radius or `z` range differs
/// from its solid's by more than the part's own sagitta at `size`, `size²/(8ρ)` (`ρ` its smallest radius, of
/// the rim or of curvature), a surface node of its solid is farther than that from the part's surfaces (a wrong
/// curvature or cap radius), the part is refused or not meshed, or neither or both of its seats take the tie.
/// `"drop"` for a lens naming no region or `mesh.regions` not one per cell, `"invalid mesh"` for a tagged face
/// of `mesh` no cell owns, `"merge"` for a tag or region in two parts; [`rumi_core::Error::NotImplemented`] as
/// the mesher, the drop, the merge or the tie give it.
pub fn tied_mesh(
    mesh: &VolumeMesh,
    lenses: &[CappedDisc],
    size: Length,
) -> Result<(VolumeMesh, Vec<Tie>), rumi_core::Error> {
    let names: Vec<&str> = lenses.iter().map(|l| l.name.as_str()).collect();
    let mut out = drop_regions(mesh, &names)?;
    for disc in lenses {
        let sizes = Sizes {
            max_edge: size,
            sectors: None,
        };
        let lens = mesh_capped_disc(disc, &sizes).map_err(|e| mesher_error(&disc.name, e))?;
        check_is_its_solid(disc, size, mesh, &lens)?;
        out = merge(&out, &lens)?;
    }
    let ties = lenses
        .iter()
        .map(|disc| seat_tie(&out, &disc.name))
        .collect::<Result<_, _>>()?;
    Ok((out, ties))
}

/// Why [`joined_mesh`] made no mesh.
#[derive(Debug)]
pub enum JoinError {
    /// The Gmsh run of the part around the lenses.
    Gmsh(rumi_mesh_gmsh::Error),
    /// Reading or meshing a lens, joining, checking or storing.
    Core(rumi_core::Error),
}

impl From<rumi_core::Error> for JoinError {
    fn from(e: rumi_core::Error) -> Self {
        Self::Core(e)
    }
}

/// The mesh of `step` at `spec` with each solid `solids` names (its region name, `Lens 1`) as hexahedra and wedges
/// read from the solid itself (`mesh_step_lens`), sharing nodes with the part around it: the Gmsh run of the rest
/// puts a grid of quads and a layer of pyramids on each lens's rim ([`mesh_step_rims`]), and each lens's rim is
/// welded onto its grid, where the rest's nodes are kept and no node moves farther than the sagitta `size²/(8ρ)`
/// of the rim (radius `ρ`). The whole passes `rumi_validate`'s checks and `validate_cells`. A lens's cap takes the
/// name `<stem>.faces.json` gives it.
///
/// It is stored as a `hex-lenses` run with no ties, upstream the Gmsh run; its inputs are the solids' names with
/// their rim grids, the size and the tolerance, so a second call with them hits and reads the stored mesh.
///
/// # Errors
/// [`JoinError::Gmsh`] as [`mesh_step_rims`] gives it. [`JoinError::Core`]: [`rumi_core::Error::Failed`]
/// `"hex_lenses"`, naming the solid, for a name no solid or two solids of `step` have, a lens the mesher refuses, or
/// no quads on its rim; `"io"` for a file that cannot be read or a run that cannot be written; `"step"` or
/// `"sidecar"` for a STEP or a face map that cannot be parsed; `"weld"` for a rim that does not meet its grid;
/// `"invalid mesh"` for a joined mesh that fails a check. A failed call leaves no `hex-lenses` run.
pub fn joined_mesh(
    step: &Path,
    solids: &[&str],
    spec: &MeshSpec,
    settings: &GmshSettings,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh), JoinError> {
    let lenses = step_lenses(step, solids, spec)?;
    let rims: Vec<QuadRim> = lenses
        .iter()
        .map(|(name, lens)| {
            Ok(QuadRim {
                solid: (*name).to_string(),
                sectors: count(name, lens.sectors)?,
                rows: count(name, lens.rows)?,
            })
        })
        .collect::<Result<_, rumi_core::Error>>()?;
    let (gmsh, rest) =
        mesh_step_rims(step, spec, settings, &rims, runs_root).map_err(JoinError::Gmsh)?;
    let solids: Value = rims
        .iter()
        .map(|r| json!({"solid": r.solid, "sectors": r.sectors, "rows": r.rows}))
        .collect();
    let params = json!({
        "size_mm": spec.size.value(),
        "boolean_tolerance_mm": spec.boolean_tolerance.value(),
    });
    let (run, mesh, _) = stored(
        runs_root,
        &[
            ("solids.json", solids.to_string().as_bytes()),
            ("params.json", params.to_string().as_bytes()),
        ],
        &gmsh.id,
        || Ok((join(&rest, &lenses, spec.size)?, Vec::new())),
    )?;
    Ok((run, mesh))
}

/// The lens of each solid of `step` that `solids` names, meshed at `spec`'s size, in their order. The STEP is read
/// with `spec`'s tolerance, as Gmsh reads it.
fn step_lenses<'a>(
    step: &Path,
    solids: &[&'a str],
    spec: &MeshSpec,
) -> Result<Vec<(&'a str, StepLens)>, rumi_core::Error> {
    let bytes = std::fs::read(step).map_err(|e| io(step, e))?;
    let model =
        rumi_step::read(&bytes, DistTol::new(spec.boolean_tolerance), BrepChecks).map_err(|e| {
            rumi_core::Error::Failed {
                what: "step",
                detail: format!("{}: {e}", step.display()),
            }
        })?;
    let points = face_points(step)?;
    solids
        .iter()
        .map(|&name| {
            // A solid's region name, as `mesh.py` takes it: the last component of its product name.
            let found: Vec<_> = (model.solids.iter())
                .filter(|s| s.product.rsplit('/').next() == Some(name))
                .collect();
            let solid = match found[..] {
                [solid] => solid,
                [] => return Err(failed(format!("no solid {name}"))),
                _ => return Err(failed(format!("{name}: {} solids", found.len()))),
            };
            let lens = mesh_step_lens(&solid.brep, name, &points, spec.size)
                .map_err(|e| mesher_error(name, e))?;
            Ok((name, lens))
        })
        .collect()
}

/// The named points of `<stem>.faces.json` beside `step`, none without the file.
fn face_points(step: &Path) -> Result<Vec<(String, Point3)>, rumi_core::Error> {
    let path = step.with_extension("faces.json");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| io(&path, e))?;
    let map: BTreeMap<String, [f64; 3]> =
        serde_json::from_str(&text).map_err(|e| rumi_core::Error::Failed {
            what: "sidecar",
            detail: format!("{}: {e}", path.display()),
        })?;
    let point = |[x, y, z]: [f64; 3]| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    Ok(map.into_iter().map(|(tag, at)| (tag, point(at))).collect())
}

/// `rest`, the mesh with the lenses left out, with each of `lenses` welded onto the quads on its rim, and checked.
fn join(
    rest: &VolumeMesh,
    lenses: &[(&str, StepLens)],
    size: Length,
) -> Result<VolumeMesh, rumi_core::Error> {
    let mut out = rest.clone();
    for (name, lens) in lenses {
        // `mesh_step_rims` names the quads `<neighbour>:<solid>`.
        let suffix = format!(":{name}");
        let grid = (out.boundary_quads.keys())
            .find(|tag| tag.ends_with(&suffix))
            .cloned()
            .ok_or_else(|| failed(format!("{name}: the Gmsh mesh has no quads on its rim")))?;
        let h = size.value();
        let sagitta = Length::new(h * h / (8.0 * lens.radius.value()));
        out = weld(&out, &grid, &lens.mesh, &format!("{name}:rim"), sagitta)?;
    }
    let (mesh, cells) = (out.validate(), validate_cells(&out));
    if !(mesh.is_pass() && cells.is_pass()) {
        return Err(rumi_core::Error::Failed {
            what: "invalid mesh",
            detail: format!("the joined mesh: {mesh}; {cells}"),
        });
    }
    Ok(out)
}

fn count(name: &str, n: usize) -> Result<u32, rumi_core::Error> {
    u32::try_from(n).map_err(|_| failed(format!("{name}: a rim grid of {n} cells")))
}

/// The lens mesher's error for the lens `name`.
fn mesher_error(name: &str, e: rumi_mesh_inhouse::axi::Error) -> rumi_core::Error {
    match e {
        rumi_mesh_inhouse::axi::Error::Part(part) => part.into(),
        e => failed(format!("{name}: {e}")),
    }
}

/// `tags.json`: what [`VolumeMesh`] holds beside its nodes and cells.
#[derive(Serialize, Deserialize)]
struct Tags {
    regions: Vec<String>,
    boundary: BTreeMap<String, Vec<[usize; 3]>>,
    boundary_quads: BTreeMap<String, Vec<[usize; 4]>>,
    tet_mids: Vec<[usize; 6]>,
    boundary_mids: BTreeMap<String, Vec<[usize; 3]>>,
}

/// One entry of `ties.json`.
#[derive(Serialize, Deserialize)]
struct TieEntry {
    slave: String,
    master: String,
}

/// The `parts.json` input of a run: every field of every lens, its tags as the mesher applies them, so equal
/// parts give equal bytes.
fn parts_json(lenses: &[CappedDisc]) -> String {
    let xyz = |x: Length, y: Length, z: Length| [x.value(), y.value(), z.value()];
    let cap = |face: &CapFace| {
        let curvature = match face.profile {
            Profile::Flat => None,
            Profile::Sphere { radius } => Some(radius.value()),
        };
        json!({"curvature_radius_mm": curvature, "cap_radius_mm": face.cap_radius.map(Length::value)})
    };
    let parts: Vec<Value> = lenses
        .iter()
        .map(|p| {
            let f = &p.frame;
            json!({
                "name": p.name,
                "frame": {
                    "origin_mm": xyz(f.origin.x, f.origin.y, f.origin.z),
                    "axis": xyz(f.z_axis.x, f.z_axis.y, f.z_axis.z),
                    "x_axis": xyz(f.x_axis.x, f.x_axis.y, f.x_axis.z),
                },
                "radius_mm": p.radius.value(),
                "thickness_mm": p.thickness.value(),
                "front": cap(&p.front),
                "back": cap(&p.back),
                "front_tag": p.front_face_tag(),
                "back_tag": p.back_face_tag(),
            })
        })
        .collect();
    Value::from(parts).to_string()
}

fn io(path: &Path, e: impl std::fmt::Display) -> rumi_core::Error {
    rumi_core::Error::Failed {
        what: "io",
        detail: format!("{}: {e}", path.display()),
    }
}

fn bad_file(path: &Path, e: impl std::fmt::Display) -> rumi_core::Error {
    rumi_core::Error::Failed {
        what: "run",
        detail: format!("{}: {e}", path.display()),
    }
}

/// The `hex-lenses` run under `runs_root` of `mesh`, the mesh of the Gmsh run `gmsh_run`, with `lenses` at
/// `size`, and the mixed mesh and ties it holds. Its inputs are the parts and the size, so a second call with
/// them hits: the stored run is read and nothing is meshed.
///
/// # Errors
/// [`tied_mesh`]'s, and [`read_run`]'s on a hit; [`rumi_core::Error::Failed`] `"io"` when the run cannot be
/// started or written, a `gmsh_run` whose files changed included. A failed call leaves no run.
pub fn write_run(
    gmsh_run: &RunId,
    mesh: &VolumeMesh,
    lenses: &[CappedDisc],
    size: Length,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh, Vec<Tie>), rumi_core::Error> {
    let parts = parts_json(lenses);
    let params = json!({"size_mm": size.value()}).to_string();
    stored(
        runs_root,
        &[
            ("parts.json", parts.as_bytes()),
            ("params.json", params.as_bytes()),
        ],
        gmsh_run,
        || tied_mesh(mesh, lenses, size),
    )
}

/// The `hex-lenses` run under `runs_root` of `inputs`, made from `gmsh_run`: the stored mesh and ties on a hit,
/// else `build`'s, written. A failed call leaves no run.
fn stored(
    runs_root: &Path,
    inputs: &[(&str, &[u8])],
    gmsh_run: &RunId,
    build: impl FnOnce() -> Result<(VolumeMesh, Vec<Tie>), rumi_core::Error>,
) -> Result<(Run, VolumeMesh, Vec<Tie>), rumi_core::Error> {
    let run = Run::start(
        runs_root,
        TOOL,
        env!("CARGO_PKG_VERSION"),
        inputs,
        std::slice::from_ref(gmsh_run),
    )
    .map_err(|e| io(runs_root, e))?;
    if run.hit {
        let (mesh, ties) = read_run(&run.dir)?;
        return Ok((run, mesh, ties));
    }
    let dir = run.dir.clone();
    let built = build().and_then(|(mesh, ties)| {
        write_files(&dir, &mesh, &ties)?;
        let run = run.finish().map_err(|e| io(runs_root, e))?;
        Ok((run, mesh, ties))
    });
    if built.is_err() {
        // `finish` removes its own temporary directory; a failure before it leaves this one.
        let _ = std::fs::remove_dir_all(&dir);
    }
    built
}

fn write_files(dir: &Path, mesh: &VolumeMesh, ties: &[Tie]) -> Result<(), rumi_core::Error> {
    let tags = Tags {
        regions: mesh.regions.clone(),
        boundary: mesh.boundary.clone(),
        boundary_quads: mesh.boundary_quads.clone(),
        tet_mids: mesh.tet_mids.clone(),
        boundary_mids: mesh.boundary_mids.clone(),
    };
    let ties: Vec<TieEntry> = ties
        .iter()
        .map(|t| TieEntry {
            slave: t.slave.clone(),
            master: t.master.clone(),
        })
        .collect();
    let write = |name: &str, text: serde_json::Result<String>| {
        let path = dir.join(name);
        let text = text.map_err(|e| bad_file(&path, e))?;
        std::fs::write(&path, text).map_err(|e| io(&path, e))
    };
    write("mesh.vtk", Ok(write_vtk(mesh, None, None)))?;
    write("tags.json", serde_json::to_string(&tags))?;
    write("ties.json", serde_json::to_string(&ties))
}

/// The mesh and ties of a `hex-lenses` run directory, the mesh unvalidated: what [`write_run`] wrote.
///
/// # Errors
/// [`rumi_core::Error::Failed`], naming the file: `what` `"io"` for one that cannot be read; `"run"` for text
/// that is not the format, regions that are not one per cell, or a node index past the nodes.
pub fn read_run(run_dir: &Path) -> Result<(VolumeMesh, Vec<Tie>), rumi_core::Error> {
    fn read(path: &Path) -> Result<String, rumi_core::Error> {
        std::fs::read_to_string(path).map_err(|e| io(path, e))
    }
    let vtk = run_dir.join("mesh.vtk");
    let mut mesh = read_vtk(&read(&vtk)?).map_err(|e| bad_file(&vtk, e))?;
    let path = run_dir.join("tags.json");
    let tags: Tags = serde_json::from_str(&read(&path)?).map_err(|e| bad_file(&path, e))?;
    mesh.regions = tags.regions;
    mesh.boundary = tags.boundary;
    mesh.boundary_quads = tags.boundary_quads;
    mesh.tet_mids = tags.tet_mids;
    mesh.boundary_mids = tags.boundary_mids;
    let cells = mesh.cell_count();
    if mesh.regions.len() != cells {
        let found = mesh.regions.len();
        return Err(bad_file(
            &path,
            format!("{found} regions for {cells} cells in mesh.vtk"),
        ));
    }
    let n = mesh.nodes.len();
    let mut indices = (mesh.boundary.values().flatten().flatten())
        .chain(mesh.boundary_quads.values().flatten().flatten())
        .chain(mesh.tet_mids.iter().flatten())
        .chain(mesh.boundary_mids.values().flatten().flatten());
    if indices.any(|&i| i >= n) {
        return Err(bad_file(&path, format!("a node index past {n} nodes")));
    }
    let path = run_dir.join("ties.json");
    let ties: Vec<TieEntry> =
        serde_json::from_str(&read(&path)?).map_err(|e| bad_file(&path, e))?;
    let ties = ties
        .into_iter()
        .map(|t| Tie {
            slave: t.slave,
            master: t.master,
        })
        .collect();
    Ok((mesh, ties))
}

fn failed(detail: String) -> rumi_core::Error {
    rumi_core::Error::Failed {
        what: "hex_lenses",
        detail,
    }
}

/// `p`'s radius about `disc`'s axis and its height along it from the frame's origin, in mm.
fn radius_height(disc: &CappedDisc, p: Point3) -> [f64; 2] {
    let xyz = |x: Length, y: Length, z: Length| [x.value(), y.value(), z.value()];
    let f = &disc.frame;
    let (o, a) = (
        xyz(f.origin.x, f.origin.y, f.origin.z),
        xyz(f.z_axis.x, f.z_axis.y, f.z_axis.z),
    );
    let p = xyz(p.x, p.y, p.z);
    let d: [f64; 3] = std::array::from_fn(|k| p[k] - o[k]);
    let z: f64 = (0..3).map(|k| d[k] * a[k]).sum();
    let off: [f64; 3] = std::array::from_fn(|k| d[k] - z * a[k]);
    [off[0].hypot(off[1]).hypot(off[2]), z]
}

/// The largest radius about `disc`'s axis and the least and greatest height along it of `nodes`, in mm.
fn extent(disc: &CappedDisc, nodes: impl Iterator<Item = Point3>) -> [f64; 3] {
    nodes.fold([0.0, f64::INFINITY, f64::NEG_INFINITY], |[r, lo, hi], p| {
        let [radius, z] = radius_height(disc, p);
        [r.max(radius), lo.min(z), hi.max(z)]
    })
}

/// The distance in mm from `p`, a radius and height, to the segment from `a` to `b`.
fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let len2 = u[0] * u[0] + u[1] * u[1];
    let t = if len2 > 0.0 {
        ((u[0] * v[0] + u[1] * v[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (v[0] - t * u[0]).hypot(v[1] - t * u[1])
}

/// The distance in mm from `p`, a radius and height, to `face`, whose vertex is at height `vertex`, out to
/// radius `rim`: its cap, the flat annulus beyond a cap that stops short, and the height at which it ends.
fn to_cap_side(p: [f64; 2], face: &CapFace, vertex: f64, rim: f64) -> (f64, f64) {
    let reach = face.cap_radius.map_or(rim, Length::value);
    let (cap, edge) = match face.profile {
        Profile::Flat => (to_segment(p, [0.0, vertex], [reach, vertex]), vertex),
        Profile::Sphere { radius } => {
            let big = radius.value();
            let centre = vertex + big;
            let edge = centre - big.signum() * (big * big - reach * reach).sqrt();
            // The nearest point of the sphere is on the radius through `p`; off the cap, the cap's edge is.
            let from_centre = p[0].hypot(p[1] - centre);
            let on_cap = (p[1] - centre) * big <= 0.0 && p[0] * big.abs() <= reach * from_centre;
            let distance = if on_cap {
                (from_centre - big.abs()).abs()
            } else {
                (p[0] - reach).hypot(p[1] - edge)
            };
            (distance, edge)
        }
    };
    (cap.min(to_segment(p, [reach, edge], [rim, edge])), edge)
}

/// The distance in mm from `p` to the surfaces of `disc`: its front and back caps with their annuli, and its rim.
fn off_surface(disc: &CappedDisc, p: Point3) -> f64 {
    let p = radius_height(disc, p);
    let rim = disc.radius.value();
    let (front, z0) = to_cap_side(p, &disc.front, 0.0, rim);
    let (back, z1) = to_cap_side(p, &disc.back, disc.thickness.value(), rim);
    front.min(back).min(to_segment(p, [rim, z0], [rim, z1]))
}

/// Refuses the region of `disc`'s name in `mesh` when it shares a tet face with a region other than `barrel` (the
/// lenses are tied to the barrel only, so that contact would be lost), and `lens`, `disc`'s mesh, when it does not
/// fill that region: the extents of the two differ, or a surface node of the region is off `disc`'s surfaces, by
/// more than the sagitta of a chord of length `size`. A right part's solid has its nodes on those surfaces.
fn check_is_its_solid(
    disc: &CappedDisc,
    size: Length,
    mesh: &VolumeMesh,
    lens: &VolumeMesh,
) -> Result<(), rumi_core::Error> {
    let others: Vec<&str> = (mesh.regions.iter().map(String::as_str))
        .filter(|r| *r != disc.name)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let solid = drop_regions(mesh, &others)?;
    // `drop_regions` tags each face the solid shared with a dropped region `<lens>:<region>`.
    let touched = others.iter().find(|&&other| {
        let tag = format!("{}:{other}", disc.name);
        other != "barrel" && solid.boundary.contains_key(&tag)
    });
    if let Some(other) = touched {
        return Err(failed(format!(
            "{}: its solid touches {other}; a lens may touch no part but barrel",
            disc.name
        )));
    }
    let (part, own) = (
        extent(disc, lens.nodes.iter().copied()),
        extent(disc, solid.nodes.iter().copied()),
    );
    let rho = [disc.front.profile, disc.back.profile]
        .into_iter()
        .filter_map(|p| match p {
            Profile::Flat => None,
            Profile::Sphere { radius } => Some(radius.value().abs()),
        })
        .fold(disc.radius.value(), f64::min);
    let sagitta = size.value() * size.value() / (8.0 * rho);
    if (0..3).any(|k| (part[k] - own[k]).abs() > sagitta) {
        return Err(failed(format!(
            "{}: the part is not the solid it replaces: largest radius, least and greatest z are {part:?} mm \
             in the part and {own:?} mm in the solid, more than {sagitta} mm apart",
            disc.name
        )));
    }
    let off = (solid.boundary.values().flatten().flatten())
        .chain(solid.boundary_mids.values().flatten().flatten())
        .map(|&n| off_surface(disc, solid.nodes[n]))
        .fold(0.0, f64::max);
    if off > sagitta {
        return Err(failed(format!(
            "{}: the part is not the solid it replaces: a surface node of the solid is {off} mm off the part's \
             surfaces, more than {sagitta} mm",
            disc.name
        )));
    }
    Ok(())
}

/// The tie of `barrel:<lens>` to the one seat of the lens that takes every one of its nodes.
fn seat_tie(mesh: &VolumeMesh, lens: &str) -> Result<Tie, rumi_core::Error> {
    let slave = format!("barrel:{lens}");
    let [seat0, seat1] = ["seat0", "seat1"].map(|seat| {
        let tie = Tie {
            slave: slave.clone(),
            master: format!("{lens}:{seat}"),
        };
        match tie_rows(mesh, &tie, Interp::Tri6, 1) {
            Ok(_) => Ok(Ok(tie)),
            Err(rumi_fem::Error::NotImplemented { what }) => {
                Err(rumi_core::Error::NotImplemented { what })
            }
            Err(e) => Ok(Err(e)),
        }
    });
    match (seat0?, seat1?) {
        (Ok(tie), Err(_)) | (Err(_), Ok(tie)) => Ok(tie),
        (Ok(a), Ok(b)) => Err(failed(format!(
            "{lens}: {slave} ties to both {} and {}",
            a.master, b.master
        ))),
        (Err(a), Err(b)) => Err(failed(format!(
            "{lens}: {slave} ties to neither {lens}:seat0 nor {lens}:seat1: {a}; {b}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use rumi_core::tolerance::IMPORT_BOOLEAN;
    use rumi_core::units::Point3;
    use rumi_mesh_gmsh::{ElementOrder, mesh_step_spec};
    use rumi_parts::axis_frame;
    use rumi_validate::{Check, Validate, validate_cells};

    use super::*;

    const H_MM: f64 = 2.0;

    /// `fixtures/step/triplet.py`'s `LENSES`: rim radius, `z` of the front and back vertices, the front's radius
    /// of curvature and cap radius, the back's radius of curvature, in mm.
    const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
        (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
        (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
        (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
    ];

    fn lenses() -> Vec<CappedDisc> {
        let sphere = |r: f64| Profile::Sphere {
            radius: Length::new(r),
        };
        LENSES
            .iter()
            .enumerate()
            .map(|(k, &(rim, zb, zt, rb, ab, rt))| {
                let mut frame = axis_frame();
                frame.origin = Point3 {
                    z: Length::new(zb),
                    ..Point3::default()
                };
                CappedDisc {
                    name: format!("lens{}", k + 1),
                    frame,
                    radius: Length::new(rim),
                    thickness: Length::new(zt - zb),
                    front: CapFace {
                        profile: sphere(rb),
                        cap_radius: Some(Length::new(ab)),
                    },
                    back: CapFace {
                        profile: sphere(-rt),
                        cap_radius: None,
                    },
                    front_tag: Some(format!("opt:{}", 2 * k)),
                    back_tag: Some(format!("opt:{}", 2 * k + 1)),
                }
            })
            .collect()
    }

    /// A runs directory of the test's own, empty.
    fn runs_dir(name: &str) -> PathBuf {
        let runs = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join(format!("rumi-mcp-hex-lenses-{name}"));
        let _ = std::fs::remove_dir_all(&runs);
        runs
    }

    /// The Gmsh run of `triplet.step` at `H_MM` under `runs`, and its all-Tet10 mesh.
    fn triplet_run(runs: &Path) -> (Run, VolumeMesh) {
        let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/triplet.step");
        let spec = MeshSpec {
            size: Length::new(H_MM),
            order: ElementOrder::Quadratic,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        };
        mesh_step_spec(&step, &spec, runs).expect("gmsh meshes the triplet")
    }

    /// The all-Tet10 Gmsh mesh of `triplet.step` at `H_MM`, its runs under a directory of the test's own.
    fn triplet(name: &str) -> VolumeMesh {
        let runs = runs_dir(name);
        let (_, mesh) = triplet_run(&runs);
        std::fs::remove_dir_all(&runs).expect("remove the runs");
        mesh
    }

    /// oracle: property a stored mesh reads back as written; spec E2-04 (a run id is the hash of its inputs)
    #[test]
    fn a_mixed_run_round_trips_and_hits() {
        let runs = runs_dir("run");
        let (gmsh, solid) = triplet_run(&runs);
        let h = Length::new(H_MM);
        let write = |lenses: &[CappedDisc]| {
            write_run(&gmsh.id, &solid, lenses, h, &runs).expect("the mixed run is written")
        };

        let (first, mesh, ties) = write(&lenses());
        assert!(!first.hit);
        assert_eq!(first.manifest.tool, "hex-lenses");
        assert_eq!(first.manifest.upstream, std::slice::from_ref(&gmsh.id));
        let (expected, expected_ties) = tied_mesh(&solid, &lenses(), h).expect("the triplet ties");
        assert!(mesh.nodes == expected.nodes && mesh.regions == expected.regions);
        assert!(mesh.tets == expected.tets && mesh.tet_mids == expected.tet_mids);
        assert!(mesh.hexes == expected.hexes && mesh.wedges == expected.wedges);
        assert_eq!(mesh.boundary, expected.boundary);
        assert_eq!(mesh.boundary_mids, expected.boundary_mids);
        assert_eq!(mesh.boundary_quads, expected.boundary_quads);
        assert_eq!(ties, expected_ties);
        assert!(!mesh.boundary_quads.is_empty() && !mesh.boundary_mids.is_empty());
        let (read, read_ties) = read_run(&first.dir).expect("the run reads");
        assert!(read == mesh, "read_run's mesh");
        assert_eq!(read_ties, ties);

        let (second, again, again_ties) = write(&lenses());
        assert!(second.hit);
        assert_eq!(second.id, first.id);
        assert!(again == mesh && again_ties == ties, "the hit's mesh");

        let mut retagged = lenses();
        retagged[0].front_tag = Some("front".into());
        let (third, ..) = write(&retagged);
        assert!(!third.hit);
        assert_ne!(third.id, first.id);

        // A region list that is not one per cell is refused, not read short.
        let path = first.dir.join("tags.json");
        let text = std::fs::read_to_string(&path).expect("tags.json");
        std::fs::write(&path, text.replacen("\"barrel\",", "", 1)).expect("write tags.json");
        let e = read_run(&first.dir).expect_err("one region short");
        assert!(e.to_string().contains("tags.json"), "{e}");
    }

    fn joined_cooke(solids: &[&str], runs: &Path) -> Result<(Run, VolumeMesh), JoinError> {
        let step = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/Cooke Triplet Barrel Demo.step");
        let spec = MeshSpec {
            size: Length::new(1.0),
            order: ElementOrder::Quadratic,
            boolean_tolerance: IMPORT_BOOLEAN.length(),
        };
        joined_mesh(&step, solids, &spec, &GmshSettings::default(), runs)
    }

    /// Given the Cooke at 1 mm; when its two lenses are joined to the barrel twice; then it is one mesh that passes
    /// every check, each pyramid's base is a lens cell's face, and the second call reads the stored run.
    /// oracle: property `rumi-validate`'s checkers over the whole mesh and a stored mesh reads back as written; spec
    /// E2-04 (a run id is the hash of its inputs)
    #[test]
    fn the_joined_cooke_is_one_checked_mesh_that_round_trips_and_hits() {
        let runs = runs_dir("joined");
        let join = || {
            joined_cooke(&["Lens 1", "Lens 3"], &runs).unwrap_or_else(|e| panic!("joined: {e:?}"))
        };

        let (first, mesh) = join();
        assert!(!first.hit);
        assert_eq!(first.manifest.tool, "hex-lenses");
        assert_eq!(first.manifest.upstream.len(), 1);
        let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
        assert_eq!(regions, BTreeSet::from(["Barrel", "Lens 1", "Lens 3"]));
        assert!(!mesh.tets.is_empty() && !mesh.pyramids.is_empty());
        assert!(!mesh.hexes.is_empty() && !mesh.wedges.is_empty());
        let tags = mesh.face_tags();
        for tag in ["opt:0", "opt:1", "opt:4", "opt:5"] {
            assert!(tags.contains(&tag), "{tag} not in {tags:?}");
        }
        // The contacts are interior.
        assert!(
            !tags
                .iter()
                .any(|t| t.starts_with("Barrel:") || t.ends_with(":rim")),
            "{tags:?}"
        );

        let report = mesh.validate();
        assert!(Check::ALL.iter().all(|c| report.ran().contains(c)));
        assert!(report.is_pass(), "{report}");
        let cells = validate_cells(&mesh);
        assert!(cells.is_pass(), "{cells}");
        // Shared nodes, not coincident ones: every pyramid's base is made of a lens cell's nodes.
        let lens_cells: Vec<BTreeSet<usize>> = (mesh.hexes.iter().map(|c| c.iter()))
            .chain(mesh.wedges.iter().map(|c| c.iter()))
            .map(|c| c.copied().collect())
            .collect();
        for p in &mesh.pyramids {
            assert!(
                lens_cells
                    .iter()
                    .any(|c| p[..4].iter().all(|n| c.contains(n))),
                "pyramid {p:?} stands on no lens cell"
            );
        }

        let (read, ties) = read_run(&first.dir).expect("the run reads");
        assert!(read == mesh, "read_run's mesh");
        assert!(ties.is_empty());
        let ties = std::fs::read_to_string(first.dir.join("ties.json")).expect("ties.json");
        assert_eq!(ties, "[]");

        let (second, again) = join();
        assert!(second.hit);
        assert_eq!(second.id, first.id);
        assert!(again == mesh, "the hit's mesh");
    }

    /// oracle: spec plan #3571, the `hex_solids` item: a wrong name is `no solid <name>`
    #[test]
    fn a_solid_the_step_does_not_hold_is_refused() {
        let e = joined_cooke(&["Lens 9"], &runs_dir("unknown")).expect_err("no such solid");
        let JoinError::Core(rumi_core::Error::Failed { what, detail }) = e else {
            panic!("expected Failed, got {e:?}");
        };
        assert_eq!((what, detail.as_str()), ("hex_lenses", "no solid Lens 9"));
    }

    /// One tied part of `mesh` as a mesh of its own: the barrel's tets, or the lenses' hexes and wedges, with the
    /// nodes those cells use (renumbered in ascending order) and the tags whose faces lie on them. No cell of one
    /// part shares a node with a cell of the other.
    fn part(mesh: &VolumeMesh, barrel: bool) -> VolumeMesh {
        let mut out = mesh.clone();
        let tets = mesh.tets.len();
        if barrel {
            out.hexes.clear();
            out.wedges.clear();
            out.regions.truncate(tets);
        } else {
            out.tets.clear();
            out.tet_mids.clear();
            out.regions.drain(..tets);
        }
        let used: BTreeSet<usize> = (out.tets.iter().flatten())
            .chain(out.tet_mids.iter().flatten())
            .chain(out.hexes.iter().flatten())
            .chain(out.wedges.iter().flatten())
            .copied()
            .collect();
        let new: BTreeMap<usize, usize> = used.iter().enumerate().map(|(k, &n)| (n, k)).collect();
        out.nodes = used.iter().map(|&n| mesh.nodes[n]).collect();
        let own = |n: &usize| new.contains_key(n);
        out.boundary.retain(|_, f| f.iter().flatten().all(own));
        out.boundary_quads
            .retain(|_, f| f.iter().flatten().all(own));
        out.boundary_mids.retain(|_, f| f.iter().flatten().all(own));
        for n in (out.tets.iter_mut().flatten())
            .chain(out.tet_mids.iter_mut().flatten())
            .chain(out.hexes.iter_mut().flatten())
            .chain(out.wedges.iter_mut().flatten())
            .chain(out.boundary.values_mut().flatten().flatten())
            .chain(out.boundary_quads.values_mut().flatten().flatten())
            .chain(out.boundary_mids.values_mut().flatten().flatten())
        {
            *n = new[n];
        }
        out
    }

    /// oracle: property `rumi-validate`'s checkers and `tie_rows`' placement (ADR-0079)
    #[test]
    fn the_triplet_ties_three_seats() {
        let (mesh, ties) =
            tied_mesh(&triplet("tied"), &lenses(), Length::new(H_MM)).expect("the triplet ties");
        let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
        assert_eq!(
            regions,
            BTreeSet::from(["barrel", "lens1", "lens2", "lens3"])
        );
        assert!(!mesh.tets.is_empty() && !mesh.hexes.is_empty() && !mesh.wedges.is_empty());
        assert_eq!(mesh.tet_mids.len(), mesh.tets.len());

        let mut tags: BTreeSet<String> = (0..6).map(|k| format!("opt:{k}")).collect();
        for k in 1..=3 {
            tags.extend([
                format!("barrel:lens{k}"),
                format!("lens{k}:rim"),
                format!("lens{k}:seat0"),
            ]);
        }
        // The barrel keeps the Gmsh run's own `gmsh:<n>` tags on its unnamed faces.
        let got: BTreeSet<String> = mesh
            .face_tags()
            .into_iter()
            .filter(|t| !t.starts_with("gmsh:"))
            .map(String::from)
            .collect();
        assert_eq!(got, tags);

        let expected: Vec<Tie> = (1..=3)
            .map(|k| Tie {
                slave: format!("barrel:lens{k}"),
                master: format!("lens{k}:seat0"),
            })
            .collect();
        assert_eq!(ties, expected);

        let cells = validate_cells(&mesh);
        assert!(cells.is_pass(), "{cells}");
        // The six mesh checks run on each tied part (ADR-0088): the parts meet at coincident, unshared nodes.
        for barrel in [true, false] {
            let report = part(&mesh, barrel).validate();
            assert!(report.is_pass(), "barrel {barrel}: {report}");
        }
    }

    /// oracle: property the part must be the solid it replaces, to its own sagitta
    #[test]
    fn a_lens_that_is_not_its_solid_is_refused() {
        let solid = triplet("wider");
        let mut wider = lenses();
        wider[0].radius = Length::new(wider[0].radius.value() + 0.5);
        let e = tied_mesh(&solid, &wider, Length::new(H_MM)).expect_err("a wider lens is refused");
        let rumi_core::Error::Failed { what, detail } = e else {
            panic!("expected Failed, got {e}");
        };
        assert_eq!(what, "hex_lenses");
        assert!(detail.contains("lens1"), "{detail}");

        let mut taller = lenses();
        taller[1].thickness = Length::new(taller[1].thickness.value() + 0.5);
        let e =
            tied_mesh(&solid, &taller, Length::new(H_MM)).expect_err("a taller lens is refused");
        assert!(e.to_string().contains("lens2"), "{e}");
    }

    /// `mesh` with the first barrel tet that shares a face with `lens1` moved to `region`.
    fn with_neighbour_of_lens1(mesh: &VolumeMesh, region: &str) -> VolumeMesh {
        let in_lens1: BTreeSet<usize> = (mesh.tets.iter().zip(&mesh.regions))
            .filter(|(_, r)| *r == "lens1")
            .flat_map(|(t, _)| *t)
            .collect();
        let shares_a_face = |c: usize| {
            mesh.regions[c] == "barrel"
                && (mesh.tets.iter().zip(&mesh.regions)).any(|(t, r)| {
                    r == "lens1" && t.iter().filter(|n| mesh.tets[c].contains(n)).count() == 3
                })
        };
        let c = (0..mesh.tets.len())
            .find(|&c| {
                mesh.tets[c].iter().filter(|n| in_lens1.contains(n)).count() >= 3
                    && shares_a_face(c)
            })
            .expect("a barrel tet on lens1");
        let mut out = mesh.clone();
        out.regions[c] = region.into();
        out
    }

    /// Given a tet face shared by a replaced lens and a region other than `barrel`, a kept one or a second
    /// replaced lens; when the lenses are replaced; then it is refused, naming both.
    /// oracle: property the ties are to the barrel only (ADR-0088), so another contact would be lost
    #[test]
    fn a_lens_that_touches_another_part_is_refused() {
        let solid = triplet("touches");
        for other in ["spacer", "lens2"] {
            let mesh = with_neighbour_of_lens1(&solid, other);
            let e = tied_mesh(&mesh, &lenses(), Length::new(H_MM))
                .expect_err("a lens that touches another part is refused");
            let rumi_core::Error::Failed { what, detail } = e else {
                panic!("expected Failed, got {e}");
            };
            assert_eq!(what, "hex_lenses");
            assert!(
                detail.contains("lens1") && detail.contains(other),
                "{detail}"
            );
        }
    }

    /// Given a lens that touches a part other than `barrel` and is also wider than its solid; when the lenses are
    /// replaced; then the refusal is the contact's.
    /// oracle: property the contact is read before the size comparisons (#3544)
    #[test]
    fn a_contact_is_refused_before_the_size_is_compared() {
        let mesh = with_neighbour_of_lens1(&triplet("touches-wider"), "spacer");
        let mut wider = lenses();
        wider[0].radius = Length::new(wider[0].radius.value() + 0.5);
        let e = tied_mesh(&mesh, &wider, Length::new(H_MM)).expect_err("both faults are refused");
        assert!(e.to_string().contains("spacer"), "{e}");
    }

    /// Given the triplet's lenses with lens1's back at -400 mm for -40, or lens3's at -25 for -50; each keeps its
    /// rim radius and `z` range.
    /// oracle: property the part must be the solid it replaces, to its own sagitta
    #[test]
    fn a_lens_with_the_wrong_curvature_is_refused() {
        let solid = triplet("curvature");
        for (k, back, name) in [(0, -400.0, "lens1"), (2, -25.0, "lens3")] {
            let mut wrong = lenses();
            wrong[k].back.profile = Profile::Sphere {
                radius: Length::new(back),
            };
            let e = tied_mesh(&solid, &wrong, Length::new(H_MM))
                .expect_err("a lens with the wrong curvature is refused");
            let rumi_core::Error::Failed { what, detail } = e else {
                panic!("expected Failed, got {e}");
            };
            assert_eq!(what, "hex_lenses");
            assert!(detail.contains(name), "{detail}");
        }
    }
}
