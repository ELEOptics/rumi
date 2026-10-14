//! O2 of plan #252: a mesh built here that breaks one invariant fails its named check.
//!
//! oracle: property conformity (no two nodes within `COINCIDENT`; Frey and George, *Mesh Generation*, 2nd
//! ed., ch. 1), skin = the faces in exactly one tet, manifoldness (the tets around each edge and vertex are
//! connected through shared faces), watertightness (tagged triangles = skin), Euler (2 chi(M) = chi(boundary)
//! for a compact 3-manifold with boundary; Hatcher, *Algebraic Topology*, 3.3). Each mesh is counted by hand
//! in the test that uses it.

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_validate::{Check, Report, Site, Validate};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// The outward-wound faces of a positively oriented tet `[a, b, c, d]`.
fn outward_faces([a, b, c, d]: [usize; 4]) -> [[usize; 3]; 4] {
    [[a, c, b], [a, b, d], [a, d, c], [b, c, d]]
}

fn key(mut f: [usize; 3]) -> [usize; 3] {
    f.sort_unstable();
    f
}

/// The skin of `tets` as outward-wound triangles: the faces in exactly one tet, in tet order.
fn skin(tets: &[[usize; 4]]) -> Vec<[usize; 3]> {
    let all: Vec<[usize; 3]> = tets.iter().flat_map(|&t| outward_faces(t)).collect();
    all.iter()
        .copied()
        .filter(|f| all.iter().filter(|g| key(**g) == key(*f)).count() == 1)
        .collect()
}

/// A mesh of `tets` over `nodes` whose single boundary face `gmsh:1` is `boundary`.
fn mesh(nodes: Vec<Point3>, tets: Vec<[usize; 4]>, boundary: Vec<[usize; 3]>) -> VolumeMesh {
    VolumeMesh {
        regions: vec!["gmsh:1".to_string(); tets.len()],
        nodes,
        tets,
        boundary: BTreeMap::from([("gmsh:1".to_string(), boundary)]),
        ..Default::default()
    }
}

fn found(report: &Report, check: Check, site: &Site) -> bool {
    report
        .violations()
        .iter()
        .any(|v| v.check == check && &v.site == site)
}

fn found_check(report: &Report, check: Check) -> bool {
    report.violations().iter().any(|v| v.check == check)
}

#[test]
fn coincident_nodes_fail_conformity() {
    // Tet 0 is the unit corner tet. Tet 1 reuses its z = 0 face through nodes 4, 5, 6, coincident with
    // 0, 1, 2, below it at node 7. Eight faces, all tagged.
    let nodes = vec![
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(0., 1., 0.),
        p(0., 0., -1.),
    ];
    let tets = vec![[0, 1, 2, 3], [4, 6, 5, 7]];
    let m = mesh(nodes, tets.clone(), skin(&tets));
    let report = m.validate();
    let coincident: Vec<_> = report
        .violations()
        .iter()
        .filter(|v| v.check == Check::Conformity)
        .map(|v| v.to_string())
        .collect();
    assert_eq!(coincident.len(), 3, "violations: {report}");
    for (high, low) in [(4, 0), (5, 1), (6, 2)] {
        assert!(
            coincident
                .iter()
                .any(|s| s.contains(&format!("node {high}")) && s.contains(&format!("node {low}"))),
            "pair {high}-{low} not named: {report}"
        );
    }
    for later in [Check::Watertightness, Check::Manifoldness, Check::Euler] {
        assert!(
            !report.ran().contains(&later),
            "{later} ran after a conformity failure: {report}"
        );
    }
}

#[test]
fn shared_vertex_fails_manifoldness_and_euler() {
    // Unit corner tet and its mirror through the origin, sharing node 0 only. V = 7, E = 12, F = 8, T = 2:
    // 2 (V - E + F - T) = 2; the skin has V = 7, E = 12, F = 8: chi = 3.
    let nodes = vec![
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(-1., 0., 0.),
        p(0., -1., 0.),
        p(0., 0., -1.),
    ];
    let tets = vec![[0, 1, 2, 3], [0, 5, 4, 6]];
    let m = mesh(nodes, tets.clone(), skin(&tets));
    let report = m.validate();
    assert!(
        found(&report, Check::Manifoldness, &Site::Node(0)),
        "violations: {report}"
    );
    assert!(
        found(&report, Check::Euler, &Site::Mesh),
        "violations: {report}"
    );
    assert!(
        !found_check(&report, Check::Watertightness),
        "violations: {report}"
    );
}

#[test]
fn shared_edge_fails_manifoldness_and_euler() {
    // Unit corner tet and a tet below it sharing the edge 0-1 only. V = 6, E = 11, F = 8, T = 2:
    // 2 (V - E + F - T) = 2; the skin has V = 6, E = 11, F = 8: chi = 3.
    let nodes = vec![
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(0., -1., 0.),
        p(0., 0., -1.),
    ];
    let tets = vec![[0, 1, 2, 3], [0, 1, 4, 5]];
    let m = mesh(nodes, tets.clone(), skin(&tets));
    let report = m.validate();
    assert!(
        found(&report, Check::Manifoldness, &Site::Edge(0, 1)),
        "violations: {report}"
    );
    assert!(
        found(&report, Check::Euler, &Site::Mesh),
        "violations: {report}"
    );
    assert!(
        !found_check(&report, Check::Watertightness),
        "violations: {report}"
    );
}

#[test]
fn untagged_face_fails_watertightness() {
    // Two tets sharing the face 0-1-2; the skin has six triangles and the first is left out of `boundary`.
    // V = 5, E = 9, F = 6 on the skin: chi = 2 = 2 (5 - 9 + 7 - 2), so Euler holds.
    let nodes = vec![
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(0., 0., -1.),
    ];
    let tets = vec![[0, 1, 2, 3], [0, 2, 1, 4]];
    let mut tagged = skin(&tets);
    let left_out = tagged.remove(0);
    let m = mesh(nodes, tets, tagged);
    let report = m.validate();
    assert!(
        found(
            &report,
            Check::Watertightness,
            &Site::Triangle(key(left_out))
        ),
        "violations: {report}"
    );
    assert!(!found_check(&report, Check::Euler), "violations: {report}");
    assert!(
        !found_check(&report, Check::Manifoldness),
        "violations: {report}"
    );
}

#[test]
fn tet10_mid_out_of_range_fails_index() {
    // oracle: spec ADR-0024 (mid-edge indices are mesh indices) and ADR-0021 (the check list, pinned in
    // tests, does not grow): `Index` fails naming the tet and stops the later checks, as for a corner index.
    // Two tets sharing the face 0-1-2, apexes 3 and 4; nodes 5..=13 are the nine distinct edge midpoints, in
    // VTK_QUADRATIC_TETRA edge order: tet 0 has 5 (0-1), 6 (1-2), 7 (2-0), 8 (0-3), 9 (1-3), 10 (2-3); tet 1
    // is [0, 2, 1, 4]: 7 (0-2), 6 (2-1), 5 (1-0), 11 (0-4), 12 (2-4), 13 (1-4). Tet 1's last mid is 99.
    let corners = [
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(0., 0., -1.),
    ];
    let mid = |a: usize, b: usize| {
        let (a, b) = (corners[a], corners[b]);
        p(
            (a.x.value() + b.x.value()) / 2.,
            (a.y.value() + b.y.value()) / 2.,
            (a.z.value() + b.z.value()) / 2.,
        )
    };
    let mut nodes = corners.to_vec();
    nodes.extend([
        mid(0, 1),
        mid(1, 2),
        mid(2, 0),
        mid(0, 3),
        mid(1, 3),
        mid(2, 3),
        mid(0, 4),
        mid(2, 4),
        mid(1, 4),
    ]);
    let tets = vec![[0, 1, 2, 3], [0, 2, 1, 4]];
    let mut m = mesh(nodes, tets.clone(), skin(&tets));
    m.tet_mids = vec![[5, 6, 7, 8, 9, 10], [7, 6, 5, 11, 12, 99]];
    // Each skin triangle carries its in-range mid-edge nodes (edges 0-1, 1-2, 2-0), as a Tet10 mesh does, so
    // tet 1's mid is the only violation.
    let edge_mid = |a: usize, b: usize| {
        let key = (a.min(b), a.max(b));
        [
            (0, 1, 5),
            (1, 2, 6),
            (0, 2, 7),
            (0, 3, 8),
            (1, 3, 9),
            (2, 3, 10),
            (0, 4, 11),
            (2, 4, 12),
            (1, 4, 13),
        ]
        .iter()
        .find(|e| (e.0, e.1) == key)
        .map(|e| e.2)
        .expect("a skin edge is one of the nine mesh edges")
    };
    let skin_mids = skin(&tets)
        .iter()
        .map(|t| {
            [
                edge_mid(t[0], t[1]),
                edge_mid(t[1], t[2]),
                edge_mid(t[2], t[0]),
            ]
        })
        .collect();
    m.boundary_mids = BTreeMap::from([("gmsh:1".to_string(), skin_mids)]);
    let report = m.validate();
    assert_eq!(report.ran(), [Check::Index], "{report}");
    assert!(
        found(&report, Check::Index, &Site::Tet(1)),
        "violations: {report}"
    );
    assert_eq!(report.violations().len(), 1, "violations: {report}");
}

#[test]
fn surplus_boundary_mids_site() {
    // oracle: spec issue 525 (the reporter's case) and ADR-0024: a surplus `boundary_mids` entry is sited at
    // its tag's last boundary triangle, never at a triangle `boundary` does not have.
    // One Tet10 tet, one skin triangle [0, 2, 1]; the tag's mids list has two entries, the second naming node 99.
    let nodes = vec![
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(0.5, 0., 0.),
        p(0.5, 0.5, 0.),
        p(0., 0.5, 0.),
        p(0., 0., 0.5),
        p(0.5, 0., 0.5),
        p(0., 0.5, 0.5),
    ];
    let mut m = mesh(nodes, vec![[0, 1, 2, 3]], vec![[0, 2, 1]]);
    m.tet_mids = vec![[4, 5, 6, 7, 8, 9]];
    m.boundary_mids = BTreeMap::from([("gmsh:1".to_string(), vec![[4, 5, 6], [4, 5, 99]])]);
    let report = m.validate();
    let face = |triangle| Site::Face {
        tag: "gmsh:1".to_string(),
        triangle,
    };
    assert!(
        !found(&report, Check::Index, &face(1)),
        "a violation sited at a triangle the tag does not have: {report}"
    );
    assert!(
        found(&report, Check::Index, &face(0)),
        "violations: {report}"
    );
}

#[test]
fn mids_only_tag_site() {
    // oracle: spec issue 642 (review M3 round 1, finding 4) and ADR-0024: a `boundary_mids` tag with no
    // `boundary` triangles is sited at the mesh and named in the text, never at a triangle it does not have.
    // The same Tet10 tet as above; tag "gmsh:2" has one mids entry and no corner triangles.
    let nodes = vec![
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(0.5, 0., 0.),
        p(0.5, 0.5, 0.),
        p(0., 0.5, 0.),
        p(0., 0., 0.5),
        p(0.5, 0., 0.5),
        p(0., 0.5, 0.5),
    ];
    let mut m = mesh(nodes, vec![[0, 1, 2, 3]], vec![[0, 2, 1]]);
    m.tet_mids = vec![[4, 5, 6, 7, 8, 9]];
    m.boundary_mids = BTreeMap::from([
        ("gmsh:1".to_string(), vec![[4, 5, 6]]),
        ("gmsh:2".to_string(), vec![[4, 5, 6]]),
    ]);
    let report = m.validate();
    assert!(
        report
            .violations()
            .iter()
            .any(|v| v.check == Check::Index && v.site == Site::Mesh && v.why.contains("gmsh:2")),
        "no Index violation at Site::Mesh naming the tag: {report}"
    );
    assert!(
        !report.violations().iter().any(|v| matches!(
            &v.site,
            Site::Face { tag, .. } if tag == "gmsh:2"
        )),
        "a violation sited at a triangle the tag does not have: {report}"
    );
}
