//! In-house Tet4 finite elements (ADR-0006): steady conduction (fixed temperatures, convective faces;
//! on tets, Hex8 and Wedge6 cells, ADR-0058) and linear thermo-elasticity on a `VolumeMesh` (tets, Hex8 and Wedge6 cells, ADR-0058), with the stress in each
//! tet; stress on a mesh with hexes or wedges is `Error::NotImplemented`. `solve_elastic` also
//! solves a Tet10 mesh (`VolumeMesh::tet_mids` non-empty, ADR-0024).
//!
//! Element kernels and matrices are crate-private; the public entry takes and returns typed quantities.
//! Node coordinates are in mm and conductivity in W/(m·K); the kernels work in m (`CONVENTIONS.md`, Units).

use std::collections::BTreeMap;

use rumi_core::{HeatFlow, HeatTransferCoeff, Temperature};

mod assemble;
mod elastic;
mod hex8;
mod stress;
mod tet10;
mod tet4;
mod wedge6;

#[cfg(test)]
#[path = "../tests/tolerances.rs"]
mod tolerances;

pub use assemble::{solve_conduction, solve_conduction_with};
pub use elastic::{
    ElasticMaterial, ElasticOptions, Hex8, Loads, solve_elastic, solve_elastic_with,
};
pub use stress::{NodalStress, element_stress, nodal_stress, principal_stresses, von_mises};

/// A steady conduction solution.
#[derive(Debug, Clone, PartialEq)]
pub struct Conduction {
    /// Temperature at every mesh node, indexed like `VolumeMesh::nodes`.
    pub temperature: Vec<Temperature>,
    /// Heat flow into the body at each fixed node and each convective node (meaning and sign convention:
    /// [`solve_conduction`], [`solve_conduction_with`]).
    pub reaction: BTreeMap<usize, HeatFlow>,
    /// Each [`ConvectiveFace`]'s heat flow into the body per node, in the order of `convection`
    /// ([`solve_conduction_with`]): at node `n`, the sum over the face's triangles of `(f_h − H T)_n`.
    pub convective: Vec<BTreeMap<usize, HeatFlow>>,
}

/// A convective boundary: heat flow `h (T∞ − T)` into the body through `triangles` (see
/// [`solve_conduction_with`]). A triangle listed in two faces, or twice in one, receives both Robin terms,
/// summed; nothing checks for it.
#[derive(Debug, Clone, PartialEq)]
pub struct ConvectiveFace {
    /// The face's boundary triangles, as mesh node indices (`VolumeMesh::boundary`'s Tri3). Orientation is
    /// not used.
    pub triangles: Vec<[usize; 3]>,
    /// Heat transfer coefficient.
    pub h: HeatTransferCoeff,
    /// Ambient temperature T∞.
    pub t_inf: Temperature,
}

/// Why a solve failed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// A fixed node or a convective triangle's node is not a mesh node.
    NodeOutOfRange {
        /// The offending index.
        node: usize,
        /// How many nodes the mesh has.
        nodes: usize,
    },
    /// A per-node input (heat source, temperature, body force, displacement) does not have one value per mesh node, or
    /// a per-cell input (conductivity, elastic material, region, stress) does not have one value per cell, in
    /// ADR-0058's order: tets, then hexes, then wedges (then `nodes` is the cell count).
    SourceLength {
        /// How many values were given.
        len: usize,
        /// How many nodes the mesh has.
        nodes: usize,
    },
    /// A hex or wedge has a Tet10 mid-edge node (`VolumeMesh::tet_mids`) as a corner (ADR-0058).
    MidNodeInCell {
        /// The mid-edge node.
        node: usize,
    },
    /// The operation is not built for this input yet (a typed refusal, never a placeholder result).
    NotImplemented {
        /// What is missing and where it comes (row AX for hex and wedge stress).
        what: &'static str,
    },
    /// The free system is not symmetric positive definite: a connected part of the mesh is not held (no
    /// fixed temperature and no convective face, or displacement components that leave a rigid-body
    /// motion free), a free node is in no cell, or a cell is degenerate.
    Singular {
        /// What the sparse Cholesky reported.
        detail: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NodeOutOfRange { node, nodes } => {
                write!(
                    f,
                    "fixed or convective node {node} is not in the mesh ({nodes} nodes)"
                )
            }
            Error::SourceLength { len, nodes } => {
                write!(
                    f,
                    "{len} values for a per-node input on a mesh of {nodes} nodes (or a per-cell \
                     input on a mesh of {nodes} cells)"
                )
            }
            Error::MidNodeInCell { node } => write!(
                f,
                "node {node} is a Tet10 mid-edge node (tet_mids) and a hex or wedge uses it as a corner"
            ),
            Error::NotImplemented { what } => write!(f, "not implemented: {what}"),
            Error::Singular { detail } => write!(
                f,
                "system is singular ({detail}); fix a temperature or add a convective face \
                 (conduction) or fix enough displacement components to remove every rigid-body motion \
                 (elasticity) on every connected part, and check no free node is outside every tet"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// The unit tet `(0,0,0), (1,0,0), (0,1,0), (0,0,1)` mm: the smallest mesh for input-length checks.
#[cfg(test)]
pub(crate) fn one_tet() -> rumi_mesh::VolumeMesh {
    use rumi_core::{Length, Point3};
    let p = |x: f64, y: f64, z: f64| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    rumi_mesh::VolumeMesh {
        nodes: vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 0.0, 0.0),
            p(0.0, 1.0, 0.0),
            p(0.0, 0.0, 1.0),
        ],
        tets: vec![[0, 1, 2, 3]],
        ..Default::default()
    }
}

/// `mesh` with each tet's six mid-edge nodes at the chord midpoints, shared between tets: `tet_mids` in
/// VTK edge order (0-1, 1-2, 2-0, 0-3, 1-3, 2-3), the new nodes appended after the corners. Boundary
/// triangles are left as they are (no `boundary_mids`).
#[cfg(test)]
pub(crate) fn promote_tet10(mut mesh: rumi_mesh::VolumeMesh) -> rumi_mesh::VolumeMesh {
    use rumi_core::{Length, Point3};
    let mut mids = BTreeMap::new();
    let mut tet_mids = Vec::new();
    for t in &mesh.tets {
        let ids = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]].map(|[a, b]| {
            let key = (t[a].min(t[b]), t[a].max(t[b]));
            *mids.entry(key).or_insert_with(|| {
                let (p, q) = (mesh.nodes[key.0], mesh.nodes[key.1]);
                let mid = |u: Length, v: Length| Length::new(0.5 * (u.value() + v.value()));
                mesh.nodes.push(Point3 {
                    x: mid(p.x, q.x),
                    y: mid(p.y, q.y),
                    z: mid(p.z, q.z),
                });
                mesh.nodes.len() - 1
            })
        });
        tet_mids.push(ids);
    }
    mesh.tet_mids = tet_mids;
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{Conductivity, HeatGeneration};

    /// Oracle: `spec` #137, a convective face holds a part (`convection_alone_holds_a_part`), so the
    /// singular message names it as a remedy.
    #[test]
    fn singular_message_names_convection() {
        let mesh = one_tet();
        let err = solve_conduction_with(
            &mesh,
            &[Conductivity::new(1.0)],
            &[HeatGeneration::default(); 4],
            &BTreeMap::new(),
            &[],
        )
        .expect_err("no fixed node and no convective face");
        assert!(matches!(err, Error::Singular { .. }), "{err:?}");
        assert!(err.to_string().contains("convective face"), "{err}");
    }
}
