//! ADR-0099: a Tet10 element that a curved edge folds is refused as `Error::Folded`, whose text says so and what to do,
//! by the solves that read it where its Jacobian determinant is not positive, and by no other.
//!
//! oracle: closed-form the unit right tet whose mid-edge node of corners 0 and 1 is moved by `a` towards corner 2 has
//! `det J = 1 - 4 a L1` (`rumi-validate/tests/folded.rs`): not positive at the stiffness rule's points from a = 0.427,
//! at the mass rule's from a = 0.346, at corner 1 from a = 0.25.

use rumi_core::{BodyForce, Cte, Density, Length, Point3, Ratio, Stress, Temperature};
use rumi_fem::{
    ElasticMaterial, Error, GeneralMaterial, Loads, element_stress, element_stress_general,
    inertia_force, solve_elastic, solve_elastic_general, solve_modes, stress_at_nodes,
    stress_at_nodes_general,
};
use rumi_mesh::{Axis, VolumeMesh};

/// The unit right tet, in mm, with the mid-edge node of corners 0 and 1 moved by `a` towards corner 2.
fn one_tet(a: f64) -> VolumeMesh {
    let nodes = [
        [0., 0., 0.],
        [1., 0., 0.],
        [0., 1., 0.],
        [0., 0., 1.],
        [0.5, a, 0.],
        [0.5, 0.5, 0.],
        [0., 0.5, 0.],
        [0., 0., 0.5],
        [0.5, 0., 0.5],
        [0., 0.5, 0.5],
    ]
    .map(|[x, y, z]| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    });
    VolumeMesh {
        nodes: nodes.to_vec(),
        tets: vec![[0, 1, 2, 3]],
        tet_mids: vec![[4, 5, 6, 7, 8, 9]],
        regions: vec!["r".to_string()],
        ..VolumeMesh::default()
    }
}

/// What each solve of `one_tet(a)` says: a displacement, its stress at the centroid, natural frequencies, inertia
/// forces and the stress at the nodes, isotropic and (where there is one) general. The nodes on x = 0 are clamped.
fn solves(a: f64) -> Vec<(&'static str, Option<Error>)> {
    let mesh = one_tet(a);
    let n = mesh.nodes.len();
    let material = [ElasticMaterial {
        e: Stress::new(70e9),
        nu: Ratio::new(0.3),
        alpha: Cte::new(1e-5),
    }];
    let general = GeneralMaterial::isotropic(material[0]);
    let general = [&general];
    let density = [Density::new(2700.0)];
    let t_ref = Temperature::new(293.15);
    let loads = Loads {
        temperature: &vec![Temperature::new(303.15); n],
        t_ref,
        body_force: &vec![[BodyForce::default(); 3]; n],
    };
    let clamped: Vec<(usize, Axis)> = (0..n)
        .filter(|&i| mesh.nodes[i].x.value() == 0.0)
        .flat_map(|i| [Axis::X, Axis::Y, Axis::Z].map(|c| (i, c)))
        .collect();
    let fixed: Vec<(usize, Axis, Length)> = clamped
        .iter()
        .map(|&(i, c)| (i, c, Length::new(0.0)))
        .collect();
    let still = vec![[Length::new(0.0); 3]; n];
    let push = vec![[rumi_core::Acceleration::new(1.0); 3]; n];
    vec![
        (
            "solve_elastic",
            solve_elastic(&mesh, &material, &loads, &fixed).err(),
        ),
        (
            "solve_elastic_general",
            solve_elastic_general(&mesh, &general, &loads, &Default::default(), &fixed).err(),
        ),
        (
            "element_stress",
            element_stress(&mesh, &material, &loads, &still).err(),
        ),
        (
            "element_stress_general",
            element_stress_general(&mesh, &general, &loads, &still).err(),
        ),
        (
            "solve_modes",
            solve_modes(&mesh, &material, &density, &clamped, 1).err(),
        ),
        ("inertia_force", inertia_force(&mesh, &density, &push).err()),
        (
            "stress_at_nodes",
            stress_at_nodes(&mesh, &material, &loads, &still).err(),
        ),
        (
            "stress_at_nodes_general",
            stress_at_nodes_general(&mesh, &general, &loads, &still).err(),
        ),
    ]
}

/// Given the unit tet with its edge bent by `a`; when each solve reads it; then the solves that read it where
/// `1 - 4 a L1` is not positive refuse it as `Folded`, naming the tet, and the others solve it. At a = 0.45 the
/// centroid still has `det J = 0.55`, so its stress is read there.
#[test]
fn a_folded_element_is_refused_as_folded_by_the_solves_that_read_the_fold() {
    let nodal = ["stress_at_nodes", "stress_at_nodes_general"];
    let mass = ["solve_modes", "inertia_force"];
    let stiffness = ["solve_elastic", "solve_elastic_general"];
    for (a, refused) in [
        (0.2, vec![]),
        (0.3, nodal.to_vec()),
        (0.4, [mass, nodal].concat()),
        (0.45, [stiffness, mass, nodal].concat()),
    ] {
        for (solve, error) in solves(a) {
            match error {
                Some(Error::Folded { tet, .. }) => {
                    assert_eq!(tet, 0, "{solve}, a = {a}");
                    assert!(refused.contains(&solve), "{solve}, a = {a}: refused");
                }
                None => assert!(!refused.contains(&solve), "{solve}, a = {a}: solved"),
                Some(other) => panic!("{solve}, a = {a}: {other:?}"),
            }
        }
    }
}

/// Given the tet folded at every solve's points, and folded at corner 1 alone; when the refusals are read; then each
/// says that the element is folded, where, and to mesh finer, and none gives the advice for a body that is not held.
#[test]
fn the_text_of_a_folded_element_says_what_to_do() {
    for (a, solve, at) in [
        (0.45, "solve_elastic", "a quadrature point"),
        (0.4, "solve_modes", "a quadrature point"),
        (0.3, "stress_at_nodes", "its node 1"),
        (0.3, "stress_at_nodes_general", "its node 1"),
    ] {
        let (_, error) = solves(a)
            .into_iter()
            .find(|(name, _)| *name == solve)
            .expect("the solve");
        let text = error.expect("folded").to_string();
        for part in ["tet 0 is folded", at, "mesh finer"] {
            assert!(text.contains(part), "{solve}: {text:?} lacks {part:?}");
        }
        for part in ["fix a temperature", "singular"] {
            assert!(!text.contains(part), "{solve}: {text:?} says {part:?}");
        }
    }
}
