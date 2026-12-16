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

/// The unit normal of the face of `p` opposite vertex `k`, oriented by one convention for the whole tet: away from
/// vertex `k` when `p` is a positive tet, toward it on every face when `p` is negative. Either way each
/// `acos(-n_k . n_l)` is the dihedral. `None` when the face has no area or a coordinate is not finite.
///
/// The face opposite `k` is taken in the order below; for a positive tet the faces opposite 0 and 2 so ordered wind
/// away from their vertex, and those opposite 1 and 3 toward it (an odd and an even permutation of 0, 1, 2, 3), so
/// those two are negated. No face is oriented on its own by a side test: on a nearly flat tet such a test is rounding
/// noise and can turn all four normals one way, reading every dihedral as 180 degrees (#3318).
fn face_normal(p: &[V3; 4], k: usize) -> Option<V3> {
    let [i, j, l] = match k {
        0 => [1, 2, 3],
        1 => [0, 2, 3],
        2 => [0, 1, 3],
        _ => [0, 1, 2],
    };
    let mut n = cross(sub(p[j], p[i]), sub(p[l], p[i]));
    if k % 2 == 1 {
        n = [-n[0], -n[1], -n[2]];
    }
    let len = dot(n, n).sqrt();
    (len > 0.0 && len.is_finite()).then(|| [n[0] / len, n[1] / len, n[2] / len])
}

/// The six interior dihedral angles of a tet, in radians, one per edge; `None` when a face is degenerate.
/// The angle at the edge shared by the faces opposite `k` and `l` is `pi - angle(n_k, n_l)` for normals oriented all
/// outward or all inward ([`face_normal`]), i.e. `acos(-n_k . n_l)`.
pub(crate) fn tet_dihedrals(p: &[V3; 4]) -> Option<[f64; 6]> {
    let n = [
        face_normal(p, 0)?,
        face_normal(p, 1)?,
        face_normal(p, 2)?,
        face_normal(p, 3)?,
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

    /// #3318: the convention orients a negative tet's four faces all inward, which leaves every dihedral as it is.
    /// oracle: closed form. Swapping two corners of the trirectangular corner tet makes it negative and permutes its
    /// edges; the multiset of its six dihedrals (three 90 deg, three arccos(1/sqrt(3))) is the same, and each face's
    /// normal is computed from the same integer components in both tets, so the sorted angles are equal bit for bit.
    #[test]
    fn a_negative_tet_has_its_positive_twins_dihedrals() {
        let positive = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        let negative = [[1., 0., 0.], [0., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        let sorted = |p: &[V3; 4]| {
            let mut a = tet_dihedrals(p).expect("faces with area");
            a.sort_by(f64::total_cmp);
            a
        };
        assert_eq!(sorted(&positive), sorted(&negative));
        assert_eq!(sorted(&positive)[5], std::f64::consts::FRAC_PI_2);
    }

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
