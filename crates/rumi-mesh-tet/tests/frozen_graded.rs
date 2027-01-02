//! ADR-0083 (CR #3370, row graded-size): `refine_frozen_graded` is the sized frozen driver with a size field in place of
//! one bound. A tet outside its exception has no edge longer than h(c) = min(`max_edge`, min_i (s_i + slope |c - p_i|)),
//! where c is the tet's centroid, p_i runs over the boundary nodes it received, and s_i is the mean length of p_i's
//! boundary edges.
//!
//! oracle: property ADR-0083's field, computed here over every boundary node, sharing no code with the driver's search
//! but in the same arithmetic as the ADR states it (edges in ascending node order, a node's lengths summed in that
//! order; the centroid summed over the tet's nodes in ascending id order; `sqrt` of the squared differences' sum), so a
//! tet at the field compares as the driver compared it, to the bit; fixture fixtures/repro/triplet-2816.txt (sha1 in
//! `fixtures/README.md`), whose surface at 5 mm is much finer than 5 mm at the lenses' rims

mod surface;

use std::collections::{BTreeMap, BTreeSet, HashSet};

use rumi_core::tolerance::{GRADE_SLOPE, RESTORE_SPLIT_ROUNDS};
use rumi_core::{Length, Ratio};
use rumi_mesh_tet::{
    DEFAULT_RADIUS_EDGE, Frozen, TetError, recover_split, refine_frozen_graded,
    refine_frozen_sized, refine_restored_graded, restore_walls,
};

type V3 = [f64; 3];

fn dist(a: V3, b: V3) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// ADR-0083's field over the boundary `received` of `f`'s mesh: each boundary node and its mean boundary edge length.
fn sources(f: &Frozen) -> Vec<(V3, f64)> {
    let m = &f.refined.mesh;
    let at = |v: usize| {
        [
            m.nodes[v].x.value(),
            m.nodes[v].y.value(),
            m.nodes[v].z.value(),
        ]
    };
    let mut edges: BTreeSet<[usize; 2]> = BTreeSet::new();
    for t in f.received.values().flatten() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edges.insert([a.min(b), a.max(b)]);
        }
    }
    let mut sum: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
    for [a, b] in edges {
        let l = dist(at(a), at(b));
        for v in [a, b] {
            let e = sum.entry(v).or_insert((0.0, 0));
            e.0 += l;
            e.1 += 1;
        }
    }
    sum.into_iter()
        .map(|(v, (s, n))| (at(v), s / n as f64))
        .collect()
}

/// The tets of `f`'s mesh outside its exception whose longest edge is over the field at their centroid, at `slope`.
fn over_field(f: &Frozen, max_edge: f64, slope: f64) -> usize {
    let src = sources(f);
    let m = &f.refined.mesh;
    let exception: HashSet<usize> = f.refined.exception.iter().copied().collect();
    let at = |v: usize| {
        [
            m.nodes[v].x.value(),
            m.nodes[v].y.value(),
            m.nodes[v].z.value(),
        ]
    };
    m.tets
        .iter()
        .enumerate()
        .filter(|(i, _)| !exception.contains(i))
        .filter(|(_, t)| {
            let mut s = **t;
            s.sort_unstable();
            let p = s.map(at);
            let c = [0, 1, 2].map(|k| (p[0][k] + p[1][k] + p[2][k] + p[3][k]) / 4.0);
            let h = src
                .iter()
                .fold(max_edge, |h, &(q, s)| h.min(s + slope * dist(c, q)));
            let mut longest = 0.0_f64;
            for i in 0..4 {
                for j in i + 1..4 {
                    longest = longest.max(dist(p[i], p[j]));
                }
            }
            longest > h
        })
        .count()
}

/// Given triplet-2816's surface at 5 mm, recovered with the split rounds; when it is refined frozen with the size bound
/// the in-house mesher passes (sqrt(2) h, ADR-0071) and graded at the user's slope; then the boundary is the one it
/// received, no tet outside its exception is over the field, and the sized driver's mesh at the same bound has such
/// tets (so the field is what removed them).
#[test]
fn the_graded_driver_bounds_every_tet_outside_its_exception_by_the_field() {
    let surface = surface::read_dump("triplet-2816");
    let recovered = recover_split(&surface, &[], RESTORE_SPLIT_ROUNDS).expect("recovers");
    let bound = 5.0 * std::f64::consts::SQRT_2;
    let cap = surface.nodes.len() * 100;
    let slope = GRADE_SLOPE.value();
    let graded = refine_frozen_graded(
        &recovered,
        DEFAULT_RADIUS_EDGE,
        Length::new(bound),
        GRADE_SLOPE,
        cap,
    )
    .expect("refines graded");
    let sized = refine_frozen_sized(&recovered, DEFAULT_RADIUS_EDGE, Length::new(bound), cap)
        .expect("refines sized");
    assert_eq!(
        graded.refined.mesh.boundary, graded.received,
        "not the boundary received"
    );
    assert_eq!(
        over_field(&graded, bound, slope),
        0,
        "graded: tets over the field"
    );
    let long = over_field(&sized, bound, slope);
    assert!(long > 0, "the sized mesh has no tet over the field");
    println!(
        "triplet-2816 at 5 mm, bound {bound:.4} mm, slope {slope}: sized {} nodes ({long} tets over the field), graded {} nodes, exception {} of {} tets",
        sized.refined.mesh.nodes.len(),
        graded.refined.mesh.nodes.len(),
        graded.refined.exception.len(),
        graded.refined.mesh.tets.len()
    );
}

/// A slope that is not finite and positive is refused, as a size bound that is not.
#[test]
fn a_slope_that_is_not_finite_and_positive_is_refused() {
    let surface = surface::read_dump("triplet-2816");
    let recovered = recover_split(&surface, &[], RESTORE_SPLIT_ROUNDS).expect("recovers");
    for slope in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        let r = refine_frozen_graded(
            &recovered,
            DEFAULT_RADIUS_EDGE,
            Length::new(5.0),
            Ratio::new(slope),
            1,
        );
        assert!(
            matches!(r, Err(TetError::InvalidBound { .. })),
            "slope {slope}: {:?}",
            r.map(|f| f.inserted)
        );
    }
}

/// Given triplet-2816's surface at 5 mm, recovered; when its walls are restored and it is refined from there; then the walls read
/// before the refinement are the mesh's boundary over the mesh's own first nodes, and the result is `refine_frozen_graded`'s.
/// oracle: property spec E4-09 (Inputs, split to recover; CR #3488): the frozen driver changes no wall after the wall swap
#[test]
fn the_walls_read_before_the_refinement_are_the_meshes() {
    let surface = surface::read_dump("triplet-2816");
    let recovered = recover_split(&surface, &[], RESTORE_SPLIT_ROUNDS).expect("recovers");
    let bound = Length::new(5.0 * std::f64::consts::SQRT_2);
    let cap = surface.nodes.len() * 100;
    let once = refine_frozen_graded(&recovered, DEFAULT_RADIUS_EDGE, bound, GRADE_SLOPE, cap)
        .expect("refines");
    let restored = restore_walls(&recovered, cap).expect("restores");
    let mesh = &once.refined.mesh;
    assert_eq!(restored.walls(), &mesh.boundary);
    assert_eq!(restored.nodes(), &mesh.nodes[..restored.nodes().len()]);
    let two = refine_restored_graded(restored, DEFAULT_RADIUS_EDGE, bound, GRADE_SLOPE, cap)
        .expect("refines from the walls");
    assert_eq!(&two.refined.mesh, mesh);
    assert_eq!(two.refined.exception, once.refined.exception);
    assert_eq!(two.received, once.received);
    assert_eq!(
        (
            two.restore_flips,
            two.inserted,
            &two.refused,
            &two.coincident
        ),
        (
            once.restore_flips,
            once.inserted,
            &once.refused,
            &once.coincident
        )
    );
}

/// A size bound or a slope that is not finite and positive is refused from the walls on too, and so is an input over the cap.
#[test]
fn the_two_steps_refuse_what_the_one_call_does() {
    let surface = surface::read_dump("triplet-2816");
    let recovered = recover_split(&surface, &[], RESTORE_SPLIT_ROUNDS).expect("recovers");
    let nodes = recovered.mesh.nodes.len();
    assert!(matches!(
        restore_walls(&recovered, nodes - 1),
        Err(TetError::NodeCap { .. })
    ));
    let restored = restore_walls(&recovered, nodes).expect("restores");
    for (edge, slope) in [
        (0.0, 0.35),
        (f64::NAN, 0.35),
        (5.0, 0.0),
        (5.0, f64::INFINITY),
    ] {
        let r = refine_restored_graded(
            restored.clone(),
            DEFAULT_RADIUS_EDGE,
            Length::new(edge),
            Ratio::new(slope),
            nodes,
        );
        assert!(
            matches!(r, Err(TetError::InvalidBound { .. })),
            "edge {edge}, slope {slope}"
        );
    }
}
