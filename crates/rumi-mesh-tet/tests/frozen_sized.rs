//! ADR-0071: `refine_frozen_sized` is the frozen driver with a size bound. It returns the surface it received, and no
//! tet outside its exception has an edge longer than the bound or a radius-edge ratio above `bound`; a bound no edge
//! reaches leaves it the unsized driver's mesh, and a bound that is not finite and positive is refused.
//!
//! oracle: property spec E4-09 as ADR-0071 amends it (`refine_frozen_sized`: boundary equals `received`, no tet outside
//! the exception over either bound, `InvalidBound`); edge lengths and the radius-edge ratio (Crelle's formula) computed
//! here, sharing no code with the driver

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_core::units::{Angle, Length, Point3};
use rumi_mesh_surf::{Params, Sizing, mesh};
use rumi_mesh_tet::{
    DEFAULT_RADIUS_EDGE, Frozen, Recovered, TetError, recover, refine_frozen, refine_frozen_sized,
};
use rumi_validate::{BrepChecks, Check, Validate};

/// The cap on the node count: far above what either input needs (the slab at 0.1 mm and a bound of sqrt(2) times
/// that measured about 4100 nodes after the improvement pass, ADR-0071).
const NODE_CAP: usize = 100_000;

/// The sized surface of the only solid of the STEP `file` (`fixtures/` relative) at `h` mm, 20 degrees, recovered.
fn recovered(file: &str, h: f64) -> Recovered {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(file);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("the STEP reads");
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(h),
            min_angle: Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    let brep = &model.solids[0].brep;
    let surface = mesh(brep, brep.solid_ids().next().unwrap(), &params).expect("surface meshes");
    recover(&surface, &[]).expect("recovers")
}

/// The longest edge of the tet `t`, in mm.
fn longest_edge(nodes: &[Point3], t: &[usize; 4]) -> f64 {
    let at = |i: usize| {
        let q = nodes[i];
        [q.x.value(), q.y.value(), q.z.value()]
    };
    let mut longest = 0.0_f64;
    for (i, &a) in t.iter().enumerate() {
        for &b in &t[i + 1..] {
            let (p, q) = (at(a), at(b));
            let l = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
            longest = longest.max(l);
        }
    }
    longest
}

/// The circumradius over the shortest edge of the tet `p`, by Crelle's formula.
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

/// Each tag's triangles as a sorted set, each rotated to start at its smallest node (the winding is kept).
fn as_sets(b: &BTreeMap<String, Vec<[usize; 3]>>) -> BTreeMap<String, Vec<[usize; 3]>> {
    b.iter()
        .map(|(tag, tris)| {
            let mut tris: Vec<[usize; 3]> = tris
                .iter()
                .map(|&[a, b, c]| {
                    let k = (0..3).min_by_key(|&k| [a, b, c][k]).unwrap();
                    [[a, b, c], [b, c, a], [c, a, b]][k]
                })
                .collect();
            tris.sort_unstable();
            (tag.clone(), tris)
        })
        .collect()
}

/// The tets of `f`'s mesh outside its exception with an edge longer than `bound` mm.
fn over(f: &Frozen, bound: f64) -> usize {
    let exception: HashSet<usize> = f.refined.exception.iter().copied().collect();
    let m = &f.refined.mesh;
    m.tets
        .iter()
        .enumerate()
        .filter(|(i, t)| !exception.contains(i) && longest_edge(&m.nodes, t) > bound)
        .count()
}

/// Given the hex prism's surface at 5 mm and the slab of `fixtures/heat_load` at 0.1 mm, each recovered; when each is
/// refined frozen with a size bound of sqrt(2) h (the bound the in-house mesher passes, ADR-0071) and without one; then
/// the sized mesh passes every check, its boundary is the one it received and `recover`'s, no tet outside its
/// exception has an edge over the bound or a radius-edge ratio over 2.5, and the unsized mesh has such long tets (so the
/// bound is what removed them).
#[test]
fn the_sized_frozen_driver_keeps_the_surface_and_bounds_every_edge_outside_its_exception() {
    for (file, h) in [("step/hex_prism.step", 5.0), ("heat_load/slab.step", 0.1)] {
        let recovered = recovered(file, h);
        let bound = h * std::f64::consts::SQRT_2;
        let free = refine_frozen(&recovered, DEFAULT_RADIUS_EDGE, NODE_CAP).expect("refines");
        let sized = refine_frozen_sized(
            &recovered,
            DEFAULT_RADIUS_EDGE,
            Length::new(bound),
            NODE_CAP,
        )
        .unwrap_or_else(|e| panic!("{file}: {e}"));
        let m = &sized.refined.mesh;

        let report = m.validate();
        assert!(report.is_pass(), "{file}: {report}");
        for check in Check::ALL {
            assert!(report.ran().contains(&check), "{file}: {check} did not run");
        }
        assert_eq!(
            m.boundary, sized.received,
            "{file}: not the boundary received"
        );
        assert_eq!(
            as_sets(&m.boundary),
            as_sets(&recovered.mesh.boundary),
            "{file}: the boundary changed"
        );
        assert_eq!(
            m.nodes[..recovered.mesh.nodes.len()],
            recovered.mesh.nodes[..],
            "{file}: an input node moved"
        );
        assert!(sized.refined.steiner.is_empty(), "{file}: a Steiner point");

        assert_eq!(over(&sized, bound), 0, "{file}: tets over {bound} mm");
        let ratio = DEFAULT_RADIUS_EDGE.value().value();
        let exception: HashSet<usize> = sized.refined.exception.iter().copied().collect();
        for (i, t) in m.tets.iter().enumerate() {
            if !exception.contains(&i) {
                let re = radius_edge(t.map(|v| m.nodes[v]));
                assert!(re <= ratio, "{file}: tet {i} radius-edge {re}");
            }
        }
        let long = over(&free, bound);
        assert!(
            long > 0,
            "{file}: the unsized mesh has no tet over {bound} mm"
        );
        println!(
            "{file} at {h} mm, bound {bound:.4} mm: unsized {} nodes ({long} tets over), sized {} nodes, {} inserted, exception {} of {} tets",
            free.refined.mesh.nodes.len(),
            m.nodes.len(),
            sized.inserted,
            sized.refined.exception.len(),
            m.tets.len()
        );
    }
}

/// Given the hex prism's surface at 5 mm; when it is refined frozen with a bound no edge reaches (1 m) and without one;
/// then the two meshes are the same, node for node bit for bit, tet for tet, with the same exception.
#[test]
fn a_bound_no_edge_reaches_is_the_unsized_driver() {
    let recovered = recovered("step/hex_prism.step", 5.0);
    let free = refine_frozen(&recovered, DEFAULT_RADIUS_EDGE, NODE_CAP).expect("refines");
    let sized = refine_frozen_sized(
        &recovered,
        DEFAULT_RADIUS_EDGE,
        Length::new(1000.0),
        NODE_CAP,
    )
    .expect("refines sized");
    let bits = |m: &rumi_mesh::VolumeMesh| -> Vec<[u64; 3]> {
        m.nodes
            .iter()
            .map(|p| [p.x.value(), p.y.value(), p.z.value()].map(f64::to_bits))
            .collect()
    };
    assert_eq!(bits(&sized.refined.mesh), bits(&free.refined.mesh));
    assert_eq!(sized.refined.mesh.tets, free.refined.mesh.tets);
    assert_eq!(sized.refined.mesh.boundary, free.refined.mesh.boundary);
    assert_eq!(sized.refined.exception, free.refined.exception);
    assert_eq!(sized.inserted, free.inserted);
}

/// Given the hex prism's surface; when it is refined frozen with a bound of 0, -1 mm, NaN or infinity; then each is
/// `InvalidBound`.
#[test]
fn a_bound_that_is_not_finite_and_positive_is_refused() {
    let recovered = recovered("step/hex_prism.step", 5.0);
    for l in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let got = refine_frozen_sized(&recovered, DEFAULT_RADIUS_EDGE, Length::new(l), NODE_CAP);
        assert!(
            matches!(got, Err(TetError::InvalidBound { .. })),
            "{l}: {:?}",
            got.err()
        );
    }
}
