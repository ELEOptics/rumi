//! Splitting a conformal interface between two regions into node-matched face pairs (ADR-0067).
//!
//! A bonded mesh shares the nodes of an interface between its two regions, so no field can jump across it.
//! [`split_interface`] gives region b its own copy of every interface node and returns the pairs of
//! triangles, a's and b's, node for node, that an interface layer (a joint's conductance, a bond's
//! stiffness) couples.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::{Error, VolumeMesh};

/// The local corners of the face opposite each corner of a positively oriented tet (VTK_TETRA), ordered
/// counter-clockwise seen from outside (`rumi_fem`'s pressure load uses the same table): the mesh's
/// orientation invariant (`CONVENTIONS.md`, Meshes) gives the outward side, so no sign is computed here.
const OUTWARD: [[usize; 3]; 4] = [[1, 2, 3], [2, 0, 3], [0, 1, 3], [0, 2, 1]];

/// The index in `VolumeMesh::tet_mids` (edges 0-1, 1-2, 2-0, 0-3, 1-3, 2-3) of the edge between the
/// local corners `a` and `b`.
fn edge_slot(a: usize, b: usize) -> usize {
    match (a.min(b), a.max(b)) {
        (0, 1) => 0,
        (1, 2) => 1,
        (0, 2) => 2,
        (0, 3) => 3,
        (1, 3) => 4,
        _ => 5,
    }
}

/// The node-matched face pairs of one split interface ([`split_interface`]).
///
/// Pair `i` is `a_side[i]` and `b_side[i]`: the same three places, a's triangle wound counter-clockwise
/// seen from b (its right-hand normal points from a to b, out of a's tet), b's the corresponding copies
/// in the same order. On a Tet10 mesh `a_mids[i]` and `b_mids[i]` are each side's mid-edge nodes of the
/// triangle's edges 0-1, 1-2, 2-0 as given; both are empty on a Tet4 mesh. A consumer that needs the
/// normal takes it from a's owning tet, not from this winding (ADR-0067).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Interface {
    /// Region a: its tets keep the original nodes.
    pub a: String,
    /// Region b: its tets use the copies.
    pub b: String,
    /// Side a's triangles, corner node ids.
    pub a_side: Vec<[usize; 3]>,
    /// Side b's triangles, corner node ids, node for node with `a_side`.
    pub b_side: Vec<[usize; 3]>,
    /// Side a's mid-edge nodes per triangle (Tet10), parallel to `a_side`; empty on Tet4.
    pub a_mids: Vec<[usize; 3]>,
    /// Side b's mid-edge nodes per triangle (Tet10), parallel to `b_side`; empty on Tet4.
    pub b_mids: Vec<[usize; 3]>,
    /// The id of the first copy: the node count of the mesh this interface was split from.
    pub first: usize,
    /// The node each copy copies: copy `first + i` is a copy of `copied[i]`. Ascending.
    pub copied: Vec<usize>,
}

/// The mesh split along the interface between regions `a` and `b`, and the face pairs.
///
/// Every node of a triangle shared by a tet of `a` and a tet of `b` (corners, and on a Tet10 mesh the
/// triangle's mid-edge nodes) gets one copy, appended after the existing nodes in ascending order of the
/// node it copies, at the same coordinates. Every tet of `b` (whether or not it touches the interface by a
/// face) and every boundary triangle a tet of `b` owns, with its mid-edge nodes, is re-pointed at the
/// copies. Nothing else changes: every other node id, the order of `tets`, `regions`, every tag and every
/// tag's triangle order stay as they were, so a boundary tag on the interface's rim keeps its triangles on
/// both sides. The split mesh has coincident nodes by design, so it passes the mesh checkers region by
/// region, not as a whole.
///
/// [`Error::Interface`] for a region the mesh does not have, `a` equal to `b`, two regions that share no
/// triangle, an interface node that a tet of a third region also uses (three regions meeting on the
/// interface's rim, ADR-0067), two regions that also touch outside their shared triangles (a node they
/// would still share after the copy, along an edge or at a point: the layer would be pinned there), and
/// `regions` or a non-empty `tet_mids` not one per tet.
pub fn split_interface(
    mesh: &VolumeMesh,
    a: &str,
    b: &str,
) -> Result<(VolumeMesh, Interface), Error> {
    let fail = |what: String| Err(Error::Interface { what });
    if a == b {
        return fail(format!("a layer lies between two regions; both are {a:?}"));
    }
    if !mesh.pyramids.is_empty() {
        return fail("the mesh has pyramids, which a split does not take".into());
    }
    let known: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
    for r in [a, b] {
        if !known.contains(r) {
            let list: Vec<&str> = known.iter().copied().collect();
            return fail(format!(
                "no region {r:?}; the mesh's regions are {}",
                list.join(", ")
            ));
        }
    }
    if mesh.regions.len() != mesh.tets.len()
        || (!mesh.tet_mids.is_empty() && mesh.tet_mids.len() != mesh.tets.len())
    {
        return fail("regions or tet_mids are not one per tet".into());
    }
    let quadratic = !mesh.tet_mids.is_empty();
    // Sorted corners of every tet face → the tets that have it.
    let mut faces: HashMap<[usize; 3], Vec<usize>> = HashMap::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        for local in &OUTWARD {
            let mut key = local.map(|i| t[i]);
            key.sort_unstable();
            faces.entry(key).or_default().push(e);
        }
    }
    let in_a = |e: usize| mesh.regions[e] == a;
    let in_b = |e: usize| mesh.regions[e] == b;
    // Interface triangles in a's tet order, then local face order: deterministic.
    let mut a_side = Vec::new();
    let mut a_mids = Vec::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        if !in_a(e) {
            continue;
        }
        for local in &OUTWARD {
            let mut key = local.map(|i| t[i]);
            key.sort_unstable();
            let owners = &faces[&key];
            if owners.len() == 2 && owners.iter().any(|&o| in_b(o)) {
                a_side.push(local.map(|i| t[i]));
                if quadratic {
                    a_mids.push(
                        [[0, 1], [1, 2], [2, 0]]
                            .map(|[p, q]| mesh.tet_mids[e][edge_slot(local[p], local[q])]),
                    );
                }
            }
        }
    }
    if a_side.is_empty() {
        return fail(format!("regions {a:?} and {b:?} share no triangle"));
    }
    let shared: BTreeSet<usize> = a_side
        .iter()
        .flatten()
        .chain(a_mids.iter().flatten())
        .copied()
        .collect();
    // A third region's tet on an interface node.
    let mut third: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        if in_a(e) || in_b(e) {
            continue;
        }
        let mids = mesh.tet_mids.get(e).map_or(&[][..], |m| &m[..]);
        for n in t.iter().chain(mids) {
            if shared.contains(n) {
                third
                    .entry(mesh.regions[e].as_str())
                    .or_default()
                    .insert(*n);
            }
        }
    }
    if !third.is_empty() {
        let list: Vec<String> = third
            .iter()
            .map(|(r, nodes)| {
                let some: Vec<&usize> = nodes.iter().take(5).collect();
                format!("{r} at nodes {some:?}")
            })
            .collect();
        return fail(format!(
            "the interface between {a:?} and {b:?} touches a third region ({}): a layer whose rim \
             meets a third region is not supported (ADR-0067)",
            list.join("; ")
        ));
    }
    let first = mesh.nodes.len();
    let copied: Vec<usize> = shared.iter().copied().collect();
    let copy: HashMap<usize, usize> = copied
        .iter()
        .enumerate()
        .map(|(i, &n)| (n, first + i))
        .collect();
    let to_b = |n: usize| copy.get(&n).copied().unwrap_or(n);

    let mut split = mesh.clone();
    split.nodes.extend(copied.iter().map(|&n| mesh.nodes[n]));
    for e in 0..split.tets.len() {
        if in_b(e) {
            split.tets[e] = split.tets[e].map(to_b);
            if quadratic {
                split.tet_mids[e] = split.tet_mids[e].map(to_b);
            }
        }
    }
    // `a` and `b` must now share no node: one they still share is where they touch outside the shared
    // triangles (along an edge, at a point), and a layer would be pinned there.
    let nodes_of = |e: usize| {
        let mids = split.tet_mids.get(e).map_or(&[][..], |m| &m[..]);
        split.tets[e].iter().chain(mids).copied()
    };
    let of_a: BTreeSet<usize> = (0..split.tets.len())
        .filter(|&e| in_a(e))
        .flat_map(nodes_of)
        .collect();
    let touching: BTreeSet<usize> = (0..split.tets.len())
        .filter(|&e| in_b(e))
        .flat_map(nodes_of)
        .filter(|n| of_a.contains(n))
        .collect();
    if !touching.is_empty() {
        let some: Vec<&usize> = touching.iter().take(5).collect();
        return fail(format!(
            "regions {a:?} and {b:?} also touch outside their shared triangles (along an edge or at a \
             point), at nodes {some:?}: a layer would be pinned there (ADR-0067)"
        ));
    }
    for (tag, tris) in &mut split.boundary {
        let mut mids = split.boundary_mids.get_mut(tag);
        for (i, tri) in tris.iter_mut().enumerate() {
            if !tri.iter().any(|n| copy.contains_key(n)) {
                continue;
            }
            let mut key = *tri;
            key.sort_unstable();
            let owned_by_b = faces
                .get(&key)
                .is_some_and(|owners| owners.iter().any(|&o| in_b(o)));
            if owned_by_b {
                *tri = tri.map(to_b);
                if let Some(m) = mids.as_mut().and_then(|m| m.get_mut(i)) {
                    *m = m.map(to_b);
                }
            }
        }
    }
    let b_side = a_side.iter().map(|t| t.map(to_b)).collect();
    let b_mids = a_mids.iter().map(|t| t.map(to_b)).collect();
    Ok((
        split,
        Interface {
            a: a.to_string(),
            b: b.to_string(),
            a_side,
            b_side,
            a_mids,
            b_mids,
            first,
            copied,
        },
    ))
}

/// [`split_interface`] for each pair of `pairs` in turn, each on the mesh the previous ones left: the split
/// mesh and the interfaces, in order. Copies of a later split are appended after an earlier one's, so the
/// ids depend on the order (ADR-0067: a run splits in the order its request lists the layers). An error is
/// the first split's that fails; a pair listed twice fails as sharing no triangle.
pub fn split_interfaces(
    mesh: &VolumeMesh,
    pairs: &[[&str; 2]],
) -> Result<(VolumeMesh, Vec<Interface>), Error> {
    let mut split = mesh.clone();
    let mut interfaces = Vec::with_capacity(pairs.len());
    for [a, b] in pairs {
        let (next, interface) = split_interface(&split, a, b)?;
        split = next;
        interfaces.push(interface);
    }
    Ok((split, interfaces))
}

/// One split, as a run's `interfaces.json` lists it (ADR-0067): the two regions, the id of its first copy and
/// the node each copy copies (copy `first + i` copies `copied[i]`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SplitRecord {
    /// Region a, which keeps the original nodes.
    pub a: String,
    /// Region b, which got the copies.
    pub b: String,
    /// The id of the split's first copy.
    pub first: usize,
    /// The node each copy copies, in copy order.
    pub copied: Vec<usize>,
}

/// The records of `interfaces` ([`split_interfaces`]).
pub fn split_records(interfaces: &[Interface]) -> Vec<SplitRecord> {
    interfaces
        .iter()
        .map(|i| SplitRecord {
            a: i.a.clone(),
            b: i.b.clone(),
            first: i.first,
            copied: i.copied.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form a box of two layers of Kuhn cells, `a` below `b`, shares the plane z = 1 mm of
    //! (n + 1)² corner nodes (and on Tet10 the 3n² + 2n mid-edge nodes of its 2n² triangles' edges: n (n + 1)
    //! along x, as many along y, n² on the diagonals); the split adds exactly those, and undoing it gives
    //! the mesh back.

    use super::*;
    use rumi_core::{Length, Point3};
    use rumi_predicates::{Orientation, orient3d};

    /// `n × n × 2` Kuhn cells of side 1 mm, region `a` for z < 1 and `b` above, boundary triangles tagged
    /// by box face (`x0` ... `z1`) and wound outward.
    pub(crate) fn two_layer_box(n: usize) -> VolumeMesh {
        layered_box(n, 2)
    }

    /// `n × n × nz` Kuhn cells of side 1 mm, one region per layer of cells (`a`, `b`, `c`, ... from z = 0
    /// up), boundary triangles tagged by box face (`x0` ... `z1`) and wound outward.
    fn layered_box(n: usize, nz: usize) -> VolumeMesh {
        let node = |i: usize, j: usize, k: usize| (k * (n + 1) + j) * (n + 1) + i;
        let mut nodes = Vec::new();
        for k in 0..=nz {
            for j in 0..=n {
                for i in 0..=n {
                    nodes.push(Point3 {
                        x: Length::new(i as f64),
                        y: Length::new(j as f64),
                        z: Length::new(k as f64),
                    });
                }
            }
        }
        let perms = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let (mut tets, mut regions) = (Vec::new(), Vec::new());
        for k in 0..nz {
            for j in 0..n {
                for i in 0..n {
                    for perm in perms {
                        let mut c = [i, j, k];
                        let mut tet = [node(i, j, k); 4];
                        for (step, &ax) in perm.iter().enumerate() {
                            c[ax] += 1;
                            tet[step + 1] = node(c[0], c[1], c[2]);
                        }
                        let o = |t: [usize; 4]| {
                            orient3d(nodes[t[0]], nodes[t[1]], nodes[t[2]], nodes[t[3]])
                        };
                        if o(tet) == Orientation::Negative {
                            tet.swap(2, 3);
                        }
                        tets.push(tet);
                        regions.push(char::from(b'a' + k as u8).to_string());
                    }
                }
            }
        }
        let mut count: HashMap<[usize; 3], usize> = HashMap::new();
        for t in &tets {
            for local in OUTWARD {
                *count.entry(sorted(local.map(|i| t[i]))).or_default() += 1;
            }
        }
        let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
        let mm = |p: &Point3| [p.x.value(), p.y.value(), p.z.value()];
        for t in &tets {
            for local in OUTWARD {
                let tri = local.map(|i| t[i]);
                if count[&sorted(tri)] != 1 {
                    continue;
                }
                for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
                    let top = if axis == 2 { nz } else { n } as f64;
                    for (end, at) in [(0, 0.0), (1, top)] {
                        if tri.iter().all(|&v| mm(&nodes[v])[axis] == at) {
                            boundary
                                .entry(format!("{name}{end}"))
                                .or_default()
                                .push(tri);
                        }
                    }
                }
            }
        }
        VolumeMesh {
            nodes,
            tets,
            regions,
            boundary,
            ..Default::default()
        }
    }

    /// `mesh` as Tet10 with chord-midpoint mid-edge nodes, shared, on tets and boundary triangles.
    fn promote(mut mesh: VolumeMesh) -> VolumeMesh {
        let mut mids: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        let mut mid = |nodes: &mut Vec<Point3>, p: usize, q: usize| {
            *mids.entry((p.min(q), p.max(q))).or_insert_with(|| {
                let (u, v) = (nodes[p], nodes[q]);
                let h = |s: Length, t: Length| Length::new(0.5 * (s.value() + t.value()));
                nodes.push(Point3 {
                    x: h(u.x, v.x),
                    y: h(u.y, v.y),
                    z: h(u.z, v.z),
                });
                nodes.len() - 1
            })
        };
        let tets = mesh.tets.clone();
        mesh.tet_mids = tets
            .iter()
            .map(|t| {
                [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]]
                    .map(|[p, q]| mid(&mut mesh.nodes, t[p], t[q]))
            })
            .collect();
        let boundary = mesh.boundary.clone();
        mesh.boundary_mids = boundary
            .iter()
            .map(|(tag, tris)| {
                let m = tris
                    .iter()
                    .map(|t| {
                        [[0, 1], [1, 2], [2, 0]].map(|[p, q]| mid(&mut mesh.nodes, t[p], t[q]))
                    })
                    .collect();
                (tag.clone(), m)
            })
            .collect();
        mesh
    }

    /// The split mesh with every copy replaced by the node it copies and the copies dropped.
    fn merged(split: &VolumeMesh, interface: &Interface) -> VolumeMesh {
        let first = interface.first;
        let back = |n: usize| {
            if n >= first {
                interface.copied[n - first]
            } else {
                n
            }
        };
        let mut m = split.clone();
        m.nodes.truncate(first);
        for t in &mut m.tets {
            *t = t.map(back);
        }
        for t in &mut m.tet_mids {
            *t = t.map(back);
        }
        for tris in m.boundary.values_mut().chain(m.boundary_mids.values_mut()) {
            for t in tris {
                *t = t.map(back);
            }
        }
        m
    }

    /// The faces in exactly one tet, as sorted corner triples.
    fn skin(mesh: &VolumeMesh) -> BTreeSet<[usize; 3]> {
        let mut count: BTreeMap<[usize; 3], usize> = BTreeMap::new();
        for t in &mesh.tets {
            for local in OUTWARD {
                *count.entry(sorted(local.map(|i| t[i]))).or_default() += 1;
            }
        }
        count
            .into_iter()
            .filter(|&(_, c)| c == 1)
            .map(|(k, _)| k)
            .collect()
    }

    fn sorted(mut t: [usize; 3]) -> [usize; 3] {
        t.sort_unstable();
        t
    }

    fn check_split(mesh: &VolumeMesh, interface_nodes: usize) {
        let (split, iface) = split_interface(mesh, "a", "b").expect("the box splits");
        // Node count grows by exactly the interface's nodes.
        assert_eq!(iface.copied.len(), interface_nodes);
        assert_eq!(split.nodes.len(), mesh.nodes.len() + interface_nodes);
        assert_eq!(iface.b_side.len(), iface.a_side.len());
        // Every pair coincident, corners and mid-edge nodes.
        for (pa, pb) in iface
            .a_side
            .iter()
            .flatten()
            .zip(iface.b_side.iter().flatten())
            .chain(
                iface
                    .a_mids
                    .iter()
                    .flatten()
                    .zip(iface.b_mids.iter().flatten()),
            )
        {
            assert_ne!(pa, pb);
            assert_eq!(split.nodes[*pa], split.nodes[*pb]);
        }
        // a's winding: its normal points from a to b (+z), out of a's tet.
        for t in &iface.a_side {
            let [p, q, r] = t.map(|n| split.nodes[n]);
            let u = [q.x.value() - p.x.value(), q.y.value() - p.y.value()];
            let v = [r.x.value() - p.x.value(), r.y.value() - p.y.value()];
            assert!(u[0] * v[1] - u[1] * v[0] > 0.0, "{t:?} is not wound +z");
        }
        // Every tet still positive; a's tets use no copy, b's no interface original.
        let first = iface.first;
        let originals: BTreeSet<usize> = iface.copied.iter().copied().collect();
        for (e, t) in split.tets.iter().enumerate() {
            let p = t.map(|n| split.nodes[n]);
            assert_eq!(orient3d(p[0], p[1], p[2], p[3]), Orientation::Positive);
            let mids = split.tet_mids.get(e).map_or(&[][..], |m| &m[..]);
            for n in t.iter().chain(mids) {
                if split.regions[e] == "a" {
                    assert!(*n < first);
                } else {
                    assert!(!originals.contains(n), "b tet {e} still uses {n}");
                }
            }
        }
        // The skin is the tags plus both interface sides; tags and their mids keep their lengths.
        let mut want: BTreeSet<[usize; 3]> = split
            .boundary
            .values()
            .flatten()
            .map(|t| sorted(*t))
            .collect();
        want.extend(iface.a_side.iter().chain(&iface.b_side).map(|t| sorted(*t)));
        assert_eq!(skin(&split), want);
        for (tag, tris) in &split.boundary {
            assert_eq!(tris.len(), mesh.boundary[tag].len(), "{tag}");
            if let Some(m) = split.boundary_mids.get(tag) {
                assert_eq!(m.len(), tris.len());
            }
        }
        // The rim tag x0 has triangles on both sides.
        let x0 = &split.boundary["x0"];
        assert!(x0.iter().flatten().any(|&n| n >= first));
        assert!(x0.iter().flatten().any(|&n| originals.contains(&n)));
        // Merging the pairs back gives the original mesh.
        assert_eq!(&merged(&split, &iface), mesh);
    }

    #[test]
    fn splits_a_two_layer_box_tet4() {
        let n = 3;
        check_split(&two_layer_box(n), (n + 1) * (n + 1));
    }

    #[test]
    fn splits_a_two_layer_box_tet10() {
        let n = 3;
        check_split(
            &promote(two_layer_box(n)),
            (n + 1) * (n + 1) + 3 * n * n + 2 * n,
        );
    }

    #[test]
    fn splits_in_turn_and_records_each_split() {
        // Three layers a | b | c: split a|b, then b|c; b's copies come first, c's after them.
        let mut mesh = two_layer_box(2);
        let three = mesh.clone();
        // Make the upper layer of cells `c` and add nothing: two regions a|c, then rename to test the order.
        for r in mesh.regions.iter_mut().filter(|r| *r == "b") {
            *r = "c".into();
        }
        let (split, interfaces) = split_interfaces(&mesh, &[["a", "c"]]).expect("one split");
        let records = split_records(&interfaces);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].first, mesh.nodes.len());
        assert_eq!(
            records[0].first + records[0].copied.len(),
            split.nodes.len()
        );
        assert_eq!((records[0].a.as_str(), records[0].b.as_str()), ("a", "c"));
        // The same pair twice: the second split finds no shared triangle.
        match split_interfaces(&three, &[["a", "b"], ["a", "b"]]) {
            Err(Error::Interface { what }) => assert!(what.contains("share no triangle"), "{what}"),
            other => panic!("want Error::Interface, got {other:?}"),
        }
        // Reversed order: the copies go to `a`.
        let (split, interfaces) = split_interfaces(&three, &[["b", "a"]]).expect("reversed");
        let first = interfaces[0].first;
        for (e, t) in split.tets.iter().enumerate() {
            if split.regions[e] == "b" {
                assert!(t.iter().all(|&n| n < first));
            }
        }
    }

    #[test]
    fn each_split_of_several_knows_its_first_copy() {
        // a | b | c: split a|b, then b|c. The first split's copies start at the mesh's node count, the
        // second's after them; each copy sits where the node it copies does.
        let mesh = layered_box(2, 3);
        let n = mesh.nodes.len();
        let (split, interfaces) =
            split_interfaces(&mesh, &[["a", "b"], ["b", "c"]]).expect("two splits");
        assert_eq!(interfaces[0].first, n);
        assert_eq!(interfaces[1].first, n + interfaces[0].copied.len());
        assert_eq!(
            interfaces[1].first + interfaces[1].copied.len(),
            split.nodes.len()
        );
        for iface in &interfaces {
            for (i, &c) in iface.copied.iter().enumerate() {
                assert_eq!(split.nodes[iface.first + i], split.nodes[c]);
            }
            assert!(
                iface
                    .b_side
                    .iter()
                    .flatten()
                    .all(|&m| (iface.first..iface.first + iface.copied.len()).contains(&m)),
                "{}|{}: b's side is not its own copies",
                iface.a,
                iface.b
            );
        }
        let records = split_records(&interfaces);
        for (record, iface) in records.iter().zip(&interfaces) {
            assert_eq!(record.first, iface.first);
            assert_eq!(record.copied, iface.copied);
        }
    }

    #[test]
    fn refuses_what_it_cannot_split() {
        let refused =
            |mesh: &VolumeMesh, a: &str, b: &str, want: &str| match split_interface(mesh, a, b) {
                Err(Error::Interface { what }) => assert!(what.contains(want), "{what}"),
                other => panic!("want Error::Interface naming {want:?}, got {other:?}"),
            };
        let mesh = two_layer_box(2);
        refused(&mesh, "a", "a", "both are");
        refused(&mesh, "a", "c", "no region \"c\"");
        // A third region on the rim: the first tet of `b` (at x = y = 0, on z = 1) becomes `c`.
        let mut three = mesh.clone();
        let e = three.regions.iter().position(|r| r == "b").unwrap();
        three.regions[e] = "c".into();
        refused(&three, "a", "b", "third region (c");
        // Two regions that do not touch: two tets apart.
        let p = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let apart = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
                p(5.0, 0.0, 0.0),
                p(6.0, 0.0, 0.0),
                p(5.0, 1.0, 0.0),
                p(5.0, 0.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3], [4, 5, 6, 7]],
            regions: vec!["a".into(), "b".into()],
            ..Default::default()
        };
        refused(&apart, "a", "b", "share no triangle");
    }

    #[test]
    fn refuses_regions_touching_along_an_edge() {
        // Two regions that share a square and also touch along an edge elsewhere: `a` the cell at the
        // origin, `b` the cell above it and the cell diagonal to it in the lower layer, which meets `a`'s
        // cell along the vertical edge x = y = 1 mm. That edge's top node is on the square and is copied;
        // its bottom node (1, 1, 0) is not, and a layer would be pinned there.
        let boxed = layered_box(2, 2);
        let cell = |t: &[usize; 4]| {
            let c = |f: fn(&Point3) -> f64| {
                (t.iter().map(|&n| f(&boxed.nodes[n])).sum::<f64>() / 4.0) as usize
            };
            [c(|p| p.x.value()), c(|p| p.y.value()), c(|p| p.z.value())]
        };
        let mut edge = VolumeMesh {
            nodes: boxed.nodes.clone(),
            ..Default::default()
        };
        for t in &boxed.tets {
            let region = match cell(t) {
                [0, 0, 0] => "a",
                [0, 0, 1] | [1, 1, 0] => "b",
                _ => continue,
            };
            edge.tets.push(*t);
            edge.regions.push(region.into());
        }
        match split_interface(&edge, "a", "b") {
            Err(Error::Interface { what }) => assert!(what.contains("also touch"), "{what}"),
            other => panic!("want Error::Interface naming \"also touch\", got {other:?}"),
        }
        // Without the diagonal cell it splits.
        let mut square = edge.clone();
        let keep: Vec<bool> = square.tets.iter().map(|t| cell(t) != [1, 1, 0]).collect();
        let mut i = 0;
        square.tets.retain(|_| {
            i += 1;
            keep[i - 1]
        });
        let mut j = 0;
        square.regions.retain(|_| {
            j += 1;
            keep[j - 1]
        });
        assert!(split_interface(&square, "a", "b").is_ok());
    }
}
