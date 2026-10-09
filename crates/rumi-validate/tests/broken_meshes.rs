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
#[ignore = "#261: M2 acceptance"]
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
#[ignore = "#261: M2 acceptance"]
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
#[ignore = "#261: M2 acceptance"]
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
#[ignore = "#261: M2 acceptance"]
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
