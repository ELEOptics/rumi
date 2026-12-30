//! `VolumeMesh::validate` on hexes, wedges and mixed meshes (ADR-0058): the six checks of `Check::ALL`.
//!
//! oracle: property the closed cell complex's own identities (2 chi(M) = chi(dM), the README's derivation) and
//! ADR-0058's cell order; the unit cube, unit right wedge and corner tet are closed by construction, and each
//! broken mesh breaks one stated invariant at a site read off its construction.

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::{VolumeMesh, merge};
use rumi_validate::{Check, Report, Site, Validate};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// The unit cube as one Hex8, its six faces as outward quads.
fn cube() -> VolumeMesh {
    VolumeMesh {
        nodes: vec![
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(1., 1., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
            p(1., 0., 1.),
            p(1., 1., 1.),
            p(0., 1., 1.),
        ],
        hexes: vec![[0, 1, 2, 3, 4, 5, 6, 7]],
        regions: vec!["cube".to_string()],
        boundary_quads: BTreeMap::from([
            ("bottom".to_string(), vec![[0, 3, 2, 1]]),
            ("top".to_string(), vec![[4, 5, 6, 7]]),
            ("side0".to_string(), vec![[0, 1, 5, 4]]),
            ("side1".to_string(), vec![[1, 2, 6, 5]]),
            ("side2".to_string(), vec![[2, 3, 7, 6]]),
            ("side3".to_string(), vec![[3, 0, 4, 7]]),
        ]),
        ..VolumeMesh::default()
    }
}

/// The unit right wedge over (0,0), (1,0), (0,1), z from `z` to `z + 1`.
fn wedge(z: f64) -> VolumeMesh {
    VolumeMesh {
        nodes: vec![
            p(0., 0., z),
            p(1., 0., z),
            p(0., 1., z),
            p(0., 0., z + 1.),
            p(1., 0., z + 1.),
            p(0., 1., z + 1.),
        ],
        wedges: vec![[0, 1, 2, 3, 4, 5]],
        regions: vec!["wedge".to_string()],
        boundary: BTreeMap::from([("ends".to_string(), vec![[0, 2, 1], [3, 4, 5]])]),
        boundary_quads: BTreeMap::from([(
            "sides".to_string(),
            vec![[0, 1, 4, 3], [1, 2, 5, 4], [2, 0, 3, 5]],
        )]),
        ..VolumeMesh::default()
    }
}

/// A Tet10 corner tet at x = 10, its four faces tagged `tet` with their mid-edge nodes.
fn tet10() -> VolumeMesh {
    VolumeMesh {
        nodes: vec![
            p(10., 0., 0.),
            p(11., 0., 0.),
            p(10., 1., 0.),
            p(10., 0., 1.),
            p(10.5, 0., 0.),
            p(10.5, 0.5, 0.),
            p(10., 0.5, 0.),
            p(10., 0., 0.5),
            p(10.5, 0., 0.5),
            p(10., 0.5, 0.5),
        ],
        tets: vec![[0, 1, 2, 3]],
        regions: vec!["tet".to_string()],
        boundary: BTreeMap::from([(
            "tet".to_string(),
            vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        )]),
        tet_mids: vec![[4, 5, 6, 7, 8, 9]],
        boundary_mids: BTreeMap::from([(
            "tet".to_string(),
            vec![[6, 5, 4], [4, 8, 7], [7, 9, 6], [5, 9, 8]],
        )]),
        ..VolumeMesh::default()
    }
}

/// The Tet10 tet (nodes 0..10), the cube (10..18) and a wedge above it at z = 3 (18..24): cells 0, 1, 2.
fn mixed() -> VolumeMesh {
    let lens = merge(&cube(), &wedge(3.)).expect("distinct tags and regions");
    merge(&tet10(), &lens).expect("distinct tags and regions")
}

/// The cube, a wedge on its x = 1 face and a Tet4 under the wedge's bottom triangle, all sharing nodes: a hex-wedge
/// quad face and a wedge-tet triangle face are interior. Cells in order: tet 0, hex 1, wedge 2.
fn joined() -> VolumeMesh {
    let mut m = cube();
    m.nodes
        .extend([p(2., 0., 0.), p(2., 0., 1.), p(1., 0., -1.)]);
    m.wedges = vec![[1, 8, 2, 5, 9, 6]];
    // The wedge's bottom triangle 1-8-2 seen from below is the tet's top face.
    m.tets = vec![[1, 2, 8, 10]];
    m.regions = vec!["tet".into(), "cube".into(), "wedge".into()];
    m.boundary_quads.remove("side1");
    m.boundary = BTreeMap::from([
        ("wedge".to_string(), vec![[5, 9, 6]]),
        ("tet".to_string(), vec![[1, 10, 8], [8, 10, 2], [2, 10, 1]]),
    ]);
    m.boundary_quads
        .insert("wedge".to_string(), vec![[1, 8, 9, 5], [8, 2, 6, 9]]);
    m
}

fn sites(report: &Report, check: Check) -> Vec<Site> {
    report
        .violations()
        .iter()
        .filter(|v| v.check == check)
        .map(|v| v.site.clone())
        .collect()
}

fn face(tag: &str, triangle: usize) -> Site {
    Site::Face {
        tag: tag.to_string(),
        triangle,
    }
}

#[test]
fn a_hex_a_wedge_and_a_mixed_mesh_pass_all_six_checks() {
    for mesh in [cube(), wedge(0.), mixed(), joined()] {
        let report = mesh.validate();
        assert_eq!(report.ran(), Check::ALL, "{report}");
        assert!(report.is_pass(), "{report}");
    }
}

#[test]
fn each_check_catches_its_defect_on_hexes_and_wedges() {
    // Index: a hex and a wedge naming a node past the end, a quad doing so, and a Tet10 face without its mid-edge
    // nodes; every later check is stopped.
    let mut out = mixed();
    out.hexes[0][6] = 99;
    out.wedges[0][0] = 99;
    let report = out.validate();
    assert_eq!(report.ran(), [Check::Index], "{report}");
    assert_eq!(
        sites(&report, Check::Index),
        [Site::Cell(1), Site::Cell(2)],
        "{report}"
    );
    let mut quad = cube();
    quad.boundary_quads.get_mut("top").unwrap()[0][0] = 99;
    let report = quad.validate();
    assert_eq!(report.ran(), [Check::Index], "{report}");
    assert_eq!(sites(&report, Check::Index), [Site::Mesh], "{report}");
    let mut short = cube();
    short.regions.clear();
    let report = short.validate();
    assert_eq!(sites(&report, Check::Index), [Site::Cell(0)], "{report}");
    let mut no_mids = mixed();
    no_mids.boundary_mids.remove("tet");
    // `boundary_mids` must stay non-empty for no other reason than the tet tag's own absence.
    let report = no_mids.validate();
    assert_eq!(sites(&report, Check::Index), [face("tet", 0)], "{report}");

    // Orientation: an inverted hex, an inverted wedge, a quad and a wedge triangle wound inward.
    let mut inverted = mixed();
    inverted.wedges[0] = {
        let [a, b, c, d, e, f] = inverted.wedges[0];
        [a, c, b, d, f, e]
    };
    let report = inverted.validate();
    assert_eq!(
        sites(&report, Check::Orientation),
        [Site::Cell(2)],
        "{report}"
    );
    let mut flipped = cube();
    flipped.hexes = vec![[4, 5, 6, 7, 0, 1, 2, 3]];
    let report = flipped.validate();
    assert_eq!(
        sites(&report, Check::Orientation),
        [Site::Cell(0)],
        "{report}"
    );
    let mut quad_in = mixed();
    quad_in.boundary_quads.get_mut("top").unwrap()[0].reverse();
    let report = quad_in.validate();
    assert_eq!(
        sites(&report, Check::Orientation),
        [Site::Cell(1)],
        "{report}"
    );
    let mut tri_in = wedge(0.);
    tri_in.boundary.get_mut("ends").unwrap()[1] = [3, 5, 4];
    let report = tri_in.validate();
    assert_eq!(
        sites(&report, Check::Orientation),
        [face("ends", 1)],
        "{report}"
    );

    // Conformity: a repeated hex and a repeated wedge (their nodes permuted), named in cell order.
    let mut twice = mixed();
    twice.hexes.push(twice.hexes[0]);
    twice.wedges.push(twice.wedges[0]);
    twice.regions = ["tet", "cube", "cube", "wedge", "wedge"]
        .map(String::from)
        .to_vec();
    let report = twice.validate();
    assert_eq!(
        sites(&report, Check::Conformity),
        [Site::Cell(2), Site::Cell(4)],
        "{report}"
    );

    // Watertightness: an untagged quad (sited at its cell), an untagged wedge triangle, a tagged interior quad.
    let mut open = mixed();
    open.boundary_quads.remove("top");
    let report = open.validate();
    assert_eq!(
        sites(&report, Check::Watertightness),
        [Site::Cell(1)],
        "{report}"
    );
    let mut open_tri = wedge(0.);
    open_tri.boundary.get_mut("ends").unwrap().pop();
    let report = open_tri.validate();
    assert_eq!(
        sites(&report, Check::Watertightness),
        [Site::Triangle([3, 4, 5])],
        "{report}"
    );
    let mut interior = joined();
    interior
        .boundary_quads
        .insert("between".to_string(), vec![[1, 2, 6, 5]]);
    let report = interior.validate();
    assert_eq!(
        sites(&report, Check::Watertightness),
        [Site::Mesh],
        "{report}"
    );

    // Manifoldness and Euler: two cubes that share only the edge 2-6. V = 14, E = 23, F = 12, C = 2 gives
    // 2 chi(M) = 2, while the skin has V - E + F = 3.
    let mut pinched = cube();
    let mut other = cube();
    other.nodes = other
        .nodes
        .iter()
        .map(|n| p(n.x.value() + 1., n.y.value() + 1., n.z.value()))
        .collect();
    // The second cube's nodes 0 and 4 are the first's 2 and 6; the other six are new.
    let ids = [2, 8, 9, 10, 6, 11, 12, 13];
    for (k, n) in other.nodes.iter().enumerate() {
        if k != 0 && k != 4 {
            pinched.nodes.push(*n);
        }
    }
    pinched.hexes.push(ids);
    pinched.regions.push("cube".to_string());
    for (tag, quads) in &other.boundary_quads {
        let quads = quads.iter().map(|q| q.map(|n| ids[n]));
        pinched.boundary_quads.get_mut(tag).unwrap().extend(quads);
    }
    let report = pinched.validate();
    assert_eq!(report.ran(), Check::ALL, "{report}");
    assert_eq!(
        sites(&report, Check::Manifoldness),
        [Site::Node(2), Site::Node(6), Site::Edge(2, 6)],
        "{report}"
    );
    assert_eq!(sites(&report, Check::Euler), [Site::Mesh], "{report}");
}
