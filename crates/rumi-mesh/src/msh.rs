//! Gmsh MSH 4.1 ASCII reader (Gmsh reference manual, "MSH file format version 4.1").

use std::collections::{HashMap, HashSet};
use std::str::SplitWhitespace;

use rumi_core::{Length, Point3};
use rumi_predicates::{Orientation, orient3d};

use crate::{Error, VolumeMesh};

/// Reads a Gmsh MSH 4.1 ASCII mesh: nodes (coordinates taken as mm), 4-node tets (type 4) or 10-node tets
/// (type 11), each in region `gmsh:<volume entity tag>`, and boundary 3-node triangles (type 2) or 6-node
/// triangles (type 9), each tagged `gmsh:<surface entity tag>`. A type 11 tet's six mid-edge nodes go to
/// `tet_mids` and a type 9 triangle's three to `boundary_mids`, both in VTK order (Gmsh's tet nodes 8 and 9
/// swap; see `11-quirks.md`). A surface that `$Entities` lists as bounding two or more volumes is
/// interior (a bonded interface) and its triangles are left out of `boundary`. Points and lines are
/// skipped, as are 3-node lines (type 8) and every section other than `$MeshFormat`, `$Entities`, `$Nodes` and
/// `$Elements`.
///
/// 4- or 9-node quads (types 3, 10) go to `boundary_quads`, tagged as triangles are, and 5- or 14-node pyramids
/// (types 7, 14) to `pyramids`, their regions after the tets'. Both are cut to their corners. A quad that is a
/// pyramid's base is wound outward from it. A tet's mid-edge node on a pyramid's edge is moved to the middle of the
/// edge, the pyramid being linear (ADR-0106). In a file with quads or pyramids, the nodes nothing then uses are
/// dropped; a file with neither keeps every node.
///
/// Errors on any other element type, on a mix of orders (Tet4 and Tet10, Tri3 and Tri6 in one tag, a Tet10
/// mesh with a Tri3 tag, a Tet4 mesh with a Tri6 tag; `Error::Parse`), and on a tet (a Tet10's four corners) that `orient3d` does not find
/// `Positive`.
pub fn read_msh(text: &str) -> Result<VolumeMesh, Error> {
    let mut mesh = VolumeMesh::default();
    let mut index = HashMap::new(); // node tag -> index in mesh.nodes
    let mut lines = text.lines().map(str::trim);
    let mut seen_format = false;
    let mut interior = HashSet::new(); // surface tags bounding two or more volumes
    let mut pyramid_regions = Vec::new(); // appended after the tets': ADR-0058's cell order
    while let Some(line) = lines.next() {
        let Some(name) = line.strip_prefix('$') else {
            continue;
        };
        let end = format!("$End{name}");
        let body = lines
            .by_ref()
            .take_while(|l| *l != end)
            .collect::<Vec<_>>()
            .join(" ");
        let mut t = Tokens(body.split_whitespace(), name);
        match name {
            "MeshFormat" => {
                let (version, file_type) = (t.next()?, t.next()?);
                if (version, file_type) != ("4.1", "0") {
                    return Err(parse(format!(
                        "MeshFormat: need version 4.1, file type 0 (ASCII), got {version} {file_type}"
                    )));
                }
                seen_format = true;
            }
            "Entities" => {
                let counts = [t.num()?, t.num()?, t.num()?, t.num()?];
                let mut volumes_of = HashMap::<u64, u32>::new();
                for (dim, &n) in counts.iter().enumerate() {
                    for _ in 0..n {
                        t.num()?; // entity tag
                        let coords = if dim == 0 { 3 } else { 6 };
                        for _ in 0..coords {
                            t.float()?;
                        }
                        let physical = t.num()?;
                        for _ in 0..physical {
                            t.int()?;
                        }
                        if dim == 0 {
                            continue;
                        }
                        let bounding = t.num()?;
                        for _ in 0..bounding {
                            let surface = t.int()?.unsigned_abs();
                            if dim == 3 {
                                *volumes_of.entry(surface).or_default() += 1;
                            }
                        }
                    }
                }
                interior.extend(
                    volumes_of
                        .into_iter()
                        .filter(|&(_, n)| n >= 2)
                        .map(|(s, _)| s),
                );
            }
            "Nodes" => {
                let (blocks, _, _, _) = (t.num()?, t.num()?, t.num()?, t.num()?);
                for _ in 0..blocks {
                    let (dim, _entity, parametric, n) = (t.num()?, t.num()?, t.num()?, t.num()?);
                    let tags = (0..n).map(|_| t.num()).collect::<Result<Vec<_>, _>>()?;
                    for tag in tags {
                        let mut c = [0.0; 3];
                        for v in &mut c {
                            *v = t.float()?;
                        }
                        for _ in 0..dim * parametric {
                            t.float()?;
                        }
                        index.insert(tag, mesh.nodes.len());
                        let [x, y, z] = c.map(Length::new);
                        mesh.nodes.push(Point3 { x, y, z });
                    }
                }
            }
            "Elements" => {
                let (blocks, _, _, _) = (t.num()?, t.num()?, t.num()?, t.num()?);
                for _ in 0..blocks {
                    let (_dim, entity, kind, n) = (t.num()?, t.num()?, t.num()?, t.num()?);
                    let per = match kind {
                        15 => 1,  // point
                        1 => 2,   // line
                        8 => 3,   // 3-node line
                        2 => 3,   // triangle
                        9 => 6,   // 6-node triangle
                        4 => 4,   // tet
                        11 => 10, // 10-node tet
                        3 => 4,   // quad
                        10 => 9,  // 9-node quad
                        7 => 5,   // pyramid
                        14 => 14, // 14-node pyramid
                        _ => {
                            return Err(Error::UnsupportedElement { element_type: kind });
                        }
                    };
                    for _ in 0..n {
                        let tag = t.num()?;
                        let mut v = [0; 14];
                        for slot in &mut v[..per] {
                            let node = t.num()?;
                            *slot = *index.get(&node).ok_or_else(|| {
                                parse(format!("Elements: element {tag} uses unknown node {node}"))
                            })?;
                        }
                        match kind {
                            2 | 3 | 9 | 10 if interior.contains(&entity) => {}
                            // Gmsh lists the corners first, in VTK's order.
                            3 | 10 => mesh
                                .boundary_quads
                                .entry(format!("gmsh:{entity}"))
                                .or_default()
                                .push([v[0], v[1], v[2], v[3]]),
                            7 | 14 => {
                                mesh.pyramids.push([v[0], v[1], v[2], v[3], v[4]]);
                                pyramid_regions.push(format!("gmsh:{entity}"));
                            }
                            2 | 9 => {
                                let key = format!("gmsh:{entity}");
                                if kind == 9 {
                                    mesh.boundary_mids
                                        .entry(key.clone())
                                        .or_default()
                                        .push([v[3], v[4], v[5]]);
                                }
                                mesh.boundary
                                    .entry(key)
                                    .or_default()
                                    .push([v[0], v[1], v[2]]);
                            }
                            4 | 11 => {
                                let [a, b, c, d] = [v[0], v[1], v[2], v[3]].map(|i| mesh.nodes[i]);
                                let orientation = orient3d(a, b, c, d);
                                if orientation != Orientation::Positive {
                                    return Err(Error::NonPositiveTet {
                                        element_tag: tag,
                                        orientation,
                                    });
                                }
                                mesh.tets.push([v[0], v[1], v[2], v[3]]);
                                if kind == 11 {
                                    // Gmsh: edges 0-1, 1-2, 2-0, 3-0, 3-2, 3-1; VTK: 0-1, 1-2, 2-0, 0-3, 1-3, 2-3.
                                    mesh.tet_mids.push([v[4], v[5], v[6], v[7], v[9], v[8]]);
                                }
                                mesh.regions.push(format!("gmsh:{entity}"));
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if !seen_format {
        return Err(parse("no $MeshFormat section".into()));
    }
    if !mesh.tet_mids.is_empty() && mesh.tet_mids.len() != mesh.tets.len() {
        return Err(parse(
            "Elements: mixes first-order tets (type 4) and second-order tets (type 11)".into(),
        ));
    }
    for (tag, mids) in &mesh.boundary_mids {
        if mids.len() != mesh.boundary[tag].len() {
            return Err(parse(format!(
                "Elements: {tag} mixes 3-node triangles (type 2) and 6-node triangles (type 9)"
            )));
        }
    }
    let second_order = !mesh.tet_mids.is_empty();
    if !second_order && !mesh.boundary_mids.is_empty() {
        return Err(parse(
            "Elements: first-order tets (type 4) with 6-node triangles (type 9)".into(),
        ));
    }
    if second_order
        && let Some(tag) = mesh
            .boundary
            .keys()
            .find(|t| !mesh.boundary_mids.contains_key(*t))
    {
        return Err(parse(format!(
            "Elements: second-order tets (type 11) with 3-node triangles (type 2) in {tag}"
        )));
    }
    mesh.regions.append(&mut pyramid_regions);
    if !mesh.pyramids.is_empty() || !mesh.boundary_quads.is_empty() {
        orient_quads(&mut mesh);
        straighten_shared_edges(&mut mesh);
        drop_unused_nodes(&mut mesh);
    }
    Ok(mesh)
}

/// Winds each boundary quad that is a pyramid's base outward from it, away from the apex. Gmsh winds a quad by its
/// CAD surface, which on a face a removed solid shared may point into the cell that stays.
fn orient_quads(mesh: &mut VolumeMesh) {
    let key = |mut q: [usize; 4]| {
        q.sort_unstable();
        q
    };
    let outward: HashMap<_, _> = mesh
        .pyramids
        .iter()
        .map(|&[a, b, c, d, _]| (key([a, b, c, d]), [a, d, c, b]))
        .collect();
    for quad in mesh.boundary_quads.values_mut().flatten() {
        if let Some(&base) = outward.get(&key(*quad)) {
            *quad = base;
        }
    }
}

/// Moves each tet's mid-edge node on a pyramid's edge to the middle of that edge.
fn straighten_shared_edges(mesh: &mut VolumeMesh) {
    let edge = |a: usize, b: usize| (a.min(b), a.max(b));
    let linear: HashSet<_> = mesh
        .pyramids
        .iter()
        .flat_map(|&[a, b, c, d, apex]| {
            [
                (a, b),
                (b, c),
                (c, d),
                (d, a),
                (a, apex),
                (b, apex),
                (c, apex),
                (d, apex),
            ]
        })
        .map(|(a, b)| edge(a, b))
        .collect();
    for (tet, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        // VTK_QUADRATIC_TETRA's edge order.
        let edges = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];
        for ((i, j), &mid) in edges.into_iter().zip(mids) {
            let (a, b) = (tet[i], tet[j]);
            if linear.contains(&edge(a, b)) {
                let (p, q) = (mesh.nodes[a], mesh.nodes[b]);
                let middle = |u: Length, v: Length| Length::new(0.5 * (u.value() + v.value()));
                mesh.nodes[mid] = Point3 {
                    x: middle(p.x, q.x),
                    y: middle(p.y, q.y),
                    z: middle(p.z, q.z),
                };
            }
        }
    }
}

/// Drops every node no cell and no boundary face uses, keeping the others in order.
fn drop_unused_nodes(mesh: &mut VolumeMesh) {
    let mut new_index = vec![None; mesh.nodes.len()];
    for &mut n in node_ids(mesh) {
        new_index[n] = Some(0);
    }
    let mut nodes = Vec::new();
    for (slot, &p) in new_index.iter_mut().zip(&mesh.nodes) {
        if let Some(i) = slot {
            *i = nodes.len();
            nodes.push(p);
        }
    }
    mesh.nodes = nodes;
    for n in node_ids(mesh) {
        // Every id `node_ids` yields was marked above.
        *n = new_index[*n].unwrap_or(*n);
    }
}

/// Every node id that a cell or a boundary face of a mesh `read_msh` built holds (it builds no hex or wedge).
fn node_ids(mesh: &mut VolumeMesh) -> impl Iterator<Item = &mut usize> {
    let cells = mesh.tets.iter_mut().flatten();
    cells
        .chain(mesh.tet_mids.iter_mut().flatten())
        .chain(mesh.pyramids.iter_mut().flatten())
        .chain(mesh.boundary.values_mut().flatten().flatten())
        .chain(mesh.boundary_quads.values_mut().flatten().flatten())
        .chain(mesh.boundary_mids.values_mut().flatten().flatten())
}

fn parse(what: String) -> Error {
    Error::Parse { what }
}

/// The whitespace-separated tokens of one section, named for error messages.
struct Tokens<'a>(SplitWhitespace<'a>, &'a str);

impl<'a> Tokens<'a> {
    fn next(&mut self) -> Result<&'a str, Error> {
        self.0
            .next()
            .ok_or_else(|| parse(format!("{}: ends early", self.1)))
    }
    fn num(&mut self) -> Result<u64, Error> {
        let s = self.next()?;
        s.parse()
            .map_err(|_| parse(format!("{}: expected an integer, got {s:?}", self.1)))
    }
    fn int(&mut self) -> Result<i64, Error> {
        let s = self.next()?;
        s.parse()
            .map_err(|_| parse(format!("{}: expected an integer, got {s:?}", self.1)))
    }
    fn float(&mut self) -> Result<f64, Error> {
        let s = self.next()?;
        s.parse()
            .map_err(|_| parse(format!("{}: expected a number, got {s:?}", self.1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{Length, Point3};
    use rumi_predicates::Orientation;

    /// One unit tet and two of its faces, hand-written to the Gmsh reference manual, section
    /// "MSH file format version 4.1" (ASCII): `$MeshFormat` `4.1 0 8`; `$Nodes` as entity blocks
    /// `entityDim entityTag parametric numNodesInBlock`, then the node tags, then `x y z` per node;
    /// `$Elements` as entity blocks `entityDim entityTag elementType numElementsInBlock`, then
    /// `elementTag nodeTag...` per element. Element type 2 is the 3-node triangle, 4 the 4-node tet.
    /// Unknown sections such as `$Entities` are skipped to their `$End` line.
    fn one_tet(tet: &str) -> String {
        format!(
            "$MeshFormat
4.1 0 8
$EndMeshFormat
$Entities
0 0 0 1
1 0 0 0 1 1 1 0 2 1 2
$EndEntities
$Nodes
2 4 1 4
0 1 0 1
1
0 0 0
3 1 0 3
2
3
4
1 0 0
0 1 0
0 0 1
$EndNodes
$Elements
3 3 1 3
2 1 2 1
1 1 3 2
2 2 2 1
2 1 4 3
3 1 4 1
3 {tet}
$EndElements
"
        )
    }

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// One unit tet as a Tet10 (element type 11), a Tri6 (type 9) and a 3-node line (type 8, skipped), in the
    /// Gmsh manual's "Node ordering": the tet's nodes 4 to 9 are the mid-edge nodes of edges 0-1, 1-2, 2-0,
    /// 3-0, 3-2, 3-1 (VTK_QUADRATIC_TETRA has 0-3, 1-3, 2-3 there, so Gmsh's last two swap); the triangle's
    /// nodes 3 to 5 are those of edges 0-1, 1-2, 2-0. Node tags 5 to 10 are the tet's nodes 4 to 9.
    fn one_tet10(tet: &str) -> String {
        format!(
            "$MeshFormat
4.1 0 8
$EndMeshFormat
$Nodes
1 10 1 10
3 1 0 10
1
2
3
4
5
6
7
8
9
10
0 0 0
1 0 0
0 1 0
0 0 1
0.5 0 0
0.5 0.5 0
0 0.5 0
0 0 0.5
0 0.5 0.5
0.5 0 0.5
$EndNodes
$Elements
3 3 1 3
1 1 8 1
1 1 2 5
2 1 9 1
2 1 3 2 7 6 5
3 1 11 1
3 {tet}
$EndElements
"
        )
    }

    #[test]
    fn reads_one_tet10_msh41() {
        // oracle: spec Gmsh manual "Node ordering" and VTK_QUADRATIC_TETRA edge order
        let mesh = read_msh(&one_tet10("1 2 3 4 5 6 7 8 9 10")).unwrap();
        assert_eq!(mesh.nodes.len(), 10);
        assert_eq!(mesh.tets, [[0, 1, 2, 3]]);
        // VTK order: edges 0-1, 1-2, 2-0, 0-3, 1-3, 2-3; Gmsh's 3-2 and 3-1 swap.
        assert_eq!(mesh.tet_mids, [[4, 5, 6, 7, 9, 8]]);
        assert_eq!(mesh.nodes[9], p(0.5, 0., 0.5), "edge 1-3");
        assert_eq!(mesh.nodes[8], p(0., 0.5, 0.5), "edge 2-3");
        assert_eq!(mesh.boundary["gmsh:1"], [[0, 2, 1]]);
        assert_eq!(mesh.boundary_mids["gmsh:1"], [[6, 5, 4]]);
        assert_eq!(mesh.regions, ["gmsh:1"]);
    }

    #[test]
    fn rejects_inverted_tet10() {
        assert_eq!(
            read_msh(&one_tet10("1 3 2 4 7 6 5 8 10 9")),
            Err(Error::NonPositiveTet {
                element_tag: 3,
                orientation: Orientation::Negative,
            })
        );
    }

    #[test]
    fn reads_one_tet_msh41() {
        let mesh = read_msh(&one_tet("1 2 3 4")).unwrap();
        assert_eq!(
            mesh.nodes,
            [p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)]
        );
        assert_eq!(mesh.tets, [[0, 1, 2, 3]]);
        assert_eq!(mesh.boundary.len(), 2);
        assert_eq!(mesh.boundary["gmsh:1"], [[0, 2, 1]]);
        assert_eq!(mesh.boundary["gmsh:2"], [[0, 3, 2]]);
    }

    /// Two tets in two volumes sharing the triangle 1-2-3 (surface 1), laid out as `one_tet`. `$Entities`
    /// per the same manual section: `numPoints numCurves numSurfaces numVolumes`, then per surface
    /// `tag minX minY minZ maxX maxY maxZ numPhysicalTags numBoundingCurves`, per volume the same with
    /// `numBoundingSurfaces surfaceTag...` (signed by orientation). Both volumes list surface 1.
    const TWO_VOLUMES: &str = "$MeshFormat
4.1 0 8
$EndMeshFormat
$Entities
0 0 3 2
1 0 0 0 1 1 0 0 0
2 0 0 0 0 1 1 0 0
3 0 0 -1 0 1 0 0 0
1 0 0 0 1 1 1 0 2 1 2
2 0 0 -1 1 1 0 0 2 -1 3
$EndEntities
$Nodes
1 5 1 5
3 1 0 5
1
2
3
4
5
0 0 0
1 0 0
0 1 0
0 0 1
0 0 -1
$EndNodes
$Elements
5 5 1 5
2 1 2 1
1 1 2 3
2 2 2 1
2 1 4 3
2 3 2 1
3 1 3 5
3 1 4 1
4 1 2 3 4
3 2 4 1
5 1 3 2 5
$EndElements
";

    #[test]
    fn regions_per_volume_and_shared_surface_not_boundary() {
        let mesh = read_msh(TWO_VOLUMES).unwrap();
        assert_eq!(mesh.tets.len(), 2);
        assert_eq!(mesh.regions, ["gmsh:1", "gmsh:2"]);
        assert_eq!(
            mesh.boundary.keys().collect::<Vec<_>>(),
            ["gmsh:2", "gmsh:3"]
        );
    }

    #[test]
    fn rejects_inverted_tet() {
        assert_eq!(
            read_msh(&one_tet("1 3 2 4")),
            Err(Error::NonPositiveTet {
                element_tag: 3,
                orientation: Orientation::Negative,
            })
        );
    }

    #[test]
    fn mixed_order_msh_is_an_error() {
        // oracle: spec ADR-0024, tet_mids and boundary_mids parallel to tets and boundary
        let tet4 = one_tet10("1 2 3 4 5 6 7 8 9 10")
            .replace("3 3 1 3\n", "4 4 1 4\n")
            .replace("$EndElements", "3 1 4 1\n4 1 2 3 4\n$EndElements");
        let Err(Error::Parse { what }) = read_msh(&tet4) else {
            panic!("a tet and a Tet10 must not read");
        };
        assert!(
            what.contains("type 4") && what.contains("type 11"),
            "{what}"
        );
        let tri3 = one_tet10("1 2 3 4 5 6 7 8 9 10")
            .replace("3 3 1 3\n", "4 4 1 4\n")
            .replace("$EndElements", "2 1 2 1\n4 1 2 3\n$EndElements");
        let Err(Error::Parse { what }) = read_msh(&tri3) else {
            panic!("a triangle and a Tri6 in one tag must not read");
        };
        assert!(what.contains("type 2") && what.contains("type 9"), "{what}");
    }

    #[test]
    fn tet10_with_tri3_boundary_is_an_error() {
        // oracle: spec ADR-0024, boundary_mids parallel to boundary per tag, tet_mids to tets
        let tet10_tri3 =
            one_tet10("1 2 3 4 5 6 7 8 9 10").replace("2 1 9 1\n2 1 3 2 7 6 5", "2 1 2 1\n2 1 3 2");
        let Err(Error::Parse { what }) = read_msh(&tet10_tri3) else {
            panic!("a Tet10 with a Tri3 tag must not read");
        };
        assert!(
            what.contains("type 11") && what.contains("type 2"),
            "{what}"
        );
        let tet4_tri6 = one_tet10("1 2 3 4").replace("3 1 11 1", "3 1 4 1");
        let Err(Error::Parse { what }) = read_msh(&tet4_tri6) else {
            panic!("a Tet4 with a Tri6 tag must not read");
        };
        assert!(what.contains("type 4") && what.contains("type 9"), "{what}");
    }

    /// A unit-square pyramid (volume 2) and a tet (volume 1) on its side x = 1, with the pyramid's base as a quad
    /// (surface 1) and the tet's face in z = 0 as a triangle (surface 3), at order 1: types 3, 2, 7 and 4 (Gmsh
    /// reference manual, "MSH file format version 4.1"). The pyramid's block comes before the tet's, and the quad
    /// is wound toward the apex: Gmsh 4.15.2 writes both for a layer added with `addElementsByType`.
    const PYRAMID_AND_TET: &str = "$MeshFormat
4.1 0 8
$EndMeshFormat
$Nodes
1 6 1 6
3 1 0 6
1
2
3
4
5
6
0 0 0
1 0 0
1 1 0
0 1 0
0.5 0.5 1
2 0.5 0
$EndNodes
$Elements
4 4 1 4
2 1 3 1
1 1 2 3 4
2 3 2 1
2 2 3 6
3 2 7 1
3 1 2 3 4 5
3 1 4 1
4 2 6 3 5
$EndElements
";

    /// [`PYRAMID_AND_TET`] at order 2: types 10, 9, 14 and 11, in the Gmsh manual's "Node ordering". After the
    /// corners, the 14-node pyramid has the mid-edge nodes of edges 0-1, 0-3, 0-4, 1-2, 1-4, 2-3, 2-4, 3-4 and
    /// the base's centre (tags 7 to 15), and the 9-node quad those of 0-1, 1-2, 2-3, 3-0 and its centre. Each tet
    /// edge's mid-edge node is off the middle, as on a curved face: tags 10, 11 and 13 are on edges the pyramid
    /// shares, tags 16 to 18 on the tet's own.
    const PYRAMID14_AND_TET10: &str = "$MeshFormat
4.1 0 8
$EndMeshFormat
$Nodes
1 18 1 18
3 1 0 18
1
2
3
4
5
6
7
8
9
10
11
12
13
14
15
16
17
18
0 0 0
1 0 0
1 1 0
0 1 0
0.5 0.5 1
2 0.5 0
0.5 0 0
0 0.5 0
0.25 0.25 0.5
1.125 0.5 0
0.8125 0.25 0.5
0.5 1 0
0.8125 0.75 0.5
0.25 0.75 0.5
0.5 0.5 0
1.5 0.1875 0
1.5 0.8125 0
1.25 0.5 0.625
$EndNodes
$Elements
4 4 1 4
2 1 10 1
1 1 2 3 4 7 10 12 8 15
2 3 9 1
2 2 3 6 10 17 16
3 2 14 1
3 1 2 3 4 5 7 8 9 10 11 12 13 14 15
3 1 11 1
4 2 6 3 5 16 17 10 11 13 18
$EndElements
";

    #[test]
    fn reads_quads_and_pyramids_with_straight_shared_edges() {
        // oracle: spec Gmsh manual "Node ordering", ADR-0106 "Shared edges"; closed-form midpoints
        let corners = [
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(1., 1., 0.),
            p(0., 1., 0.),
            p(0.5, 0.5, 1.),
            p(2., 0.5, 0.),
        ];
        let check = |mesh: &VolumeMesh| {
            assert_eq!(mesh.tets, [[1, 5, 2, 4]]);
            assert_eq!(mesh.pyramids, [[0, 1, 2, 3, 4]]);
            assert_eq!(mesh.regions, ["gmsh:1", "gmsh:2"], "tets, then pyramids");
            assert_eq!(mesh.boundary_quads["gmsh:1"], [[0, 3, 2, 1]], "outward");
            assert_eq!(mesh.boundary["gmsh:3"], [[1, 2, 5]]);
            assert_eq!(mesh.nodes[..6], corners);
        };
        let linear = read_msh(PYRAMID_AND_TET).unwrap();
        check(&linear);
        assert_eq!(linear.nodes.len(), 6);

        let mesh = read_msh(PYRAMID14_AND_TET10).unwrap();
        check(&mesh);
        // Only the tet's six mid-edge nodes stay: tags 10, 11, 13, 16, 17, 18.
        assert_eq!(mesh.nodes.len(), 12);
        assert_eq!(mesh.tet_mids, [[9, 10, 6, 7, 11, 8]]);
        assert_eq!(mesh.boundary_mids["gmsh:3"], [[6, 10, 9]]);
        assert_eq!(
            mesh.nodes[6..],
            [
                p(1., 0.5, 0.),
                p(0.75, 0.25, 0.5),
                p(0.75, 0.75, 0.5),
                p(1.5, 0.1875, 0.),
                p(1.5, 0.8125, 0.),
                p(1.25, 0.5, 0.625),
            ]
        );
    }

    #[test]
    fn tet_only_keeps_its_nodes_and_hexes_stay_refused() {
        // oracle: property, what the reader did before it read quads and pyramids
        let spare = one_tet("1 2 3 4")
            .replace("2 4 1 4\n", "2 5 1 5\n")
            .replace("3 1 0 3\n2\n3\n4\n", "3 1 0 4\n2\n3\n4\n5\n")
            .replace("0 0 1\n$EndNodes", "0 0 1\n7 7 7\n$EndNodes");
        assert_eq!(read_msh(&spare).unwrap().nodes.len(), 5);
        let hex = PYRAMID_AND_TET.replace("3 2 7 1", "3 2 5 1");
        assert_eq!(
            read_msh(&hex),
            Err(Error::UnsupportedElement { element_type: 5 })
        );
    }
}
