//! Point location for the Delaunay core (E4-06, plan #1220): a remembering stochastic walk.
//!
//! The walk starts at a tet (the last one inserted) and, at each finite tet, steps across a facet that
//! has the query point strictly on its far side, trying the three or four facets in a pseudo-random
//! rotation. Every step is an `orient3d` call. It ends in a finite tet that has the point inside or on
//! its boundary, or in the ghost tet across a hull facet that has the point strictly outside it.
//! A `Zero` `orient3d` (the point on a facet's plane) is not a step: the walk stays, and a point on a facet or
//! edge of the tet it ends in lies strictly inside that tet's circumsphere, so `insphere_sos` (ordered by input
//! index) agrees that the tet conflicts and no further tie-break is needed here.

use rumi_core::Point3;
use rumi_predicates::{Orientation, orient3d};

use crate::triangulation::{Tet, TetId};

/// The tet found for `p`: a finite tet with `p` inside or on its boundary, or a ghost tet whose facet has
/// `p` strictly outside the hull. Starts from `start`; a ghost start steps to its finite neighbour first.
///
/// `tets` must be a closed triangulation (every `adj` valid) over `points`.
pub(crate) fn locate(points: &[Point3], tets: &[Tet], start: TetId, p: Point3) -> TetId {
    let mut cur = start;
    if tets[cur as usize].is_ghost() {
        cur = tets[cur as usize].adj[3];
    }
    // A fixed-seed xorshift picks the facet to try first, which breaks the walk's cycles.
    let mut rng: u32 = 0x9E37_79B9;
    'walk: loop {
        let tet = &tets[cur as usize];
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let first = (rng & 3) as usize;
        for k in 0..4 {
            let i = (first + k) % 4;
            let mut v = tet.v.map(|j| points[j as usize]);
            v[i] = p;
            if orient3d(v[0], v[1], v[2], v[3]) == Orientation::Negative {
                let next = tet.adj[i];
                let n = &tets[next as usize];
                if n.is_ghost() {
                    return next;
                }
                cur = next;
                continue 'walk;
            }
        }
        return cur;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::triangulation::Triangulation;
    use rumi_core::Length;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A tet with one interior point: a star of four live tets (and the four ghosts).
    fn star() -> Triangulation {
        let mut t = Triangulation::from_first_tet(&[
            p(0., 0., 0.),
            p(8., 0., 0.),
            p(0., 8., 0.),
            p(0., 0., 8.),
        ])
        .unwrap();
        t.insert(p(1., 1., 1.));
        t
    }

    #[test]
    fn each_query_is_located_in_the_tet_that_contains_it() {
        let t = star();
        let apex = 4;
        for (id, tet) in t.tets.iter().enumerate().filter(|(_, x)| !x.is_ghost()) {
            // The centroid of this tet lies in it and in no other.
            let vs = tet.v.map(|i| t.points[i as usize]);
            let q = p(
                vs.iter().map(|v| v.x.value()).sum::<f64>() / 4.,
                vs.iter().map(|v| v.y.value()).sum::<f64>() / 4.,
                vs.iter().map(|v| v.z.value()).sum::<f64>() / 4.,
            );
            assert!(tet.v.contains(&apex));
            for start in 0..t.tets.len() as TetId {
                assert_eq!(locate(&t.points, &t.tets, start, q), id as TetId);
            }
        }
    }

    #[test]
    fn a_point_outside_the_hull_is_located_in_a_ghost_tet_facing_it() {
        let t = star();
        let q = p(-3., 1., 1.);
        for start in 0..t.tets.len() as TetId {
            let g = locate(&t.points, &t.tets, start, q);
            let ghost = &t.tets[g as usize];
            assert!(ghost.is_ghost());
            let [a, b, c] = [0, 1, 2].map(|k| t.points[ghost.v[k] as usize]);
            assert_eq!(orient3d(a, b, c, q), Orientation::Positive);
        }
    }
}
