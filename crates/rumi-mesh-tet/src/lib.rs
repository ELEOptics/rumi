//! The Delaunay tetrahedralization of a finite point set (E4-06, plan #1220).

#[allow(dead_code)] // the store's counts and closure check are used by its tests only
mod triangulation;

mod locate;

use rumi_core::Point3;
use rumi_mesh::VolumeMesh;

use triangulation::Triangulation;

/// The face tag of the hull, the one boundary of the mesh.
const HULL_TAG: &str = "hull";
/// The region of every tet.
const REGION: &str = "delaunay";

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
/// Every tet is a positively oriented Tet4 in one region; the hull facets are the boundary under one tag.
/// Only sets in general position are handled: fewer than four points is `TooFewPoints` and a coplanar
/// first four is `Coplanar`; the other refusals and degenerate sets are M3's.
pub fn tetrahedralize(points: &[Point3]) -> Result<VolumeMesh, TetError> {
    if points.len() < 4 {
        return Err(TetError::TooFewPoints);
    }
    let mut tri = Triangulation::from_first_tet(&points[..4]).ok_or(TetError::Coplanar)?;
    for &p in &points[4..] {
        tri.insert(p);
    }
    let mut tets = Vec::new();
    let mut hull = Vec::new();
    for t in &tri.tets {
        let v = t.v.map(|i| i as usize);
        if t.is_ghost() {
            // [a, b, c, INFINITE], (a, b, c) wound outward.
            hull.push([v[0], v[1], v[2]]);
        } else {
            tets.push(v);
        }
    }
    let mesh = VolumeMesh {
        nodes: tri.points,
        regions: vec![REGION.to_string(); tets.len()],
        tets,
        boundary: [(HULL_TAG.to_string(), hull)].into(),
        ..Default::default()
    };
    #[cfg(debug_assertions)]
    {
        use rumi_validate::Validate;
        let report = mesh.validate();
        assert!(report.is_pass(), "tet mesh check: {report}");
    }
    Ok(mesh)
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
    fn tags_are_the_specs_hull_and_delaunay() {
        let pts = [
            p(0., 0., 0.),
            p(1., 0.1, 0.2),
            p(0.1, 1., 0.3),
            p(0.2, 0.3, 1.),
            p(0.3, 0.35, 0.3),
        ];
        let mesh = tetrahedralize(&pts).unwrap();
        assert!(mesh.regions.iter().all(|r| r == "delaunay"));
        let tags: Vec<&String> = mesh.boundary.keys().collect();
        assert_eq!(tags, vec!["hull"]);
    }

    #[test]
    fn fewer_than_four_points_are_refused() {
        let pts = [p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.)];
        assert_eq!(tetrahedralize(&pts).unwrap_err(), TetError::TooFewPoints);
    }
}
