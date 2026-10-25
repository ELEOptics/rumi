//! The surface mesher of a `rumi-brep` solid (spec E4-05). Walking skeleton: `mesh` is not implemented yet.

pub mod edges;
pub mod face;

use rumi_brep::{Brep, SolidId};
use rumi_core::Error;
use rumi_core::tolerance::{AngTol, DistTol, MESH_ANGLE, MESH_CHORD};
use rumi_mesh::SurfaceMesh;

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
/// # Errors
/// `Error::NotImplemented` until plan #1077 M2 lands the meshing.
pub fn mesh(_brep: &Brep, _solid: SolidId, _params: &Params) -> Result<SurfaceMesh, Error> {
    Err(Error::NotImplemented {
        what: "rumi-mesh-surf::mesh",
    })
}
