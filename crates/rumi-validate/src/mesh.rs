//! The `VolumeMesh` checks: index, orientation, conformity, then watertightness, manifoldness and Euler, over
//! every cell (tets, hexes, wedges, pyramids).

use std::collections::{BTreeSet, HashMap, HashSet};

use rumi_core::tolerance::COINCIDENT;
use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

use crate::cells::{
    HEX_CORNERS, HEX_FACES, PYRAMID_CORNERS, PYRAMID_FACES, WEDGE_CORNERS, WEDGE_FACES,
};
use crate::{Check, Report, Site, Violation};

/// Fills the fourth place of a triangle's [`FaceKey`]; it sorts after every node.
const NO_NODE: usize = usize::MAX;

/// A face as its sorted nodes: a quad's four, or a triangle's three and [`NO_NODE`].
pub(crate) type FaceKey = [usize; 4];

/// Each face of the mesh's cells to the cells that have it (ADR-0058's order, ascending). Built once the index
/// check has passed; the orientation check finds each boundary face's owning cell through it, and the
/// face-incidence checks read it.
pub(crate) type FaceMap = HashMap<FaceKey, Vec<usize>>;

/// The sorted node triple of `tri`.
pub(crate) fn face_key(tri: [usize; 3]) -> [usize; 3] {
    let mut key = tri;
    key.sort_unstable();
    key
}

/// The [`FaceKey`] of a face of three or four nodes.
fn key_of(face: &[usize]) -> FaceKey {
    let mut key = [NO_NODE; 4];
    key[..face.len()].copy_from_slice(face);
    key.sort_unstable();
    key
}

/// The nodes of a [`FaceKey`]: three or four.
pub(crate) fn key_nodes(key: &FaceKey) -> &[usize] {
    &key[..if key[3] == NO_NODE { 3 } else { 4 }]
}

/// The four faces of a tet, by local index, each wound outward of a positive tet.
const TET_FACES: [&[usize]; 4] = [&[1, 2, 3], &[2, 0, 3], &[0, 1, 3], &[0, 2, 1]];
/// The edges of a tet, a Hex8, a Wedge6 and a Pyramid5, as positions into the cell's node array.
const TET_EDGES: [[usize; 2]; 6] = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];
const HEX_EDGES: [[usize; 2]; 12] = [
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
const WEDGE_EDGES: [[usize; 2]; 9] = [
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
const PYRAMID_EDGES: [[usize; 2]; 8] = [
    [0, 1],
    [1, 2],
    [2, 3],
    [3, 0],
    [0, 4],
    [1, 4],
    [2, 4],
    [3, 4],
];

/// One cell: its nodes, and its faces and edges by local index.
#[derive(Clone, Copy)]
pub(crate) struct Cell<'a> {
    pub(crate) nodes: &'a [usize],
    faces: &'static [&'static [usize]],
    pub(crate) edges: &'static [[usize; 2]],
}

/// The cells of `mesh` in ADR-0058's order: tets (corner nodes), then hexes, then wedges, then pyramids.
pub(crate) fn cells(mesh: &VolumeMesh) -> Vec<Cell<'_>> {
    let tets = mesh.tets.iter().map(|c| Cell {
        nodes: c,
        faces: &TET_FACES,
        edges: &TET_EDGES,
    });
    let hexes = mesh.hexes.iter().map(|c| Cell {
        nodes: c,
        faces: &HEX_FACES,
        edges: &HEX_EDGES,
    });
    let wedges = mesh.wedges.iter().map(|c| Cell {
        nodes: c,
        faces: &WEDGE_FACES,
        edges: &WEDGE_EDGES,
    });
    let pyramids = mesh.pyramids.iter().map(|c| Cell {
        nodes: c,
        faces: &PYRAMID_FACES,
        edges: &PYRAMID_EDGES,
    });
    tets.chain(hexes).chain(wedges).chain(pyramids).collect()
}

/// The site of cell `c` (ADR-0058's order): a tet is still `Site::Tet`.
fn cell_site(mesh: &VolumeMesh, c: usize) -> Site {
    if c < mesh.tets.len() {
        Site::Tet(c)
    } else {
        Site::Cell(c)
    }
}

/// What a report calls the mesh's cells.
pub(crate) fn noun(mesh: &VolumeMesh) -> &'static str {
    if mesh.is_all_tets() { "tet" } else { "cell" }
}

/// The [`FaceMap`] of `mesh`. Every cell index must be within `nodes` (the index check).
pub(crate) fn face_map(mesh: &VolumeMesh) -> FaceMap {
    let mut faces = FaceMap::new();
    for (c, cell) in cells(mesh).iter().enumerate() {
        for face in cell.faces {
            let nodes: Vec<usize> = face.iter().map(|&k| cell.nodes[k]).collect();
            faces.entry(key_of(&nodes)).or_default().push(c);
        }
    }
    faces
}

/// The checks of [`Validate for VolumeMesh`](crate::Validate): index, then orientation and conformity if index
/// passed, then watertightness, manifoldness and Euler if conformity passed. The dihedral histogram and range
/// are filled once index passed.
pub(crate) fn validate(mesh: &VolumeMesh) -> Report {
    let mut report = Report::default();
    if mesh.cell_count() == 0 {
        return report;
    }
    if !index(mesh, &mut report) {
        return report;
    }
    let faces = face_map(mesh);
    crate::quality::dihedrals(mesh, &mut report);
    orientation(mesh, &faces, &mut report);
    if conformity(mesh, &faces, &mut report) {
        watertightness(mesh, &faces, &mut report);
        crate::topology::manifoldness(mesh, &faces, &mut report);
        crate::topology::euler(mesh, &faces, &mut report);
    }
    report
}

/// Every cell, triangle and quad index, mid-edge nodes included, lies within `nodes`, `regions` has one entry per
/// cell, and `tet_mids` and `boundary_mids` are parallel to their corner arrays (`boundary_mids` is empty when
/// `tet_mids` is). With wedges or pyramids, only a tag
/// with a tet's face needs mid-edge nodes. True when no violation was
/// found.
pub(crate) fn index(mesh: &VolumeMesh, report: &mut Report) -> bool {
    report.ran.push(Check::Index);
    let before = report.violations.len();
    let n = mesh.nodes.len();
    let out_of_range = |site: &Site, nodes: &[usize]| -> Vec<Violation> {
        nodes
            .iter()
            .filter(|&&i| i >= n)
            .map(|i| Violation {
                check: Check::Index,
                site: site.clone(),
                why: format!("names node {i}, out of range ({n} nodes)"),
            })
            .collect()
    };
    for (t, tet) in mesh.tets.iter().enumerate() {
        report.violations.extend(out_of_range(&Site::Tet(t), tet));
    }
    for (c, cell) in cells(mesh).iter().enumerate().skip(mesh.tets.len()) {
        report
            .violations
            .extend(out_of_range(&Site::Cell(c), cell.nodes));
    }
    let (regions, tets) = (mesh.regions.len(), mesh.tets.len());
    let count = mesh.cell_count();
    if regions != count {
        // The first cell without a region, or, when regions outnumber cells, the last cell that exists: a caller
        // indexes the cells by the site. A mesh with no cell has none to site.
        let noun = noun(mesh);
        report.violations.push(Violation {
            check: Check::Index,
            site: cell_site(mesh, regions.min(count.saturating_sub(1))),
            why: format!(
                "breaks regions parallel to {noun}s (regions: {regions}, {noun}s: {count})"
            ),
        });
    }
    for (tag, tris) in &mesh.boundary {
        for (k, tri) in tris.iter().enumerate() {
            let site = Site::Face {
                tag: tag.clone(),
                triangle: k,
            };
            report.violations.extend(out_of_range(&site, tri));
        }
    }
    for (tag, quads) in &mesh.boundary_quads {
        for (k, quad) in quads.iter().enumerate() {
            // `Site::Face` names a triangle, so a quad is named in the reason.
            report
                .violations
                .extend(out_of_range(&Site::Mesh, quad).into_iter().map(|mut v| {
                    v.why = format!("has quad {k} of face {tag:?} that {}", v.why);
                    v
                }));
        }
    }
    // Mid-edge nodes (ADR-0024): empty for a first-order mesh, else parallel to the corner array.
    for (t, mids) in mesh.tet_mids.iter().take(tets).enumerate() {
        report.violations.extend(out_of_range(&Site::Tet(t), mids));
    }
    if !mesh.tet_mids.is_empty() && mesh.tet_mids.len() != tets {
        report.violations.push(Violation {
            check: Check::Index,
            site: if tets == 0 {
                Site::Mesh
            } else {
                Site::Tet(mesh.tet_mids.len().min(tets - 1))
            },
            why: format!(
                "breaks tet_mids parallel to tets (tet_mids: {}, tets: {tets})",
                mesh.tet_mids.len()
            ),
        });
    }
    for (tag, mids) in &mesh.boundary_mids {
        let corners = mesh.boundary.get(tag).map_or(0, Vec::len);
        // Only entries with a corner triangle: a surplus entry is reported by the parallel check below.
        for (k, tri) in mids.iter().take(corners).enumerate() {
            let site = Site::Face {
                tag: tag.clone(),
                triangle: k,
            };
            report.violations.extend(out_of_range(&site, tri));
        }
        if mids.len() != corners {
            // A tag with no corner triangle has no triangle to site: site the mesh and name the tag.
            let (site, tag_note) = if corners == 0 {
                (Site::Mesh, format!("tag {tag:?} "))
            } else {
                (
                    Site::Face {
                        tag: tag.clone(),
                        triangle: mids.len().min(corners - 1),
                    },
                    String::new(),
                )
            };
            report.violations.push(Violation {
                check: Check::Index,
                site,
                why: format!(
                    "{tag_note}breaks boundary_mids parallel to boundary (boundary_mids: {}, boundary: {corners})",
                    mids.len()
                ),
            });
        }
    }
    // A Tet10 mesh whose non-empty boundary tag has no mids entry: `face_nodes(tag, true)` would drop its mid-edge nodes.
    if !mesh.tet_mids.is_empty() {
        let tet_faces: HashSet<FaceKey> = mesh
            .tets
            .iter()
            .flat_map(|t| TET_FACES.map(|f| key_of(&[t[f[0]], t[f[1]], t[f[2]]])))
            .collect();
        // On a mesh with wedges or pyramids a tag with no tet face has no mids: their triangles have no mid-edge
        // nodes.
        let linear_triangles = !mesh.wedges.is_empty() || !mesh.pyramids.is_empty();
        for (tag, tris) in &mesh.boundary {
            let needs = !tris.is_empty()
                && (!linear_triangles || tris.iter().any(|&tri| tet_faces.contains(&key_of(&tri))));
            if needs && !mesh.boundary_mids.contains_key(tag) {
                report.violations.push(Violation {
                    check: Check::Index,
                    site: Site::Face {
                        tag: tag.clone(),
                        triangle: 0,
                    },
                    why: format!(
                        "breaks boundary_mids parallel to boundary (boundary_mids: 0, boundary: {})",
                        tris.len()
                    ),
                });
            }
        }
    }
    // ADR-0024: a Tet4 mesh has both mid arrays empty; `face_nodes(tag, true)` would add nodes of no tet.
    if mesh.tet_mids.is_empty()
        && let Some(tag) = mesh.boundary_mids.keys().next()
    {
        report.violations.push(Violation {
            check: Check::Index,
            site: Site::Face {
                tag: tag.clone(),
                triangle: 0,
            },
            why: "has boundary_mids on a mesh with no tet_mids".to_string(),
        });
    }
    report.violations.len() == before
}

/// Every tet is `orient3d` `Positive`, every hex and wedge corner and every pyramid base corner is right-handed,
/// every boundary triangle or quad with exactly one owning cell is wound outward, and the two cells of a shared
/// face wind it oppositely ([`same_side`]). A face owned by no cell, or a boundary face owned by two, is left to
/// the face-incidence checks (watertightness, M2).
fn orientation(mesh: &VolumeMesh, faces: &FaceMap, report: &mut Report) {
    report.ran.push(Check::Orientation);
    let at = |i: usize| mesh.nodes[i];
    let mut violate = |site: Site, why: String| {
        report.violations.push(Violation {
            check: Check::Orientation,
            site,
            why,
        });
    };
    // Cells that are not positive: their faces' winding is not checked (their inside is undefined).
    let mut inverted = HashSet::new();
    for (t, &[a, b, c, d]) in mesh.tets.iter().enumerate() {
        let why = match orient3d(at(a), at(b), at(c), at(d)) {
            Orientation::Positive => continue,
            Orientation::Negative => "is inverted (negative signed volume)",
            Orientation::Zero => "is degenerate (zero signed volume)",
        };
        inverted.insert(t);
        violate(Site::Tet(t), why.to_string());
    }
    let cells = cells(mesh);
    let corners_of = |cell: &Cell| -> &'static [[usize; 4]] {
        match cell.nodes.len() {
            8 => &HEX_CORNERS,
            6 => &WEDGE_CORNERS,
            _ => &PYRAMID_CORNERS,
        }
    };
    for (id, cell) in cells.iter().enumerate().skip(mesh.tets.len()) {
        let node = |k: usize| at(cell.nodes[k]);
        let bad = corners_of(cell).iter().find(|[c, a, b, d]| {
            orient3d(node(*c), node(*a), node(*b), node(*d)) != Orientation::Positive
        });
        if let Some([c, ..]) = bad {
            inverted.insert(id);
            violate(
                Site::Cell(id),
                format!("is inverted or degenerate at its corner {c}"),
            );
        }
    }
    // Why `face`, a face of the hex, wedge or pyramid `cell`, is wound wrongly, if it is. At the corner of
    // `face[1]` (a pyramid's apex has no corner of its own, so a face with it there is turned by one), its two
    // neighbours on the face and the one off it make that corner's own determinant, permuted, so the sign is
    // exact for any cell that passed the corner check, a quad off its plane included.
    let inward = |cell: &Cell, face: &[usize]| -> Option<&'static str> {
        let row = |node: usize| {
            let corner = cell.nodes.iter().position(|&n| n == node)?;
            corners_of(cell).iter().find(|row| row[0] == corner)
        };
        let mut face = face.to_vec();
        if row(face[1]).is_none() {
            face.rotate_left(1);
        }
        let [_, next @ ..] = *row(face[1])?;
        let next = next.map(|k| cell.nodes[k]);
        match next.iter().find(|n| !face.contains(n)) {
            Some(&off) if next.contains(&face[0]) && next.contains(&face[2]) => {
                (orient3d(at(face[0]), at(face[1]), at(face[2]), at(off)) != Orientation::Negative)
                    .then_some("is wound inward")
            }
            _ => Some("is not listed around its cell's face"),
        }
    };
    for (tag, tris) in &mesh.boundary {
        for (k, &[p, q, r]) in tris.iter().enumerate() {
            let Some(&[owner]) = faces.get(&key_of(&[p, q, r])).map(Vec::as_slice) else {
                continue;
            };
            let why = if owner < mesh.tets.len() {
                let Some(&apex) = mesh.tets[owner]
                    .iter()
                    .find(|&&i| i != p && i != q && i != r)
                else {
                    continue; // a tet with every node in the triangle: reported degenerate above
                };
                match orient3d(at(p), at(q), at(r), at(apex)) {
                    Orientation::Negative => continue,
                    Orientation::Positive => "is wound inward".to_string(),
                    Orientation::Zero => format!("is coplanar with tet {owner}'s fourth node"),
                }
            } else {
                match inward(&cells[owner], &[p, q, r]) {
                    Some(why) if !inverted.contains(&owner) => why.to_string(),
                    _ => continue,
                }
            };
            violate(
                Site::Face {
                    tag: tag.clone(),
                    triangle: k,
                },
                why,
            );
        }
    }
    for (tag, quads) in &mesh.boundary_quads {
        for (k, quad) in quads.iter().enumerate() {
            let Some(&[owner]) = faces.get(&key_of(quad)).map(Vec::as_slice) else {
                continue;
            };
            if inverted.contains(&owner) {
                continue;
            }
            if let Some(why) = inward(&cells[owner], quad) {
                violate(
                    Site::Cell(owner),
                    format!("has quad {k} of face {tag:?} that {why}"),
                );
            }
        }
    }
    for (site, why) in same_side(mesh, &cells, faces, &inverted) {
        violate(site, why);
    }
}

/// Each face of exactly two cells that they do not wind oppositely, in node order, with its site. Cells of
/// positive volume that do so lie on the same side of the face, so they overlap (CR #3613), or list its nodes in
/// two different cycles. Purely topological, from each cell's outward faces: the sign that makes a cell positive
/// is the caller's, and it names in `skip` the cells that failed it. Two cells with the same nodes are a repeated
/// cell, not this.
pub(crate) fn same_side(
    mesh: &VolumeMesh,
    cells: &[Cell<'_>],
    faces: &FaceMap,
    skip: &HashSet<usize>,
) -> Vec<(Site, String)> {
    let cycle = |c: usize, key: &FaceKey| -> Option<Vec<usize>> {
        let cell = &cells[c];
        cell.faces
            .iter()
            .map(|f| f.iter().map(|&k| cell.nodes[k]).collect::<Vec<_>>())
            .find(|nodes| key_of(nodes) == *key)
    };
    let nodes = |c: usize| cells[c].nodes.iter().collect::<BTreeSet<_>>();
    let opposite = |a: &[usize], b: &[usize]| {
        let n = a.len();
        b.len() == n && (0..n).any(|s| (0..n).all(|i| b[i] == a[(s + n - i) % n]))
    };
    let mut found: Vec<(&FaceKey, usize, usize)> = faces
        .iter()
        .filter_map(|(key, owners)| {
            let &[a, b] = owners.as_slice() else {
                return None;
            };
            if skip.contains(&a) || skip.contains(&b) || opposite(&cycle(a, key)?, &cycle(b, key)?)
            {
                return None;
            }
            (nodes(a) != nodes(b)).then_some((key, a, b))
        })
        .collect();
    found.sort_unstable();
    let noun = noun(mesh);
    found
        .into_iter()
        .map(|(key, a, b)| {
            let why = format!(
                "is wound the same way by {noun}s {a} and {b}: they lie on the same side of it"
            );
            match *key_nodes(key) {
                [p, q, r] => (Site::Triangle([p, q, r]), why),
                ref quad => (
                    cell_site(mesh, b),
                    format!("has quad face {quad:?} that {why}"),
                ),
            }
        })
        .collect()
}

/// No two nodes within `COINCIDENT`, no cell repeated, no face in more than two cells. True when no violation
/// was found; a failure stops the topology checks, which assume a conforming mesh.
fn conformity(mesh: &VolumeMesh, faces: &FaceMap, report: &mut Report) -> bool {
    report.ran.push(Check::Conformity);
    let before = report.violations.len();
    let tol = COINCIDENT.length().value();
    let coord = |i: usize| {
        let n = mesh.nodes[i];
        [n.x.value(), n.y.value(), n.z.value()]
    };
    // Nodes by x: a node can only coincide with those whose x lies within `tol` of its own.
    let mut by_x: Vec<usize> = (0..mesh.nodes.len()).collect();
    by_x.sort_by(|&a, &b| coord(a)[0].total_cmp(&coord(b)[0]));
    let mut pairs = Vec::new();
    for (k, &i) in by_x.iter().enumerate() {
        let ci = coord(i);
        for &j in &by_x[k + 1..] {
            let cj = coord(j);
            if cj[0] - ci[0] >= tol {
                break;
            }
            let d2: f64 = (0..3).map(|a| (cj[a] - ci[a]).powi(2)).sum();
            if d2 < tol * tol {
                pairs.push((i.max(j), i.min(j)));
            }
        }
    }
    pairs.sort_unstable();
    for (high, low) in pairs {
        report.violations.push(Violation {
            check: Check::Conformity,
            site: Site::Node(high),
            why: format!("coincides with node {low}"),
        });
    }
    let noun = noun(mesh);
    let mut seen: HashMap<Vec<usize>, usize> = HashMap::new();
    for (c, cell) in cells(mesh).iter().enumerate() {
        let mut key = cell.nodes.to_vec();
        key.sort_unstable();
        if let Some(&first) = seen.get(&key) {
            report.violations.push(Violation {
                check: Check::Conformity,
                site: cell_site(mesh, c),
                why: format!("repeats {noun} {first}"),
            });
        } else {
            seen.insert(key, c);
        }
    }
    let mut over: Vec<(&FaceKey, &Vec<usize>)> = faces
        .iter()
        .filter(|(_, owners)| owners.len() > 2)
        .collect();
    over.sort_unstable();
    for (key, owners) in over {
        let n = owners.len();
        let (site, why) = match *key_nodes(key) {
            [a, b, c] => (Site::Triangle([a, b, c]), format!("is in {n} {noun}s")),
            ref quad => (
                cell_site(mesh, owners[2]),
                format!("has quad face {quad:?} in {n} {noun}s"),
            ),
        };
        report.violations.push(Violation {
            check: Check::Conformity,
            site,
            why,
        });
    }
    report.violations.len() == before
}

/// The tagged triangles and quads, as node sets, equal the skin (the faces in exactly one cell): a tagged
/// triangle off the skin or tagged twice is sited at its face, a tagged quad at the mesh; a skin triangle left
/// untagged at the triangle, a skin quad at its cell.
fn watertightness(mesh: &VolumeMesh, faces: &FaceMap, report: &mut Report) {
    report.ran.push(Check::Watertightness);
    let noun = noun(mesh);
    let mut tagged: HashSet<FaceKey> = HashSet::new();
    // Why tagging the face `nodes` is wrong, if it is.
    let mut tag_face = |nodes: &[usize]| -> Option<String> {
        let key = key_of(nodes);
        let owners = faces.get(&key).map_or(0, Vec::len);
        if !tagged.insert(key) {
            Some("is tagged twice".to_string())
        } else {
            (owners != 1).then(|| format!("is not on the skin (in {owners} {noun}s)"))
        }
    };
    for (tag, tris) in &mesh.boundary {
        for (k, tri) in tris.iter().enumerate() {
            if let Some(why) = tag_face(tri) {
                report.violations.push(Violation {
                    check: Check::Watertightness,
                    site: Site::Face {
                        tag: tag.clone(),
                        triangle: k,
                    },
                    why,
                });
            }
        }
    }
    for (tag, quads) in &mesh.boundary_quads {
        for (k, quad) in quads.iter().enumerate() {
            if let Some(why) = tag_face(quad) {
                report.violations.push(Violation {
                    check: Check::Watertightness,
                    site: Site::Mesh,
                    why: format!("has quad {k} of face {tag:?} that {why}"),
                });
            }
        }
    }
    let mut untagged: Vec<(&FaceKey, &Vec<usize>)> = faces
        .iter()
        .filter(|(key, owners)| owners.len() == 1 && !tagged.contains(*key))
        .collect();
    untagged.sort_unstable();
    for (key, owners) in untagged {
        let (site, why) = match *key_nodes(key) {
            [a, b, c] => (
                Site::Triangle([a, b, c]),
                "is on the skin but in no boundary face".to_string(),
            ),
            ref quad => (
                cell_site(mesh, owners[0]),
                format!("has quad face {quad:?} on the skin but in no boundary face"),
            ),
        };
        report.violations.push(Violation {
            check: Check::Watertightness,
            site,
            why,
        });
    }
}

#[cfg(test)]
mod tests {
    // oracle: property CONVENTIONS.md Meshes: signed volume > 0 for every tet, boundary triangles wound with
    // the outward normal; the expected windings below are worked by hand from the node coordinates.
    use std::collections::BTreeMap;

    use rumi_core::{Length, Point3};
    use rumi_mesh::VolumeMesh;

    use crate::{Check, Site, Validate};

    /// The checks a mesh that passes conformity runs, in order (ADR-0021).
    const FULL: [Check; 6] = [
        Check::Index,
        Check::Orientation,
        Check::Conformity,
        Check::Watertightness,
        Check::Manifoldness,
        Check::Euler,
    ];

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    fn face(tag: &str, triangle: usize) -> Site {
        Site::Face {
            tag: tag.to_string(),
            triangle,
        }
    }

    /// The unit corner tet 0..4 (0 at the origin, 1, 2, 3 on x, y, z: `0 1 2 3` is positive) with its four
    /// faces tagged; `inward` winds the z = 0 face `0 1 2`, normal +z, into the tet.
    fn corner_tet(inward: bool) -> VolumeMesh {
        let bottom = if inward { [0, 1, 2] } else { [0, 2, 1] };
        VolumeMesh {
            nodes: vec![p(0., 0., 0.), p(1., 0., 0.), p(0., 1., 0.), p(0., 0., 1.)],
            tets: vec![[0, 1, 2, 3]],
            regions: vec!["r".to_string()],
            boundary: BTreeMap::from([
                ("gmsh:1".to_string(), vec![bottom]),
                // y = 0, x = 0 and the slanted face, each wound so its normal points away from the tet.
                ("gmsh:2".to_string(), vec![[0, 1, 3], [0, 3, 2], [1, 2, 3]]),
            ]),
            ..Default::default()
        }
    }

    #[test]
    fn outward_corner_tet_passes() {
        let report = corner_tet(false).validate();
        assert_eq!(report.ran(), FULL);
        assert!(report.is_pass(), "{report}");
    }

    #[test]
    fn inward_triangle_and_inverted_tet_fail_orientation() {
        let mut mesh = corner_tet(true);
        // A second, disjoint tet with two nodes swapped: negative signed volume.
        mesh.nodes
            .extend([p(5., 0., 0.), p(6., 0., 0.), p(5., 1., 0.), p(5., 0., 1.)]);
        mesh.tets.push([4, 6, 5, 7]);
        mesh.regions.push("r".to_string());
        // Tet 1's four faces, tagged and wound outward (ADR-0021): watertightness finds nothing to add.
        mesh.boundary.insert(
            "gmsh:3".to_string(),
            vec![[4, 6, 5], [4, 5, 7], [4, 7, 6], [5, 6, 7]],
        );

        let report = mesh.validate();
        assert_eq!(report.ran(), FULL);
        let sites: Vec<(Check, &Site)> = report
            .violations()
            .iter()
            .map(|v| (v.check, &v.site))
            .collect();
        assert_eq!(
            sites,
            [
                (Check::Orientation, &Site::Tet(1)),
                (Check::Orientation, &face("gmsh:1", 0)),
            ],
            "{report}"
        );
        assert_eq!(
            report.violations()[1].to_string(),
            "orientation: face \"gmsh:1\" triangle 0 is wound inward"
        );
        assert!(!report.is_pass());
    }

    fn sites(report: &crate::Report, check: Check) -> Vec<&Site> {
        report
            .violations()
            .iter()
            .filter(|v| v.check == check)
            .map(|v| &v.site)
            .collect()
    }

    #[test]
    fn face_in_three_tets_fails_conformity() {
        // Three tets on the face 0-1-2: the corner tet and two apexes below it.
        let mut mesh = corner_tet(false);
        mesh.nodes.extend([p(0., 0., -1.), p(0., 0., -2.)]);
        mesh.tets.extend([[0, 2, 1, 4], [0, 2, 1, 5]]);
        mesh.regions.extend(["r".to_string(), "r".to_string()]);

        let report = mesh.validate();
        assert_eq!(
            sites(&report, Check::Conformity),
            [&Site::Triangle([0, 1, 2])],
            "{report}"
        );
        assert_eq!(
            report
                .violations()
                .last()
                .map(ToString::to_string)
                .as_deref(),
            Some("conformity: triangle 0-1-2 is in 3 tets")
        );
        assert!(!report.ran().contains(&Check::Watertightness), "{report}");
    }

    #[test]
    fn repeated_tet_fails_conformity() {
        let mut mesh = corner_tet(false);
        mesh.tets.push([0, 1, 2, 3]);
        mesh.regions.push("r".to_string());

        let report = mesh.validate();
        assert_eq!(
            sites(&report, Check::Conformity),
            [&Site::Tet(1)],
            "{report}"
        );
        assert_eq!(
            report
                .violations()
                .last()
                .map(ToString::to_string)
                .as_deref(),
            Some("conformity: tet 1 repeats tet 0")
        );
        assert!(!report.ran().contains(&Check::Watertightness), "{report}");
    }

    #[test]
    fn tagged_interior_face_fails_watertightness() {
        // Two tets sharing 0-1-2; the shared (interior) face is tagged beside the six skin triangles.
        let mut mesh = corner_tet(false);
        mesh.nodes.push(p(0., 0., -1.));
        mesh.tets.push([0, 2, 1, 4]);
        mesh.regions.push("r".to_string());
        mesh.boundary
            .insert("gmsh:3".to_string(), vec![[0, 1, 4], [0, 4, 2], [1, 2, 4]]);
        // corner_tet tags the shared z = 0 face as gmsh:1 triangle 0: the interior one.
        let report = mesh.validate();
        let watertight = sites(&report, Check::Watertightness);
        assert!(
            watertight.contains(&&face("gmsh:1", 0)),
            "interior face not named: {report}"
        );
        assert!(
            report.ran().contains(&Check::Watertightness),
            "watertightness did not run: {report}"
        );
        assert!(!report.is_pass());
    }

    #[test]
    fn out_of_range_index_stops_checks() {
        let mut mesh = corner_tet(true); // wound inward too: orientation must not run to say so.
        mesh.tets.push([0, 1, 2, 9]);
        mesh.boundary
            .get_mut("gmsh:2")
            .expect("corner_tet tags gmsh:2")
            .push([1, 4, 3]);

        let report = mesh.validate();
        assert_eq!(report.ran(), [Check::Index], "{report}");
        let sites: Vec<(Check, &Site)> = report
            .violations()
            .iter()
            .map(|v| (v.check, &v.site))
            .collect();
        // Tet 1 names node 9; it also has no region (regions has one entry for two tets).
        assert_eq!(
            sites,
            [
                (Check::Index, &Site::Tet(1)),
                (Check::Index, &Site::Tet(1)),
                (Check::Index, &face("gmsh:2", 3)),
            ],
            "{report}"
        );
        assert!(!report.is_pass());
    }

    #[test]
    fn extra_region_is_sited_at_last_tet() {
        let mut mesh = corner_tet(false);
        mesh.tets.push([0, 1, 2, 3]);
        mesh.regions.extend(["r".to_string(), "r".to_string()]);

        let report = mesh.validate();
        assert_eq!(report.ran(), [Check::Index], "{report}");
        let sites: Vec<(Check, &Site)> = report
            .violations()
            .iter()
            .map(|v| (v.check, &v.site))
            .collect();
        // Two tets and three regions: the site is tet 1, the last tet that exists, not tet 2.
        assert_eq!(sites, [(Check::Index, &Site::Tet(1))], "{report}");
        assert_eq!(
            report.violations()[0].to_string(),
            "index: tet 1 breaks regions parallel to tets (regions: 3, tets: 2)"
        );
    }

    #[test]
    fn out_of_range_index_skips_dihedrals() {
        // oracle: property quality.rs `dihedrals` precondition (every tet index within `nodes`) and lib.rs
        // `Validate` rustdoc: dihedrals read node indices, so an index violation leaves them unfilled.
        let mut mesh = corner_tet(false);
        mesh.tets = vec![[0, 1, 2, 9]];
        let report = mesh.validate();
        assert_eq!(report.ran(), [Check::Index]);
        assert_eq!(report.dihedral_histogram().iter().sum::<usize>(), 0);
        assert_eq!(report.min_dihedral(), None);
    }

    #[test]
    fn index_covers_boundary_mids() {
        // oracle: property ADR-0024 (`tet_mids` and `boundary_mids` hold node indices, each parallel to its
        // corner array); a mid-edge node past `nodes` or a short mids array is an index violation.
        let mut mesh = corner_tet(false);
        mesh.tet_mids = vec![[0, 1, 2, 3, 3, 9]];
        mesh.boundary_mids = BTreeMap::from([
            ("gmsh:1".to_string(), vec![[0, 1, 2]]),
            ("gmsh:2".to_string(), vec![[0, 1, 12]]),
        ]);

        let report = mesh.validate();
        assert_eq!(report.ran(), [Check::Index], "{report}");
        let sites: Vec<(Check, &Site)> = report
            .violations()
            .iter()
            .map(|v| (v.check, &v.site))
            .collect();
        // gmsh:2 has three triangles and one mids entry: the parallel break is sited at the first missing one.
        assert_eq!(
            sites,
            [
                (Check::Index, &Site::Tet(0)),
                (Check::Index, &face("gmsh:2", 0)),
                (Check::Index, &face("gmsh:2", 1)),
            ],
            "{report}"
        );
    }

    #[test]
    fn index_site_stays_in_tets_for_surplus_mids() {
        // oracle: property ADR-0024 (`tet_mids` is parallel to `tets`); a caller indexes `tets` by `Site::Tet`,
        // so a surplus mids entry reports only the parallel-length break, never a site past `tets`.
        let mut mesh = corner_tet(false);
        mesh.tet_mids = vec![[0, 1, 2, 3, 0, 1], [0, 1, 2, 3, 0, 99]];

        let report = mesh.validate();
        assert_eq!(report.ran(), [Check::Index], "{report}");
        for v in report.violations() {
            let Site::Tet(t) = v.site else { continue };
            assert!(t < 1, "site past tets: {report}");
        }
        assert!(
            report
                .violations()
                .iter()
                .any(|v| v.why.contains("parallel to tets")),
            "{report}"
        );
    }

    #[test]
    fn index_fails_boundary_tag_without_mids() {
        // oracle: property ADR-0024 (`boundary_mids` is parallel to `boundary` on a Tet10 mesh); a tag with no
        // mids entry makes `face_nodes(tag, true)` drop its mid-edge nodes, so it is an index violation.
        let mut mesh = corner_tet(false);
        mesh.boundary = BTreeMap::from([("a".to_string(), vec![[0, 2, 1]])]);
        mesh.tet_mids = vec![[0, 1, 2, 3, 3, 3]];

        let report = mesh.validate();
        assert_eq!(report.ran(), [Check::Index], "{report}");
        assert_eq!(report.violations().len(), 1, "{report}");
        assert_eq!(report.violations()[0].site, face("a", 0), "{report}");
        assert_eq!(
            report.violations()[0].to_string(),
            "index: face \"a\" triangle 0 breaks boundary_mids parallel to boundary (boundary_mids: 0, boundary: 1)"
        );
    }

    #[test]
    fn index_passes_empty_boundary_tag_without_mids() {
        // oracle: property ADR-0024 (`boundary_mids` is parallel to `boundary` on a Tet10 mesh); an empty tag
        // has nothing for mids to be parallel to, so a missing mids entry is no violation.
        let mut mesh = corner_tet(false);
        mesh.boundary = BTreeMap::from([("a".to_string(), Vec::new())]);
        mesh.tet_mids = vec![[0, 1, 2, 3, 3, 3]];

        // Index passes, so later checks run too; only Index violations matter here.
        let report = mesh.validate();
        assert!(report.ran().contains(&Check::Index), "{report}");
        assert!(
            !report.violations().iter().any(|v| v.check == Check::Index),
            "{report}"
        );
    }

    #[test]
    fn index_fails_boundary_mids_without_tet_mids() {
        // oracle: property ADR-0024 (both mid arrays are empty for a Tet4 mesh); `boundary_mids` with no
        // `tet_mids` makes `face_nodes(tag, true)` add nodes that belong to no tet.
        let mut mesh = corner_tet(false);
        mesh.boundary_mids = BTreeMap::from([("gmsh:1".to_string(), vec![[3, 3, 3]])]);

        let report = mesh.validate();
        assert_eq!(report.ran(), [Check::Index], "{report}");
        assert_eq!(report.violations().len(), 1, "{report}");
        assert_eq!(report.violations()[0].site, face("gmsh:1", 0), "{report}");
        assert!(
            report.violations()[0]
                .why
                .contains("boundary_mids on a mesh with no tet_mids"),
            "{report}"
        );
    }

    /// The unit cube (hex, nodes 0..8), a pyramid on its top face (apex 8) and a tet on each of the pyramid's
    /// y = 0 and x = 1 triangles (apexes 9 and 10), every skin face tagged outward. Cells: tets 0 and 1, hex 2,
    /// pyramid 3.
    fn joined() -> VolumeMesh {
        VolumeMesh {
            nodes: vec![
                p(0., 0., 0.),
                p(1., 0., 0.),
                p(1., 1., 0.),
                p(0., 1., 0.),
                p(0., 0., 1.),
                p(1., 0., 1.),
                p(1., 1., 1.),
                p(0., 1., 1.),
                p(0.5, 0.5, 2.),
                p(0.5, -1., 1.5),
                p(2., 0.5, 1.5),
            ],
            tets: vec![[4, 5, 8, 9], [5, 6, 8, 10]],
            hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7]],
            pyramids: vec![[4, 5, 6, 7, 8]],
            regions: ["t", "t", "h", "p"].map(String::from).to_vec(),
            boundary: BTreeMap::from([
                ("pyramid".to_string(), vec![[6, 7, 8], [7, 4, 8]]),
                (
                    "tets".to_string(),
                    vec![
                        [5, 8, 9],
                        [8, 4, 9],
                        [4, 5, 9],
                        [6, 8, 10],
                        [8, 5, 10],
                        [5, 6, 10],
                    ],
                ),
            ]),
            boundary_quads: BTreeMap::from([(
                "hex".to_string(),
                vec![
                    [0, 3, 2, 1],
                    [0, 1, 5, 4],
                    [1, 2, 6, 5],
                    [2, 3, 7, 6],
                    [3, 0, 4, 7],
                ],
            )]),
            ..Default::default()
        }
    }

    /// [`joined`] with its tets as Tet10: mid-edge nodes on their nine edges, and on the faces of the tet tag
    /// alone. The pyramid has none.
    fn joined_tet10() -> VolumeMesh {
        let mut mesh = joined();
        let mut mids = BTreeMap::new();
        let mut mid = |nodes: &mut Vec<Point3>, a: usize, b: usize| {
            *mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (u, v) = (nodes[a], nodes[b]);
                nodes.push(p(
                    (u.x.value() + v.x.value()) / 2.,
                    (u.y.value() + v.y.value()) / 2.,
                    (u.z.value() + v.z.value()) / 2.,
                ));
                nodes.len() - 1
            })
        };
        for t in mesh.tets.clone() {
            let edges = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];
            let row = edges.map(|(i, j)| mid(&mut mesh.nodes, t[i], t[j]));
            mesh.tet_mids.push(row);
        }
        let rows = mesh.boundary["tets"]
            .clone()
            .iter()
            .map(|t| [(0, 1), (1, 2), (2, 0)].map(|(i, j)| mid(&mut mesh.nodes, t[i], t[j])))
            .collect();
        mesh.boundary_mids.insert("tets".to_string(), rows);
        mesh
    }

    #[test]
    fn a_hex_a_pyramid_and_two_tets_pass() {
        // oracle: property the closed cell complex is conforming and positively oriented by construction, with
        // linear and with quadratic tets (ADR-0106).
        for mesh in [joined(), joined_tet10()] {
            let report = mesh.validate();
            assert_eq!(report.ran(), FULL, "{report}");
            assert!(report.is_pass(), "{report}");
            let cells = crate::validate_cells(&mesh);
            assert_eq!(cells.ran(), [Check::CellJacobian, Check::CellFaces]);
            assert!(cells.is_pass(), "{cells}");
        }
    }

    #[test]
    fn an_inverted_pyramid_is_named() {
        // oracle: property two base nodes swapped turns the pyramid inside out: negative at every base corner.
        let mut mesh = joined();
        mesh.pyramids = vec![[4, 7, 6, 5, 8]];
        let report = mesh.validate();
        assert_eq!(
            sites(&report, Check::Orientation),
            [&Site::Cell(3)],
            "{report}"
        );
        let cells = crate::validate_cells(&mesh);
        assert_eq!(
            sites(&cells, Check::CellJacobian),
            [&Site::Cell(3)],
            "{cells}"
        );

        // The apex below the base at one corner only: the base is folded out of its plane past the apex.
        let mut folded = joined();
        folded.nodes[6] = p(1., 1., 3.5);
        let report = folded.validate();
        assert!(
            sites(&report, Check::Orientation).contains(&&Site::Cell(3)),
            "{report}"
        );

        // A pyramid's triangle wound inward, listed with the apex second.
        let mut inward = joined();
        inward.boundary.get_mut("pyramid").expect("tagged")[0] = [6, 8, 7];
        let report = inward.validate();
        assert_eq!(
            sites(&report, Check::Orientation),
            [&face("pyramid", 0)],
            "{report}"
        );
    }

    #[test]
    fn a_missing_pyramid_is_named() {
        // oracle: property without the pyramid, the hex's top quad and the tets' two triangles against it are
        // untagged skin, and the pyramid's two tagged triangles are faces of no cell.
        let mut mesh = joined();
        mesh.pyramids.clear();
        mesh.regions.pop();
        let report = mesh.validate();
        assert_eq!(
            sites(&report, Check::Watertightness),
            [
                &face("pyramid", 0),
                &face("pyramid", 1),
                &Site::Cell(2),
                &Site::Triangle([4, 5, 8]),
                &Site::Triangle([5, 6, 8]),
            ],
            "{report}"
        );
        assert!(!crate::validate_cells(&mesh).is_pass());
    }

    #[test]
    fn two_cells_on_the_same_side_of_a_face_are_named() {
        // oracle: property two cells of positive volume on opposite sides of a shared face wind it oppositely;
        // each mesh here puts both on one side, so they overlap (CR #3613).
        let shared = |mesh: &VolumeMesh, check: Check, site: Site| {
            for report in [mesh.validate(), crate::validate_cells(mesh)] {
                if report.ran().is_empty() {
                    continue; // validate_cells on tets alone
                }
                let check = if report.ran().contains(&Check::CellFaces) {
                    Check::CellFaces
                } else {
                    check
                };
                let found: Vec<_> = (report.violations().iter())
                    .filter(|v| v.why.contains("same side"))
                    .map(|v| (v.check, v.site.clone()))
                    .collect();
                assert_eq!(found, [(check, site.clone())], "{report}");
            }
        };
        // Tet and tet: a second apex above the face 0 1 2.
        let mut tets = corner_tet(false);
        tets.nodes.push(p(0.2, 0.2, 0.5));
        tets.tets.push([0, 1, 2, 4]);
        tets.regions.push("r".to_string());
        shared(&tets, Check::Orientation, Site::Triangle([0, 1, 2]));
        // Hex and pyramid: the pyramid on the cube's top quad points down, into the cube.
        let mut quad = joined();
        quad.tets.clear();
        quad.boundary.clear();
        quad.regions = vec!["h".to_string(), "p".to_string()];
        quad.nodes[8] = p(0.5, 0.5, 0.5);
        quad.pyramids = vec![[4, 7, 6, 5, 8]];
        shared(&quad, Check::Orientation, Site::Cell(1));
        // Pyramid and tet: the first tet's apex inside the pyramid, so it lists the face the other way.
        let mut tri = joined();
        tri.nodes[9] = p(0.5, 0.5, 1.25);
        tri.tets[0] = [5, 4, 8, 9];
        shared(&tri, Check::Orientation, Site::Triangle([4, 5, 8]));
    }
}
