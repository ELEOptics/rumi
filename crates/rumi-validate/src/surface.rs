//! The `SurfaceMesh` checks: closed manifold and coincident nodes, then orientation and Euler per shell.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rumi_core::Point3;
use rumi_core::tolerance::COINCIDENT;
use rumi_mesh::SurfaceMesh;
use rumi_predicates::{Orientation, orient3d};

use crate::{Check, Report, Site, Violation};

/// The checks of [`Validate for SurfaceMesh`](crate::Validate): closed manifold and coincident nodes always;
/// orientation and Euler only if the surface is closed and manifold, since both assume it.
pub(crate) fn validate(mesh: &SurfaceMesh) -> Report {
    let mut report = Report::default();
    if mesh.boundary.values().all(Vec::is_empty) {
        return report;
    }
    let closed = closed_manifold(mesh, &mut report);
    if closed {
        orientation(mesh, &mut report);
    }
    coincident(mesh, &mut report);
    if closed {
        euler(mesh, &mut report);
    }
    report
}

fn push(report: &mut Report, check: Check, site: Site, why: String) {
    report.violations.push(Violation { check, site, why });
}

/// Every triangle, in face-tag order.
fn triangles(mesh: &SurfaceMesh) -> impl Iterator<Item = [usize; 3]> + '_ {
    mesh.boundary.values().flatten().copied()
}

/// The face tags of each shell; the mesh's whole boundary as one shell when `shells` is empty.
fn shells(mesh: &SurfaceMesh) -> Vec<Vec<[usize; 3]>> {
    if mesh.shells.is_empty() {
        return vec![triangles(mesh).collect()];
    }
    mesh.shells
        .iter()
        .map(|tags| {
            tags.iter()
                .filter_map(|t| mesh.boundary.get(t))
                .flatten()
                .copied()
                .collect()
        })
        .collect()
}

/// Each undirected edge is in exactly two triangles, one traversing it each way. A triangle index out of
/// range or a triangle with a repeated node is reported and ends the check (the rest assumes valid indices).
/// True when no violation was found.
fn closed_manifold(mesh: &SurfaceMesh, report: &mut Report) -> bool {
    report.ran.push(Check::ClosedManifold);
    let before = report.violations.len();
    let n = mesh.nodes.len();
    for tri in triangles(mesh) {
        if let Some(i) = tri.iter().find(|&&i| i >= n) {
            push(
                report,
                Check::ClosedManifold,
                Site::Triangle(tri),
                format!("names node {i}, out of range ({n} nodes)"),
            );
        } else if tri[0] == tri[1] || tri[1] == tri[2] || tri[0] == tri[2] {
            push(
                report,
                Check::ClosedManifold,
                Site::Triangle(tri),
                "repeats a node".to_string(),
            );
        }
    }
    if report.violations.len() > before {
        return false;
    }
    // Per undirected edge (low, high): how many triangles traverse it low -> high and high -> low.
    let mut edges: BTreeMap<[usize; 2], [usize; 2]> = BTreeMap::new();
    for [a, b, c] in triangles(mesh) {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let count = edges.entry([u.min(v), u.max(v)]).or_default();
            count[usize::from(u > v)] += 1;
        }
    }
    for ([u, v], [fwd, back]) in edges {
        if (fwd, back) != (1, 1) {
            push(
                report,
                Check::ClosedManifold,
                Site::Edge(u, v),
                format!(
                    "is in {} triangles ({fwd} low to high, {back} high to low), not one each way",
                    fwd + back
                ),
            );
        }
    }
    report.violations.len() == before
}

/// The signed volume of each shell is positive. Each triangle with the shell's first node is a tet whose
/// sign is the exact `orient3d` and whose size is its determinant; a closed, consistently wound shell sums
/// to its enclosed volume, positive when wound outward.
fn orientation(mesh: &SurfaceMesh, report: &mut Report) {
    report.ran.push(Check::SurfaceOrientation);
    for tris in shells(mesh) {
        let Some(&[r, ..]) = tris.first() else {
            continue;
        };
        let origin = mesh.nodes[r];
        let mut volume = 0.0;
        for &[a, b, c] in &tris {
            let (pa, pb, pc) = (mesh.nodes[a], mesh.nodes[b], mesh.nodes[c]);
            let sign = match orient3d(origin, pa, pb, pc) {
                Orientation::Positive => 1.0,
                Orientation::Negative => -1.0,
                Orientation::Zero => continue,
            };
            volume += sign * triple(origin, pa, pb, pc).abs() / 6.0;
        }
        if volume <= 0.0 {
            push(
                report,
                Check::SurfaceOrientation,
                Site::Triangle(tris[0]),
                "is in a shell of non-positive signed volume (wound inward)".to_string(),
            );
        }
    }
}

/// `(b - a) x (c - a) . (d - a)` in mm^3, in floating point: only its magnitude is used.
fn triple(a: Point3, b: Point3, c: Point3, d: Point3) -> f64 {
    let v = |p: Point3| {
        [
            p.x.value() - a.x.value(),
            p.y.value() - a.y.value(),
            p.z.value() - a.z.value(),
        ]
    };
    let (u, w, x) = (v(b), v(c), v(d));
    u[0] * (w[1] * x[2] - w[2] * x[1]) - u[1] * (w[0] * x[2] - w[2] * x[0])
        + u[2] * (w[0] * x[1] - w[1] * x[0])
}

/// No two nodes within `COINCIDENT`: a spatial hash with cells `COINCIDENT` wide, each node compared with the
/// nodes of the 27 cells around its own.
fn coincident(mesh: &SurfaceMesh, report: &mut Report) {
    report.ran.push(Check::SurfaceCoincident);
    let tol = COINCIDENT.length().value();
    let coord = |i: usize| {
        let n = mesh.nodes[i];
        [n.x.value(), n.y.value(), n.z.value()]
    };
    let cell = |c: [f64; 3]| c.map(|x| (x / tol).floor() as i64);
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for i in 0..mesh.nodes.len() {
        grid.entry(cell(coord(i))).or_default().push(i);
    }
    let mut pairs = BTreeSet::new();
    for i in 0..mesh.nodes.len() {
        let (ci, k) = (coord(i), cell(coord(i)));
        for d in 0..27_i64 {
            let key = [k[0] + d % 3 - 1, k[1] + d / 3 % 3 - 1, k[2] + d / 9 - 1];
            for &j in grid.get(&key).into_iter().flatten().filter(|&&j| j < i) {
                let cj = coord(j);
                let d2: f64 = (0..3).map(|a| (cj[a] - ci[a]).powi(2)).sum();
                if d2 < tol * tol {
                    pairs.insert((i, j));
                }
            }
        }
    }
    for (high, low) in pairs {
        push(
            report,
            Check::SurfaceCoincident,
            Site::Node(high),
            format!("coincides with node {low}"),
        );
    }
}

/// Per shell, V - E + F = 2 (1 - genus), the genus from `mesh.genus` (0 when absent), counted in integers over the nodes, undirected edges and triangles the shell has.
fn euler(mesh: &SurfaceMesh, report: &mut Report) {
    report.ran.push(Check::SurfaceEuler);
    for (i, tris) in shells(mesh).into_iter().enumerate() {
        let genus = mesh.genus.get(i).copied().unwrap_or(0);
        let want = 2 * (1 - i64::from(genus));
        let Some(&first) = tris.first() else {
            continue;
        };
        let nodes: BTreeSet<usize> = tris.iter().flatten().copied().collect();
        let edges: BTreeSet<[usize; 2]> = tris
            .iter()
            .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
            .map(|(u, v)| [u.min(v), u.max(v)])
            .collect();
        let chi = nodes.len() as i64 - edges.len() as i64 + tris.len() as i64;
        if chi != want {
            push(
                report,
                Check::SurfaceEuler,
                Site::Triangle(first),
                format!(
                    "is in a shell with V - E + F = {} - {} + {} = {chi}, but genus {genus} needs {want}",
                    nodes.len(),
                    edges.len(),
                    tris.len()
                ),
            );
        }
    }
}
