//! How many rigid-body motions the held components leave a mesh (ADR-0105): the modes that `solve_modes` may report at 0 Hz.
//!
//! Tets that share a face move together, so a mesh is a few rigid bodies, each with three translations and three rotations. A held
//! component takes a motion away from its body, and a node that two bodies share makes them move alike there (a hinge along an edge, a ball
//! joint at a corner). What is left is six for each body less the rank of those conditions.

use std::collections::BTreeMap;

use rumi_core::tolerance::MODAL_MOTION_RANK;
use rumi_mesh::{Axis, VolumeMesh};

use crate::tet4::Xyz;

/// The motions of a rigid body: three translations and three rotations.
const MOTIONS: usize = 6;

/// The parts of a disjoint-set forest, one entry for each member: the member that stands for its set.
struct Sets(Vec<usize>);

impl Sets {
    fn new(len: usize) -> Self {
        Self((0..len).collect())
    }

    fn find(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// An orthonormal basis of the space that `rows` span, by Gram–Schmidt that takes the largest remainder first. A row whose remainder is at
/// most [`MODAL_MOTION_RANK`] of the largest row adds nothing.
fn basis(mut rows: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    let square = |r: &Vec<f64>| r.iter().map(|v| v * v).sum::<f64>();
    let mut out: Vec<Vec<f64>> = Vec::new();
    let mut least = None;
    loop {
        let largest = rows
            .iter()
            .map(square)
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, size)) = largest.map(|(i, s)| (i, s.sqrt())) else {
            return out;
        };
        if size <= *least.get_or_insert(MODAL_MOTION_RANK.ratio().value() * size) {
            return out;
        }
        let unit: Vec<f64> = rows.swap_remove(i).iter().map(|v| v / size).collect();
        for row in &mut rows {
            let along: f64 = row.iter().zip(&unit).map(|(a, b)| a * b).sum();
            for (a, b) in row.iter_mut().zip(&unit) {
                *a -= along * b;
            }
        }
        out.push(unit);
    }
}

/// How many independent rigid-body motions `held` leaves the tets of `mesh`, `xyz` the node coordinates.
pub(crate) fn free_motions(mesh: &VolumeMesh, xyz: &[Xyz], held: &[(usize, Axis)]) -> usize {
    // The bodies: tets joined through their faces.
    let mut sets = Sets::new(mesh.tets.len());
    let mut across: BTreeMap<[usize; 3], usize> = BTreeMap::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        for skip in 0..4 {
            let mut face = [t[(skip + 1) % 4], t[(skip + 2) % 4], t[(skip + 3) % 4]];
            face.sort_unstable();
            match across.remove(&face) {
                Some(other) => sets.join(e, other),
                None => {
                    across.insert(face, e);
                }
            }
        }
    }
    drop(across);
    // The bodies at each node, and each body's box: its rotations are taken about the middle, over the size, so every condition is of order
    // one.
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); mesh.nodes.len()];
    let mut boxes: BTreeMap<usize, (Xyz, Xyz)> = BTreeMap::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        let body = sets.find(e);
        let mids = mesh.tet_mids.get(e).into_iter().flatten();
        for &node in t.iter().chain(mids) {
            if !at[node].contains(&body) {
                at[node].push(body);
            }
            let (low, high) = boxes.entry(body).or_insert((xyz[node], xyz[node]));
            for c in 0..3 {
                low[c] = low[c].min(xyz[node][c]);
                high[c] = high[c].max(xyz[node][c]);
            }
        }
    }
    // The motion of a point of `body` along axis `c`, as a row over the body's six motions: `(t + ω × r)_c`.
    let row = |body: usize, node: usize, c: usize| -> [f64; MOTIONS] {
        let (low, high) = boxes[&body];
        let size = (0..3).map(|a| high[a] - low[a]).fold(0.0, f64::max);
        let r: Xyz = std::array::from_fn(|a| (xyz[node][a] - 0.5 * (low[a] + high[a])) / size);
        let mut row = [0.0; MOTIONS];
        row[c] = 1.0;
        let (next, after) = ((c + 1) % 3, (c + 2) % 3);
        row[3 + next] = r[after];
        row[3 + after] = -r[next];
        row
    };

    // Six rows at most for each body that is held and each pair that shares nodes, so the last elimination is small.
    let mut on_body: BTreeMap<usize, Vec<Vec<f64>>> = BTreeMap::new();
    for &(node, axis) in held {
        for &body in &at[node] {
            let held = row(body, node, axis as usize).to_vec();
            on_body.entry(body).or_default().push(held);
        }
    }
    let mut on_pair: BTreeMap<(usize, usize), Vec<Vec<f64>>> = BTreeMap::new();
    for (node, bodies) in at.iter().enumerate() {
        let Some((&first, others)) = bodies.split_first() else {
            continue;
        };
        for &other in others {
            for c in 0..3 {
                let against = row(other, node, c).map(|v| -v);
                let both = [row(first, node, c), against].concat();
                on_pair.entry((first, other)).or_default().push(both);
            }
        }
    }
    // Bodies that share no node, one after another, are independent of each other.
    let mut linked: BTreeMap<usize, usize> = boxes.keys().map(|&b| (b, b)).collect();
    for &(a, b) in on_pair.keys() {
        let (a, b) = (linked[&a], linked[&b]);
        for group in linked.values_mut().filter(|g| **g == b) {
            *group = a;
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (&body, &group) in &linked {
        groups.entry(group).or_default().push(body);
    }
    groups
        .values()
        .map(|bodies| {
            let place = |body: usize| MOTIONS * bodies.partition_point(|&b| b < body);
            let width = MOTIONS * bodies.len();
            let mut rows = Vec::new();
            for &body in bodies {
                for held in on_body.get(&body).cloned().map(basis).unwrap_or_default() {
                    let mut wide = vec![0.0; width];
                    wide[place(body)..][..MOTIONS].copy_from_slice(&held);
                    rows.push(wide);
                }
            }
            for ((a, b), shared) in on_pair.iter().filter(|((a, _), _)| bodies.contains(a)) {
                for both in basis(shared.clone()) {
                    let mut wide = vec![0.0; width];
                    wide[place(*a)..][..MOTIONS].copy_from_slice(&both[..MOTIONS]);
                    wide[place(*b)..][..MOTIONS].copy_from_slice(&both[MOTIONS..]);
                    rows.push(wide);
                }
            }
            width - basis(rows).len()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elastic::nodes_m;
    use rumi_core::{Length, Point3};

    const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    /// Tets over the given corners, in mm; only which nodes they share and where these lie matters here.
    fn mesh(nodes: &[[f64; 3]], tets: &[[usize; 4]]) -> VolumeMesh {
        VolumeMesh {
            nodes: nodes
                .iter()
                .map(|p| Point3 {
                    x: Length::new(p[0]),
                    y: Length::new(p[1]),
                    z: Length::new(p[2]),
                })
                .collect(),
            tets: tets.to_vec(),
            ..Default::default()
        }
    }

    fn left(mesh: &VolumeMesh, held: &[(usize, Axis)]) -> usize {
        free_motions(mesh, &nodes_m(mesh), held)
    }

    /// The corner tet of a box of 1 × 2 × 3 mm: the origin and a node along each axis.
    fn corner() -> VolumeMesh {
        let nodes = [[0., 0., 0.], [1., 0., 0.], [0., 2., 0.], [0., 0., 3.]];
        mesh(&nodes, &[[0, 1, 2, 3]])
    }

    /// Given one tet; when it is held at no, one, two and three nodes, or by six components that stop every motion, or six that do not;
    /// then the motions left are those of a rigid body so held.
    /// oracle: closed-form a free body has 6, about a point 3, about a line 1, and none with three points fixed; the 3-2-1 support stops
    /// all six, and any number of components along one axis leave the other two translations and the turn about that axis
    #[test]
    fn a_body_keeps_the_motions_its_supports_leave() {
        let body = corner();
        let at = |nodes: &[usize]| -> Vec<(usize, Axis)> {
            nodes.iter().flat_map(|&n| ALL.map(|a| (n, a))).collect()
        };
        assert_eq!(left(&body, &[]), 6);
        assert_eq!(left(&body, &at(&[0])), 3);
        assert_eq!(left(&body, &at(&[0, 1])), 1);
        assert_eq!(left(&body, &at(&[0, 1, 2])), 0);
        let (x, y, z) = (Axis::X, Axis::Y, Axis::Z);
        let three_two_one = [(0, z), (1, z), (2, z), (0, y), (1, y), (0, x)];
        assert_eq!(left(&body, &three_two_one), 0);
        let one_way = [(0, z), (1, z), (2, z), (3, z)];
        assert_eq!(left(&body, &one_way), 3);
    }

    /// Given two tets that share a face, an edge, a corner or nothing; when nothing holds them, and when the first is fixed; then the second
    /// moves with the first, turns about the edge, turns about the corner or moves freely.
    /// oracle: closed-form a hinge leaves 1 motion between two bodies, a ball joint 3 and no joint 6
    #[test]
    fn bodies_that_share_an_edge_or_a_corner_turn_about_it() {
        let nodes = [
            [0., 0., 0.],
            [1., 0., 0.],
            [0., 2., 0.],
            [0., 0., 3.],
            [2., 2., 2.],
            [-1., -1., 1.],
            [-2., 1., -1.],
            [5., 5., 5.],
        ];
        for (second, between) in [
            ([1, 2, 3, 4], 0),
            ([0, 3, 5, 6], 1),
            ([0, 4, 5, 6], 3),
            ([4, 5, 6, 7], 6),
        ] {
            let two = mesh(&nodes, &[[0, 1, 2, 3], second]);
            assert_eq!(left(&two, &[]), 6 + between, "{second:?}, free");
            let mut fixed: Vec<(usize, Axis)> = Vec::new();
            for n in [0, 1, 2] {
                // The nodes the second body shares are held for it as well.
                fixed.extend(ALL.map(|a| (n, a)));
            }
            let held = left(&two, &fixed);
            assert_eq!(held, between, "{second:?}, the first fixed");
        }
    }

    /// Given a tet 4 m long and 10 mm wide; when only two nodes 10 mm apart at one end, and then a third off their line, are fixed; then the
    /// first support leaves the turn about the line and the second none, however long the arm is.
    /// oracle: closed-form as above; the arm is 400 times the support's width, far from `MODAL_MOTION_RANK`
    #[test]
    fn a_narrow_support_of_a_long_part_still_counts() {
        let nodes = [[0., 0., 0.], [10., 0., 0.], [0., 10., 0.], [0., 0., 4000.]];
        let long = mesh(&nodes, &[[0, 1, 2, 3]]);
        let mut held: Vec<(usize, Axis)> =
            [0, 1].iter().flat_map(|&n| ALL.map(|a| (n, a))).collect();
        assert_eq!(left(&long, &held), 1);
        held.push((2, Axis::Z));
        assert_eq!(left(&long, &held), 0);
    }
}
