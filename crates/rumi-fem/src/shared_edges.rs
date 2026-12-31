//! Where a Tet10 shares an edge with a hex, wedge or pyramid (ADR-0106). The linear cell's edge stays straight
//! and the Tet10's bends at its mid-edge node, so without a row that node can leave the line between the edge's
//! ends and open a gap.

use std::collections::{BTreeMap, BTreeSet};

use rumi_mesh::VolumeMesh;

use crate::Constraint;

/// A Tet10's edges, by corner, in the order of its mid-edge nodes (`VolumeMesh::tet_mids`).
const TET: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];
/// The edges of a hex, wedge and pyramid in their VTK corner order (`CONVENTIONS.md`).
const HEX: [[usize; 2]; 12] = [
    [0, 1],
    [1, 2],
    [2, 3],
    [3, 0],
    [4, 5],
    [5, 6],
    [6, 7],
    [7, 4],
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];
const WEDGE: [[usize; 2]; 9] = [
    [0, 1],
    [1, 2],
    [2, 0],
    [3, 4],
    [4, 5],
    [5, 3],
    [0, 3],
    [1, 4],
    [2, 5],
];
const PYRAMID: [[usize; 2]; 8] = [
    [0, 1],
    [1, 2],
    [2, 3],
    [3, 0],
    [0, 4],
    [1, 4],
    [2, 4],
    [3, 4],
];

fn key(a: usize, b: usize) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

/// The rows (ADR-0079) that hold each Tet10 mid-edge node on an edge of a hex, wedge or pyramid at the mean of
/// that edge's ends, in all three displacement components, so the two cells move together along the whole edge.
/// Edges are shared by node index: a part tied to the tets with its own nodes has none. Empty on a Tet4 mesh
/// and on a mesh of tets alone. Ordered by mid-edge node, then component.
///
/// [`crate::solve_elastic_constrained`] takes them, and every elastic solve refuses a mesh that needs one it
/// was not given. A mid-edge node these rows name as slave cannot also be fixed, and it is assumed to sit at
/// the middle of its edge.
pub fn shared_edge_rows(mesh: &VolumeMesh) -> Vec<Constraint> {
    let mut linear = BTreeSet::new();
    for h in &mesh.hexes {
        linear.extend(HEX.iter().map(|&[a, b]| key(h[a], h[b])));
    }
    for w in &mesh.wedges {
        linear.extend(WEDGE.iter().map(|&[a, b]| key(w[a], w[b])));
    }
    for p in &mesh.pyramids {
        linear.extend(PYRAMID.iter().map(|&[a, b]| key(p[a], p[b])));
    }
    let mut shared = BTreeMap::new();
    for (t, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        for (&[a, b], &mid) in TET.iter().zip(mids) {
            let ends = key(t[a], t[b]);
            if linear.contains(&ends) {
                shared.insert(mid, ends);
            }
        }
    }
    shared
        .into_iter()
        .flat_map(|(mid, [a, b])| {
            (0..3).map(move |c| Constraint {
                slave: (mid, c),
                terms: vec![((a, c), 0.5), ((b, c), 0.5)],
                gap: None,
                b: 0.0,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(mid: usize, a: usize, b: usize, c: usize) -> Constraint {
        Constraint {
            slave: (mid, c),
            terms: vec![((a, c), 0.5), ((b, c), 0.5)],
            gap: None,
            b: 0.0,
        }
    }

    /// Oracle (closed-form, read off the node lists): a Tet10 on corners 0 to 3 (mid-edge nodes 20 to 25) shares
    /// edge 0-1 with a hex and edge 2-3 with a wedge; its other four edges are no linear cell's.
    #[test]
    fn a_row_per_component_on_each_edge_of_a_hex_or_wedge() {
        let mut mesh = VolumeMesh {
            tets: vec![[0, 1, 2, 3]],
            tet_mids: vec![[20, 21, 22, 23, 24, 25]],
            hexes: vec![[1, 0, 4, 5, 6, 7, 8, 9]],
            wedges: vec![[10, 11, 12, 3, 2, 13]],
            ..Default::default()
        };
        let want: Vec<_> = [(20, 0, 1), (25, 2, 3)]
            .into_iter()
            .flat_map(|(m, a, b)| (0..3).map(move |c| row(m, a, b, c)))
            .collect();
        assert_eq!(shared_edge_rows(&mesh), want);
        mesh.tet_mids.clear();
        assert_eq!(
            shared_edge_rows(&mesh),
            vec![],
            "a Tet4 has no mid-edge node"
        );
    }
}
