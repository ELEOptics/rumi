//! The repair of a folded Tet10 mesh (ADR-0100). Gmsh puts the mid-edge nodes of a curved face onto the face, which can fold an
//! element beside a small feature (ADR-0099). Here the curved edges of such an element lose half their bend, again and again,
//! until it is clear of folded.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rumi_core::tolerance::{COINCIDENT, TET10_REPAIRED};
use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_validate::{SolveFor, folded};

type V3 = [f64; 3];

/// An edge of the mesh: its two corner nodes, ascending.
type Edge = [usize; 2];

/// The corner pair of each mid-edge node of a tet and of a boundary triangle (`CONVENTIONS.md`, Meshes; ADR-0024).
const TET_EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];
const TRI_EDGES: [[usize; 2]; 3] = [[0, 1], [1, 2], [2, 0]];

/// How many faces the text names before `and <k> more`.
const NAMED_FACES: usize = 10;

/// Straightens the curved edges of `mesh` where an element is folded or close to it, and gives the text that says so. `None`,
/// with the mesh as it was, when no element is folded for any solve, or when no folded one has a curved edge.
///
/// An element is clear when its `det J` is nowhere less than [`TET10_REPAIRED`] of its straight element's. While one is not,
/// the mid-edge node of each of its curved edges moves half the way to the edge's midpoint. A straight element is clear, so
/// this ends. Corners never move, and the same mesh always gives the same result.
pub(crate) fn straighten(mesh: &mut VolumeMesh) -> Option<String> {
    let found = match (
        folded(mesh, SolveFor::Frequency),
        folded(mesh, SolveFor::NodalStress),
    ) {
        (Some(a), Some(b)) => a.union(b),
        (a, b) => a.or(b)?,
    };
    let mut shared = shared_nodes(mesh);
    // Each node that has moved, with where Gmsh put it.
    let mut from: BTreeMap<usize, Point3> = BTreeMap::new();
    let mut tets: Vec<usize> = (0..mesh.tets.len()).collect();
    loop {
        tets.retain(|&t| !is_clear(mesh, t));
        // Each edge once, though several tets have it.
        let curved: BTreeMap<Edge, usize> = (tets.iter())
            .flat_map(|&t| edges(mesh, t))
            .filter(|&(edge, mid)| is_curved(mesh, edge, mid))
            .collect();
        if curved.is_empty() {
            break;
        }
        let mut moved = BTreeSet::new();
        for (edge, mid) in curved {
            let mid = own_mid(mesh, &mut shared, edge, mid);
            from.entry(mid).or_insert(mesh.nodes[mid]);
            let (at, straight) = (xyz(&mesh.nodes[mid]), midpoint(mesh, edge));
            let [x, y, z] =
                [0, 1, 2].map(|c| Length::new(straight[c] + (at[c] - straight[c]) / 2.0));
            mesh.nodes[mid] = Point3 { x, y, z };
            moved.insert(mid);
        }
        tets = (0..mesh.tets.len())
            .filter(|&t| mesh.tet_mids[t].iter().any(|mid| moved.contains(mid)))
            .collect();
    }
    (!from.is_empty()).then(|| told(mesh, found.tets().len(), &from))
}

/// The text: `count` elements of `mesh` were folded, and each node of `from` has moved from there.
fn told(mesh: &VolumeMesh, count: usize, from: &BTreeMap<usize, Point3>) -> String {
    let moves: BTreeMap<usize, f64> = (from.iter())
        .map(|(&n, p)| (n, distance(xyz(p), xyz(&mesh.nodes[n]))))
        .collect();
    let (farthest, largest) = (moves.iter())
        .max_by(|a, b| a.1.total_cmp(b.1))
        .expect("a node has moved");
    let [x, y, z] = xyz(&from[farthest]);
    format!(
        "{count} of {} quadratic tets came out of Gmsh folded (a curved edge turns part of the element inside out). rumi \
         repaired that by making curved edges there straighter, which moved {} by up to {} mm (at ({x:.3}, {y:.3}, {z:.3}) \
         mm), off {}. Where such a face has to be exact, use the in-house mesher or a smaller size",
        mesh.tets.len(),
        match moves.len() {
            1 => "1 node".to_string(),
            n => format!("{n} nodes"),
        },
        two_digits(*largest),
        faces_of(mesh, &moves),
    )
}

/// The faces of `mesh` with a node of `moves`, as the text lists them: those with a name of their own before Gmsh's, then
/// by their largest move.
fn faces_of(mesh: &VolumeMesh, moves: &BTreeMap<usize, f64>) -> String {
    let mut faces: Vec<(bool, f64, &String)> = (mesh.boundary_mids.iter())
        .filter_map(|(tag, mids)| {
            let here = mids.iter().flatten().filter_map(|n| moves.get(n).copied());
            Some((tag.starts_with("gmsh:"), here.reduce(f64::max)?, tag))
        })
        .collect();
    faces.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut names: Vec<String> = (faces.iter().take(NAMED_FACES))
        .map(|(_, _, tag)| format!("{tag:?}"))
        .collect();
    if faces.len() > NAMED_FACES {
        names.push(format!("{} more", faces.len() - NAMED_FACES));
    }
    // A face that two bonded parts share has no tag. The elements around a node on it are of two regions, which those around
    // an edge inside a part are not: `removeDuplicateNodes` can leave such an edge a hair's bend.
    let tagged: BTreeSet<&usize> = mesh.boundary_mids.values().flatten().flatten().collect();
    let mut region_at: BTreeMap<usize, &String> = BTreeMap::new();
    let between = (mesh.tet_mids.iter().zip(&mesh.regions)).any(|(mids, region)| {
        (mids
            .iter()
            .filter(|n| moves.contains_key(n) && !tagged.contains(n)))
        .any(|&n| *region_at.entry(n).or_insert(region) != region)
    });
    if between && !names.is_empty() {
        names.push("those between bonded parts".into());
    }
    match &names[..] {
        [] => "the faces between bonded parts".into(),
        [one] => format!("face {one}"),
        [first @ .., last] => format!("faces {} and {last}", first.join(", ")),
    }
}

/// `x` > 0 to two significant digits, in plain decimals.
fn two_digits(x: f64) -> String {
    let decimals = (1.0 - x.log10().floor()).max(0.0);
    format!("{x:.*}", decimals as usize)
}

fn xyz(p: &Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn distance(a: V3, b: V3) -> f64 {
    let d = [0, 1, 2].map(|c| a[c] - b[c]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// The six edges of tet `t`, each with its mid-edge node.
fn edges(mesh: &VolumeMesh, t: usize) -> [(Edge, usize); 6] {
    let (tet, mids) = (&mesh.tets[t], &mesh.tet_mids[t]);
    std::array::from_fn(|k| (edge_of(tet, TET_EDGES[k]), mids[k]))
}

/// The edge between two of `corners`.
fn edge_of(corners: &[usize], [a, b]: [usize; 2]) -> Edge {
    let (a, b) = (corners[a], corners[b]);
    [a.min(b), a.max(b)]
}

fn midpoint(mesh: &VolumeMesh, edge: Edge) -> V3 {
    let [a, b] = edge.map(|n| xyz(&mesh.nodes[n]));
    [0, 1, 2].map(|c| (a[c] + b[c]) / 2.0)
}

/// True when the mid-edge node `mid` lies off the midpoint of `edge`. Not for a node at no finite place, which no halving
/// would bring closer.
fn is_curved(mesh: &VolumeMesh, edge: Edge, mid: usize) -> bool {
    let bend = distance(xyz(&mesh.nodes[mid]), midpoint(mesh, edge));
    bend > COINCIDENT.length().value() && bend.is_finite()
}

/// Each node that is the mid-edge node of more than one edge, or of an edge and a corner too, with those edges; corner `n`
/// counts as the edge `[n, n]`. `mesh.py`'s `removeDuplicateNodes` leaves one node where Gmsh made two at one place.
fn shared_nodes(mesh: &VolumeMesh) -> HashMap<usize, BTreeSet<Edge>> {
    let mut uses: HashMap<usize, BTreeSet<Edge>> = HashMap::new();
    for (t, tet) in mesh.tets.iter().enumerate() {
        let corners = tet.iter().map(|&n| ([n, n], n));
        for (edge, node) in corners.chain(edges(mesh, t)) {
            uses.entry(node).or_default().insert(edge);
        }
    }
    uses.retain(|_, edges| edges.len() > 1);
    uses
}

/// The node to move for `edge`: its mid-edge node `mid`, or, while that is `shared`, a copy that every tet and boundary
/// triangle on the edge gets instead.
fn own_mid(
    mesh: &mut VolumeMesh,
    shared: &mut HashMap<usize, BTreeSet<Edge>>,
    edge: Edge,
    mid: usize,
) -> usize {
    let Some(uses) = shared.get_mut(&mid).filter(|uses| uses.len() > 1) else {
        return mid;
    };
    uses.remove(&edge);
    let own = mesh.nodes.len();
    mesh.nodes.push(mesh.nodes[mid]);
    let give = |corners: &[usize], pairs: &[[usize; 2]], mids: &mut [usize]| {
        for (m, &pair) in mids.iter_mut().zip(pairs) {
            if edge_of(corners, pair) == edge {
                *m = own;
            }
        }
    };
    for (tet, mids) in mesh.tets.iter().zip(&mut mesh.tet_mids) {
        give(tet, &TET_EDGES, mids);
    }
    for (tag, rows) in &mut mesh.boundary_mids {
        for (tri, mids) in mesh.boundary[tag].iter().zip(rows) {
            give(tri, &TRI_EDGES, mids);
        }
    }
    own
}

/// True when `det J` of tet `t` is nowhere less than [`TET10_REPAIRED`] of its straight element's.
fn is_clear(mesh: &VolumeMesh, t: usize) -> bool {
    let mut x = [[0.0; 3]; 10];
    for (x, &n) in (x.iter_mut()).zip(mesh.tets[t].iter().chain(&mesh.tet_mids[t])) {
        *x = xyz(&mesh.nodes[n]);
    }
    let edge = |k: usize| [0, 1, 2].map(|c| x[k][c] - x[0][c]);
    let straight = det([edge(1), edge(2), edge(3)]);
    least_det_jacobian(&x) >= TET10_REPAIRED.value() * straight
}

/// The least Bernstein coefficient of `det J` of the Tet10 with nodes `x`, which `det J` is nowhere below.
///
/// With the shape functions of Zienkiewicz, Taylor and Zhu, *The Finite Element Method: Its Basis and Fundamentals* (7th ed.,
/// ch. 6), and `x_ab` the mid-edge node of corners `a` and `b` (`x_aa` is `x_a`), `∂x/∂L_a = Σ_b L_b (4 x_ab − x_a)`. The
/// columns of `J` are `∂x/∂L_k − ∂x/∂L_0 = Σ_b L_b v_kb` for `k` = 1, 2, 3, so `det J = Σ_abc L_a L_b L_c det(v_1a, v_2b, v_3c)`:
/// a cubic whose Bernstein coefficient for the corners `a`, `b`, `c` is the mean of `det(...)` over their orders. In the
/// element the Bernstein polynomials are positive and sum to one, so the least coefficient bounds the cubic.
fn least_det_jacobian(x: &[V3; 10]) -> f64 {
    /// The node between two corners: `x_ab`.
    const BETWEEN: [[usize; 4]; 4] = [[0, 4, 6, 7], [4, 1, 5, 8], [6, 5, 2, 9], [7, 8, 9, 3]];
    let column = |k: usize, b: usize| -> V3 {
        let along = |a: usize, c: usize| 4.0 * x[BETWEEN[a][b]][c] - x[a][c];
        [0, 1, 2].map(|c| along(k, c) - along(0, c))
    };
    let v: [[V3; 4]; 3] = std::array::from_fn(|k| std::array::from_fn(|b| column(k + 1, b)));
    let mut least = f64::INFINITY;
    for a in 0..4 {
        for b in a..4 {
            for c in b..4 {
                let orders = [
                    [a, b, c],
                    [b, c, a],
                    [c, a, b],
                    [a, c, b],
                    [c, b, a],
                    [b, a, c],
                ];
                let sum: f64 = orders
                    .iter()
                    .map(|&[i, j, k]| det([v[0][i], v[1][j], v[2][k]]))
                    .sum();
                least = least.min(sum / 6.0);
            }
        }
    }
    least
}

fn det([a, b, c]: [V3; 3]) -> f64 {
    a[0] * (b[1] * c[2] - b[2] * c[1])
        + a[1] * (b[2] * c[0] - b[0] * c[2])
        + a[2] * (b[0] * c[1] - b[1] * c[0])
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form the unit right tet whose mid-edge node of corners 0 and 1 is moved by `a` towards corner 2 has
    //! `det J = 1 - 4 a L1` (`rumi-validate/tests/folded.rs`), 1 with straight edges: it is folded for the stress at the
    //! nodes from a = 0.25, and clear by a tenth up to a = 0.225. The tet of corners (-1, 0, 0), (1, 0, 0), (0, 1, h) and
    //! (0, -1, h), its edge 0-1 bent by `d` towards the edge 2-3, has `det J = 4 h (1 - 2 (d / h) (L0 + L1))`: folded from
    //! d = h / 2, clear up to 0.45 h.

    use rumi_validate::Validate;

    use super::*;

    /// The corners and mid-edge nodes of a tet's four outward faces.
    const FACES: [([usize; 3], [usize; 3]); 4] = [
        ([0, 2, 1], [6, 5, 4]),
        ([0, 1, 3], [4, 8, 7]),
        ([0, 3, 2], [7, 9, 6]),
        ([1, 2, 3], [5, 9, 8]),
    ];

    /// The ten nodes of the tet with corners `p` and straight edges.
    fn straight(p: [V3; 4]) -> [V3; 10] {
        let mut x = [[0.0; 3]; 10];
        x[..4].copy_from_slice(&p);
        for (k, [a, b]) in TET_EDGES.into_iter().enumerate() {
            x[4 + k] = [0, 1, 2].map(|c| (p[a][c] + p[b][c]) / 2.0);
        }
        x
    }

    /// The unit right tet with corner 0 at `x0`, its mid-edge node of corners 0 and 1 moved by `a` towards corner 2: that
    /// edge is on its faces 0 and 1.
    fn bent(x0: f64, a: f64) -> [V3; 10] {
        let mut x = straight([
            [x0, 0.0, 0.0],
            [x0 + 1.0, 0.0, 0.0],
            [x0, 1.0, 0.0],
            [x0, 0.0, 1.0],
        ]);
        x[4][1] = a;
        x
    }

    /// The mesh of `tets`, each by its ten nodes, with face `f` of tet `t` the boundary face `gmsh:<t>.<f>`. Nodes at one
    /// place are one node, as `removeDuplicateNodes` leaves them.
    fn mesh_of(tets: &[[V3; 10]]) -> VolumeMesh {
        let mut mesh = VolumeMesh::default();
        let mut at: BTreeMap<[u64; 3], usize> = BTreeMap::new();
        for (t, x) in tets.iter().enumerate() {
            let n = x.map(|p| {
                *at.entry(p.map(f64::to_bits)).or_insert_with(|| {
                    let [x, y, z] = p.map(Length::new);
                    mesh.nodes.push(Point3 { x, y, z });
                    mesh.nodes.len() - 1
                })
            });
            mesh.tets.push([0, 1, 2, 3].map(|k| n[k]));
            mesh.tet_mids.push([4, 5, 6, 7, 8, 9].map(|k| n[k]));
            mesh.regions.push("part".into());
            for (f, (tri, mids)) in FACES.into_iter().enumerate() {
                let tag = format!("gmsh:{t}.{f}");
                mesh.boundary.insert(tag.clone(), vec![tri.map(|k| n[k])]);
                mesh.boundary_mids.insert(tag, vec![mids.map(|k| n[k])]);
            }
        }
        mesh
    }

    /// The text of [`straighten`] on a `mesh` that passes every check, before and after, and has no fold for any solve then.
    fn straightened(mesh: &mut VolumeMesh) -> String {
        assert!(mesh.validate().is_pass(), "{}", mesh.validate());
        let text = straighten(mesh).expect("a folded element");
        assert!(mesh.validate().is_pass(), "{}", mesh.validate());
        for solve_for in [
            SolveFor::Displacement,
            SolveFor::Frequency,
            SolveFor::NodalStress,
        ] {
            assert_eq!(folded(mesh, solve_for), None);
        }
        text
    }

    /// Given one element bent more and more; when it is repaired; then the bent edge's mid-edge node has moved half the way
    /// to the edge's midpoint as often as it takes to be clear by a tenth, no other node has moved, and the text says how
    /// far that one went, from where and on which faces, and what to use instead.
    #[test]
    fn a_folded_element_loses_half_its_bend_until_it_is_clear() {
        for (a, left, moved) in [
            (0.3, 0.15, "0.15 mm"),
            (0.44, 0.22, "0.22 mm"),
            (0.46, 0.115, "0.35 mm"),
            (1.0, 0.125, "0.88 mm"),
        ] {
            let mut mesh = mesh_of(&[bent(0.0, a)]);
            let made = mesh.clone();
            let text = straightened(&mut mesh);
            let mid = mesh.tet_mids[0][0];
            assert_eq!(xyz(&mesh.nodes[mid]), [0.5, left, 0.0]);
            mesh.nodes[mid] = made.nodes[mid];
            assert!(mesh == made, "a = {a}: no other node moves");
            for part in [
                "1 of 1 quadratic tets",
                "moved 1 node ",
                &format!("by up to {moved} (at (0.500, {a:.3}, 0.000) mm)"),
                "off faces \"gmsh:0.0\" and \"gmsh:0.1\". ",
                "in-house mesher",
                "smaller size",
            ] {
                assert!(text.contains(part), "{text:?} lacks {part:?}");
            }
        }
    }

    /// Given an element that is close to folded but isn't; when its mesh is repaired; then nothing changes. Given it beside
    /// a folded one; then both lose half their bend, and a third that is clear by a tenth keeps its own.
    #[test]
    fn only_a_mesh_with_a_folded_element_changes() {
        let mut close = mesh_of(&[bent(0.0, 0.24)]);
        let made = close.clone();
        assert_eq!(straighten(&mut close), None);
        assert!(close == made);

        let mut mesh = mesh_of(&[bent(0.0, 0.2), bent(3.0, 0.24), bent(6.0, 0.3)]);
        let made = mesh.clone();
        let text = straightened(&mut mesh);
        let mids = [0, 1, 2].map(|t| mesh.tet_mids[t][0]);
        assert_eq!(mids.map(|n| mesh.nodes[n].y.value()), [0.2, 0.12, 0.15]);
        for n in mids {
            mesh.nodes[n] = made.nodes[n];
        }
        assert!(mesh == made, "no other node moves");
        for part in ["1 of 3 quadratic tets", "moved 2 nodes", "0.15 mm"] {
            assert!(text.contains(part), "{text:?} lacks {part:?}");
        }
    }

    /// Given a thin element on the wall of a hole, whose bent edge has its middle at the middle of the opposite edge, where
    /// Gmsh leaves one node for both; when it is repaired; then the bent edge has a node of its own, a quarter of the bend
    /// off its midpoint, on the element and on its two faces, and the straight edge keeps the old one.
    #[test]
    fn an_edge_that_shares_its_node_gets_its_own() {
        let h = 0.25;
        let mut x = straight([
            [-1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, h],
            [0.0, -1.0, h],
        ]);
        x[4] = x[9];
        let mut mesh = mesh_of(&[x]);
        let [one, .., both] = mesh.tet_mids[0];
        assert_eq!((one, mesh.nodes.len()), (both, 9));
        straightened(&mut mesh);

        let mids = mesh.tet_mids[0];
        assert_eq!((mids[0], mids[5], mesh.nodes.len()), (9, both, 10));
        assert_eq!(xyz(&mesh.nodes[9]), [0.0, 0.0, h / 4.0]);
        assert_eq!(xyz(&mesh.nodes[both]), [0.0, 0.0, h]);
        for (f, (_, on_face)) in FACES.into_iter().enumerate() {
            let row = mesh.boundary_mids[&format!("gmsh:0.{f}")][0];
            assert_eq!(row, on_face.map(|k| mids[k - 4]), "face {f}");
        }
    }

    /// Given a bent edge whose mid-edge node is, as one node, the corner of another element; when it is repaired; then the
    /// edge gets a node of its own, and the corner stays where it is.
    #[test]
    fn a_corner_never_moves() {
        let below = [
            [0.0, 0.0, -1.0],
            [1.0, 0.0, -1.0],
            [0.0, 1.0, -1.0],
            [0.5, 0.3, 0.0],
        ];
        let mut mesh = mesh_of(&[bent(0.0, 0.3), straight(below)]);
        let corner = mesh.tets[1][3];
        assert_eq!(mesh.tet_mids[0][0], corner);
        straightened(&mut mesh);
        assert_eq!(xyz(&mesh.nodes[corner]), [0.5, 0.3, 0.0]);
        assert_eq!(xyz(&mesh.nodes[mesh.tet_mids[0][0]]), [0.5, 0.15, 0.0]);
    }

    /// Given an element with straight edges, so flat that only rounding gives its `det J` a sign; when it is repaired; then
    /// there is no bend to take away, and the mesh is left as it is.
    #[test]
    fn a_folded_element_with_straight_edges_is_left_as_it_is() {
        let flat = |z: f64| {
            let corners = [[0.1, 0.0], [1.1, 0.0], [0.1, 1.0], [0.4, 0.3]];
            let mut p = corners.map(|[x, y]| [x, y, z]);
            p[3][2] = z.next_up();
            mesh_of(&[straight(p)])
        };
        let mut mesh = (1..50)
            .map(|k| flat(f64::from(k) / 7.0))
            .find(|mesh| folded(mesh, SolveFor::Displacement).is_some())
            .expect("one of them rounds to a det J that is not positive");
        let made = mesh.clone();
        assert_eq!(straighten(&mut mesh), None);
        assert!(mesh == made);
    }

    /// Given six folded elements, each with its bent edge on two faces, one face with a name of its own; when they are
    /// repaired; then the text names that face first, then nine of Gmsh's from the largest move down, and counts the
    /// others.
    #[test]
    fn the_text_says_where_the_nodes_moved() {
        let mut mesh = mesh_of(&[0.3, 0.31, 0.32, 0.33, 0.34, 0.35].map(|a| bent(1000.0 * a, a)));
        for faces in [&mut mesh.boundary, &mut mesh.boundary_mids] {
            let face = faces.remove("gmsh:0.1").unwrap();
            faces.insert("opt:1".into(), face);
        }
        let text = straightened(&mut mesh);
        let places = "off faces \"opt:1\", \"gmsh:5.0\", \"gmsh:5.1\", \"gmsh:4.0\", \"gmsh:4.1\", \"gmsh:3.0\", \"gmsh:3.1\", \
                      \"gmsh:2.0\", \"gmsh:2.1\", \"gmsh:1.0\" and 2 more. ";
        assert!(text.contains(places), "{text}");
    }

    /// Given two elements whose bent edge is on no boundary face, beside one whose bent edge is; when they are repaired; then
    /// the text says that the first is between bonded parts when the two are of two regions, and leaves it out when they are
    /// of one: Gmsh can leave a hair's bend on an edge inside a part.
    #[test]
    fn a_node_between_two_regions_is_said_to_be_between_bonded_parts() {
        let mut below = straight([
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
        ]);
        below[6][1] = 0.3;
        for (regions, others, places) in [
            (
                ["a", "b", "a"],
                true,
                "off faces \"gmsh:2.0\", \"gmsh:2.1\" and those between bonded parts. ",
            ),
            (
                ["a", "b", "a"],
                false,
                "off the faces between bonded parts. ",
            ),
            (
                ["a", "a", "a"],
                true,
                "off faces \"gmsh:2.0\" and \"gmsh:2.1\". ",
            ),
        ] {
            let mut mesh = mesh_of(&[bent(0.0, 0.3), below, bent(3.0, 0.3)]);
            assert_eq!(mesh.tet_mids[0][0], mesh.tet_mids[1][2], "one bent edge");
            mesh.regions = regions.map(String::from).to_vec();
            for faces in [&mut mesh.boundary, &mut mesh.boundary_mids] {
                faces.retain(|tag, _| others && tag.starts_with("gmsh:2."));
            }
            let text = straighten(&mut mesh).expect("folded elements");
            assert!(text.contains(places), "{text}");
        }
    }
}
