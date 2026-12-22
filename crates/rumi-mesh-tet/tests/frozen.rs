//! Plan #2470 O2 (#2475): `refine_frozen` of the hex prism's sized surface (5 mm, `min_angle` 20 degrees) returns the
//! surface it received, node for node and triangle for triangle, and no tet outside the exception has a radius-edge
//! ratio above the bound.
//!
//! oracle: property spec E4-09 (`refine_frozen`: boundary equals `received`; the hex prism has no wall swap, so its boundary
//! also equals `recovered`'s, with no Steiner point; no tet outside the exception above the bound), the radius-edge ratio by Crelle's formula

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_core::units::{Angle, Length, Point3};
use rumi_mesh_surf::{Params, Sizing, mesh};
use rumi_mesh_tet::{DEFAULT_RADIUS_EDGE, improve, recover, refine_frozen};
use rumi_validate::{BrepChecks, Check, Validate};

/// The cap on the node count: far above what the hex prism at 5 mm needs (68 nodes measured, plan #2470).
const NODE_CAP: usize = 10_000;

/// The circumradius over the shortest edge of the tet `p`, by Crelle's formula: it shares no code with the driver.
fn radius_edge(p: [Point3; 4]) -> f64 {
    let q = p.map(|q| [q.x.value(), q.y.value(), q.z.value()]);
    let d = |i: usize, j: usize| {
        let v = [0, 1, 2].map(|k| q[i][k] - q[j][k]);
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    };
    let (a, b, c) = (d(0, 1) * d(2, 3), d(0, 2) * d(1, 3), d(0, 3) * d(1, 2));
    let u = [0, 1, 2].map(|k| q[1][k] - q[0][k]);
    let v = [0, 1, 2].map(|k| q[2][k] - q[0][k]);
    let w = [0, 1, 2].map(|k| q[3][k] - q[0][k]);
    let det = u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
        + u[2] * (v[0] * w[1] - v[1] * w[0]);
    let volume = det.abs() / 6.0;
    let radius = ((a + b + c) * (a + b - c) * (a - b + c) * (-a + b + c)).sqrt() / (24.0 * volume);
    let shortest = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
        .iter()
        .map(|&(i, j)| d(i, j))
        .fold(f64::INFINITY, f64::min);
    radius / shortest
}

/// Each tag's triangles as a sorted set, each triangle rotated to start at its smallest node (the winding is kept):
/// the order of a patch's triangles is the store's, not a property of the boundary.
fn as_sets(b: &BTreeMap<String, Vec<[usize; 3]>>) -> BTreeMap<String, Vec<[usize; 3]>> {
    b.iter()
        .map(|(tag, tris)| {
            let mut tris: Vec<[usize; 3]> = tris
                .iter()
                .map(|&[a, b, c]| {
                    let k = [a, b, c]
                        .iter()
                        .enumerate()
                        .min_by_key(|&(_, &v)| v)
                        .unwrap()
                        .0;
                    [[a, b, c], [b, c, a], [c, a, b]][k]
                })
                .collect();
            tris.sort_unstable();
            (tag.clone(), tris)
        })
        .collect()
}

#[test]
fn hex_prism_refines_frozen() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("hex_prism reads");
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(5.0),
            min_angle: Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    let brep = &model.solids[0].brep;
    let surface = mesh(brep, brep.solid_ids().next().unwrap(), &params).expect("surface meshes");
    let recovered = recover(&surface, &[]).expect("recovers");
    assert!(
        recovered.steiner.is_empty(),
        "the sized surface needs no Steiner point"
    );

    let frozen = refine_frozen(&recovered, DEFAULT_RADIUS_EDGE, NODE_CAP).expect("refines frozen");
    let m = &frozen.refined.mesh;
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }

    assert_eq!(
        as_sets(&m.boundary),
        as_sets(&recovered.mesh.boundary),
        "the boundary changed"
    );
    assert_eq!(
        m.boundary, frozen.received,
        "the boundary is not what the driver received"
    );
    assert_eq!(
        m.nodes[..recovered.mesh.nodes.len()],
        recovered.mesh.nodes[..],
        "an input node moved"
    );
    assert!(frozen.refined.steiner.is_empty());

    let bound = DEFAULT_RADIUS_EDGE.value().value();
    let exception: std::collections::HashSet<usize> =
        frozen.refined.exception.iter().copied().collect();
    for (i, t) in m.tets.iter().enumerate() {
        if exception.contains(&i) {
            continue;
        }
        let re = radius_edge(t.map(|v| m.nodes[v]));
        assert!(
            re <= bound,
            "tet {i} {t:?} has radius-edge {re}, over {bound}"
        );
    }
}

/// The smallest dihedral (radians) of the positive tet `p` from the outward normals of its faces (a negative tet reads
/// the same angles, from inward normals): it shares no code with `improve`.
fn min_dihedral(p: [Point3; 4]) -> f64 {
    let q = p.map(|q| [q.x.value(), q.y.value(), q.z.value()]);
    let sub = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    // The unit normal of the face opposite corner k, pointing out of the tet.
    let normal = |k: usize| {
        let [a, b, c] = match k {
            0 => [1, 2, 3],
            1 => [0, 2, 3],
            2 => [0, 1, 3],
            _ => [0, 1, 2],
        };
        let mut n = cross(sub(q[b], q[a]), sub(q[c], q[a]));
        // One convention for the whole tet, not a side test per face, which is rounding noise on a flat tet (#3318):
        // in this order the faces opposite 1 and 3 wind toward their corner on a positive tet.
        if k % 2 == 1 {
            n = n.map(|x| -x);
        }
        let l = dot(n, n).sqrt();
        n.map(|x| x / l)
    };
    let mut worst = std::f64::consts::PI;
    for (i, j) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
        let mut other = (0..4).filter(|&k| k != i && k != j);
        let (k, l) = (other.next().unwrap(), other.next().unwrap());
        let angle = std::f64::consts::PI - dot(normal(k), normal(l)).clamp(-1.0, 1.0).acos();
        worst = worst.min(angle);
    }
    worst
}

/// The hex prism's sized surface, recovered.
fn hex_recovered() -> rumi_mesh_tet::Recovered {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("hex_prism reads");
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(5.0),
            min_angle: Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    let brep = &model.solids[0].brep;
    let surface = mesh(brep, brep.solid_ids().next().unwrap(), &params).expect("surface meshes");
    recover(&surface, &[]).expect("recovers")
}

#[test]
fn improve_lifts_the_hex_prism() {
    // oracle: property spec E4-09 (`improve`: the worst dihedral outside the exception rises, the boundary and its
    // nodes are the input's bit for bit, the exception tets are untouched, `Check::ALL`), the dihedral by the
    // face normals of each tet
    let recovered = hex_recovered();
    let frozen = refine_frozen(&recovered, DEFAULT_RADIUS_EDGE, NODE_CAP).expect("refines frozen");
    let before = &frozen.refined;
    let improved = improve(before, NODE_CAP).expect("improves");
    let after = &improved.refined;
    let m = &after.mesh;

    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }

    let worst = |r: &rumi_mesh_tet::Refined| {
        let exception: std::collections::HashSet<usize> = r.exception.iter().copied().collect();
        r.mesh
            .tets
            .iter()
            .enumerate()
            .filter(|(i, _)| !exception.contains(i))
            .map(|(_, t)| min_dihedral(t.map(|v| r.mesh.nodes[v])))
            .fold(std::f64::consts::PI, f64::min)
    };
    let (b, a) = (worst(before), worst(after));
    assert!(
        a > b,
        "the worst dihedral did not rise: {:.3} deg before, {:.3} after ({:?})",
        b.to_degrees(),
        a.to_degrees(),
        improved.ops
    );

    assert_eq!(m.boundary, before.mesh.boundary, "the boundary changed");
    let boundary_nodes: std::collections::BTreeSet<usize> =
        m.boundary.values().flatten().flatten().copied().collect();
    for &v in &boundary_nodes {
        assert_eq!(m.nodes[v], before.mesh.nodes[v], "boundary node {v} moved");
    }
    assert!(after.steiner.is_empty());
    // The exception's tets keep their four nodes, at their coordinates, in order.
    let corners = |r: &rumi_mesh_tet::Refined| -> Vec<[Point3; 4]> {
        r.exception
            .iter()
            .map(|&i| r.mesh.tets[i].map(|v| r.mesh.nodes[v]))
            .collect()
    };
    assert_eq!(corners(after), corners(before), "an exception tet changed");
}

#[test]
fn improve_ignores_the_exception() {
    // oracle: property spec E4-09 as amended by #2539 (`improve` locks the boundary only: with every tet named in
    // the input exception, the worst dihedral over the whole mesh rises, the output exception is empty, the boundary
    // and its nodes are the input's bit for bit, `Check::ALL`), the dihedral by the face normals of each tet
    let recovered = hex_recovered();
    let frozen = refine_frozen(&recovered, DEFAULT_RADIUS_EDGE, NODE_CAP).expect("refines frozen");
    let mut before = frozen.refined.clone();
    before.exception = (0..before.mesh.tets.len()).collect();
    let improved = improve(&before, NODE_CAP).expect("improves");
    let after = &improved.refined;
    let m = &after.mesh;

    assert!(after.exception.is_empty(), "the exception is not empty");
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }

    let worst = |r: &rumi_mesh_tet::Refined| {
        r.mesh
            .tets
            .iter()
            .map(|t| min_dihedral(t.map(|v| r.mesh.nodes[v])))
            .fold(std::f64::consts::PI, f64::min)
    };
    let (b, a) = (worst(&before), worst(after));
    assert!(
        a > b,
        "the worst dihedral did not rise: {:.3} deg before, {:.3} after ({:?})",
        b.to_degrees(),
        a.to_degrees(),
        improved.ops
    );

    assert_eq!(m.boundary, before.mesh.boundary, "the boundary changed");
    let boundary_nodes: std::collections::BTreeSet<usize> =
        m.boundary.values().flatten().flatten().copied().collect();
    for &v in &boundary_nodes {
        assert_eq!(m.nodes[v], before.mesh.nodes[v], "boundary node {v} moved");
    }
}

#[test]
fn scaling_the_hex_prism_by_2_scales_the_nodes_by_2() {
    // oracle: metamorphic spec E4-09 (a uniform scaling of the input by 2 scales the outputs' nodes by 2: the hex
    // prism's sized surface at 5 mm, and the same surface scaled to 10 mm)
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/hex_prism.step");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("hex_prism reads");
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(5.0),
            min_angle: Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    let brep = &model.solids[0].brep;
    let small = mesh(brep, brep.solid_ids().next().unwrap(), &params).expect("surface meshes");
    // A scale by 2 is exact in f64.
    let mut big = small.clone();
    for p in &mut big.nodes {
        *p = Point3 {
            x: Length::new(p.x.value() * 2.0),
            y: Length::new(p.y.value() * 2.0),
            z: Length::new(p.z.value() * 2.0),
        };
    }

    let same_doubled = |stage: &str, ma: &rumi_mesh::VolumeMesh, mb: &rumi_mesh::VolumeMesh| {
        assert_eq!(
            ma.nodes.len(),
            mb.nodes.len(),
            "{stage}: the node counts differ"
        );
        for (i, (p, q)) in ma.nodes.iter().zip(&mb.nodes).enumerate() {
            let doubled = [p.x, p.y, p.z].map(|c| c.value() * 2.0);
            assert_eq!(
                [q.x.value(), q.y.value(), q.z.value()].map(f64::to_bits),
                doubled.map(f64::to_bits),
                "{stage}: node {i} is not the doubled node"
            );
        }
        assert_eq!(ma.tets, mb.tets, "{stage}: the tets differ");
        assert_eq!(ma.boundary, mb.boundary, "{stage}: the boundary differs");
    };
    let run = |s: &rumi_mesh::SurfaceMesh| {
        let recovered = recover(s, &[]).expect("recovers");
        refine_frozen(&recovered, DEFAULT_RADIUS_EDGE, NODE_CAP).expect("refines frozen")
    };
    let (a, b) = (run(&small), run(&big));
    same_doubled("refine_frozen", &a.refined.mesh, &b.refined.mesh);
    let ia = improve(&a.refined, NODE_CAP).expect("improves");
    let ib = improve(&b.refined, NODE_CAP).expect("improves");
    same_doubled("improve", &ia.refined.mesh, &ib.refined.mesh);
    // `Ops` has no `PartialEq` (src is outside this item's files): its fields are counts, so `Debug` compares them.
    assert_eq!(
        format!("{:?}", ia.ops),
        format!("{:?}", ib.ops),
        "the improve op counts differ"
    );
}
