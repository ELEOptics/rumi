//! Dihedral angles of the tets: a quality measure from `f64` face normals, not a topological decision
//! (ADR-0007 covers orientation, in-circle, in-sphere and intersection side only).

use rumi_mesh::VolumeMesh;

use crate::{DIHEDRAL_BINS, Dihedral, Report};

pub(crate) type V3 = [f64; 3];

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The unit normal of the face of `p` opposite vertex `k`, pointing away from vertex `k`. `None` when the
/// face has no area or a coordinate is not finite.
fn outward_normal(p: &[V3; 4], k: usize) -> Option<V3> {
    if SCRATCH_OLD.with(|c| c.get()) {
        return outward_normal_old(p, k);
    }
    let [i, j, l] = match k {
        0 => [1, 2, 3],
        1 => [0, 2, 3],
        2 => [0, 1, 3],
        _ => [0, 1, 2],
    };
    // SCRATCH (#3318): one orientation for the whole tet. For a positive tet the faces opposite 0 and 2, so
    // ordered, wind outward and those opposite 1 and 3 inward; a negative tet has all four the other way, which
    // leaves every acos(-n_k . n_l) the same. No per-face side test.
    let mut n = cross(sub(p[j], p[i]), sub(p[l], p[i]));
    if k % 2 == 1 {
        n = [-n[0], -n[1], -n[2]];
    }
    let len = dot(n, n).sqrt();
    (len > 0.0 && len.is_finite()).then(|| [n[0] / len, n[1] / len, n[2] / len])
}

thread_local! {
    /// SCRATCH (#3318): measure with the per-face side test, as on main.
    pub(crate) static SCRATCH_OLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// SCRATCH (#3318): main's normal, oriented per face by an `f64` side test.
fn outward_normal_old(p: &[V3; 4], k: usize) -> Option<V3> {
    let [i, j, l] = match k {
        0 => [1, 2, 3],
        1 => [0, 2, 3],
        2 => [0, 1, 3],
        _ => [0, 1, 2],
    };
    let mut n = cross(sub(p[j], p[i]), sub(p[l], p[i]));
    if dot(n, sub(p[k], p[i])) > 0.0 {
        n = [-n[0], -n[1], -n[2]];
    }
    let len = dot(n, n).sqrt();
    (len > 0.0 && len.is_finite()).then(|| [n[0] / len, n[1] / len, n[2] / len])
}

/// The six interior dihedral angles of a tet, in radians, one per edge; `None` when a face is degenerate.
/// The angle at the edge shared by the faces opposite `k` and `l` is `pi - angle(n_k, n_l)` for outward
/// normals, i.e. `acos(-n_k . n_l)`.
pub(crate) fn tet_dihedrals(p: &[V3; 4]) -> Option<[f64; 6]> {
    let n = [
        outward_normal(p, 0)?,
        outward_normal(p, 1)?,
        outward_normal(p, 2)?,
        outward_normal(p, 3)?,
    ];
    let mut out = [0.0; 6];
    let mut slot = 0;
    for k in 0..4 {
        for l in (k + 1)..4 {
            out[slot] = (-dot(n[k], n[l])).clamp(-1.0, 1.0).acos();
            slot += 1;
        }
    }
    Some(out)
}

/// Fills the report's dihedral histogram and range from every tet of `mesh` whose faces all have area.
/// Every tet index must be within `nodes` (the index check). A mesh whose tets are all degenerate leaves the
/// histogram empty and the range `None`.
pub(crate) fn dihedrals(mesh: &VolumeMesh, report: &mut Report) {
    let at = |i: usize| {
        let p = mesh.nodes[i];
        [p.x.value(), p.y.value(), p.z.value()]
    };
    let mut hist = vec![0usize; DIHEDRAL_BINS];
    let mut range: Option<(f64, f64)> = None;
    for &[a, b, c, d] in &mesh.tets {
        let Some(angles) = tet_dihedrals(&[at(a), at(b), at(c), at(d)]) else {
            continue;
        };
        for angle in angles {
            let bin = ((angle.to_degrees() / 10.0) as usize).min(DIHEDRAL_BINS - 1);
            hist[bin] += 1;
            range = Some(range.map_or((angle, angle), |(lo, hi)| (lo.min(angle), hi.max(angle))));
        }
    }
    if let Some((lo, hi)) = range {
        report.dihedral_histogram = hist;
        report.dihedral_range = Some((Dihedral::new(lo), Dihedral::new(hi)));
    }
}

#[cfg(test)]
mod tests {
    use rumi_core::{Length, Point3};

    use super::*;

    #[test]
    fn right_angle_dihedral_bin() {
        // oracle: closed form. The trirectangular corner tet has three 90 deg dihedrals (bin 9, [90, 100))
        // and three arccos(1/sqrt(3)) = 54.7356 deg (bin 5).
        let pt = |x, y, z| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mesh = VolumeMesh {
            nodes: vec![
                pt(0., 0., 0.),
                pt(1., 0., 0.),
                pt(0., 1., 0.),
                pt(0., 0., 1.),
            ],
            tets: vec![[0, 1, 2, 3]],
            regions: vec!["gmsh:1".to_string()],
            ..VolumeMesh::default()
        };
        let mut report = Report::default();
        dihedrals(&mesh, &mut report);
        let hist = report.dihedral_histogram();
        assert_eq!(hist.len(), DIHEDRAL_BINS);
        assert_eq!(hist[9], 3, "{hist:?}");
        assert_eq!(hist[5], 3, "{hist:?}");
        assert_eq!(hist.iter().sum::<usize>(), 6);
        assert!(report.min_dihedral().unwrap() < report.max_dihedral().unwrap());
    }
}
