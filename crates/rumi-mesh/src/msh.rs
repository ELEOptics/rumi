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
/// Errors on any other element type, on a mix of orders (Tet4 and Tet10, Tri3 and Tri6 in one tag, a Tet10
/// mesh with a Tri3 tag, a Tet4 mesh with a Tri6 tag; `Error::Parse`), and on a tet (a Tet10's four corners) that `orient3d` does not find
/// `Positive`.
pub fn read_msh(text: &str) -> Result<VolumeMesh, Error> {
    let mut mesh = VolumeMesh::default();
    let mut index = HashMap::new(); // node tag -> index in mesh.nodes
    let mut lines = text.lines().map(str::trim);
    let mut seen_format = false;
    let mut interior = HashSet::new(); // surface tags bounding two or more volumes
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
                        _ => {
                            return Err(Error::UnsupportedElement { element_type: kind });
                        }
                    };
                    for _ in 0..n {
                        let tag = t.num()?;
                        let mut v = [0; 10];
                        for slot in &mut v[..per] {
                            let node = t.num()?;
                            *slot = *index.get(&node).ok_or_else(|| {
                                parse(format!("Elements: element {tag} uses unknown node {node}"))
                            })?;
                        }
                        match kind {
                            2 | 9 if interior.contains(&entity) => {}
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
    Ok(mesh)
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
}
