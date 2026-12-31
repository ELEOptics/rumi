//! Each region of a volume mesh as a mesh of its own, and the mesh checks run on each (ADR-0067). A mesh whose
//! interfaces were split (`rumi_mesh::split_interfaces`) has coincident nodes by design, so the whole mesh fails
//! `Conformity`; each region on its own, with its side of every interface as a tagged face, must pass every check.

use std::collections::{BTreeSet, HashMap};

use rumi_mesh::{Interface, VolumeMesh};

use crate::mesh::face_key;
use crate::{Check, Report, Validate};

/// The face tag [`region_mesh`] gives a region's side of each interface it is a region of.
pub const INTERFACE_TAG: &str = "interface";

/// The outward faces of a positive tet (VTK_TETRA), as local corner indices.
const OUTWARD: [[usize; 3]; 4] = [[1, 2, 3], [2, 0, 3], [0, 1, 3], [0, 2, 1]];

/// The edges of a tet, as local corner pairs, in the order of `VolumeMesh::tet_mids`.
const TET_EDGES: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];

/// Region `region` of `mesh` as a mesh of its own: its tets (in mesh order), the nodes they use, mid-edge nodes
/// included (renumbered in ascending order of their ids in `mesh`), every triangle of `mesh`'s boundary tags
/// that is a face of one of its tets (on its skin or not), under its tag and with its mid-edge nodes, and its
/// side of each of `interfaces` (the ones [`rumi_mesh::split_interfaces`] returned with `mesh`) under
/// [`INTERFACE_TAG`]: `a_side` as given when the region is the interface's `a`, `b_side` reversed (mid-edge
/// nodes of edges 2-0, 1-2, 0-1) when it is its `b`, so both are wound outward of the region. It also tags each face of the region that a tet of another region
/// shares in `mesh` (a conforming, unsplit interface, such as a bolt head on a plate), under [`INTERFACE_TAG`] too, wound outward of the region, with
/// its mid-edge nodes. Nothing else is tagged, so a skin triangle of the region that is in no tag, no interface side and
/// no shared face fails its
/// `Watertightness`, and a tagged triangle inside it fails too.
///
/// Each side holds ids of the final split mesh: `split_interface` refuses an interface node that a third
/// region's tet uses, so after a split its `a` side's nodes are used by `a`'s tets alone and its `b` side's
/// copies by `b`'s alone, and no later split copies either (that node would be on an interface of a third
/// region). A node, corner or mid-edge, that the region does not use is written out of range, so the region's
/// `Index` check names it rather than this function panicking. Every index of `mesh`'s tets must be in range
/// ([`validate_regions`] checks that first).
pub fn region_mesh(mesh: &VolumeMesh, interfaces: &[Interface], region: &str) -> VolumeMesh {
    let quadratic = !mesh.tet_mids.is_empty();
    let tets: Vec<usize> = (0..mesh.tets.len())
        .filter(|&e| mesh.regions[e] == region)
        .collect();
    // Pyramids are the last cells (ADR-0106). They are carried so that the region's checks read them. None of their
    // faces is tagged here, so one on the region's skin fails its `Watertightness`.
    let first_pyramid = mesh.cell_count() - mesh.pyramids.len();
    let pyramids: Vec<[usize; 5]> = (mesh.pyramids.iter().enumerate())
        .filter(|&(i, _)| mesh.regions[first_pyramid + i] == region)
        .map(|(_, &c)| c)
        .collect();
    let mut used: BTreeSet<usize> = pyramids.iter().flatten().copied().collect();
    for &e in &tets {
        used.extend(mesh.tets[e]);
        if quadratic {
            used.extend(mesh.tet_mids[e]);
        }
    }
    let new: HashMap<usize, usize> = used.iter().enumerate().map(|(i, &n)| (n, i)).collect();
    let map = |t: [usize; 3]| t.map(|n| new.get(&n).copied().unwrap_or(usize::MAX));
    let owned: BTreeSet<[usize; 3]> = tets
        .iter()
        .flat_map(|&e| OUTWARD.map(|local| face_key(local.map(|i| mesh.tets[e][i]))))
        .collect();
    let mut sub = VolumeMesh {
        nodes: used.iter().map(|&n| mesh.nodes[n]).collect(),
        tets: tets
            .iter()
            .map(|&e| mesh.tets[e].map(|n| new[&n]))
            .collect(),
        pyramids: pyramids.iter().map(|c| c.map(|n| new[&n])).collect(),
        regions: vec![region.to_string(); tets.len() + pyramids.len()],
        tet_mids: if quadratic {
            tets.iter()
                .map(|&e| mesh.tet_mids[e].map(|n| new[&n]))
                .collect()
        } else {
            Vec::new()
        },
        ..VolumeMesh::default()
    };
    for (tag, tris) in &mesh.boundary {
        for (i, &tri) in tris.iter().enumerate() {
            if !owned.contains(&face_key(tri)) {
                continue;
            }
            sub.boundary.entry(tag.clone()).or_default().push(map(tri));
            if quadratic {
                let mids = (mesh.boundary_mids.get(tag).and_then(|m| m.get(i)))
                    .map_or([usize::MAX; 3], |&m| map(m));
                sub.boundary_mids.entry(tag.clone()).or_default().push(mids);
            }
        }
    }
    for interface in interfaces {
        let (side, mids, flip) = if interface.a == region {
            (&interface.a_side, &interface.a_mids, false)
        } else if interface.b == region {
            (&interface.b_side, &interface.b_mids, true)
        } else {
            continue;
        };
        for (i, &[p, q, r]) in side.iter().enumerate() {
            let tri = if flip { [p, r, q] } else { [p, q, r] };
            sub.boundary
                .entry(INTERFACE_TAG.to_string())
                .or_default()
                .push(map(tri));
            if quadratic {
                // Reversing (0, 1, 2) to (0, 2, 1) takes the mid-edge nodes of edges 2-0, 1-2, 0-1.
                let m = mids.get(i).map_or([usize::MAX; 3], |&m| map(m));
                let m = if flip { [m[2], m[1], m[0]] } else { m };
                sub.boundary_mids
                    .entry(INTERFACE_TAG.to_string())
                    .or_default()
                    .push(m);
            }
        }
    }
    // A conforming, unsplit interface: a face of this region's tets that a tet of another region shares.
    let mut holders: HashMap<[usize; 3], BTreeSet<&str>> = HashMap::new();
    for (e, tet) in mesh.tets.iter().enumerate() {
        for local in OUTWARD {
            holders
                .entry(face_key(local.map(|i| tet[i])))
                .or_default()
                .insert(mesh.regions[e].as_str());
        }
    }
    let tagged: BTreeSet<[usize; 3]> = mesh
        .boundary
        .values()
        .flatten()
        .map(|&t| face_key(t))
        .collect();
    for &e in &tets {
        for local in OUTWARD {
            let tri = local.map(|i| mesh.tets[e][i]);
            let key = face_key(tri);
            if tagged.contains(&key) || holders[&key].iter().all(|&r| r == region) {
                continue;
            }
            sub.boundary
                .entry(INTERFACE_TAG.to_string())
                .or_default()
                .push(map(tri));
            if quadratic {
                let mids = [(0, 1), (1, 2), (2, 0)].map(|(p, q)| {
                    let (u, v) = (local[p], local[q]);
                    let edge = TET_EDGES
                        .iter()
                        .position(|&(i, j)| (i, j) == (u, v) || (i, j) == (v, u))
                        .expect("a face's edge is an edge of the tet");
                    new.get(&mesh.tet_mids[e][edge])
                        .copied()
                        .unwrap_or(usize::MAX)
                });
                sub.boundary_mids
                    .entry(INTERFACE_TAG.to_string())
                    .or_default()
                    .push(mids);
            }
        }
    }
    sub
}

/// Every region of `mesh`, in name order, with the report of [`Validate::validate`] on its [`region_mesh`]
/// with `interfaces`. When an index of `mesh` is out of range no region is cut: the one entry is named `""`
/// and holds the whole mesh's `Index` check.
pub fn validate_regions(mesh: &VolumeMesh, interfaces: &[Interface]) -> Vec<(String, Report)> {
    let mut whole = Report::default();
    if !crate::mesh::index(mesh, &mut whole) {
        return vec![(String::new(), whole)];
    }
    let names: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
    names
        .into_iter()
        .map(|r| (r.to_string(), region_mesh(mesh, interfaces, r).validate()))
        .collect()
}

/// The first region of [`validate_regions`] (in name order; `""` for an index of `mesh` out of range) whose
/// report fails a check or did not run every check of [`Check::ALL`], with that report; `None` when every region
/// passes every check. A run's debug check after a split (ADR-0067) maps `Some` to its own error.
pub fn failing_region(mesh: &VolumeMesh, interfaces: &[Interface]) -> Option<(String, Report)> {
    validate_regions(mesh, interfaces)
        .into_iter()
        .find(|(_, report)| {
            !report.is_pass() || !Check::ALL.iter().all(|c| report.ran().contains(c))
        })
}

#[cfg(test)]
mod tests {
    //! oracle: property ADR-0067's split, checked per region: two tets sharing a face, regions `a` and `b`,
    //! split by `rumi_mesh::split_interface`; each region alone is a closed, positively oriented tet with its
    //! side of the interface as one tagged triangle, so it passes every mesh check, Tet4 and Tet10; an
    //! inverted tet fails its region's `Orientation` and only its region's; a skin triangle in no tag fails its
    //! region's `Watertightness`, as a tagged triangle inside a region does; the whole split mesh fails
    //! `Conformity` (its interface nodes coincide by design).

    use std::collections::BTreeMap;

    use rumi_core::{Length, Point3};
    use rumi_mesh::{VolumeMesh, split_interface};

    use super::*;
    use crate::Site;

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

    fn of<'r>(reports: &'r [(String, Report)], region: &str) -> &'r Report {
        &reports
            .iter()
            .find(|(name, _)| name == region)
            .expect("region")
            .1
    }

    #[test]
    fn each_region_of_a_split_passes_every_check_tet4_and_tet10() {
        for quadratic in [false, true] {
            let mesh = two_tets(quadratic);
            assert!(passes(&mesh.validate()), "{}", mesh.validate());
            let (split, interface) = split_interface(&mesh, "a", "b").expect("split");
            assert!(
                !split.validate().is_pass(),
                "the whole split mesh has coincident nodes"
            );
            let interfaces = [interface];
            let reports = validate_regions(&split, &interfaces);
            assert_eq!(reports.len(), 2);
            for (region, report) in &reports {
                assert!(
                    passes(report),
                    "quadratic {quadratic}, region {region}: {report}"
                );
            }
            for r in ["a", "b"] {
                let sub = region_mesh(&split, &interfaces, r);
                assert_eq!(sub.tets.len(), 1);
                assert_eq!(sub.boundary[INTERFACE_TAG].len(), 1, "region {r}");
                assert_eq!(sub.boundary["skin"].len(), 3, "region {r}");
                assert_eq!(sub.nodes.len(), if quadratic { 10 } else { 4 });
            }
        }
    }

    #[test]
    fn an_inverted_tet_fails_only_its_region() {
        let (mut split, interface) = split_interface(&two_tets(false), "a", "b").expect("split");
        let b = split.regions.iter().position(|r| r == "b").expect("b");
        split.tets[b].swap(1, 2);
        let reports = validate_regions(&split, &[interface]);
        assert!(passes(of(&reports, "a")), "{}", of(&reports, "a"));
        assert!(
            of(&reports, "b")
                .violations()
                .iter()
                .any(|v| v.check == Check::Orientation),
            "{}",
            of(&reports, "b")
        );
    }

    #[test]
    fn an_index_out_of_range_cuts_no_region() {
        let mut mesh = two_tets(false);
        mesh.tets[1][3] = 99;
        let reports = validate_regions(&mesh, &[]);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].0, "");
        assert!(!reports[0].1.is_pass());
        assert_eq!(reports[0].1.ran(), [Check::Index]);
    }

    /// Given the split of two tets, as is, with region b's tet inverted, and with an index out of range; when
    /// the first failing region is asked for; then none, region b (failing `Orientation`), and `""` (only
    /// `Index` ran, so not every check of `Check::ALL`).
    #[test]
    fn the_first_failing_region_is_named_with_its_report() {
        let (split, interface) = split_interface(&two_tets(false), "a", "b").expect("split");
        let interfaces = [interface];
        assert_eq!(failing_region(&split, &interfaces), None);
        let mut inverted = split.clone();
        inverted.tets[1].swap(1, 2);
        let (region, report) = failing_region(&inverted, &interfaces).expect("b fails");
        assert_eq!(region, "b");
        assert!(
            (report.violations().iter()).any(|v| v.check == Check::Orientation),
            "{report}"
        );
        let mut out = split;
        out.tets[0][3] = 99;
        let (region, report) = failing_region(&out, &interfaces).expect("index");
        assert_eq!(region, "");
        assert_eq!(report.ran(), [Check::Index]);
    }

    /// Given the split of two tets with one of region b's skin triangles taken out of the `skin` tag (Tet4 and
    /// Tet10); when the regions are checked; then region b fails `Watertightness` at that triangle (it is in
    /// no tag and on no interface side, so nothing tags it) and region a passes.
    #[test]
    fn an_untagged_skin_triangle_fails_its_regions_watertightness() {
        for quadratic in [false, true] {
            let mut mesh = two_tets(quadratic);
            let skin = mesh.boundary.get_mut("skin").expect("skin");
            let k = skin.iter().position(|t| t.contains(&4)).expect("b's");
            skin.remove(k);
            if quadratic {
                mesh.boundary_mids.get_mut("skin").expect("mids").remove(k);
            }
            let (split, interface) = split_interface(&mesh, "a", "b").expect("split");
            let reports = validate_regions(&split, &[interface]);
            assert!(passes(of(&reports, "a")), "{}", of(&reports, "a"));
            let b = of(&reports, "b");
            let watertight: Vec<_> = b
                .violations()
                .iter()
                .filter(|v| v.check == Check::Watertightness)
                .collect();
            assert_eq!(watertight.len(), 1, "quadratic {quadratic}: {b}");
            assert!(
                matches!(watertight[0].site, Site::Triangle(_))
                    && watertight[0].why.contains("in no boundary face"),
                "quadratic {quadratic}: {b}"
            );
        }
    }

    /// Given the two tets as one region `a`, the face they share tagged `inside` as well as the skin; when the
    /// region is checked; then it fails `Watertightness` at that tagged triangle, which is not on its skin (a
    /// tagged triangle inside a region is kept, not dropped).
    #[test]
    fn a_tagged_triangle_inside_a_region_fails_its_watertightness() {
        let mut mesh = two_tets(false);
        mesh.regions = vec!["a".into(), "a".into()];
        mesh.boundary.insert("inside".into(), vec![[0, 1, 2]]);
        let sub = region_mesh(&mesh, &[], "a");
        assert_eq!(sub.boundary["inside"].len(), 1, "kept");
        let reports = validate_regions(&mesh, &[]);
        let report = of(&reports, "a");
        assert!(
            report
                .violations()
                .iter()
                .any(|v| v.check == Check::Watertightness
                    && v.site
                        == Site::Face {
                            tag: "inside".into(),
                            triangle: 0
                        }),
            "{report}"
        );
    }

    /// Given a tet a over the triangle 0-1-2, a chain of three tets of region b under it, and a tet c on the
    /// last one's face 4-5-6 (away from the interface's nodes, which `split_interface` requires), a|b split by `split_interface` and b|c conforming and unsplit, the other faces tagged
    /// `skin`; when each region is checked (Tet4 and Tet10); then every region passes every check, and region b
    /// has two interface faces (its side of a|b and its face on c), a and c one each.
    #[test]
    fn an_unsplit_interface_to_a_third_region_is_a_face() {
        for quadratic in [false, true] {
            let mut mesh = VolumeMesh {
                nodes: vec![
                    p(0.0, 0.0, 0.0),
                    p(1.0, 0.0, 0.0),
                    p(0.0, 1.0, 0.0),
                    p(0.0, 0.0, 1.0),
                    p(0.0, 0.0, -1.0),
                    p(1.0, 1.0, 0.0),
                    p(0.0, 2.0, -1.0),
                    p(1.0, 1.0, -1.0),
                ],
                tets: vec![
                    [0, 1, 2, 3],
                    [0, 2, 1, 4],
                    [4, 2, 1, 5],
                    [4, 5, 2, 6],
                    [4, 5, 6, 7],
                ],
                regions: ["a", "b", "b", "b", "c"].map(String::from).to_vec(),
                ..VolumeMesh::default()
            };
            for t in &mut mesh.tets {
                let v = |i: usize, j: usize| {
                    let (a, b) = (mesh.nodes[t[i]], mesh.nodes[t[j]]);
                    [
                        b.x.value() - a.x.value(),
                        b.y.value() - a.y.value(),
                        b.z.value() - a.z.value(),
                    ]
                };
                let (u, w, x) = (v(0, 1), v(0, 2), v(0, 3));
                let det = u[0] * (w[1] * x[2] - w[2] * x[1]) - u[1] * (w[0] * x[2] - w[2] * x[0])
                    + u[2] * (w[0] * x[1] - w[1] * x[0]);
                if det < 0.0 {
                    t.swap(1, 2);
                }
            }
            let all: Vec<[usize; 3]> = mesh
                .tets
                .iter()
                .flat_map(|t| OUTWARD.map(|l| l.map(|i| t[i])))
                .collect();
            let skin: Vec<[usize; 3]> = all
                .iter()
                .copied()
                .filter(|t| all.iter().filter(|u| face_key(**u) == face_key(*t)).count() == 1)
                .collect();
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
            if quadratic {
                for e in 0..mesh.tets.len() {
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
            assert!(passes(&mesh.validate()), "{}", mesh.validate());
            let (split, interface) = split_interface(&mesh, "a", "b").expect("split");
            let interfaces = [interface];
            let reports = validate_regions(&split, &interfaces);
            assert_eq!(reports.len(), 3);
            for (region, report) in &reports {
                assert!(
                    passes(report),
                    "quadratic {quadratic}, region {region}: {report}"
                );
            }
            for (r, n) in [("a", 1), ("b", 2), ("c", 1)] {
                let sub = region_mesh(&split, &interfaces, r);
                assert_eq!(sub.boundary[INTERFACE_TAG].len(), n, "region {r}");
            }
        }
    }
}
