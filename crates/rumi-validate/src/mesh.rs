//! The `VolumeMesh` checks: index, then orientation.

use std::collections::HashMap;

use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

use crate::{Check, Report, Site, Violation};

/// Each face of the mesh's tets, as its sorted node triple, to the tets that have it (in tet order).
/// Built once the index check has passed; the orientation check finds each boundary triangle's owning tet
/// through it, and M2's face-incidence checks read it.
pub(crate) type FaceMap = HashMap<[usize; 3], Vec<usize>>;

/// The sorted node triple that keys `tri` in a [`FaceMap`].
pub(crate) fn face_key(tri: [usize; 3]) -> [usize; 3] {
    let mut key = tri;
    key.sort_unstable();
    key
}

/// The [`FaceMap`] of `mesh`. Every tet index must be within `nodes` (the index check).
pub(crate) fn face_map(mesh: &VolumeMesh) -> FaceMap {
    let mut faces = FaceMap::new();
    for (t, &[a, b, c, d]) in mesh.tets.iter().enumerate() {
        for tri in [[a, b, c], [a, b, d], [a, c, d], [b, c, d]] {
            faces.entry(face_key(tri)).or_default().push(t);
        }
    }
    faces
}

/// The checks of [`Validate for VolumeMesh`](crate::Validate): index, then orientation if index passed.
pub(crate) fn validate(mesh: &VolumeMesh) -> Report {
    let mut report = Report::default();
    if mesh.tets.is_empty() {
        return report;
    }
    if !index(mesh, &mut report) {
        return report;
    }
    orientation(mesh, &face_map(mesh), &mut report);
    report
}

/// Every tet and triangle index lies within `nodes`, and `regions` is parallel to `tets`. True when no
/// violation was found.
fn index(mesh: &VolumeMesh, report: &mut Report) -> bool {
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
    let (regions, tets) = (mesh.regions.len(), mesh.tets.len());
    if regions != tets {
        // The first tet without a region, or, when regions outnumber tets, the last tet that exists: a caller
        // indexes `tets` by the site. With no tets at all the site is tet 0 and `why` carries the counts.
        report.violations.push(Violation {
            check: Check::Index,
            site: Site::Tet(regions.min(tets.saturating_sub(1))),
            why: format!("breaks regions parallel to tets (regions: {regions}, tets: {tets})"),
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
    report.violations.len() == before
}

/// Every tet is `orient3d` `Positive`, and every boundary triangle with exactly one owning tet is wound
/// outward: that tet's fourth node is `Negative` against it. A triangle owned by no tet or by two is left to
/// the face-incidence checks (watertightness, M2).
fn orientation(mesh: &VolumeMesh, faces: &FaceMap, report: &mut Report) {
    report.ran.push(Check::Orientation);
    let at = |i: usize| mesh.nodes[i];
    for (t, &[a, b, c, d]) in mesh.tets.iter().enumerate() {
        let why = match orient3d(at(a), at(b), at(c), at(d)) {
            Orientation::Positive => continue,
            Orientation::Negative => "is inverted (negative signed volume)",
            Orientation::Zero => "is degenerate (zero signed volume)",
        };
        report.violations.push(Violation {
            check: Check::Orientation,
            site: Site::Tet(t),
            why: why.to_string(),
        });
    }
    for (tag, tris) in &mesh.boundary {
        for (k, &[p, q, r]) in tris.iter().enumerate() {
            let Some(&[owner]) = faces.get(&face_key([p, q, r])).map(Vec::as_slice) else {
                continue;
            };
            let Some(&apex) = mesh.tets[owner]
                .iter()
                .find(|&&i| i != p && i != q && i != r)
            else {
                continue; // a tet with every node in the triangle: orientation reported it degenerate above
            };
            let why = match orient3d(at(p), at(q), at(r), at(apex)) {
                Orientation::Negative => continue,
                Orientation::Positive => "is wound inward".to_string(),
                Orientation::Zero => format!("is coplanar with tet {owner}'s fourth node"),
            };
            report.violations.push(Violation {
                check: Check::Orientation,
                site: Site::Face {
                    tag: tag.clone(),
                    triangle: k,
                },
                why,
            });
        }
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
        }
    }

    #[test]
    fn outward_corner_tet_passes() {
        let report = corner_tet(false).validate();
        assert_eq!(report.ran(), [Check::Index, Check::Orientation]);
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

        let report = mesh.validate();
        assert_eq!(report.ran(), [Check::Index, Check::Orientation]);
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
}
