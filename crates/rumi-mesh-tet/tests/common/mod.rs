//! The Delaunay check for `rumi-mesh-tet`'s tests (plan #1220, O2). It stays a test helper until refinement
//! needs it in `rumi-validate` (E4-02 owns that promotion).
//!
//! oracle: closed-form for the unit tests: integer point sets whose circumspheres are worked by hand
//! (a bipyramid over a triangle, three tets around its axis, and five points on the sphere of radius 3).
//! The check's own oracle is the Delaunay lemma (Cheng, Dey and Shewchuk 2012, ch. 4): a tetrahedralization
//! whose every interior facet is locally Delaunay and whose hull is convex is the Delaunay one.

use std::collections::BTreeMap;

use rumi_core::Point3;
use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, insphere, orient3d};

/// Checks `mesh` against `points`: every point is a node, no point lies strictly outside a hull facet, and
/// every interior facet is locally Delaunay. `Err` names the first failure.
pub fn check_delaunay(points: &[Point3], mesh: &VolumeMesh) -> Result<(), String> {
    every_point_is_a_node(points, &mesh.nodes)?;
    no_point_outside_hull(points, mesh)?;
    locally_delaunay(&mesh.nodes, &mesh.tets)
}

/// Every input point is a node (same coordinates), as a lookup rather than a geometric decision.
fn every_point_is_a_node(points: &[Point3], nodes: &[Point3]) -> Result<(), String> {
    for (i, p) in points.iter().enumerate() {
        if !nodes.contains(p) {
            return Err(format!("input point {i} is not a node"));
        }
    }
    Ok(())
}

/// No input point is strictly outside a hull facet. The boundary triangles are outward (counter-clockwise
/// seen from outside), so a point outside has `orient3d(a, b, c, p)` `Positive`; `Zero` is allowed (a point on
/// the facet's plane, as a grid's points are on its hull).
fn no_point_outside_hull(points: &[Point3], mesh: &VolumeMesh) -> Result<(), String> {
    for (tag, tris) in &mesh.boundary {
        for t in tris {
            let [a, b, c] = t.map(|i| mesh.nodes[i]);
            for (i, &p) in points.iter().enumerate() {
                if orient3d(a, b, c, p) == Orientation::Positive {
                    return Err(format!(
                        "input point {i} is outside hull facet {t:?} of {tag}"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Each interior facet (shared by two tets) is locally Delaunay: the opposite vertex of the second tet is not
/// strictly inside the first tet's circumsphere. One `insphere` call per facet; `Zero` is allowed
/// (cospherical). Tets must be positively oriented, as `VolumeMesh` guarantees.
pub fn locally_delaunay(nodes: &[Point3], tets: &[[usize; 4]]) -> Result<(), String> {
    // Facet (sorted corners) -> the tets on it, each with its opposite vertex.
    let mut facets: BTreeMap<[usize; 3], Vec<(usize, usize)>> = BTreeMap::new();
    for (ti, t) in tets.iter().enumerate() {
        for opp in 0..4 {
            let mut f = [0; 3];
            let mut k = 0;
            for (j, &v) in t.iter().enumerate() {
                if j != opp {
                    f[k] = v;
                    k += 1;
                }
            }
            f.sort_unstable();
            facets.entry(f).or_default().push((ti, t[opp]));
        }
    }
    for (f, on) in &facets {
        if let [(t0, _), (_, d1)] = on[..] {
            let [a, b, c, d] = tets[t0].map(|i| nodes[i]);
            if insphere(a, b, c, d, nodes[d1]) == Orientation::Positive {
                return Err(format!(
                    "facet {f:?}: vertex {d1} is strictly inside the circumsphere of tet {t0}"
                ));
            }
        } else if on.len() > 2 {
            return Err(format!("facet {f:?} is on {} tets", on.len()));
        }
    }
    Ok(())
}

/// The all-nodes form, for small sets: no node is strictly inside any tet's circumsphere. Quadratic.
pub fn all_nodes_delaunay(nodes: &[Point3], tets: &[[usize; 4]]) -> Result<(), String> {
    for (ti, t) in tets.iter().enumerate() {
        let [a, b, c, d] = t.map(|i| nodes[i]);
        for (ni, &n) in nodes.iter().enumerate() {
            if insphere(a, b, c, d, n) == Orientation::Positive {
                return Err(format!(
                    "node {ni} is strictly inside the circumsphere of tet {ti}"
                ));
            }
        }
    }
    Ok(())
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

    /// `tets` with each one's last two corners swapped when it is negatively oriented.
    fn oriented(nodes: &[Point3], tets: &[[usize; 4]]) -> Vec<[usize; 4]> {
        tets.iter()
            .map(|&[a, b, c, d]| {
                if orient3d(nodes[a], nodes[b], nodes[c], nodes[d]) == Orientation::Negative {
                    [a, b, d, c]
                } else {
                    [a, b, c, d]
                }
            })
            .collect()
    }

    /// Triangle `a b c` (0, 1, 2) in z = 0 with the origin inside, `d` above and `e` below on the z axis.
    /// The circumsphere of `a b c d` has centre (-1/6, 0, -11/6) and contains `e`.
    fn bipyramid() -> Vec<Point3> {
        vec![
            p(2., 0., 0.),
            p(-1., 2., 0.),
            p(-1., -2., 0.),
            p(0., 0., 1.),
            p(0., 0., -1.),
        ]
    }

    #[test]
    fn a_non_locally_delaunay_pair_fails() {
        let nodes = bipyramid();
        let tets = oriented(&nodes, &[[0, 1, 2, 3], [0, 1, 2, 4]]);
        let err = locally_delaunay(&nodes, &tets).unwrap_err();
        assert!(err.contains("strictly inside"), "{err}");
        assert!(all_nodes_delaunay(&nodes, &tets).is_err());
    }

    #[test]
    fn the_flipped_triple_passes() {
        let nodes = bipyramid();
        let tets = oriented(&nodes, &[[3, 4, 0, 1], [3, 4, 1, 2], [3, 4, 2, 0]]);
        locally_delaunay(&nodes, &tets).unwrap();
        all_nodes_delaunay(&nodes, &tets).unwrap();
    }

    #[test]
    fn a_cospherical_pair_passes() {
        // All five on x^2 + y^2 + z^2 = 9; the facet (3,0,0) (0,3,0) (0,0,3) lies in x + y + z = 3, with
        // (1,2,2) on one side and (-3,0,0) on the other.
        let nodes = vec![
            p(3., 0., 0.),
            p(0., 3., 0.),
            p(0., 0., 3.),
            p(1., 2., 2.),
            p(-3., 0., 0.),
        ];
        let tets = oriented(&nodes, &[[0, 1, 2, 3], [0, 1, 2, 4]]);
        locally_delaunay(&nodes, &tets).unwrap();
        all_nodes_delaunay(&nodes, &tets).unwrap();
    }
}
