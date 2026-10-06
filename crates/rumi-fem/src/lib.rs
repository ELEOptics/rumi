//! In-house Tet4 finite elements (ADR-0006): steady conduction on a `VolumeMesh`.
//!
//! Element kernels and matrices are crate-private; the public entry takes and returns typed quantities.
//! Node coordinates are in mm and conductivity in W/(m·K); the kernels work in m (`CONVENTIONS.md`, Units).

use std::collections::BTreeMap;

use rumi_core::{HeatFlow, Temperature};

mod assemble;
mod elastic;
mod tet4;

pub use assemble::solve_conduction;
pub use elastic::{ElasticMaterial, Loads, solve_elastic};

/// A steady conduction solution.
#[derive(Debug, Clone, PartialEq)]
pub struct Conduction {
    /// Temperature at every mesh node, indexed like `VolumeMesh::nodes`.
    pub temperature: Vec<Temperature>,
    /// Heat flow into the body at each fixed node (sign convention: [`solve_conduction`]).
    pub reaction: BTreeMap<usize, HeatFlow>,
}

/// Why a solve failed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// A fixed node index is not a mesh node.
    NodeOutOfRange {
        /// The offending index.
        node: usize,
        /// How many nodes the mesh has.
        nodes: usize,
    },
    /// A per-node input (heat source, temperature, body force) does not have one value per mesh node, or
    /// a per-tet input (conductivity, elastic material) does not have one value per tet (then `nodes` is
    /// the tet count).
    SourceLength {
        /// How many values were given.
        len: usize,
        /// How many nodes the mesh has.
        nodes: usize,
    },
    /// The free system is not symmetric positive definite: a connected part of the mesh is not held (no
    /// fixed temperature, or displacement components that leave a rigid-body motion free), a free node
    /// is in no tet, or a tet is degenerate.
    Singular {
        /// What the sparse Cholesky reported.
        detail: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NodeOutOfRange { node, nodes } => {
                write!(f, "fixed node {node} is not in the mesh ({nodes} nodes)")
            }
            Error::SourceLength { len, nodes } => {
                write!(
                    f,
                    "{len} values for a per-node input on a mesh of {nodes} nodes (or a per-tet \
                     input on a mesh of {nodes} tets)"
                )
            }
            Error::Singular { detail } => write!(
                f,
                "system is singular ({detail}); fix a temperature (conduction) or enough displacement \
                 components to remove every rigid-body motion (elasticity) on every connected part, \
                 and check no free node is outside every tet"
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
