//! Boundary recovery: a conforming tetrahedral mesh of one solid's surface (spec E4-07, plan #1310).
//!
//! The entry point and its types; the skeleton returns `NotImplemented` until the algorithm lands.

use rumi_core::Point3;
use rumi_mesh::{SurfaceMesh, VolumeMesh};

use crate::TetError;

/// A Steiner point added to make the surface conform.
#[derive(Debug, Clone, PartialEq)]
pub struct Steiner {
    /// Where the point is.
    pub at: Point3,
    /// The face tag of the edge it splits.
    pub tag: String,
}

/// The conforming mesh of a solid and the Steiner points it needed.
#[derive(Debug, Clone)]
pub struct Recovered {
    /// Nodes: the surface's, then the Steiner points in insertion order.
    pub mesh: VolumeMesh,
    /// Every Steiner point in insertion order.
    pub steiner: Vec<Steiner>,
}

/// The conforming tetrahedral mesh of the solid bounded by `surface`, with no Steiner point on a face
/// whose tag is in `protected`. Tags are opaque strings.
///
/// Not implemented yet: always `TetError::NotImplemented`.
pub fn recover(surface: &SurfaceMesh, protected: &[&str]) -> Result<Recovered, TetError> {
    let _ = (surface, protected);
    Err(TetError::NotImplemented)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::Length;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    #[test]
    fn a_boxs_surface_is_not_implemented() {
        let mut nodes = Vec::new();
        for x in [0., 1.] {
            for y in [0., 1.] {
                for z in [0., 1.] {
                    nodes.push(p(x, y, z));
                }
            }
        }
        // Node index = 4x + 2y + z. Two outward triangles per face.
        let faces = [
            ("-x", [[0, 1, 3], [0, 3, 2]]),
            ("+x", [[4, 6, 7], [4, 7, 5]]),
            ("-y", [[0, 4, 5], [0, 5, 1]]),
            ("+y", [[2, 3, 7], [2, 7, 6]]),
            ("-z", [[0, 2, 6], [0, 6, 4]]),
            ("+z", [[1, 5, 7], [1, 7, 3]]),
        ];
        let boundary = faces
            .iter()
            .map(|(t, tris)| (t.to_string(), tris.to_vec()))
            .collect();
        let surface = SurfaceMesh {
            nodes,
            boundary,
            shells: vec![faces.iter().map(|(t, _)| t.to_string()).collect()],
            genus: vec![0],
        };
        assert_eq!(surface.nodes.len(), 8);
        assert_eq!(surface.boundary.values().map(Vec::len).sum::<usize>(), 12);
        assert_eq!(
            recover(&surface, &[]).unwrap_err(),
            TetError::NotImplemented
        );
    }
}
