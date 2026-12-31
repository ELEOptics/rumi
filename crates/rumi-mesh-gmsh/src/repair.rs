//! The repair of a folded Tet10 mesh (ADR-0100). Gmsh puts the mid-edge nodes of a curved face onto the face, which can fold an
//! element beside a small feature (ADR-0099). Here the curved edges of such an element lose half their bend, again and again,
//! until it is clear of folded.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Length, Point3, Ratio};
use rumi_mesh::VolumeMesh;
use rumi_validate::{SolveFor, folded};

type V3 = [f64; 3];

/// An edge of the mesh: its two corner nodes, ascending.
type Edge = [usize; 2];

/// The corner pair of each mid-edge node of a tet and of a boundary triangle (`CONVENTIONS.md`, Meshes; ADR-0024).
const TET_EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];
const TRI_EDGES: [[usize; 2]; 3] = [[0, 1], [1, 2], [2, 0]];

/// The corners and the mid-edge nodes of a tet's four outward faces, among its ten nodes.
const TET_FACES: [([usize; 3], [usize; 3]); 4] = [
    ([0, 2, 1], [6, 5, 4]),
    ([0, 1, 3], [4, 8, 7]),
    ([0, 3, 2], [7, 9, 6]),
    ([1, 2, 3], [5, 9, 8]),
];

/// How many faces the text names before `and <k> more`.
const NAMED_FACES: usize = 10;

/// Straightens the curved edges of `mesh` where an element is folded or close to it, and gives the text that says so. `None`,
/// with the mesh as it was, when no element is folded for any solve, or when no folded one has a curved edge.
///
/// An element is clear when its `det J` is nowhere less than `share` of its straight element's. While one is not, the mid-edge
/// node of each of its curved edges moves half the way to the edge's midpoint. A straight element is clear, so this ends.
/// Corners never move. A mesh is repaired again whenever its run is read, and has to come out the same: a run keeps its
/// `share`, but any other change here changes the meshes of the runs there are (ADR-0100).
pub(crate) fn straighten(mesh: &mut VolumeMesh, share: Ratio) -> Option<String> {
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
        tets.retain(|&t| !is_clear(mesh, t, share));
        // Each edge once, though several tets have it.
        let curved: BTreeMap<Edge, (usize, Point3)> = (tets.iter())
            .flat_map(|&t| edges(mesh, t))
            .filter_map(|(edge, mid)| Some((edge, (mid, halfway(mesh, edge, mid)?))))
            .collect();
        if curved.is_empty() {
            break;
        }
        let mut moved = BTreeSet::new();
        for (edge, (mid, to)) in curved {
            let mid = own_mid(mesh, &mut shared, edge, mid);
            from.entry(mid).or_insert(mesh.nodes[mid]);
            mesh.nodes[mid] = to;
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
    let (at, farthest) = (from.iter())
        .map(|(&n, p)| (xyz(p), distance(xyz(p), xyz(&mesh.nodes[n]))))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("a node has moved");
    let [x, y, z] = at;
    format!(
        "{count} of {} quadratic tets came out of Gmsh folded (a curved edge turns part of the element inside out). rumi \
         repaired that by making curved edges there straighter, which moved {} by up to {} mm (at ({x:.3}, {y:.3}, {z:.3}) \
         mm), {}",
        mesh.tets.len(),
        match from.len() {
            1 => "1 node".to_string(),
            n => format!("{n} nodes"),
        },
        two_digits(farthest),
        match faces_left(mesh, from) {
            Some(faces) => format!(
                "off {faces}. Where such a face has to be exact, use {}",
                // The in-house mesher refuses a mesh of more than tets.
                if mesh.is_all_tets() {
                    "the in-house mesher or a smaller size"
                } else {
                    "a smaller size"
                }
            ),
            None => "none off an outer face or one between two regions".to_string(),
        }
    )
}

/// The faces of `mesh` that nodes of `from` have left, as the text lists them, each with how far off it the farthest is: those
/// with a name of their own before Gmsh's, then from the largest distance down. `None` when each node has only moved within
/// its faces, or is on none. A face between two bonded solids counts when their regions differ: with one region, `mesh` does
/// not tell it from the inside of a solid.
fn faces_left(mesh: &VolumeMesh, from: &BTreeMap<usize, Point3>) -> Option<String> {
    let was = |n: usize| xyz(from.get(&n).unwrap_or(&mesh.nodes[n]));
    // How far off a triangle its farthest node is, when one has left it.
    let left = |tri: [usize; 3], mids: [usize; 3]| {
        (0..3)
            .filter(|&k| from.contains_key(&mids[k]))
            .map(|k| off_face(tri.map(was), mids.map(was), k, xyz(&mesh.nodes[mids[k]])))
            .filter(|&off| off > COINCIDENT.length().value())
            .reduce(f64::max)
    };
    let mut faces: Vec<(bool, f64, &String)> = (mesh.boundary_mids.iter())
        .filter_map(|(tag, rows)| {
            let off = (mesh.boundary[tag].iter().zip(rows))
                .filter_map(|(&tri, &mids)| left(tri, mids))
                .reduce(f64::max)?;
            Some((tag.starts_with("gmsh:"), off, tag))
        })
        .collect();
    faces.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));

    // A face that two bonded parts share has no tag. There, two elements of different regions have the same triangle.
    let mut region_at: HashMap<[usize; 3], &String> = HashMap::new();
    let mut between: Option<f64> = None;
    for (t, region) in mesh.regions.iter().enumerate() {
        let nodes = nodes_of(mesh, t);
        for (corners, mids) in TET_FACES {
            let mut tri = corners.map(|k| nodes[k]);
            if let Some(off) = left(tri, mids.map(|k| nodes[k])) {
                tri.sort_unstable();
                if *region_at.entry(tri).or_insert(region) != region {
                    between = Some(between.map_or(off, |far| far.max(off)));
                }
            }
        }
    }

    // The first distance says what it is.
    let mut about = "up to about ";
    let mut with = |name: &str, off: f64| {
        format!(
            "{name} ({}{} mm)",
            std::mem::take(&mut about),
            two_digits(off)
        )
    };
    let mut names: Vec<String> = (faces.iter().take(NAMED_FACES))
        .map(|(_, off, tag)| with(&format!("{tag:?}"), *off))
        .collect();
    if faces.len() > NAMED_FACES {
        names.push(format!("{} more", faces.len() - NAMED_FACES));
    }
    if let Some(off) = between {
        let the = if faces.is_empty() {
            "the faces"
        } else {
            "those"
        };
        names.push(with(&format!("{the} between bonded parts"), off));
    }
    match &names[..] {
        [] => None,
        [one] if faces.is_empty() => Some(one.clone()),
        [one] => Some(format!("face {one}")),
        [first @ .., last] => Some(format!("faces {} and {last}", first.join(", "))),
    }
}

/// How far `to` is off the face that Gmsh meshed with the triangle of corners `x` and mid-edge nodes `mids`, when the mid-edge
/// node `k` moves there: the distance to the plane that touches the curved triangle at that node. On a flat face it is zero.
/// On the 841 curved faces that the repair moves nodes of in ADR-0100's meshes it is 0.77 to 1.07 of the distance to the CAD
/// surface. Where a curved face runs smoothly into a flat one, a rim node hardly leaves it, and the estimate can be several
/// times too large.
///
/// The triangle is `x(L) = Σ_a L_a (2 L_a − 1) x_a + 4 Σ_ab L_a L_b x_ab` (Zienkiewicz, Taylor and Zhu, ch. 6). At the middle
/// of the edge between `u` and `v`, `∂x/∂L_u = x_u + 2 x_uv`, `∂x/∂L_v = x_v + 2 x_uv` and `∂x/∂L_w = 2 x_vw + 2 x_wu − x_w`,
/// and two differences of these are along the plane.
fn off_face(x: [V3; 3], mids: [V3; 3], k: usize, to: V3) -> f64 {
    let (u, v, w) = (k, (k + 1) % 3, (k + 2) % 3);
    let along = [0, 1, 2].map(|c| x[v][c] - x[u][c]);
    let across = [0, 1, 2].map(|c| {
        2.0 * (mids[v][c] + mids[w][c] - mids[u][c]) - x[w][c] - (x[u][c] + x[v][c]) / 2.0
    });
    let moved = [0, 1, 2].map(|c| to[c] - mids[k][c]);
    let normal = [
        along[1] * across[2] - along[2] * across[1],
        along[2] * across[0] - along[0] * across[2],
        along[0] * across[1] - along[1] * across[0],
    ];
    det([moved, along, across]).abs() / distance(normal, [0.0; 3])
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

/// The ten nodes of tet `t`: its corners, then its mid-edge nodes.
fn nodes_of(mesh: &VolumeMesh, t: usize) -> [usize; 10] {
    let [a, b, c, d] = mesh.tets[t];
    let [e, f, g, h, i, j] = mesh.tet_mids[t];
    [a, b, c, d, e, f, g, h, i, j]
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

/// Where the mid-edge node `mid` of `edge` goes when the edge loses half its bend: half the way to its midpoint. `None` when
/// that is the same point to within [`COINCIDENT`], or not a finite one. Rounding never takes it farther from the midpoint
/// than it was, so the halving ends however far from the origin the mesh is.
fn halfway(mesh: &VolumeMesh, edge: Edge, mid: usize) -> Option<Point3> {
    let (at, straight) = (xyz(&mesh.nodes[mid]), midpoint(mesh, edge));
    let to = [0, 1, 2].map(|c| straight[c] + (at[c] - straight[c]) / 2.0);
    let step = distance(at, to);
    let [x, y, z] = to.map(Length::new);
    (step > COINCIDENT.length().value() && step.is_finite()).then_some(Point3 { x, y, z })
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

/// True when `det J` of tet `t` is nowhere less than `share` of its straight element's.
fn is_clear(mesh: &VolumeMesh, t: usize, share: Ratio) -> bool {
    let x = nodes_of(mesh, t).map(|n| xyz(&mesh.nodes[n]));
    let edge = |k: usize| [0, 1, 2].map(|c| x[k][c] - x[0][c]);
    let straight = det([edge(1), edge(2), edge(3)]);
    least_det_jacobian(&x) >= share.value() * straight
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
    //! nodes from a = 0.25, and clear by a tenth up to a = 0.225. That edge is on two faces. The one in the plane z = 0 is flat,
    //! and the node stays on it. The other bulges by `a` at the node and has the slope `2 a` there, so a node that moves back by
    //! `m` is `m / sqrt(1 + 4 a^2)` off it. The tet of corners (-1, 0, 0), (1, 0, 0), (0, 1, h) and (0, -1, h), its edge 0-1
    //! bent by `d` towards the edge 2-3, has `det J = 4 h (1 - 2 (d / h) (L0 + L1))`: folded from d = h / 2, clear up to
    //! 0.45 h.

    use rumi_core::tolerance::TET10_REPAIRED;
    use rumi_validate::Validate;

    use super::*;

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
    /// edge is on its flat face 0 and its bulging face 1.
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
            for (f, (tri, mids)) in TET_FACES.into_iter().enumerate() {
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
        let text = straighten(mesh, TET10_REPAIRED).expect("a folded element");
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
    /// far that one went, from where, how far off which face it is, and what to use instead.
    #[test]
    fn a_folded_element_loses_half_its_bend_until_it_is_clear() {
        for (a, left, moved, off) in [
            (0.3, 0.15, "0.15 mm", "0.13 mm"),
            (0.44, 0.22, "0.22 mm", "0.17 mm"),
            (0.46, 0.115, "0.35 mm", "0.25 mm"),
            (1.0, 0.125, "0.88 mm", "0.39 mm"),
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
                &format!(" mm), off face \"gmsh:0.1\" (up to about {off}). "),
                "in-house mesher",
                "smaller size",
            ] {
                assert!(text.contains(part), "{text:?} lacks {part:?}");
            }
        }
    }

    /// Given a folded element beside a pyramid, as in the Gmsh mesh around joined lenses; when it is repaired; then the
    /// text advises a smaller size and no mesher.
    /// oracle: property `mesh` with `hex_solids` refuses `mesher: inhouse`
    #[test]
    fn a_repair_beside_a_pyramid_advises_no_mesher() {
        let mut mesh = mesh_of(&[bent(0.0, 0.3)]);
        mesh.pyramids.push([0, 1, 2, 3, 4]);
        let text = straighten(&mut mesh, TET10_REPAIRED).expect("a folded element");
        assert!(
            text.ends_with("Where such a face has to be exact, use a smaller size"),
            "{text}"
        );
    }

    /// Given an element that is close to folded but isn't; when its mesh is repaired; then nothing changes. Given it beside
    /// a folded one; then both lose half their bend, and a third that is clear by a tenth keeps its own.
    #[test]
    fn only_a_mesh_with_a_folded_element_changes() {
        let mut close = mesh_of(&[bent(0.0, 0.24)]);
        let made = close.clone();
        assert_eq!(straighten(&mut close, TET10_REPAIRED), None);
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
        for (f, (_, on_face)) in TET_FACES.into_iter().enumerate() {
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
        assert_eq!(straighten(&mut mesh, TET10_REPAIRED), None);
        assert!(mesh == made);
    }

    /// Given an element whose `det J` is 0.12 or more at every corner, but -0.4 at the middle of an edge; when it is repaired;
    /// then no part of it is folded: the corners alone don't tell.
    #[test]
    fn an_element_folded_between_its_corners_is_repaired() {
        let mut x = straight([
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ]);
        x[4][0] += 0.3;
        x[5][1] -= 0.4;
        x[9][0] += 0.2;
        straightened(&mut mesh_of(&[x]));
    }

    /// Given a folded element with another edge a hair off straight, whose mid-edge node is a corner of a second element too;
    /// when it is repaired; then that node stays: a copy moved by half a hair would lie at the same place.
    #[test]
    fn a_hair_of_a_bend_is_left_alone() {
        let hair = 1.5 * COINCIDENT.length().value();
        let mut x = bent(0.0, 0.3);
        x[9][0] = -hair;
        let beside = straight([
            [-1.0, 0.0, 0.0],
            [-1.0, 1.0, 0.0],
            [-1.0, 0.5, 1.0],
            [-hair, 0.5, 0.5],
        ]);
        let mut mesh = mesh_of(&[x, beside]);
        assert_eq!(mesh.tet_mids[0][5], mesh.tets[1][3], "one node");
        let made = mesh.clone();
        let text = straightened(&mut mesh);
        assert!(text.contains("moved 1 node "), "{text}");
        assert_eq!(mesh.tet_mids, made.tet_mids);
    }

    /// Given an edge so far from the origin that a coordinate can only be told from the next one if they are more than
    /// [`COINCIDENT`] apart, with its mid-edge node one to four such steps off the midpoint; when its bend is halved again and
    /// again; then that ends.
    #[test]
    fn halving_a_bend_ends_far_from_the_origin_too() {
        for far in [1e11, f64::next_up(1e11)] {
            let mut at = far;
            for steps in 1..=4 {
                at = at.next_up();
                let mut mesh = VolumeMesh {
                    nodes: [[0.0, far, 0.0], [1.0, far, 0.0], [0.5, at, 0.0]]
                        .map(|p| {
                            let [x, y, z] = p.map(Length::new);
                            Point3 { x, y, z }
                        })
                        .to_vec(),
                    ..VolumeMesh::default()
                };
                let rounds = (0..100)
                    .take_while(|_| {
                        halfway(&mesh, [0, 1], 2)
                            .map(|to| mesh.nodes[2] = to)
                            .is_some()
                    })
                    .count();
                assert!(rounds < 100, "{steps} steps off {far}");
            }
        }
    }

    /// Given twelve folded elements, each with its bent edge on a flat face and a bulging one, one of the latter with a name of
    /// its own; when they are repaired; then the text names no flat face, but the one with a name first, then nine of Gmsh's
    /// from the largest distance down, each with its distance, and counts the others.
    #[test]
    fn the_text_says_how_far_off_which_faces_the_nodes_are() {
        let bend = |t: usize| 0.3 + 0.01 * t as f64;
        let tets: Vec<_> = (0..12).map(|t| bent(3.0 * t as f64, bend(t))).collect();
        let mut mesh = mesh_of(&tets);
        for faces in [&mut mesh.boundary, &mut mesh.boundary_mids] {
            let face = faces.remove("gmsh:0.1").unwrap();
            faces.insert("opt:1".into(), face);
        }
        let text = straightened(&mut mesh);
        let off = |t: usize| {
            let a = bend(t);
            format!("{:.2} mm", a / 2.0 / (1.0 + 4.0 * a * a).sqrt())
        };
        let mut faces = format!("off faces \"opt:1\" (up to about {})", off(0));
        for t in (3..12).rev() {
            faces += &format!(", \"gmsh:{t}.1\" ({})", off(t));
        }
        assert!(text.contains(&format!("{faces} and 2 more. ")), "{text}");
    }

    /// Given an element with its bent edge beside one that shares the edge; when the two are repaired; then the node is off the
    /// face between them when that bulges and parts two regions, also beside a face that another node left; off neither that
    /// one nor the flat faces around it when the two are of one region; and off their two bulging faces outside when the one
    /// between them is flat.
    #[test]
    fn a_node_is_off_the_faces_it_left_not_off_those_it_moved_in() {
        let sharing = |corner: V3, top: V3| {
            let mut x = straight([[0.0, 0.0, 0.0], corner, [1.0, 0.0, 0.0], top]);
            x[6][1] = 0.3;
            x
        };
        let beside = sharing([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]);
        let below = sharing([0.0, 1.0, 0.0], [0.0, 0.0, -1.0]);
        let apart = bent(3.0, 0.3);
        for (others, between, regions, places) in [
            (
                vec![beside],
                ["gmsh:0.1", "gmsh:1.2"],
                vec!["a", "b"],
                "mm), off the faces between bonded parts (up to about 0.13 mm). ",
            ),
            (
                vec![beside, apart],
                ["gmsh:0.1", "gmsh:1.2"],
                vec!["a", "b", "a"],
                "mm), off faces \"gmsh:2.1\" (up to about 0.13 mm) and those between bonded parts (0.13 mm). ",
            ),
            (
                vec![beside],
                ["gmsh:0.1", "gmsh:1.2"],
                vec!["a", "a"],
                "mm), none off an outer face or one between two regions",
            ),
            (
                vec![below],
                ["gmsh:0.0", "gmsh:1.0"],
                vec!["a", "b"],
                "mm), off faces \"gmsh:0.1\" (up to about 0.13 mm) and \"gmsh:1.2\" (0.13 mm). ",
            ),
        ] {
            let mut mesh = mesh_of(&[vec![bent(0.0, 0.3)], others].concat());
            assert_eq!(mesh.tet_mids[0][0], mesh.tet_mids[1][2], "one bent edge");
            mesh.regions = regions.into_iter().map(String::from).collect();
            for faces in [&mut mesh.boundary, &mut mesh.boundary_mids] {
                faces.retain(|tag, _| !between.contains(&tag.as_str()));
            }
            let text = straightened(&mut mesh);
            assert!(text.contains(places), "{text}");
        }
    }

    /// Given a triangle on a sphere with one edge along the rim of a lens; when that edge's middle moves half the way to its
    /// midpoint; then it is off the sphere by what the sphere's equation gives, half of how far it moved.
    /// oracle: closed-form a point at `r` from the center is `R - r` off a sphere of radius `R`
    #[test]
    fn a_node_on_the_rim_of_a_lens_is_off_it_by_less_than_it_moved() {
        let (radius, rim, half_angle) = (50.0_f64, 25.0_f64, 0.2_f64);
        let height = (radius * radius - rim * rim).sqrt();
        let from_center = |p: V3| distance(p, [0.0; 3]);
        let on_sphere = |p: V3| p.map(|c| c * radius / from_center(p));
        let middle = |a: V3, b: V3| [0, 1, 2].map(|c| (a[c] + b[c]) / 2.0);
        let on_rim = |angle: f64| [rim * angle.cos(), rim * angle.sin(), height];
        let (a, b) = (on_rim(-half_angle), on_rim(half_angle));
        let c = on_sphere([16.0, 0.0, height]);
        let made = on_rim(0.0);
        let to = middle(made, middle(a, b));
        let mids = [made, on_sphere(middle(b, c)), on_sphere(middle(c, a))];
        let hundredths = |x: f64| format!("{x:.2}");
        assert_eq!(hundredths(distance(made, to)), "0.25");
        assert_eq!(hundredths(radius - from_center(to)), "0.12");
        assert_eq!(hundredths(off_face([a, b, c], mids, 0, to)), "0.12");
    }
}
