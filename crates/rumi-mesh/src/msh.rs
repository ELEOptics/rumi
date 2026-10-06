//! Gmsh MSH 4.1 ASCII reader (Gmsh reference manual, "MSH file format version 4.1").

use std::collections::{HashMap, HashSet};
use std::str::SplitWhitespace;

use rumi_core::{Length, Point3};
use rumi_predicates::{Orientation, orient3d};

use crate::{Error, VolumeMesh};

/// Reads a Gmsh MSH 4.1 ASCII mesh: nodes (coordinates taken as mm), 4-node tets (type 4), each in
/// region `gmsh:<volume entity tag>`, and boundary 3-node triangles (type 2), each tagged
/// `gmsh:<surface entity tag>`. A surface that `$Entities` lists as bounding two or more volumes is
/// interior (a bonded interface) and its triangles are left out of `boundary`. Points and lines are
/// skipped, as is every section other than `$MeshFormat`, `$Entities`, `$Nodes` and `$Elements`.
///
/// Errors on any other element type, and on a tet that `orient3d` does not find `Positive`.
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
                        15 => 1, // point
                        1 => 2,  // line
                        2 => 3,  // triangle
                        4 => 4,  // tet
                        _ => {
                            return Err(Error::UnsupportedElement { element_type: kind });
                        }
                    };
                    for _ in 0..n {
                        let tag = t.num()?;
                        let mut v = [0; 4];
                        for slot in &mut v[..per] {
                            let node = t.num()?;
                            *slot = *index.get(&node).ok_or_else(|| {
                                parse(format!("Elements: element {tag} uses unknown node {node}"))
                            })?;
                        }
                        match kind {
                            2 if interior.contains(&entity) => {}
                            2 => mesh
                                .boundary
                                .entry(format!("gmsh:{entity}"))
                                .or_default()
                                .push([v[0], v[1], v[2]]),
                            4 => {
                                let [a, b, c, d] = v.map(|i| mesh.nodes[i]);
                                let orientation = orient3d(a, b, c, d);
                                if orientation != Orientation::Positive {
                                    return Err(Error::NonPositiveTet {
                                        element_tag: tag,
                                        orientation,
                                    });
                                }
                                mesh.tets.push(v);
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
}
