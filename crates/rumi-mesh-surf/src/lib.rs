//! The surface mesher of a `rumi-brep` solid (spec E4-05).

pub mod edges;
pub mod face;

use rumi_brep::{Brep, FaceId, SolidId};
use rumi_core::Error;
use rumi_core::tolerance::{AngTol, DistTol, MESH_ANGLE, MESH_CHORD};
use rumi_mesh::SurfaceMesh;
use std::collections::{BTreeMap, BTreeSet};

/// The insertion budget of one face, in points (a count, not a tolerance). 100 000. At the default chord of
/// 0.01 mm the densest face estimated in spec E4-05 needs about 1000 inserted points; the budget is two decades
/// above, so a face over it is mis-sampled or degenerate, not large.
pub const DEFAULT_FACE_BUDGET: usize = 100_000;

/// What the mesh must meet, and the insertion budget of one face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// The largest distance from the true surface to a triangle at its centroid, and the largest sag of an
    /// edge's chord.
    pub chord: DistTol,
    /// The largest angle between the face normals at two corners of one triangle.
    pub angle: AngTol,
    /// The most points inserted into one face before it is reported as over budget.
    pub max_points_per_face: usize,
}

impl Default for Params {
    /// `MESH_CHORD`, `MESH_ANGLE` and `DEFAULT_FACE_BUDGET`.
    fn default() -> Self {
        Self {
            chord: MESH_CHORD,
            angle: MESH_ANGLE,
            max_points_per_face: DEFAULT_FACE_BUDGET,
        }
    }
}

/// Meshes the boundary of `solid` into a watertight triangle surface, triangles by face tag.
///
/// Every face is triangulated over the shared edge nodes of one [`edges::EdgeCache`], so two faces meeting at
/// an edge use the same node ids and no coordinate merge is made. A face's tag is its `Face::tag`, or
/// `brep:<face index>` when it has none (ADR-0032). Debug builds run `Check::SURFACE` on the result.
///
/// # Errors
/// `Error::Failed` when a face or edge cannot be meshed, a given tag equals a generated one (ADR-0032), or
/// (debug builds) the mesh fails a surface check; `Error::NotImplemented` for what `face::triangulate` does not
/// yet mesh.
pub fn mesh(brep: &Brep, solid: SolidId, params: &Params) -> Result<SurfaceMesh, Error> {
    let solid_shells = &brep.solid(solid).shells;
    let faces: Vec<FaceId> = solid_shells
        .iter()
        .flat_map(|&s| brep.shell(s).faces.iter().copied())
        .collect();
    let mut vertices = BTreeSet::new();
    for &f in &faces {
        for &l in &brep.face(f).loops {
            for &t in &brep.loop_(l).trims {
                if let Some(e) = brep.trim(t).edge {
                    vertices.extend(brep.edge(e).vertices);
                }
            }
        }
    }
    let mut cache = edges::EdgeCache::new(brep, vertices, params);
    let tag_of = |f: FaceId| {
        brep.face(f)
            .tag
            .clone()
            .unwrap_or_else(|| format!("brep:{}", f.index()))
    };
    let generated: BTreeSet<String> = faces
        .iter()
        .map(|f| format!("brep:{}", f.index()))
        .collect();
    for &f in &faces {
        if brep
            .face(f)
            .tag
            .as_ref()
            .is_some_and(|t| generated.contains(t))
        {
            return Err(Error::Failed {
                what: "mesh-surf tag",
                detail: format!(
                    "face {}: a given tag equals a generated `brep:<i>` tag",
                    f.index()
                ),
            });
        }
    }
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for &f in &faces {
        let tris = face::triangulate(brep, f, &mut cache)?;
        boundary.entry(tag_of(f)).or_default().extend(tris);
    }
    let shells = solid_shells
        .iter()
        .map(|&s| {
            let mut tags: Vec<String> = Vec::new();
            for &f in &brep.shell(s).faces {
                let t = tag_of(f);
                if !tags.contains(&t) {
                    tags.push(t);
                }
            }
            tags
        })
        .collect();
    let m = SurfaceMesh {
        nodes: cache.positions().to_vec(),
        boundary,
        shells,
        genus: solid_shells.iter().map(|&s| brep.shell(s).genus).collect(),
    };
    #[cfg(debug_assertions)]
    {
        use rumi_validate::Validate;
        let report = m.validate();
        if !report.is_pass() {
            return Err(Error::Failed {
                what: "mesh-surf surface check",
                detail: report.to_string(),
            });
        }
    }
    Ok(m)
}
