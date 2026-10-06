//! Volume meshes: `Point3` nodes in mm, Tet4 elements, boundary Tri3 grouped by face tag.
//!
//! Node order is VTK (`CONVENTIONS.md`, Meshes): every Tet4 is positively oriented.

use std::collections::BTreeMap;

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Length, Point3};
use rumi_predicates::Orientation;

pub mod export;
pub mod msh;
pub mod vtk;

pub use export::{FaceField, FieldExport, write_export};
pub use msh::read_msh;
pub use vtk::write_vtk;

/// A Tet4 volume mesh with its tagged boundary triangles.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VolumeMesh {
    /// Node coordinates, in mm. Elements index into this.
    pub nodes: Vec<Point3>,
    /// Tet4 elements in VTK_TETRA order, each positively oriented.
    pub tets: Vec<[usize; 4]>,
    /// The region of each tet, parallel to `tets` (`gmsh:<volume entity tag>` for a Gmsh mesh). Opaque.
    pub regions: Vec<String>,
    /// Boundary Tri3 elements by face tag (`gmsh:<surface id>` for a Gmsh mesh). Tags are opaque.
    /// Interior surfaces (shared by two regions) are not boundary and are not here.
    pub boundary: BTreeMap<String, Vec<[usize; 3]>>,
}

/// A coordinate axis of the part's right-handed frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// The x axis.
    X,
    /// The y axis.
    Y,
    /// The z axis.
    Z,
}

/// The plane `axis = at`. Selects every boundary face lying in it (within `rumi_core::tolerance::COINCIDENT`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacePlane {
    /// The axis normal to the plane.
    pub axis: Axis,
    /// The plane's coordinate along `axis`.
    pub at: Length,
}

impl FacePlane {
    /// True when `p` lies in the plane, within `rumi_core::tolerance::COINCIDENT`.
    pub fn contains(&self, p: &Point3) -> bool {
        let c = match self.axis {
            Axis::X => p.x,
            Axis::Y => p.y,
            Axis::Z => p.z,
        };
        (c.value() - self.at.value()).abs() <= COINCIDENT.length().value()
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_plane_contains_on_and_off() {
        let plane = FacePlane {
            axis: Axis::Z,
            at: Length::new(10.0),
        };
        let tol = COINCIDENT.length().value();
        let p = |z: f64| Point3 {
            x: Length::new(1.0),
            y: Length::new(2.0),
            z: Length::new(z),
        };
        assert!(plane.contains(&p(10.0)));
        assert!(plane.contains(&p(10.0 + 0.5 * tol)));
        assert!(!plane.contains(&p(10.0 + 2.0 * tol)));
        assert!(!plane.contains(&p(9.0)));
    }
}
