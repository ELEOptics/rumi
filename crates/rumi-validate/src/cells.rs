//! The hex, wedge and pyramid checks (spec E4-13, row AW; ADR-0058, ADR-0106): `Check::CellJacobian` and
//! `Check::CellFaces` over a mesh's Hex8, Wedge6 and Pyramid5 cells. Not in `Check::ALL`, which stays the six volume-mesh checks (ADR-0021): a tet-only mesh
//! never runs them.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

use crate::mesh::{cells, face_map, same_side};
use crate::{Check, Report, Site, Violation};

/// Each Hex8 corner and its three edge neighbours, right-handed on ADR-0058's winding (face 0-1-2-3
/// counter-clockwise seen from 4-5-6-7): a bottom corner `k` takes `k + 1`, `k - 1` and `k + 4`, a top corner
/// `4 + k` takes `4 + (k - 1)`, `4 + (k + 1)` and `k` (indices mod 4 within a face).
pub(crate) const HEX_CORNERS: [[usize; 4]; 8] = [
    [0, 1, 3, 4],
    [1, 2, 0, 5],
    [2, 3, 1, 6],
    [3, 0, 2, 7],
    [4, 7, 5, 0],
    [5, 4, 6, 1],
    [6, 5, 7, 2],
    [7, 6, 4, 3],
];

/// Each Wedge6 corner and its three edge neighbours, as [`HEX_CORNERS`] on a triangle (0-1-2 counter-clockwise
/// seen from 3-4-5).
pub(crate) const WEDGE_CORNERS: [[usize; 4]; 6] = [
    [0, 1, 2, 3],
    [1, 2, 0, 4],
    [2, 0, 1, 5],
    [3, 5, 4, 0],
    [4, 3, 5, 1],
    [5, 4, 3, 2],
];

/// Each base corner of a Pyramid5 and its three edge neighbours, as [`HEX_CORNERS`] on the base 0-1-2-3 with the
/// apex 4 above every corner. Positive at all four, the pyramid is positive everywhere below its apex: it is the
/// hex with its top in one node, whose Jacobian determinant is `(1 - t)²` times a function bilinear in the base
/// coordinates with these corner values.
pub(crate) const PYRAMID_CORNERS: [[usize; 4]; 4] =
    [[0, 1, 3, 4], [1, 2, 0, 4], [2, 3, 1, 4], [3, 0, 2, 4]];

/// The six faces of a Hex8 and the five of a Wedge6 and of a Pyramid5, by local index, each wound outward of a
/// positive cell.
pub(crate) const HEX_FACES: [&[usize]; 6] = [
    &[0, 3, 2, 1],
    &[4, 5, 6, 7],
    &[0, 1, 5, 4],
    &[1, 2, 6, 5],
    &[2, 3, 7, 6],
    &[3, 0, 4, 7],
];
pub(crate) const WEDGE_FACES: [&[usize]; 5] = [
    &[0, 2, 1],
    &[3, 4, 5],
    &[0, 1, 4, 3],
    &[1, 2, 5, 4],
    &[2, 0, 3, 5],
];
pub(crate) const PYRAMID_FACES: [&[usize]; 5] = [
    &[0, 3, 2, 1],
    &[0, 1, 4],
    &[1, 2, 4],
    &[2, 3, 4],
    &[3, 0, 4],
];

/// Runs `Check::CellJacobian`, then `Check::CellFaces`, on `mesh`'s hexes, wedges and pyramids. Cell `i`
/// in a site is ADR-0058's cell order (tets, then hexes, then wedges, then pyramids). A mesh of tets alone runs no
/// check, so it is not a pass. Indices out of `nodes` are
/// left to the index check: such a cell is skipped here.
///
/// - `CellJacobian`: at every corner of every hex and wedge, and every base corner of every pyramid, the corner's
///   three edges are right-handed, decided exactly by `orient3d` (ADR-0007); a negative or zero one names the cell.
/// - `CellFaces`: no hex, wedge or pyramid repeats another's nodes; no face (as a node set) is in more than two
///   cells, tets included; the two cells of a shared face wind it oppositely, unless one is not positive, so that
///   they lie on opposite sides of it (CR #3613); the faces of exactly one cell are exactly the tagged boundary
///   faces (`boundary` and `boundary_quads`), each once, a hex's, wedge's or pyramid's wound outward unless
///   `CellJacobian` failed its cell (a node of its cell off the face is below the plane of its first three
///   corners, by `orient3d`); and every edge of the tagged boundary is in exactly two tagged faces.
pub fn validate_cells(mesh: &VolumeMesh) -> Report {
    let mut report = Report::default();
    if mesh.is_all_tets() {
        return report;
    }
    let n = mesh.nodes.len();
    let in_range = |cell: &[usize]| cell.iter().all(|&v| v < n);
    let first_hex = mesh.tets.len();
    let first_wedge = first_hex + mesh.hexes.len();
    let first_pyramid = first_wedge + mesh.wedges.len();

    report.ran.push(Check::CellJacobian);
    // Cells with a corner that is not positive: their faces' winding is not checked (their inside is undefined).
    let mut inverted = BTreeSet::new();
    let jacobians = mesh
        .hexes
        .iter()
        .enumerate()
        .map(|(i, c)| (first_hex + i, &c[..], &HEX_CORNERS[..]))
        .chain(
            mesh.wedges
                .iter()
                .enumerate()
                .map(|(i, c)| (first_wedge + i, &c[..], &WEDGE_CORNERS[..])),
        )
        .chain(
            mesh.pyramids
                .iter()
                .enumerate()
                .map(|(i, c)| (first_pyramid + i, &c[..], &PYRAMID_CORNERS[..])),
        );
    for (id, cell, corners) in jacobians {
        if !in_range(cell) {
            continue;
        }
        let at = |k: usize| mesh.nodes[cell[k]];
        let bad = corners
            .iter()
            .find(|[c, a, b, d]| orient3d(at(*c), at(*a), at(*b), at(*d)) != Orientation::Positive);
        if let Some([c, ..]) = bad {
            inverted.insert(id);
            report.violations.push(Violation {
                check: Check::CellJacobian,
                site: Site::Cell(id),
                why: format!("has a Jacobian that is not positive at its corner {c}"),
            });
        }
    }

    report.ran.push(Check::CellFaces);
    let key = |face: &[usize]| face.iter().copied().collect::<BTreeSet<usize>>();
    let mut uses: BTreeMap<BTreeSet<usize>, usize> = BTreeMap::new();
    for tet in mesh.tets.iter().filter(|t| in_range(&t[..])) {
        for skip in 0..4 {
            let face: Vec<usize> = (0..4).filter(|&k| k != skip).map(|k| tet[k]).collect();
            *uses.entry(key(&face)).or_default() += 1;
        }
    }
    let local = mesh
        .hexes
        .iter()
        .map(|c| (&c[..], &HEX_FACES[..]))
        .chain(mesh.wedges.iter().map(|c| (&c[..], &WEDGE_FACES[..])))
        .chain(mesh.pyramids.iter().map(|c| (&c[..], &PYRAMID_FACES[..])));
    // A node of the hex, wedge or pyramid each face belongs to that is not on the face: on the cell's side of it.
    let mut inner: BTreeMap<BTreeSet<usize>, usize> = BTreeMap::new();
    let mut cell_sets: BTreeMap<BTreeSet<usize>, usize> = BTreeMap::new();
    let mut repeated = Vec::new();
    for (id, (cell, faces)) in local.enumerate() {
        if !in_range(cell) {
            continue;
        }
        if let Some(first) = cell_sets.insert(key(cell), first_hex + id) {
            repeated.push((first_hex + id, first));
        }
        for face in faces {
            let nodes: Vec<usize> = face.iter().map(|&k| cell[k]).collect();
            let set = key(&nodes);
            if inverted.contains(&(first_hex + id)) {
                *uses.entry(set).or_default() += 1;
                continue;
            }
            if let Some(&off) = cell.iter().find(|v| !set.contains(v)) {
                inner.insert(set.clone(), off);
            }
            *uses.entry(set).or_default() += 1;
        }
    }
    // Winding between two cells: not read off a cell that has a node out of range or is not positive (a tet has no
    // `CellJacobian`, so its sign is taken here).
    let all = cells(mesh);
    let skip: HashSet<usize> = all
        .iter()
        .enumerate()
        .filter(|(id, cell)| {
            !in_range(cell.nodes)
                || inverted.contains(id)
                || (*id < first_hex && {
                    let at = |k: usize| mesh.nodes[cell.nodes[k]];
                    orient3d(at(0), at(1), at(2), at(3)) != Orientation::Positive
                })
        })
        .map(|(id, _)| id)
        .collect();
    let mut violate = |site: Site, why: String| {
        report.violations.push(Violation {
            check: Check::CellFaces,
            site,
            why,
        });
    };
    for (cell, first) in repeated {
        violate(
            Site::Cell(cell),
            format!("repeats the nodes of cell {first}"),
        );
    }
    for (face, &count) in &uses {
        if count > 2 {
            violate(Site::Mesh, format!("has face {face:?} in {count} cells"));
        }
    }
    for (site, why) in same_side(mesh, &all, &face_map(mesh), &skip) {
        violate(site, why);
    }
    let mut tagged: BTreeMap<BTreeSet<usize>, &str> = BTreeMap::new();
    let mut edges: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let faces = mesh
        .boundary
        .iter()
        .flat_map(|(tag, ts)| ts.iter().map(move |t| (tag.as_str(), t.to_vec())))
        .chain(
            mesh.boundary_quads
                .iter()
                .flat_map(|(tag, qs)| qs.iter().map(move |q| (tag.as_str(), q.to_vec()))),
        );
    for (tag, face) in faces {
        let set = key(&face);
        if let Some(other) = tagged.insert(set.clone(), tag) {
            violate(
                Site::Mesh,
                format!("has face {set:?} tagged twice ({other:?} and {tag:?})"),
            );
        }
        if uses.get(&set) != Some(&1) {
            violate(
                Site::Mesh,
                format!("tags face {set:?} ({tag:?}), which is not the face of exactly one cell"),
            );
        } else if let Some(&off) = inner.get(&set) {
            // Outward (CONVENTIONS.md): the cell's own node off the face is below its first three corners.
            let at = |i: usize| mesh.nodes[i];
            if face.iter().all(|&v| v < n)
                && orient3d(at(face[0]), at(face[1]), at(face[2]), at(off)) != Orientation::Negative
            {
                violate(Site::Mesh, format!("winds face {set:?} ({tag:?}) inward"));
            }
        }
        for k in 0..face.len() {
            let (a, b) = (face[k], face[(k + 1) % face.len()]);
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    for (face, _) in uses.iter().filter(|(_, c)| **c == 1) {
        if !tagged.contains_key(face) {
            violate(
                Site::Mesh,
                format!("leaves face {face:?} of one cell on no tag"),
            );
        }
    }
    for ((a, b), count) in edges {
        if count != 2 {
            violate(
                Site::Edge(a, b),
                format!("is in {count} tagged boundary faces, not 2"),
            );
        }
    }
    report
}
