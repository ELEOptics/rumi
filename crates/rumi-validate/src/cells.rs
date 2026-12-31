//! The hex and wedge checks (spec E4-13, row AW; ADR-0058): `Check::CellJacobian` and `Check::CellFaces` over a
//! mesh's Hex8 and Wedge6 cells. Not in `Check::ALL`, which stays the six volume-mesh checks (ADR-0021): a tet-only mesh
//! never runs them.

use std::collections::{BTreeMap, BTreeSet};

use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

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

/// The six faces of a Hex8 and the five of a Wedge6, by local index, each listed around its boundary
/// (`validate_cells` compares corner sets only, not the winding).
pub(crate) const HEX_FACES: [&[usize]; 6] = [
    &[0, 1, 2, 3],
    &[4, 5, 6, 7],
    &[0, 1, 5, 4],
    &[1, 2, 6, 5],
    &[2, 3, 7, 6],
    &[3, 0, 4, 7],
];
pub(crate) const WEDGE_FACES: [&[usize]; 5] = [
    &[0, 1, 2],
    &[3, 4, 5],
    &[0, 1, 4, 3],
    &[1, 2, 5, 4],
    &[2, 0, 3, 5],
];

/// Runs `Check::CellJacobian`, then `Check::CellFaces`, on `mesh`'s hexes and wedges. Cell `i` in a site is
/// ADR-0058's cell order (tets, then hexes, then wedges). A mesh of tets alone runs no check, so it is not a
/// pass. A mesh with pyramids is a `CellFaces` violation and nothing else is checked. Indices out of `nodes` are
/// left to the index check: such a cell is skipped here.
///
/// - `CellJacobian`: at every corner of every cell, the corner's three edges are right-handed, decided exactly by
///   `orient3d` (ADR-0007); a negative or zero one names the cell.
/// - `CellFaces`: no hex or wedge repeats another's nodes; no face (as a node set) is in more than two cells, tets
///   included; the faces of exactly one cell are exactly the tagged boundary faces (`boundary` and
///   `boundary_quads`), each once, a hex's or wedge's wound outward unless `CellJacobian` failed its cell (a node of its cell off the face is below the
///   plane of its first three corners, by `orient3d`); and every edge of the tagged boundary is in exactly two
///   tagged faces.
pub fn validate_cells(mesh: &VolumeMesh) -> Report {
    let mut report = Report::default();
    if mesh.is_all_tets() {
        return report;
    }
    if !mesh.pyramids.is_empty() {
        report.ran.push(Check::CellFaces);
        report.violations.push(Violation {
            check: Check::CellFaces,
            site: Site::Mesh,
            why: "has pyramids, which are not checked yet".to_string(),
        });
        return report;
    }
    let n = mesh.nodes.len();
    let in_range = |cell: &[usize]| cell.iter().all(|&v| v < n);
    let first_hex = mesh.tets.len();
    let first_wedge = first_hex + mesh.hexes.len();

    report.ran.push(Check::CellJacobian);
    // Cells with a corner that is not positive: their faces' winding is not checked (their inside is undefined).
    let mut inverted = BTreeSet::new();
    let cells = mesh
        .hexes
        .iter()
        .enumerate()
        .map(|(i, c)| (first_hex + i, &c[..], &HEX_CORNERS[..]))
        .chain(
            mesh.wedges
                .iter()
                .enumerate()
                .map(|(i, c)| (first_wedge + i, &c[..], &WEDGE_CORNERS[..])),
        );
    for (id, cell, corners) in cells {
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
        .chain(mesh.wedges.iter().map(|c| (&c[..], &WEDGE_FACES[..])));
    // A node of the hex or wedge each face belongs to that is not on the face: on the cell's side of it.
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
