//! Hex lenses in a tet barrel (plan #3390, ADR-0088): the lens solids of a mesh replaced by `rumi_mesh_inhouse::axi`
//! hexahedra and wedges, each tied to the face it left in the rest of the mesh.
//!
//! The mixed mesh is stored as a `hex-lenses` run, upstream the Gmsh run it was made from ([`write_run`],
//! [`read_run`]): `mesh.vtk` holds the nodes and cells, `tags.json` the regions, the boundary faces and the mid-edge
//! nodes, and `ties.json` the ties, `[{"slave": "<tag>", "master": "<tag>"}, ...]`. A mixed mesh that lies far off the part, or
//! was not compared with it, has the texts that say so in `off_part.json`, a list ([`off_part`], ADR-0101).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rumi_core::units::{Length, Point3};
use rumi_fem::{Interp, Tie, tie_rows};
use rumi_jobs::{Run, RunId};
use rumi_mesh::merge::drop_regions;
use rumi_mesh::vtk::read_vtk;
use rumi_mesh::{VolumeMesh, merge, write_vtk};
use rumi_mesh_inhouse::axi::{Sizes, mesh_capped_disc};
use rumi_parts::{CapFace, CappedDisc, Profile};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The tool of a mixed mesh run's manifest.
pub(crate) const TOOL: &str = "hex-lenses";

/// The file of a run whose mixed mesh is warned of. Any other run has none.
const OFF_PART: &str = "off_part.json";

/// The `what` of the error of [`write_run_within`] for a mesh over its limit.
pub(crate) const MAX_NODES: &str = "max_nodes";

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
        let lens = mesh_capped_disc(disc, &sizes).map_err(|e| match e {
            rumi_mesh_inhouse::axi::Error::Part(part) => part.into(),
            e => failed(format!("{}: {e}", disc.name)),
        })?;
        check_is_its_solid(disc, size, mesh, &lens)?;
        out = merge(&out, &lens)?;
    }
    let ties = lenses
        .iter()
        .map(|disc| seat_tie(&out, &disc.name))
        .collect::<Result<_, _>>()?;
    Ok((out, ties))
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
    write_run_within(gmsh_run, mesh, lenses, size, None, runs_root)
}

/// [`write_run`] of a mixed mesh with at most `most` nodes at corners of cells, the limit `gmsh_run` was made with
/// (it is in that run's id, so in this one's).
///
/// # Errors
/// [`write_run`]'s, and [`rumi_core::Error::Failed`] [`MAX_NODES`] for a mesh with more nodes, which leaves no run.
pub(crate) fn write_run_within(
    gmsh_run: &RunId,
    mesh: &VolumeMesh,
    lenses: &[CappedDisc],
    size: Length,
    most: Option<u32>,
    runs_root: &Path,
) -> Result<(Run, VolumeMesh, Vec<Tie>), rumi_core::Error> {
    let parts = parts_json(lenses);
    let params = json!({"size_mm": size.value()}).to_string();
    let run = Run::start(
        runs_root,
        TOOL,
        env!("CARGO_PKG_VERSION"),
        &[
            ("parts.json", parts.as_bytes()),
            ("params.json", params.as_bytes()),
        ],
        std::slice::from_ref(gmsh_run),
    )
    .map_err(|e| io(runs_root, e))?;
    if run.hit {
        let (mesh, ties) = read_run(&run.dir)?;
        return Ok((run, mesh, ties));
    }
    let dir = run.dir.clone();
    let built = tied_mesh(mesh, lenses, size).and_then(|(mesh, ties)| {
        if let Some(most) = most.filter(|most| corner_nodes(&mesh) > *most as usize) {
            return Err(rumi_core::Error::Failed {
                what: MAX_NODES,
                detail: rumi_mesh_gmsh::Error::Nodes { most }.to_string(),
            });
        }
        write_files(&dir, &mesh, &ties)?;
        write_off_part(&dir, &runs_root.join(gmsh_run.as_str()), &mesh, &ties)?;
        let run = run.finish().map_err(|e| io(runs_root, e))?;
        Ok((run, mesh, ties))
    });
    if built.is_err() {
        // `finish` removes its own temporary directory; a failure before it leaves this one.
        let _ = std::fs::remove_dir_all(&dir);
    }
    built
}

/// How many nodes of `mesh` are corners of its cells: a node on an edge of a Tet10 is none.
fn corner_nodes(mesh: &VolumeMesh) -> usize {
    let corners: BTreeSet<usize> = (mesh.tets.iter().flatten())
        .chain(mesh.hexes.iter().flatten())
        .chain(mesh.wedges.iter().flatten())
        .copied()
        .collect();
    corners.len()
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

/// Compares `mesh` with the STEP file of the Gmsh run in `gmsh_dir` (ADR-0101), and writes what it is warned of into `dir`. The
/// barrel's side of each tie is a face between two solids, which is not compared.
fn write_off_part(
    dir: &Path,
    gmsh_dir: &Path,
    mesh: &VolumeMesh,
    ties: &[Tie],
) -> Result<(), rumi_core::Error> {
    let between: Vec<&str> = ties.iter().map(|t| t.slave.as_str()).collect();
    let texts =
        rumi_mesh_gmsh::off_part_warnings(gmsh_dir, mesh, &between).map_err(|e| io(gmsh_dir, e))?;
    if texts.is_empty() {
        return Ok(());
    }
    let path = dir.join(OFF_PART);
    std::fs::write(&path, Value::from(texts).to_string()).map_err(|e| io(&path, e))
}

/// What the mixed mesh of the `hex-lenses` run directory `run_dir` is warned of: that it lies far off the part, or was not
/// compared with it. Empty when there is nothing to say, and for a run from before the comparison.
///
/// # Errors
/// [`rumi_core::Error::Failed`], naming the file: `"io"` when it cannot be read, `"run"` when it is no list of texts.
pub fn off_part(run_dir: &Path) -> Result<Vec<String>, rumi_core::Error> {
    let path = run_dir.join(OFF_PART);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| io(&path, e))?;
    serde_json::from_str(&text).map_err(|e| bad_file(&path, e))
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
    let cells = mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len();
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
    use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
    use rumi_parts::axis_frame;
    use rumi_validate::{Validate, validate_cells};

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

    /// Given a lens whose caps turn through all but 45 degrees, the most a part may, meshed as coarsely as the mesher goes; when the middles of
    /// the edges and of the faces of its caps and its rim are measured; then none lies far off (ADR-0101), so a warning of a mixed mesh is always
    /// of a face that Gmsh made, which its advice holds for.
    /// oracle: closed-form a cap's point lies | |p - c| - R | off its sphere, and a rim's |r - a| off its cylinder
    #[test]
    fn the_coarsest_lens_lies_near_its_surfaces() {
        let (radius, rim) = (10.0, 7.07);
        let cap = |radius: f64| CapFace {
            profile: Profile::Sphere {
                radius: Length::new(radius),
            },
            cap_radius: None,
        };
        let mut disc = lenses().remove(0);
        disc.frame = axis_frame();
        disc.radius = Length::new(rim);
        disc.thickness = Length::new(8.0);
        (disc.front, disc.back) = (cap(radius), cap(-radius));
        let sizes = Sizes {
            max_edge: Length::new(100.0),
            sectors: None,
        };
        let mesh = mesh_capped_disc(&disc, &sizes).expect("a lens");
        let middle = |nodes: &[usize]| -> [f64; 3] {
            let at = nodes.iter().map(|&n| mesh.nodes[n]);
            let sum = at.fold([0.0; 3], |s, p| {
                [s[0] + p.x.value(), s[1] + p.y.value(), s[2] + p.z.value()]
            });
            sum.map(|x| x / nodes.len() as f64)
        };
        let mut worst = BTreeMap::new();
        for tag in mesh.face_tags() {
            let triangles = mesh.boundary.get(tag).into_iter().flatten();
            let quads = mesh.boundary_quads.get(tag).into_iter().flatten();
            for face in (triangles.map(|t| &t[..])).chain(quads.map(|q| &q[..])) {
                let edges = (0..face.len()).map(|i| [face[i], face[(i + 1) % face.len()]]);
                for [x, y, z] in edges.map(|e| middle(&e)).chain([middle(face)]) {
                    let share = match tag {
                        "opt:0" => (x.hypot(y).hypot(z - radius) / radius - 1.0).abs(),
                        "opt:1" => (x.hypot(y).hypot(z - 8.0 + radius) / radius - 1.0).abs(),
                        _ => (x.hypot(y) / rim - 1.0).abs(),
                    };
                    let so_far = worst.entry(tag).or_insert(0.0_f64);
                    *so_far = so_far.max(share);
                }
            }
        }
        assert_eq!(worst.len(), 3, "{worst:?}");
        let told = rumi_core::tolerance::MESH_OFF_RADIUS.ratio().value();
        assert!(worst.values().all(|&w| w > 0.0 && w < told), "{worst:?}");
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
