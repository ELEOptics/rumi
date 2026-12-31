//! The constrained Delaunay check (E4-02): every face of two tets that is not a boundary face is locally
//! Delaunay. Not in `Check::ALL` (ADR-0021): Gmsh's meshes need not be Delaunay.

use std::collections::{BTreeMap, BTreeSet};

use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, insphere};

use crate::{Check, Report, Site, Violation};

/// The three corners of `t` other than the one at position `opp`.
fn face_opposite(t: &[usize; 4], opp: usize) -> [usize; 3] {
    let mut out = [0; 3];
    let mut k = 0;
    for (j, &v) in t.iter().enumerate() {
        if j != opp {
            out[k] = v;
            k += 1;
        }
    }
    out
}

fn sorted(mut f: [usize; 3]) -> [usize; 3] {
    f.sort_unstable();
    f
}

/// Runs `Check::ConstrainedDelaunay` on `mesh`: for each face shared by two tets and absent from the tagged
/// boundary, the opposite vertex of the second tet is not strictly inside the first tet's circumsphere
/// (`insphere`; cospherical passes). Tets must be positively oriented and indices in range (`Check::Index`,
/// `Check::Orientation`). A mesh with no tets runs no check, so it does not read as a pass.
pub fn constrained_delaunay(mesh: &VolumeMesh) -> Report {
    let mut report = Report::default();
    if !mesh.pyramids.is_empty() {
        report.ran.push(Check::ConstrainedDelaunay);
        report.violations.push(Violation {
            check: Check::ConstrainedDelaunay,
            site: Site::Mesh,
            why: "has pyramids, which are not checked".to_string(),
        });
        return report;
    }
    if mesh.tets.is_empty() {
        return report;
    }
    report.ran.push(Check::ConstrainedDelaunay);
    let walls: BTreeSet<[usize; 3]> = mesh
        .boundary
        .values()
        .flatten()
        .map(|&f| sorted(f))
        .collect();
    // Face (sorted corners) -> the tets on it, each with its opposite vertex.
    let mut faces: BTreeMap<[usize; 3], Vec<(usize, usize)>> = BTreeMap::new();
    for (ti, t) in mesh.tets.iter().enumerate() {
        for opp in 0..4 {
            let f = sorted(face_opposite(t, opp));
            faces.entry(f).or_default().push((ti, t[opp]));
        }
    }
    for (f, on) in &faces {
        if walls.contains(f) {
            continue;
        }
        if let [(t0, _), (_, d1)] = on[..] {
            let [a, b, c, d] = mesh.tets[t0].map(|i| mesh.nodes[i]);
            if insphere(a, b, c, d, mesh.nodes[d1]) == Orientation::Positive {
                report.violations.push(Violation {
                    check: Check::ConstrainedDelaunay,
                    site: Site::Triangle(*f),
                    why: format!("has vertex {d1} strictly inside the circumsphere of tet {t0}"),
                });
            }
        }
    }
    report
}
