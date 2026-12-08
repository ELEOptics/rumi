//! Each region of a volume mesh as a mesh of its own, and the mesh checks run on each (ADR-0067). A mesh whose
//! interfaces were split (`rumi_mesh::split_interfaces`) has coincident nodes by design, so the whole mesh fails
//! `Conformity`; each region on its own, with its side of every interface as a tagged face, must pass every check.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rumi_mesh::VolumeMesh;

use crate::mesh::face_key;
use crate::{Report, Validate};

/// The face tag [`region_mesh`] gives a region's skin triangles that carry no tag of the mesh: its side of an
/// interface, split or not.
pub const INTERFACE_TAG: &str = "interface";

/// The outward faces of a positive tet (VTK_TETRA), as local corner indices.
const OUTWARD: [[usize; 3]; 4] = [[1, 2, 3], [2, 0, 3], [0, 1, 3], [0, 2, 1]];

/// The index in a tet's `tet_mids` (VTK_QUADRATIC_TETRA: edges 0-1, 1-2, 2-0, 0-3, 1-3, 2-3) of the edge
/// between local corners `i` and `j`.
fn mid_index(i: usize, j: usize) -> usize {
    match (i.min(j), i.max(j)) {
        (0, 1) => 0,
        (1, 2) => 1,
        (0, 2) => 2,
        (0, 3) => 3,
        (1, 3) => 4,
        _ => 5,
    }
}

/// Region `region` of `mesh` as a mesh of its own: its tets (in mesh order), the nodes they use, mid-edge nodes
/// included (renumbered in ascending order of their ids in `mesh`), the triangles of `mesh`'s boundary tags that
/// lie on its skin, under their tags and with their mid-edge nodes, and every other triangle of its skin under
/// [`INTERFACE_TAG`], wound outward of the region (from its tet), with the tet's mid-edge nodes. Every index of
/// `mesh` must be in range ([`validate_regions`] checks that first).
pub fn region_mesh(mesh: &VolumeMesh, region: &str) -> VolumeMesh {
    let quadratic = !mesh.tet_mids.is_empty();
    let tets: Vec<usize> = (0..mesh.tets.len())
        .filter(|&e| mesh.regions[e] == region)
        .collect();
    let mut used = BTreeSet::new();
    for &e in &tets {
        used.extend(mesh.tets[e]);
        if quadratic {
            used.extend(mesh.tet_mids[e]);
        }
    }
    let new: HashMap<usize, usize> = used.iter().enumerate().map(|(i, &n)| (n, i)).collect();
    let map = |t: [usize; 3]| t.map(|n| new[&n]);
    // The region's faces: each sorted triple to its tets and local face.
    let mut faces: BTreeMap<[usize; 3], Vec<(usize, usize)>> = BTreeMap::new();
    for &e in &tets {
        for (f, local) in OUTWARD.iter().enumerate() {
            faces
                .entry(face_key(local.map(|i| mesh.tets[e][i])))
                .or_default()
                .push((e, f));
        }
    }
    let mut sub = VolumeMesh {
        nodes: used.iter().map(|&n| mesh.nodes[n]).collect(),
        tets: tets
            .iter()
            .map(|&e| mesh.tets[e].map(|n| new[&n]))
            .collect(),
        regions: vec![region.to_string(); tets.len()],
        tet_mids: if quadratic {
            tets.iter()
                .map(|&e| mesh.tet_mids[e].map(|n| new[&n]))
                .collect()
        } else {
            Vec::new()
        },
        ..VolumeMesh::default()
    };
    let mut tagged = BTreeSet::new();
    for (tag, tris) in &mesh.boundary {
        for (i, &tri) in tris.iter().enumerate() {
            let key = face_key(tri);
            if faces.get(&key).is_some_and(|owners| owners.len() == 1) {
                tagged.insert(key);
                sub.boundary.entry(tag.clone()).or_default().push(map(tri));
                if quadratic {
                    // A mid-edge node no tet of the region has is written out of range, so the region's
                    // `Index` check names it rather than this function panicking.
                    let mids = (mesh.boundary_mids.get(tag).and_then(|m| m.get(i)))
                        .map_or([usize::MAX; 3], |m| {
                            m.map(|n| new.get(&n).copied().unwrap_or(usize::MAX))
                        });
                    sub.boundary_mids.entry(tag.clone()).or_default().push(mids);
                }
            }
        }
    }
    for (key, owners) in &faces {
        if owners.len() != 1 || tagged.contains(key) {
            continue;
        }
        let (e, f) = owners[0];
        let local = OUTWARD[f];
        sub.boundary
            .entry(INTERFACE_TAG.to_string())
            .or_default()
            .push(local.map(|i| new[&mesh.tets[e][i]]));
        if quadratic {
            let [a, b, c] = local;
            let mid = |i: usize, j: usize| new[&mesh.tet_mids[e][mid_index(i, j)]];
            sub.boundary_mids
                .entry(INTERFACE_TAG.to_string())
                .or_default()
                .push([mid(a, b), mid(b, c), mid(c, a)]);
        }
    }
    sub
}

/// Every region of `mesh`, in name order, with the report of [`Validate::validate`] on its
/// [`region_mesh`]. When an index of `mesh` is out of range no region is cut: the one entry is named `""` and
/// holds the whole mesh's `Index` check.
pub fn validate_regions(mesh: &VolumeMesh) -> Vec<(String, Report)> {
    let mut whole = Report::default();
    if !crate::mesh::index(mesh, &mut whole) {
        return vec![(String::new(), whole)];
    }
    let names: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
    names
        .into_iter()
        .map(|r| (r.to_string(), region_mesh(mesh, r).validate()))
        .collect()
}

#[cfg(test)]
mod tests {
    //! oracle: property ADR-0067's split, checked per region: two tets sharing a face, regions `a` and `b`,
    //! split by `rumi_mesh::split_interface`; each region alone is a closed, positively oriented tet with its
    //! side of the interface as one tagged triangle, so it passes every mesh check, Tet4 and Tet10; an
    //! inverted tet fails its region's `Orientation` and only its region's; the whole split mesh fails
    //! `Conformity` (its interface nodes coincide by design).

    use std::collections::BTreeMap;

    use rumi_core::{Length, Point3};
    use rumi_mesh::{VolumeMesh, split_interface};

    use super::*;
    use crate::Check;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// Tet `a` over the triangle (0, 0, 0), (1, 0, 0), (0, 1, 0) up to (0, 0, 1), tet `b` under it down to
    /// (0, 0, -1), both positive ((p1 - p0) x (p2 - p0) . (p3 - p0) = 1); the six skin triangles tagged `skin`,
    /// wound outward. With `quadratic`, a mid-edge node at the middle of each edge.
    fn two_tets(quadratic: bool) -> VolumeMesh {
        let mut mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
                p(0.0, 0.0, -1.0),
            ],
            tets: vec![[0, 1, 2, 3], [0, 2, 1, 4]],
            regions: vec!["a".into(), "b".into()],
            ..VolumeMesh::default()
        };
        let skin: Vec<[usize; 3]> = mesh
            .tets
            .iter()
            .flat_map(|t| OUTWARD.map(|l| l.map(|i| t[i])))
            .filter(|tri| face_key(*tri) != [0, 1, 2])
            .collect();
        if quadratic {
            let mut mids: BTreeMap<[usize; 2], usize> = BTreeMap::new();
            let mut mid = |mesh: &mut VolumeMesh, i: usize, j: usize| {
                *mids.entry([i.min(j), i.max(j)]).or_insert_with(|| {
                    let (a, b) = (mesh.nodes[i], mesh.nodes[j]);
                    mesh.nodes.push(p(
                        (a.x.value() + b.x.value()) / 2.0,
                        (a.y.value() + b.y.value()) / 2.0,
                        (a.z.value() + b.z.value()) / 2.0,
                    ));
                    mesh.nodes.len() - 1
                })
            };
            for e in 0..2 {
                let t = mesh.tets[e];
                let edges = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];
                let m = edges.map(|(i, j)| mid(&mut mesh, t[i], t[j]));
                mesh.tet_mids.push(m);
            }
            let tri_mids: Vec<[usize; 3]> = skin
                .iter()
                .map(|&[a, b, c]| {
                    [
                        mid(&mut mesh, a, b),
                        mid(&mut mesh, b, c),
                        mid(&mut mesh, c, a),
                    ]
                })
                .collect();
            mesh.boundary_mids.insert("skin".into(), tri_mids);
        }
        mesh.boundary.insert("skin".into(), skin);
        mesh
    }

    fn passes(report: &Report) -> bool {
        report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c))
    }

    #[test]
    fn each_region_of_a_split_passes_every_check_tet4_and_tet10() {
        for quadratic in [false, true] {
            let mesh = two_tets(quadratic);
            assert!(passes(&mesh.validate()), "{}", mesh.validate());
            let (split, _) = split_interface(&mesh, "a", "b").expect("split");
            assert!(
                !split.validate().is_pass(),
                "the whole split mesh has coincident nodes"
            );
            let reports = validate_regions(&split);
            assert_eq!(reports.len(), 2);
            for (region, report) in &reports {
                assert!(
                    passes(report),
                    "quadratic {quadratic}, region {region}: {report}"
                );
            }
            for r in ["a", "b"] {
                let sub = region_mesh(&split, r);
                assert_eq!(sub.tets.len(), 1);
                assert_eq!(sub.boundary[INTERFACE_TAG].len(), 1, "region {r}");
                assert_eq!(sub.boundary["skin"].len(), 3, "region {r}");
                assert_eq!(sub.nodes.len(), if quadratic { 10 } else { 4 });
            }
        }
    }

    #[test]
    fn an_inverted_tet_fails_only_its_region() {
        let (mut split, _) = split_interface(&two_tets(false), "a", "b").expect("split");
        let b = split.regions.iter().position(|r| r == "b").expect("b");
        split.tets[b].swap(1, 2);
        let reports = validate_regions(&split);
        let report = |r: &str| {
            &reports
                .iter()
                .find(|(name, _)| name == r)
                .expect("region")
                .1
        };
        assert!(passes(report("a")), "{}", report("a"));
        assert!(
            report("b")
                .violations()
                .iter()
                .any(|v| v.check == Check::Orientation),
            "{}",
            report("b")
        );
    }

    #[test]
    fn an_index_out_of_range_cuts_no_region() {
        let mut mesh = two_tets(false);
        mesh.tets[1][3] = 99;
        let reports = validate_regions(&mesh);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].0, "");
        assert!(!reports[0].1.is_pass());
        assert_eq!(reports[0].1.ran(), [Check::Index]);
    }
}
