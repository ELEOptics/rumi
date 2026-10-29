//! The Delaunay tetrahedralization of a finite point set (E4-06, plan #1220).

#[allow(dead_code)] // no caller until #1230
mod triangulation;

#[allow(dead_code)] // no caller until #1235
mod locate;

use rumi_core::Point3;
use rumi_mesh::VolumeMesh;

/// Why a point set was not tetrahedralized.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TetError {
    /// Fewer than four points: no tetrahedron exists.
    #[error("too few points: a tetrahedralization needs at least four")]
    TooFewPoints,
    /// Two points within `COINCIDENT`, by their indices in the input.
    #[error("points {a} and {b} coincide")]
    Coincident {
        /// Index of the first point.
        a: usize,
        /// Index of the second point.
        b: usize,
    },
    /// Every point lies in one plane: the set has no volume.
    #[error("all points are coplanar")]
    Coplanar,
    /// The path exists in the API but has no implementation yet.
    #[error("not implemented: rumi_mesh_tet::tetrahedralize")]
    NotImplemented,
}

/// The Delaunay tetrahedralization of `points` as a `VolumeMesh`.
///
/// Not implemented yet: always `TetError::NotImplemented`.
pub fn tetrahedralize(points: &[Point3]) -> Result<VolumeMesh, TetError> {
    let _ = points;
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
    fn four_points_are_not_implemented() {
        let pts = [p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)];
        assert_eq!(tetrahedralize(&pts).unwrap_err(), TetError::NotImplemented);
    }
}
