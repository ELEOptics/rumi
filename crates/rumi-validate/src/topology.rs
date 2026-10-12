//! The topology checks on a conforming `VolumeMesh`: manifoldness and Euler.

use std::collections::{BTreeMap, BTreeSet};

use rumi_mesh::VolumeMesh;

use crate::mesh::FaceMap;
use crate::{Check, Report, Site, Violation};

/// Union-find with path halving.
struct Dsu(Vec<usize>);

impl Dsu {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a] = b;
    }
}

/// The six edges of a tet, as positions into the tet's node array.
const TET_EDGES: [[usize; 2]; 6] = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];

/// The tets around each vertex, and around each edge, are connected through shared faces that contain it.
/// A tet's corner (or edge) is one slot; two tets sharing a face join the slots of that face's nodes (and
/// edges); a vertex or edge whose slots fall into more than one set is a pinch. Needs a conforming mesh.
pub(crate) fn manifoldness(mesh: &VolumeMesh, faces: &FaceMap, report: &mut Report) {
    report.ran.push(Check::Manifoldness);
    let corner =
        |t: usize, node: usize| 4 * t + mesh.tets[t].iter().position(|&n| n == node).unwrap_or(0);
    let edge_slot = |t: usize, a: usize, b: usize| {
        let tet = mesh.tets[t];
        let k = TET_EDGES
            .iter()
            .position(|&[i, j]| (tet[i] == a && tet[j] == b) || (tet[i] == b && tet[j] == a))
            .unwrap_or(0);
        6 * t + k
    };
    let mut vertices = Dsu::new(4 * mesh.tets.len());
    let mut edges = Dsu::new(6 * mesh.tets.len());
    for (key, owners) in faces {
        let &[t1, t2] = owners.as_slice() else {
            continue;
        };
        for &n in key {
            vertices.union(corner(t1, n), corner(t2, n));
        }
        for [a, b] in [[key[0], key[1]], [key[0], key[2]], [key[1], key[2]]] {
            edges.union(edge_slot(t1, a, b), edge_slot(t2, a, b));
        }
    }
    let mut at_vertex: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut at_edge: BTreeMap<[usize; 2], BTreeSet<usize>> = BTreeMap::new();
    for (t, &tet) in mesh.tets.iter().enumerate() {
        for (k, &n) in tet.iter().enumerate() {
            at_vertex
                .entry(n)
                .or_default()
                .insert(vertices.find(4 * t + k));
        }
        for (k, &[i, j]) in TET_EDGES.iter().enumerate() {
            let key = [tet[i].min(tet[j]), tet[i].max(tet[j])];
            at_edge
                .entry(key)
                .or_default()
                .insert(edges.find(6 * t + k));
        }
    }
    for (n, sets) in at_vertex {
        if sets.len() > 1 {
            report.violations.push(Violation {
                check: Check::Manifoldness,
                site: Site::Node(n),
                why: format!("has {} separate groups of tets around it", sets.len()),
            });
        }
    }
    for ([a, b], sets) in at_edge {
        if sets.len() > 1 {
            report.violations.push(Violation {
                check: Check::Manifoldness,
                site: Site::Edge(a, b),
                why: format!("has {} separate groups of tets around it", sets.len()),
            });
        }
    }
}

/// 2·(V − E + F − T) of the tets equals V − E + F of the skin (the faces in exactly one tet), in integers.
/// V, E, F count the nodes, edges and faces the tets use.
pub(crate) fn euler(mesh: &VolumeMesh, faces: &FaceMap, report: &mut Report) {
    report.ran.push(Check::Euler);
    let nodes: BTreeSet<usize> = mesh.tets.iter().flatten().copied().collect();
    let mut edges = BTreeSet::new();
    for tet in &mesh.tets {
        for &[i, j] in &TET_EDGES {
            edges.insert([tet[i].min(tet[j]), tet[i].max(tet[j])]);
        }
    }
    let skin: Vec<&[usize; 3]> = faces
        .iter()
        .filter(|(_, owners)| owners.len() == 1)
        .map(|(key, _)| key)
        .collect();
    let skin_nodes: BTreeSet<usize> = skin.iter().flat_map(|k| k.iter().copied()).collect();
    let skin_edges: BTreeSet<[usize; 2]> = skin
        .iter()
        .flat_map(|k| [[k[0], k[1]], [k[0], k[2]], [k[1], k[2]]])
        .collect();
    let chi = |v: usize, e: usize, f: usize, t: usize| v as i64 - e as i64 + f as i64 - t as i64;
    let volume = chi(nodes.len(), edges.len(), faces.len(), mesh.tets.len());
    let surface = chi(skin_nodes.len(), skin_edges.len(), skin.len(), 0);
    if 2 * volume != surface {
        report.violations.push(Violation {
            check: Check::Euler,
            site: Site::Mesh,
            why: format!(
                "has 2*chi of the tets {} but chi of the skin {surface}",
                2 * volume
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use rumi_core::{Length, Point3};
    use rumi_mesh::VolumeMesh;

    use crate::{Check, Site, Validate};

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// Two tets on the face 0 1 2: the corner tet above it (apex 3) and its mirror below (apex 4). V = 5,
    /// E = 9, F = 7, T = 2, so V - E + F - T = 1 and the skin (6 triangles, 5 nodes, 9 edges) has chi 2.
    fn two_tets() -> VolumeMesh {
        VolumeMesh {
            nodes: vec![
                p(0., 0., 0.),
                p(1., 0., 0.),
                p(0., 1., 0.),
                p(0., 0., 1.),
                p(0., 0., -1.),
            ],
            tets: vec![[0, 1, 2, 3], [0, 2, 1, 4]],
            regions: vec!["r".to_string(); 2],
            boundary: BTreeMap::from([(
                "gmsh:1".to_string(),
                vec![
                    [0, 1, 3],
                    [0, 3, 2],
                    [1, 2, 3],
                    [0, 2, 4],
                    [0, 4, 1],
                    [1, 4, 2],
                ],
            )]),
            ..Default::default()
        }
    }

    #[test]
    fn two_tets_sharing_a_face_are_manifold_with_euler_1() {
        // oracle: property Euler-Poincare for a 3-ball: V - E + F - T = 1 (hand count above), and the skin
        // is a sphere, chi = 2.
        let report = two_tets().validate();
        assert_eq!(
            report.ran(),
            [
                Check::Index,
                Check::Orientation,
                Check::Conformity,
                Check::Watertightness,
                Check::Manifoldness,
                Check::Euler
            ]
        );
        assert!(report.is_pass(), "{report}");
    }

    #[test]
    fn tets_pinched_at_a_vertex_fail_manifoldness_and_euler() {
        // oracle: property a vertex whose tets form two groups is not a manifold point; two corner tets
        // sharing only node 0 have 2*chi of the tets 2 and chi of the skin 3 (V = 7, E = 12, F = 8).
        let mut mesh = two_tets();
        mesh.nodes = vec![
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
            p(-1., 0., 0.),
            p(0., -1., 0.),
            p(0., 0., -1.),
        ];
        mesh.tets = vec![[0, 1, 2, 3], [0, 5, 4, 6]];
        mesh.boundary = BTreeMap::from([(
            "gmsh:1".to_string(),
            vec![
                [0, 2, 1],
                [0, 1, 3],
                [0, 3, 2],
                [1, 2, 3],
                [0, 4, 5],
                [0, 6, 4],
                [0, 5, 6],
                [4, 6, 5],
            ],
        )]);
        let report = mesh.validate();
        let at: Vec<_> = report
            .violations()
            .iter()
            .filter(|v| matches!(v.check, Check::Manifoldness | Check::Euler))
            .map(|v| (v.check, v.site.clone()))
            .collect();
        assert_eq!(
            at,
            [
                (Check::Manifoldness, Site::Node(0)),
                (Check::Euler, Site::Mesh)
            ],
            "{report}"
        );
    }
}
