//! `rumi_mesh::merge::drop_regions` (#3394): the mesh left after dropping a region passes `rumi_validate`.
//!
//! oracle: property rumi-validate's mesh and cell checkers (a closed, conformal, positively oriented mesh with
//! no orphan node); the dropped tet's faces become one tagged interface, so the kept tet's skin stays closed.

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh::merge::drop_regions;
use rumi_validate::Validate;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// Two Tet10 tets bonded on the triangle (0, 1, 2): `a` above it, `b` below, every outer face tagged
/// `a_side` or `b_side`.
fn bonded_pair() -> VolumeMesh {
    let mut nodes = vec![
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(0., 0., -1.),
    ];
    // 5-7: shared edges 0-1, 1-2, 2-0; 8-10: a's 0-3, 1-3, 2-3; 11-13: b's 0-4, 2-4, 1-4.
    for (i, j) in [
        (0, 1),
        (1, 2),
        (2, 0),
        (0, 3),
        (1, 3),
        (2, 3),
        (0, 4),
        (2, 4),
        (1, 4),
    ] {
        let (c, d) = (nodes[i], nodes[j]);
        nodes.push(p(
            (c.x.value() + d.x.value()) / 2.,
            (c.y.value() + d.y.value()) / 2.,
            (c.z.value() + d.z.value()) / 2.,
        ));
    }
    VolumeMesh {
        nodes,
        tets: vec![[0, 1, 2, 3], [0, 2, 1, 4]],
        regions: vec!["a".into(), "b".into()],
        boundary: BTreeMap::from([
            ("a_side".to_string(), vec![[1, 2, 3], [2, 0, 3], [0, 1, 3]]),
            ("b_side".to_string(), vec![[2, 1, 4], [1, 0, 4], [0, 2, 4]]),
        ]),
        tet_mids: vec![[5, 6, 7, 8, 9, 10], [7, 6, 5, 11, 12, 13]],
        boundary_mids: BTreeMap::from([
            (
                "a_side".to_string(),
                vec![[6, 10, 9], [7, 8, 10], [5, 9, 8]],
            ),
            (
                "b_side".to_string(),
                vec![[6, 13, 12], [5, 11, 13], [7, 12, 11]],
            ),
        ]),
        ..VolumeMesh::default()
    }
}

#[test]
fn dropping_a_region_leaves_a_mesh_that_validates() {
    let pair = bonded_pair();
    // the fixture itself is closed, or the check below would prove nothing
    assert!(
        pair.validate().is_pass(),
        "{:?}",
        pair.validate().violations()
    );
    let m = drop_regions(&pair, &["b"]).unwrap();
    let report = m.validate();
    assert!(!report.ran().is_empty());
    assert!(report.is_pass(), "{:?}", report.violations());
    assert_eq!(m.boundary["a:b"].len(), 1);
}
