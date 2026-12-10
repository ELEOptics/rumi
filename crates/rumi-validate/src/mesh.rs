//! The `VolumeMesh` checks: index, orientation, conformity, then watertightness, manifoldness and Euler.

use std::collections::{HashMap, HashSet};

use rumi_core::tolerance::COINCIDENT;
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

/// The checks of [`Validate for VolumeMesh`](crate::Validate): index, then orientation and conformity if index
/// passed, then watertightness, manifoldness and Euler if conformity passed. The dihedral histogram and range
/// are filled once index passed.
pub(crate) fn validate(mesh: &VolumeMesh) -> Report {
    let mut report = Report::default();
    if mesh.tets.is_empty() {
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

/// Every tet and triangle index, mid-edge nodes included, lies within `nodes`, and `regions`, `tet_mids` and
/// `boundary_mids` are parallel to their corner arrays (`boundary_mids` is empty when `tet_mids` is). True when no
/// violation was found.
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
    let (regions, tets) = (mesh.regions.len(), mesh.tets.len());
    if regions != tets {
        // The first tet without a region, or, when regions outnumber tets, the last tet that exists: a caller
        // indexes `tets` by the site. The guard in `validate` makes `tets` at least 1.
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
    // Mid-edge nodes (ADR-0024): empty for a first-order mesh, else parallel to the corner array.
    for (t, mids) in mesh.tet_mids.iter().take(tets).enumerate() {
        report.violations.extend(out_of_range(&Site::Tet(t), mids));
    }
    if !mesh.tet_mids.is_empty() && mesh.tet_mids.len() != tets {
        report.violations.push(Violation {
            check: Check::Index,
            site: Site::Tet(mesh.tet_mids.len().min(tets.saturating_sub(1))),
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
        for (tag, tris) in &mesh.boundary {
            if !tris.is_empty() && !mesh.boundary_mids.contains_key(tag) {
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

/// No two nodes within `COINCIDENT`, no tet repeated, no face in more than two tets. True when no violation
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
    let mut seen: HashMap<[usize; 4], usize> = HashMap::new();
    for (t, &tet) in mesh.tets.iter().enumerate() {
        let mut key = tet;
        key.sort_unstable();
        if let Some(&first) = seen.get(&key) {
            report.violations.push(Violation {
                check: Check::Conformity,
                site: Site::Tet(t),
                why: format!("repeats tet {first}"),
            });
        } else {
            seen.insert(key, t);
        }
    }
    let mut over: Vec<(&[usize; 3], usize)> = faces
        .iter()
        .filter(|(_, owners)| owners.len() > 2)
        .map(|(key, owners)| (key, owners.len()))
        .collect();
    over.sort_unstable();
    for (key, n) in over {
        report.violations.push(Violation {
            check: Check::Conformity,
            site: Site::Triangle(*key),
            why: format!("is in {n} tets"),
        });
    }
    report.violations.len() == before
}

/// The tagged triangles, as node sets, equal the skin (the faces in exactly one tet): a tagged triangle
/// off the skin or tagged twice is sited at its face, a skin triangle left untagged at the triangle.
fn watertightness(mesh: &VolumeMesh, faces: &FaceMap, report: &mut Report) {
    report.ran.push(Check::Watertightness);
    let mut tagged: HashSet<[usize; 3]> = HashSet::new();
    for (tag, tris) in &mesh.boundary {
        for (k, &tri) in tris.iter().enumerate() {
            let key = face_key(tri);
            let owners = faces.get(&key).map_or(0, Vec::len);
            let why = if !tagged.insert(key) {
                "is tagged twice".to_string()
            } else if owners == 1 {
                continue;
            } else {
                format!("is not on the skin (in {owners} tets)")
            };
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
    let mut untagged: Vec<[usize; 3]> = faces
        .iter()
        .filter(|(key, owners)| owners.len() == 1 && !tagged.contains(*key))
        .map(|(key, _)| *key)
        .collect();
    untagged.sort_unstable();
    for key in untagged {
        report.violations.push(Violation {
            check: Check::Watertightness,
            site: Site::Triangle(key),
            why: "is on the skin but in no boundary face".to_string(),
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
}
