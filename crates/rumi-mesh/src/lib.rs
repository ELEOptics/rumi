//! Volume meshes: `Point3` nodes in mm, Tet4 elements, boundary Tri3 grouped by face tag.
//!
//! Node order is VTK (`CONVENTIONS.md`, Meshes): every Tet4 is positively oriented.

use std::collections::BTreeMap;

use rumi_core::Point3;
use rumi_predicates::Orientation;

pub mod msh;

pub use msh::read_msh;

/// A Tet4 volume mesh with its tagged boundary triangles.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VolumeMesh {
    /// Node coordinates, in mm. Elements index into this.
    pub nodes: Vec<Point3>,
    /// Tet4 elements in VTK_TETRA order, each positively oriented.
    pub tets: Vec<[usize; 4]>,
    /// Boundary Tri3 elements by face tag (`gmsh:<surface id>` for a Gmsh mesh). Tags are opaque.
    pub boundary: BTreeMap<String, Vec<[usize; 3]>>,
}

/// Why a mesh could not be read.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// The file does not follow the format. `what` says where and what was expected.
    Parse {
        /// The section and the expectation that failed.
        what: String,
    },
    /// An element type the reader does not handle (Gmsh element type number).
    UnsupportedElement {
        /// Gmsh element type, e.g. 11 for a 10-node tet.
        element_type: u64,
    },
    /// A Tet4 whose signed volume is not positive: inverted (`Negative`) or flat (`Zero`).
    NonPositiveTet {
        /// The element's tag in the file.
        element_tag: u64,
        /// Its exact orientation.
        orientation: Orientation,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Parse { what } => write!(f, "malformed mesh: {what}"),
            Error::UnsupportedElement { element_type } => write!(
                f,
                "unsupported Gmsh element type {element_type}; mesh with first-order tets (type 4)"
            ),
            Error::NonPositiveTet {
                element_tag,
                orientation,
            } => write!(
                f,
                "tet {element_tag} is not positively oriented ({orientation:?}); \
                 check the node order is VTK_TETRA and the element is not degenerate"
            ),
        }
    }
}

impl std::error::Error for Error {}
