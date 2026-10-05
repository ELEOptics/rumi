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
pub use elastic::solve_elastic;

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
    /// A per-node input (heat source, body force) does not have one value per mesh node, or the per-tet
    /// conductivity does not have one value per tet (then `nodes` is the tet count).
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
                    "{len} per-node source values for a mesh of {nodes} nodes"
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
