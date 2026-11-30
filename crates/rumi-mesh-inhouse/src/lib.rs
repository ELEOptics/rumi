//! STEP to a Tet4 `VolumeMesh` with the in-house mesher (plan 2470). One solid per model: `mesh_solids` runs the
//! sized surface, `recover`, `refine_frozen` and `improve`; `mesh_step` reads the file and writes the run.

pub mod interface;

use std::path::Path;

use rumi_core::tolerance::DistTol;
use rumi_core::units::Angle;
use rumi_core::{Error, Length};
use rumi_jobs::Run;
use rumi_mesh::{SurfaceMesh, VolumeMesh, write_vtk};
use rumi_mesh_surf::{Params, Sizing};
use rumi_mesh_tet::{DEFAULT_RADIUS_EDGE, TetError, improve, recover, refine_frozen};
use rumi_step::StepModel;
use rumi_validate::{BrepChecks, Check, Validate};

/// What to mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    /// The target edge length `h`, at most.
    pub max_edge: Length,
    /// The STEP import tolerance.
    pub import_tolerance: Length,
}

/// The smallest triangle angle the surface mesh aims for, in degrees (spec E4-09).
const SURFACE_MIN_ANGLE_DEG: f64 = 20.0;
/// The node cap of the volume steps, per surface node (count): far above what the measured solids need (about
/// 1.3 times Gmsh's count), so only a runaway reaches it.
const NODES_PER_SURFACE_NODE: usize = 100;
/// The tool name of the run.
const TOOL: &str = "inhouse";

fn tet_error(e: TetError) -> Error {
    Error::Failed {
        what: "mesh-tet",
        detail: e.to_string(),
    }
}

/// The sized surface mesh of `solid` (`spec.max_edge`, minimum angle 20 degrees).
fn sized_surface(solid: &rumi_step::StepSolid, spec: &Spec) -> Result<SurfaceMesh, Error> {
    let id = solid.brep.solid_ids().next().ok_or(Error::Failed {
        what: "inhouse",
        detail: "the solid has no shell".into(),
    })?;
    let params = Params {
        sizing: Some(Sizing {
            max_edge: spec.max_edge,
            min_angle: Angle::new(SURFACE_MIN_ANGLE_DEG.to_radians()),
        }),
        ..Params::default()
    };
    rumi_mesh_surf::mesh(&solid.brep, id, &params)
}

/// The bits of a node's coordinates, to compare nodes exactly.
fn node_bits(p: &rumi_core::units::Point3) -> [u64; 3] {
    [
        p.x.value().to_bits(),
        p.y.value().to_bits(),
        p.z.value().to_bits(),
    ]
}

/// A triangle's corners rotated to start at the smallest id, so the winding is kept and the rotation is not.
fn canonical(t: [usize; 3]) -> [usize; 3] {
    let k = (0..3).min_by_key(|&i| t[i]).unwrap_or(0);
    [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]
}

/// Whether the triangles `got` are the triangles `want`, except for quads that carry their other diagonal: the
/// triangles lost and gained pair off two for two, each pair the same four nodes and the same directed outline edges
/// (so the winding is kept), every lost and every gained triangle in exactly one pair. By node id only (ADR-0007).
fn same_but_swapped_quads(want: &[[usize; 3]], got: &[[usize; 3]]) -> bool {
    use std::collections::BTreeSet;
    let set = |ts: &[[usize; 3]]| -> Option<BTreeSet<[usize; 3]>> {
        let s: BTreeSet<[usize; 3]> = ts.iter().map(|&t| canonical(t)).collect();
        (s.len() == ts.len()).then_some(s)
    };
    let (Some(want), Some(got)) = (set(want), set(got)) else {
        return false;
    };
    let lost: Vec<[usize; 3]> = want.difference(&got).copied().collect();
    let gained: BTreeSet<[usize; 3]> = got.difference(&want).copied().collect();
    if lost.len() != gained.len() {
        return false;
    }
    // Every lost triangle must have exactly one neighbour (opposite directed shared edge) among the lost whose
    // quad's other diagonal is two gained triangles; each gained triangle is then used in one pair.
    let mut used: BTreeSet<[usize; 3]> = BTreeSet::new();
    for (i, a) in lost.iter().enumerate() {
        let mut found: Vec<[[usize; 3]; 2]> = Vec::new();
        for (j, b) in lost.iter().enumerate() {
            if i == j {
                continue;
            }
            for k in 0..3 {
                let (u, v, w) = (a[k], a[(k + 1) % 3], a[(k + 2) % 3]);
                for l in 0..3 {
                    if b[l] == v && b[(l + 1) % 3] == u {
                        let x = b[(l + 2) % 3];
                        let (s1, s2) = (canonical([x, v, w]), canonical([w, u, x]));
                        if gained.contains(&s1) && gained.contains(&s2) {
                            found.push([s1, s2]);
                        }
                    }
                }
            }
        }
        let [pair] = found.as_slice() else {
            return false;
        };
        for t in pair {
            used.insert(*t);
        }
    }
    // `used` is a set: a pair is found from both of its lost triangles, so each gained triangle is inserted twice
    // and counts once. Every gained triangle used means the pairs cover `gained` exactly.
    used.len() == gained.len()
}

/// Refuses a volume mesh whose boundary is not the surface mesh: its first `recovered.len()` nodes are `recover`'s,
/// bit for bit (so a later merge by node id holds; they may differ from the surface's by up to `PLANAR_SNAP`, which
/// `recover` snaps by design), the face tags are the surface's, and every tag has the surface's triangles by id, with
/// the same winding, except for wall quads that carry their other diagonal (spec E4-09, `same_but_swapped_quads`).
/// Steiner points and any other boundary change of `recover` show up in the triangles.
fn check_boundary(
    surface: &SurfaceMesh,
    recovered: &[rumi_core::units::Point3],
    mesh: &VolumeMesh,
) -> Result<(), Error> {
    let fail = |detail: String| Error::Failed {
        what: "boundary",
        detail,
    };
    let n = recovered.len();
    if mesh.nodes.len() < n
        || recovered
            .iter()
            .zip(&mesh.nodes)
            .any(|(a, b)| node_bits(a) != node_bits(b))
    {
        return Err(fail(
            "the volume mesh's first nodes are not recover's".into(),
        ));
    }
    if !surface.boundary.keys().eq(mesh.boundary.keys()) {
        return Err(fail(
            "the volume mesh's face tags are not the surface mesh's".into(),
        ));
    }
    for (tag, want) in &surface.boundary {
        if !same_but_swapped_quads(want, &mesh.boundary[tag]) {
            return Err(fail(
                "the volume mesh's boundary triangles are not the surface mesh's".into(),
            ));
        }
    }
    Ok(())
}

/// Meshes the one solid of `model` into a `VolumeMesh`: the sized surface (`spec.max_edge`, minimum angle 20 degrees),
/// `recover`, `refine_frozen`, `improve`, then every `rumi-validate` check. The region is the solid's product name;
/// face tags are the surface mesh's (`brep:<i>`, ADR-0032).
///
/// # Errors
/// `Error::NotImplemented` for more than one solid; `Error::Failed` for no solid, a failing stage (`what`
/// `mesh-surf` stages as they come, `mesh-tet`), a boundary that is not the surface mesh (`boundary`: other
/// nodes than `recover`'s first, other tags, or other triangles per tag but for quads that carry their other diagonal), or a mesh that fails a check (`invalid mesh`).
pub fn mesh_solids(model: &StepModel, spec: &Spec) -> Result<VolumeMesh, Error> {
    let solid = match model.solids.as_slice() {
        [one] => one,
        [] => {
            return Err(Error::Failed {
                what: "inhouse",
                detail: "the model has no solid".into(),
            });
        }
        _ => {
            return Err(Error::NotImplemented {
                what: "rumi_mesh_inhouse::mesh_solids of more than one solid",
            });
        }
    };
    let surface = sized_surface(solid, spec)?;
    let max_nodes = surface.nodes.len().saturating_mul(NODES_PER_SURFACE_NODE);
    let recovered = recover(&surface, &[]).map_err(tet_error)?;
    let frozen = refine_frozen(&recovered, DEFAULT_RADIUS_EDGE, max_nodes).map_err(tet_error)?;
    let improved = improve(&frozen.refined, max_nodes).map_err(tet_error)?;
    let mut mesh = improved.refined.mesh;
    mesh.regions = vec![solid.product.clone(); mesh.tets.len()];
    check_boundary(&surface, &recovered.mesh.nodes, &mesh)?;
    let report = mesh.validate();
    if !report.is_pass() || !Check::ALL.iter().all(|c| report.ran().contains(c)) {
        return Err(Error::Failed {
            what: "invalid mesh",
            detail: report.to_string(),
        });
    }
    Ok(mesh)
}

/// Meshes the STEP file `step` into a new run under `runs_root` (tool `inhouse`) that keeps `input.step`,
/// `params.json` and `mesh.vtk`. The STEP is read with `spec.import_tolerance`. A missing or unreadable file is
/// `Error::Failed` with `what` `"io"`, naming the path; a `<stem>.faces.json` or `<stem>.heal.json` beside it is
/// `Error::Failed` with `what` `"sidecar"`, naming the file (this mesher reads neither); the rest is [`mesh_solids`].
pub fn mesh_step(step: &Path, spec: &Spec, runs_root: &Path) -> Result<(Run, VolumeMesh), Error> {
    let io = |path: &Path, e: std::io::Error| Error::Failed {
        what: "io",
        detail: format!("{}: {e}", path.display()),
    };
    let bytes = std::fs::read(step).map_err(|e| io(step, e))?;
    for ext in ["faces.json", "heal.json"] {
        let beside = step.with_extension(ext);
        if beside.exists() {
            return Err(Error::Failed {
                what: "sidecar",
                detail: format!(
                    "{}: the in-house mesher reads no face map or heal map; mesh a copy without it",
                    beside.display()
                ),
            });
        }
    }
    let model =
        rumi_step::read(&bytes, DistTol::new(spec.import_tolerance), BrepChecks).map_err(|e| {
            Error::Failed {
                what: "step",
                detail: format!("{}: {e}", step.display()),
            }
        })?;
    let mesh = mesh_solids(&model, spec)?;
    let params = serde_json::json!({
        "max_edge_mm": spec.max_edge.value(),
        "import_tolerance_mm": spec.import_tolerance.value(),
        "min_angle_deg": SURFACE_MIN_ANGLE_DEG,
    })
    .to_string();
    let inputs: [(&str, &[u8]); 2] = [("input.step", &bytes), ("params.json", params.as_bytes())];
    let run = Run::create(runs_root, TOOL, env!("CARGO_PKG_VERSION"), &inputs, &[])
        .map_err(|e| io(runs_root, e))?;
    for (name, content) in inputs {
        let path = run.dir.join(name);
        std::fs::write(&path, content).map_err(|e| io(&path, e))?;
    }
    let path = run.dir.join("mesh.vtk");
    std::fs::write(&path, write_vtk(&mesh, None, None)).map_err(|e| io(&path, e))?;
    Ok((run, mesh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_step_is_io() {
        let spec = Spec {
            max_edge: rumi_core::Length::new(1.0),
            import_tolerance: rumi_core::Length::new(1.0e-3),
        };
        let path = std::path::Path::new("/nonexistent/rumi-inhouse/missing.step");
        let err = mesh_step(path, &spec, std::path::Path::new("/nonexistent/runs"))
            .map(|_| ())
            .unwrap_err();
        match err {
            rumi_core::Error::Failed { what: "io", detail } => {
                assert!(detail.contains("missing.step"), "{detail}")
            }
            other => panic!("expected io, got {other:?}"),
        }
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(format!("rumi-mesh-inhouse-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn hex_step() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step")
    }

    fn hex_spec() -> Spec {
        Spec {
            max_edge: rumi_core::Length::new(5.0),
            import_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        }
    }

    /// Given the hex prism at 5 mm; when `mesh_step` meshes it; then every `Check::ALL` passes, the eight faces
    /// carry `brep:0` to `brep:7`, the one region is the product, and the run holds its files.
    /// oracle: property `rumi-validate` checkers; the face tags of ADR-0032
    #[test]
    fn the_hex_prism_meshes() {
        use rumi_validate::{Check, Validate};
        let root = scratch("hex");
        let (run, m) = mesh_step(&hex_step(), &hex_spec(), &root).expect("the hex prism meshes");
        let report = m.validate();
        assert!(report.is_pass(), "{report}");
        for check in Check::ALL {
            assert!(report.ran().contains(&check), "{check} did not run");
        }
        let tags: Vec<&str> = m.boundary.keys().map(String::as_str).collect();
        let mut want: Vec<String> = (0..8).map(|i| format!("brep:{i}")).collect();
        want.sort();
        assert_eq!(tags, want);
        assert!(
            m.regions.iter().all(|r| r == "hex_prism"),
            "{:?}",
            m.regions[0]
        );
        assert_eq!(run.manifest.tool, "inhouse");
        for f in ["input.step", "params.json", "mesh.vtk", "manifest.json"] {
            assert!(run.dir.join(f).is_file(), "{f} is missing");
        }
    }

    /// Given a STEP with a `faces.json` or a `heal.json` beside it; when it is meshed; then the error names the file.
    /// oracle: spec E4-09 (the in-house mesher reads no sidecar)
    #[test]
    fn a_face_map_beside_is_refused() {
        for sidecar in ["faces.json", "heal.json"] {
            let dir = scratch(&format!("beside-{sidecar}"));
            let step = dir.join("hex_prism.step");
            std::fs::copy(hex_step(), &step).unwrap();
            std::fs::write(dir.join(format!("hex_prism.{sidecar}")), "{}").unwrap();
            let err = mesh_step(&step, &hex_spec(), &dir.join("runs"))
                .map(|_| ())
                .unwrap_err();
            match err {
                rumi_core::Error::Failed {
                    what: "sidecar",
                    detail,
                } => {
                    assert!(detail.contains(sidecar), "{detail}")
                }
                other => panic!("expected sidecar, got {other:?}"),
            }
        }
    }

    /// Given the triplet's `lens2` alone at 1 mm; when `mesh_solids` meshes it; then it is Ok: `recover`'s nodes
    /// may differ from the surface's by up to `PLANAR_SNAP` and the check holds the mesh to `recover`'s.
    /// oracle: property `rumi-mesh-tet` README (`recover` snaps planar faces by at most `PLANAR_SNAP`)
    #[test]
    fn a_snapped_lens_meshes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/triplet.step");
        let bytes = std::fs::read(path).unwrap();
        let mut model = rumi_step::read(
            &bytes,
            DistTol::new(rumi_core::tolerance::IMPORT_BOOLEAN.length()),
            BrepChecks,
        )
        .unwrap();
        model.solids.retain(|s| s.product == "lens2");
        assert_eq!(model.solids.len(), 1);
        let spec = Spec {
            max_edge: rumi_core::Length::new(1.0),
            import_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        };
        mesh_solids(&model, &spec).expect("lens2 meshes");
    }

    /// Given the hex prism's surface and its volume mesh; when the boundary is compared; then the mesh passes, and
    /// a moved node (one bit), a node added first, a triangle of another tag or a reversed winding is `Failed`.
    /// oracle: metamorphic a boundary edited from the passing one differs from the surface
    #[test]
    fn a_boundary_that_is_not_the_surface_is_failed() {
        let bytes = std::fs::read(hex_step()).unwrap();
        let model = rumi_step::read(
            &bytes,
            DistTol::new(hex_spec().import_tolerance),
            BrepChecks,
        )
        .unwrap();
        let surface = sized_surface(&model.solids[0], &hex_spec()).unwrap();
        let mesh = mesh_solids(&model, &hex_spec()).unwrap();
        let nodes = recover(&surface, &[]).unwrap().mesh.nodes;
        check_boundary(&surface, &nodes, &mesh).expect("the hex prism's boundary is its surface");

        let failed = |m: &VolumeMesh| match check_boundary(&surface, &nodes, m) {
            Err(rumi_core::Error::Failed {
                what: "boundary", ..
            }) => {}
            other => panic!("expected boundary, got {other:?}"),
        };
        let mut moved = mesh.clone();
        let x = moved.nodes[0].x.value();
        moved.nodes[0].x = rumi_core::Length::new(f64::from_bits(x.to_bits() ^ 1));
        failed(&moved);

        let mut shifted = mesh.clone();
        shifted.nodes.remove(0);
        failed(&shifted);

        let mut retagged = mesh.clone();
        let mut tags = retagged.boundary.keys().cloned();
        let (a, b) = (tags.next().unwrap(), tags.next().unwrap());
        let t = retagged.boundary.get_mut(&a).unwrap().pop().unwrap();
        retagged.boundary.get_mut(&b).unwrap().push(t);
        failed(&retagged);

        let mut reversed = mesh.clone();
        let t = &mut reversed.boundary.values_mut().next().unwrap()[0];
        t.swap(1, 2);
        failed(&reversed);
    }

    /// The first pair of triangles of one tag that share an edge with opposite directions, and the pair of the quad's
    /// other diagonal with the same outline: `(tag, [t1, t2], [s1, s2])`.
    fn a_quad(m: &VolumeMesh) -> (String, [[usize; 3]; 2], [[usize; 3]; 2]) {
        for (tag, ts) in &m.boundary {
            for (i, a) in ts.iter().enumerate() {
                for b in &ts[i + 1..] {
                    for k in 0..3 {
                        let (u, v, w) = (a[k], a[(k + 1) % 3], a[(k + 2) % 3]);
                        for l in 0..3 {
                            if b[l] == v && b[(l + 1) % 3] == u {
                                let x = b[(l + 2) % 3];
                                return (tag.clone(), [*a, *b], [[x, v, w], [w, u, x]]);
                            }
                        }
                    }
                }
            }
        }
        panic!("no quad");
    }

    fn replace(m: &mut VolumeMesh, tag: &str, old: [[usize; 3]; 2], new: &[[usize; 3]]) {
        let ts = m.boundary.get_mut(tag).unwrap();
        ts.retain(|t| !old.iter().any(|o| canonical(*o) == canonical(*t)));
        ts.extend_from_slice(new);
    }

    /// Given the hex prism's passing mesh; when one quad's diagonal is changed; then the boundary passes, and
    /// changing one triangle only, a gained pair of another tag or a gained pair of reversed winding is `Failed`.
    /// oracle: metamorphic a boundary edited from the passing one by one diagonal swap (spec E4-09)
    #[test]
    fn a_swapped_quad_is_accepted() {
        let bytes = std::fs::read(hex_step()).unwrap();
        let model = rumi_step::read(
            &bytes,
            DistTol::new(hex_spec().import_tolerance),
            BrepChecks,
        )
        .unwrap();
        let surface = sized_surface(&model.solids[0], &hex_spec()).unwrap();
        let mesh = mesh_solids(&model, &hex_spec()).unwrap();
        let nodes = recover(&surface, &[]).unwrap().mesh.nodes;
        let (tag, old, new) = a_quad(&mesh);

        let mut swapped = mesh.clone();
        replace(&mut swapped, &tag, old, &new);
        check_boundary(&surface, &nodes, &swapped).expect("a swapped quad is accepted");

        let failed = |m: &VolumeMesh| match check_boundary(&surface, &nodes, m) {
            Err(rumi_core::Error::Failed {
                what: "boundary", ..
            }) => {}
            other => panic!("expected boundary, got {other:?}"),
        };
        let mut alone = mesh.clone();
        replace(&mut alone, &tag, [old[0], old[0]], &new[..1]);
        failed(&alone);

        let mut other = mesh.clone();
        let other_tag = mesh.boundary.keys().find(|k| **k != tag).unwrap().clone();
        replace(&mut other, &tag, old, &[]);
        other.boundary.get_mut(&other_tag).unwrap().extend(new);
        failed(&other);

        let mut extra_tag = mesh.clone();
        extra_tag.boundary.insert("brep:none".into(), Vec::new());
        failed(&extra_tag);

        let mut reversed = mesh.clone();
        let rev: Vec<[usize; 3]> = new.iter().map(|t| [t[0], t[2], t[1]]).collect();
        replace(&mut reversed, &tag, old, &rev);
        failed(&reversed);
    }

    /// Given Cooke Lens 2 at 1 mm (`IMPORT_COOKE`); when `mesh_solids` meshes it; then it is Ok: its boundary
    /// differs from the surface's by wall quads that carry their other diagonal.
    /// oracle: property spec E4-09 (a wall quad may carry its other diagonal)
    #[test]
    fn cooke_lens2_meshes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/Cooke Triplet Barrel Demo.step");
        let bytes = std::fs::read(path).unwrap();
        let mut model = rumi_step::read(
            &bytes,
            DistTol::new(rumi_core::tolerance::IMPORT_COOKE.length()),
            BrepChecks,
        )
        .unwrap();
        model.solids.retain(|s| s.product == "Lens 2");
        assert_eq!(model.solids.len(), 1);
        let spec = Spec {
            max_edge: rumi_core::Length::new(1.0),
            import_tolerance: rumi_core::tolerance::IMPORT_COOKE.length(),
        };
        mesh_solids(&model, &spec).expect("Cooke Lens 2 meshes");
    }

    /// Given literal triangle lists; when `same_but_swapped_quads` pairs the lost with the gained triangles; then a
    /// pentagon and a hexagon re-fan and the unpaired cases are false, and two edge-sharing swapped quads are true.
    /// oracle: spec E4-09 (the pairing rule), checked by hand on literal lists
    #[test]
    fn the_quad_pairing_is_unique() {
        // A pentagon fan re-fanned from node 1 is no set of swapped quads, nor is the matching hexagon.
        assert!(!same_but_swapped_quads(
            &[[0, 1, 2], [0, 2, 3], [0, 3, 4]],
            &[[1, 2, 3], [1, 3, 4], [1, 4, 0]]
        ));
        assert!(!same_but_swapped_quads(
            &[[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]],
            &[[1, 2, 3], [1, 3, 4], [1, 4, 5], [1, 5, 0]]
        ));
        // Two quads sharing an edge, both on their other diagonal.
        assert!(same_but_swapped_quads(
            &[[0, 1, 4], [0, 4, 3], [1, 2, 5], [1, 5, 4]],
            &[[0, 1, 3], [1, 4, 3], [1, 2, 4], [2, 5, 4]]
        ));
        // One lost triangle with two partners, each completing a gained pair: not unique.
        assert!(!same_but_swapped_quads(
            &[[2, 0, 3], [3, 0, 4], [2, 3, 4], [4, 0, 2], [1, 2, 0]],
            &[[1, 2, 4], [4, 0, 1], [2, 4, 3], [3, 0, 2], [0, 4, 2]]
        ));
        // Every lost triangle has one partner, but a gained triangle is left out of the pairs.
        assert!(!same_but_swapped_quads(
            &[[0, 1, 4], [0, 2, 4], [0, 3, 1], [0, 3, 2]],
            &[[0, 1, 2], [0, 3, 4], [1, 4, 3], [2, 4, 3]]
        ));
    }

    /// Given the five literal lists of `the_quad_pairing_is_unique`; when their triangles are listed in reverse order
    /// and each is rotated one corner; then `same_but_swapped_quads` gives the same five answers.
    /// oracle: metamorphic, a triangle set has no order and a rotation keeps the winding
    #[test]
    fn the_quad_pairing_ignores_order() {
        type Tris<'a> = &'a [[usize; 3]];
        let cases: [(Tris, Tris, bool); 5] = [
            (
                &[[0, 1, 2], [0, 2, 3], [0, 3, 4]],
                &[[1, 2, 3], [1, 3, 4], [1, 4, 0]],
                false,
            ),
            (
                &[[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]],
                &[[1, 2, 3], [1, 3, 4], [1, 4, 5], [1, 5, 0]],
                false,
            ),
            (
                &[[0, 1, 4], [0, 4, 3], [1, 2, 5], [1, 5, 4]],
                &[[0, 1, 3], [1, 4, 3], [1, 2, 4], [2, 5, 4]],
                true,
            ),
            (
                &[[2, 0, 3], [3, 0, 4], [2, 3, 4], [4, 0, 2], [1, 2, 0]],
                &[[1, 2, 4], [4, 0, 1], [2, 4, 3], [3, 0, 2], [0, 4, 2]],
                false,
            ),
            (
                &[[0, 1, 4], [0, 2, 4], [0, 3, 1], [0, 3, 2]],
                &[[0, 1, 2], [0, 3, 4], [1, 4, 3], [2, 4, 3]],
                false,
            ),
        ];
        let shuffled =
            |ts: Tris| -> Vec<[usize; 3]> { ts.iter().rev().map(|&[a, b, c]| [b, c, a]).collect() };
        for (want, got, answer) in cases {
            assert_eq!(
                same_but_swapped_quads(&shuffled(want), &shuffled(got)),
                answer
            );
        }
    }
}
