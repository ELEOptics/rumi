//! ADR-0099: `folded` finds the Tet10 elements a solver refuses, at the points each kind of solve reads.
//!
//! oracle: closed-form the unit right tet with straight edges, but for the mid-edge node of the edge from corner 0 to
//! corner 1, moved by `a` towards corner 2: `x = L1 e1 + L2 e2 + L3 e3 + 4 L0 L1 a e2`, so by the matrix determinant
//! lemma `det J = 1 + 4 a d(L0 L1)/dL2 = 1 - 4 a L1`. It is not positive first where `L1` is largest: at corner 1
//! (`L1 = 1`) from a = 0.25, at the mass rule's largest coordinate 0.721794 from a = 0.346360, and at the
//! stiffness rule's 0.585410 from a = 0.427051. With the mid-edge nodes of the edges from corner 0 to corners 1 and 2
//! moved by `a` towards corner 0 instead, `x = L1 (1 - 4 a L0) e1 + L2 (1 - 4 a L0) e2 + L3 e3`, so
//! `det J = (1 - 4 a L0) (1 - 4 a (L0 - L1 - L2))`: at corner 0 it is a square, and it is negative between there and
//! the plane `L0 = 1 / 4a`, first at the mass rule's point with `L0` = 0.721794 (from the same a = 0.346360).

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_validate::{SolveFor, folded};

const ALL: [SolveFor; 3] = [
    SolveFor::Displacement,
    SolveFor::Frequency,
    SolveFor::NodalStress,
];

/// The corner pair of each mid-edge node, in VTK_QUADRATIC_TETRA order.
const EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// The unit right tet, node 4 (the mid-edge node of corners 0 and 1) moved by `a` mm towards corner 2, with its
/// corners listed in the order `corners`.
fn one_tet(a: f64, corners: [usize; 4]) -> VolumeMesh {
    let c = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let mut nodes: Vec<Point3> = c.iter().map(|&[x, y, z]| p(x, y, z)).collect();
    let mid = |i: usize, j: usize| [0, 1, 2].map(|k| (c[i][k] + c[j][k]) / 2.0);
    for [i, j] in EDGES {
        let [x, y, z] = mid(i, j);
        nodes.push(p(x, y, z));
    }
    nodes[4].y = Length::new(a);
    let mid_of = |i: usize, j: usize| {
        let at = |e: &[usize; 2]| *e == [i, j] || *e == [j, i];
        4 + EDGES.iter().position(at).expect("an edge")
    };
    VolumeMesh {
        nodes,
        tets: vec![corners],
        tet_mids: vec![EDGES.map(|[i, j]| mid_of(corners[i], corners[j]))],
        regions: vec!["r".to_string()],
        ..VolumeMesh::default()
    }
}

/// The unit right tet with the mid-edge nodes of corners 0 and 1 and of corners 0 and 2 moved by `a` mm towards corner 0.
fn pulled(a: f64) -> VolumeMesh {
    let mut mesh = one_tet(0.0, [0, 1, 2, 3]);
    mesh.nodes[4].x = Length::new(0.5 - a);
    mesh.nodes[6].y = Length::new(0.5 - a);
    mesh
}

/// One mesh of the one-tet meshes `ones`, each 10 mm further along x than the one before.
fn side_by_side(ones: &[VolumeMesh]) -> VolumeMesh {
    let mut mesh = VolumeMesh::default();
    for (i, one) in ones.iter().enumerate() {
        let first = mesh.nodes.len();
        for n in &one.nodes {
            mesh.nodes
                .push(p(n.x.value() + 10.0 * i as f64, n.y.value(), n.z.value()));
        }
        mesh.tets.push(one.tets[0].map(|n| first + n));
        mesh.tet_mids.push(one.tet_mids[0].map(|n| first + n));
        mesh.regions.push("r".to_string());
    }
    mesh
}

/// The twelve orders of a tet's corners that keep it positively oriented.
fn even_orders() -> Vec<[usize; 4]> {
    let mut out = Vec::new();
    for i in 0..4 {
        for j in (0..4).filter(|&j| j != i) {
            for k in (0..4).filter(|&k| k != i && k != j) {
                let o = [i, j, k, 6 - i - j - k];
                let swaps = (0..4)
                    .flat_map(|a| (a + 1..4).map(move |b| (a, b)))
                    .filter(|&(a, b)| o[a] > o[b])
                    .count();
                if swaps % 2 == 0 {
                    out.push(o);
                }
            }
        }
    }
    out
}

/// Given the unit tet with one edge bent inwards by `a`, its corners in each of the twelve positive orders; when it is
/// read for each solve; then it is folded from the `a` at which `1 - 4 a L1` first reaches zero at one of that solve's
/// points, and not before.
#[test]
fn an_element_is_folded_for_the_solves_that_read_it_where_det_j_is_not_positive() {
    let orders = even_orders();
    assert_eq!(orders.len(), 12);
    for order in orders {
        for (a, want) in [
            (0.24, [false, false, false]),
            (0.26, [false, false, true]),
            (0.34, [false, false, true]),
            (0.35, [false, true, true]),
            (0.42, [false, true, true]),
            (0.43, [true, true, true]),
        ] {
            let mesh = one_tet(a, order);
            let got = ALL.map(|solve| folded(&mesh, solve).is_some());
            assert_eq!(got, want, "a = {a}, corners {order:?}");
        }
    }
}

/// Given the unit tet with two edges of corner 0 pulled towards it by `a`; when it is read for each solve; then from
/// a = 0.346 it is folded for frequencies alone, since no node and no point of the stiffness is in the fold, and from
/// a = 0.427, where the stiffness reads it, for all three.
#[test]
fn an_element_folded_between_its_nodes_is_folded_for_frequencies_alone() {
    for (a, want) in [
        (0.34, [false, false, false]),
        (0.35, [false, true, false]),
        (0.42, [false, true, false]),
        (0.43, [true, true, true]),
    ] {
        let mesh = pulled(a);
        let got = ALL.map(|solve| folded(&mesh, solve).is_some());
        assert_eq!(got, want, "a = {a}");
    }
}

/// Given three tets, the first folded for frequencies alone, the second for the stress at the nodes alone and the third
/// for both; when the two findings are joined, either way round; then each tet is counted once, and the first is where
/// the first of all is.
#[test]
fn two_findings_on_one_mesh_are_joined() {
    let mesh = side_by_side(&[
        pulled(0.4),
        one_tet(0.3, [0, 1, 2, 3]),
        one_tet(0.4, [0, 1, 2, 3]),
    ]);
    let frequency = folded(&mesh, SolveFor::Frequency).expect("the first and the third");
    let stress = folded(&mesh, SolveFor::NodalStress).expect("the second and the third");
    assert_eq!(frequency.tets(), [0, 2]);
    assert_eq!(stress.tets(), [1, 2]);
    for both in [
        frequency.clone().union(stress.clone()),
        stress.union(frequency),
    ] {
        assert_eq!(both.tets(), [0, 1, 2]);
        assert_eq!(both.at(), mesh.nodes[4]);
    }
}

/// Given a determinant of exactly zero at a corner (a = 0.25); when read for the stress at the nodes; then the element
/// is folded: the solver divides by it.
#[test]
fn a_zero_determinant_is_folded() {
    let mesh = one_tet(0.25, [0, 1, 2, 3]);
    assert!(folded(&mesh, SolveFor::NodalStress).is_some());
    assert!(folded(&mesh, SolveFor::Displacement).is_none());
}

/// Given the same tet with straight edges, and the Tet4 of its corners; when read for each solve; then nothing is
/// folded.
#[test]
fn a_straight_tet_and_a_linear_mesh_have_no_folded_element() {
    let straight = one_tet(0.0, [0, 1, 2, 3]);
    let linear = VolumeMesh {
        tet_mids: Vec::new(),
        ..straight.clone()
    };
    for solve in ALL {
        assert_eq!(folded(&straight, solve), None, "{solve:?}");
        assert_eq!(folded(&linear, solve), None, "{solve:?}");
    }
}

/// Given three tets, the second and the third folded, whose bent edges lie on named faces; when read; then both are
/// listed, and the text says how many of how many, and where the first one is: at its bent edge's node, on its faces.
#[test]
fn the_text_says_how_many_and_where_the_first_is() {
    let mut mesh = side_by_side(&[0.0, 0.5, 0.6].map(|a| one_tet(a, [0, 1, 2, 3])));
    // The bent edge 0-1 of a tet is on two of its faces, z = 0 (corners 0, 2, 1) and y = 0 (corners 0, 1, 3).
    let on = |t: usize, tri: [usize; 3]| tri.map(|n| 10 * t + n);
    mesh.boundary = BTreeMap::from([
        ("bore".to_string(), vec![on(1, [0, 1, 3])]),
        ("rim".to_string(), vec![on(1, [0, 2, 1]), on(2, [0, 2, 1])]),
        ("slant".to_string(), vec![on(1, [1, 2, 3])]),
    ]);
    mesh.boundary_mids = BTreeMap::from([
        ("bore".to_string(), vec![on(1, [4, 8, 7])]),
        ("rim".to_string(), vec![on(1, [6, 5, 4]), on(2, [6, 5, 4])]),
        ("slant".to_string(), vec![on(1, [5, 9, 8])]),
    ]);
    let found = folded(&mesh, SolveFor::Displacement).expect("two folded tets");
    assert_eq!(found.tets(), [1, 2]);
    assert_eq!(
        found.to_string(),
        "2 of 3 quadratic tets are folded (a curved edge turns part of the element inside out); the first is tet 1, \
         at (10.500, 0.500, 0.000) mm on faces \"bore\" and \"rim\""
    );

    // One folded tet, on no named face: an edge of a curved interface between two parts.
    mesh.boundary_mids.clear();
    mesh.boundary.clear();
    mesh.nodes[24].y = Length::new(0.0);
    let one = folded(&mesh, SolveFor::Displacement).expect("one folded tet");
    assert_eq!(
        one.to_string(),
        "1 of 3 quadratic tets is folded (a curved edge turns part of the element inside out): tet 1, at (10.500, \
         0.500, 0.000) mm"
    );
}

/// Given a mesh whose mid-edge rows are short, or name a node that is not there; when read; then the element that
/// cannot be read is left to the index check, and nothing panics.
#[test]
fn an_index_out_of_range_is_left_to_the_index_check() {
    let mut mesh = one_tet(0.5, [0, 1, 2, 3]);
    mesh.tets.push([0, 1, 2, 99]);
    let found = folded(&mesh, SolveFor::Displacement).expect("the first tet");
    assert_eq!(found.tets(), [0]);
    mesh.tet_mids.push([4, 5, 6, 7, 8, 99]);
    mesh.tets[1] = [0, 1, 2, 3];
    let found = folded(&mesh, SolveFor::Displacement).expect("the first tet");
    assert_eq!(found.tets(), [0]);
}
