//! oracle: closed-form the mass of a box, ρ V (and Σ ρ_i V_i for two layers), and its moment of inertia
//! about a centroidal axis, m (a² + b²) / 12; property the consistent mass matrix is symmetric and
//! positive definite.
//!
//! Roadmap row `modal` (R16), ADR-0066. The matrix is read through `inertia_force`, the nodal forces
//! `M a` of a nodal acceleration field: a rigid translation and a rigid rotation are linear fields,
//! which Tet4 and Tet10 hold exactly, and the consistent mass integrates `N_a N_b` exactly on a
//! straight-sided tet, so each closed form is met to round-off.

mod blocks;
mod tolerances;

use blocks::{kuhn_box, mm, promote_tet10};
use rumi_core::{Acceleration, Density, Force, Length};
use rumi_fem::{Error, MassQuadrature, inertia_force, inertia_force_with};
use rumi_mesh::VolumeMesh;
use tolerances::MASS_REL;

/// Cells and the cell's side in mm: a 20 × 30 × 40 mm box, so the three moments of inertia differ.
const CELLS: [usize; 3] = [2, 3, 4];
const H_MM: f64 = 10.0;
/// kg/m³: aluminium-like.
const RHO: f64 = 2700.0;

fn sides_m() -> [f64; 3] {
    CELLS.map(|c| c as f64 * H_MM * 1e-3)
}

fn meshes() -> [(&'static str, VolumeMesh); 2] {
    let tet4 = kuhn_box(CELLS, H_MM);
    [("Tet4", tet4.clone()), ("Tet10", promote_tet10(tet4))]
}

fn uniform(mesh: &VolumeMesh) -> Vec<Density> {
    vec![Density::new(RHO); mesh.tets.len()]
}

/// A node's coordinates in m.
fn xyz_m(mesh: &VolumeMesh, n: usize) -> [f64; 3] {
    mm(&mesh.nodes[n]).map(|c| c * 1e-3)
}

fn values(f: &[[Force; 3]]) -> Vec<[f64; 3]> {
    f.iter().map(|n| n.map(Force::value)).collect()
}

/// `M a` for a field given per node in m/s².
fn times(mesh: &VolumeMesh, density: &[Density], a: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let a: Vec<[Acceleration; 3]> = a.iter().map(|n| n.map(Acceleration::new)).collect();
    values(&inertia_force(mesh, density, &a).expect("inertia_force"))
}

fn dot(a: &[[f64; 3]], b: &[[f64; 3]]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(p, q)| p[0] * q[0] + p[1] * q[1] + p[2] * q[2])
        .sum()
}

/// A repeatable field in (−1, 1): a linear congruential generator, so the test needs no dependency.
fn pseudo_random(len: usize, seed: u64) -> Vec<[f64; 3]> {
    let mut state = seed;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 11) as f64) / ((1u64 << 53) as f64) * 2.0 - 1.0
    };
    (0..len).map(|_| [next(), next(), next()]).collect()
}

/// oracle: closed-form A unit acceleration along an axis is carried by forces along that axis that sum
/// to the mass ρ V, and by none along the other two; `rᵀ M r = m`.
#[test]
fn a_rigid_translation_carries_the_mass() {
    let [a, b, c] = sides_m();
    let mass = RHO * a * b * c;
    for (name, mesh) in meshes() {
        let density = uniform(&mesh);
        for axis in 0..3 {
            let mut unit = [0.0; 3];
            unit[axis] = 1.0;
            let r = vec![unit; mesh.nodes.len()];
            let f = times(&mesh, &density, &r);
            for comp in 0..3 {
                let sum: f64 = f.iter().map(|n| n[comp]).sum();
                let want = if comp == axis { mass } else { 0.0 };
                assert!(
                    (sum - want).abs() <= MASS_REL * mass,
                    "{name}: Σ f_{comp} = {sum} N under a unit acceleration along {axis}, want {want}"
                );
            }
            let rmr = dot(&r, &f);
            assert!(
                (rmr - mass).abs() <= MASS_REL * mass,
                "{name}: rᵀ M r = {rmr} kg along {axis}, want {mass}"
            );
        }
        println!("{name}: mass {mass} kg carried along x, y and z");
    }
}

/// oracle: closed-form A unit angular acceleration about a centroidal axis, `a = e × (x − x_c)`, needs
/// the torque `I e` with `I = m (p² + q²) / 12` for the two sides `p`, `q` across the axis, and no net
/// force.
#[test]
fn a_rigid_rotation_carries_the_moment_of_inertia() {
    let sides = sides_m();
    let mass = RHO * sides[0] * sides[1] * sides[2];
    let centre = sides.map(|s| 0.5 * s);
    for (name, mesh) in meshes() {
        let density = uniform(&mesh);
        for axis in 0..3 {
            let (p, q) = ((axis + 1) % 3, (axis + 2) % 3);
            let inertia = mass * (sides[p] * sides[p] + sides[q] * sides[q]) / 12.0;
            // e × d for the unit vector e along `axis`: the component along p is −d_q, along q is +d_p.
            let field: Vec<[f64; 3]> = (0..mesh.nodes.len())
                .map(|n| {
                    let x = xyz_m(&mesh, n);
                    let mut a = [0.0; 3];
                    a[p] = -(x[q] - centre[q]);
                    a[q] = x[p] - centre[p];
                    a
                })
                .collect();
            let f = times(&mesh, &density, &field);
            // The torque about the axis through the centre: Σ (d × f) · e = Σ (d_p f_q − d_q f_p).
            let torque: f64 = (0..mesh.nodes.len())
                .map(|n| {
                    let x = xyz_m(&mesh, n);
                    (x[p] - centre[p]) * f[n][q] - (x[q] - centre[q]) * f[n][p]
                })
                .sum();
            assert!(
                (torque - inertia).abs() <= MASS_REL * inertia,
                "{name}: torque {torque} N·m about axis {axis}, want I = {inertia} kg·m²"
            );
            for comp in 0..3 {
                let sum: f64 = f.iter().map(|n| n[comp]).sum();
                assert!(
                    sum.abs() <= MASS_REL * mass * sides[0],
                    "{name}: a rotation about the centroid needs no net force, got {sum} N along {comp}"
                );
            }
            println!("{name}: I about axis {axis} = {torque} kg·m² (closed form {inertia})");
        }
    }
}

/// oracle: closed-form With ρ₁ in the lower half of the cells along z and ρ₂ in the upper half the mass
/// is `(ρ₁ + ρ₂) V / 2`, and the force's moment puts the centre of mass at
/// `z = L (ρ₁ + 3 ρ₂) / (4 (ρ₁ + ρ₂))`.
#[test]
fn each_tet_carries_its_own_density() {
    let [a, b, c] = sides_m();
    let (rho1, rho2) = (2700.0, 7800.0);
    let mass = 0.5 * (rho1 + rho2) * a * b * c;
    let z_cm = c * (rho1 + 3.0 * rho2) / (4.0 * (rho1 + rho2));
    for (name, mesh) in meshes() {
        let density: Vec<Density> = mesh
            .tets
            .iter()
            .map(|t| {
                let z: f64 = t.iter().map(|&n| xyz_m(&mesh, n)[2]).sum::<f64>() / 4.0;
                Density::new(if z < 0.5 * c { rho1 } else { rho2 })
            })
            .collect();
        let down = vec![[0.0, 0.0, 1.0]; mesh.nodes.len()];
        let f = times(&mesh, &density, &down);
        let total: f64 = f.iter().map(|n| n[2]).sum();
        let moment: f64 = (0..mesh.nodes.len())
            .map(|n| xyz_m(&mesh, n)[2] * f[n][2])
            .sum();
        assert!(
            (total - mass).abs() <= MASS_REL * mass,
            "{name}: mass {total} kg, want {mass}"
        );
        assert!(
            (moment / total - z_cm).abs() <= MASS_REL * c,
            "{name}: centre of mass at z = {} m, want {z_cm}",
            moment / total
        );
        println!(
            "{name}: two densities, mass {total} kg, centre of mass z = {} m",
            moment / total
        );
    }
}

/// oracle: closed-form Moving a mid-edge node that lies inside the box bends its tets and leaves the
/// box's volume as it was, so the mass is still ρ V: a Tet10's total mass is `ρ ∫ det J`, a cubic, which
/// the rule integrates exactly on a curved tet too (ADR-0066).
#[test]
fn a_curved_tet10_keeps_the_mass() {
    let [a, b, c] = sides_m();
    let mass = RHO * a * b * c;
    let mut mesh = promote_tet10(kuhn_box(CELLS, H_MM));
    let corners = (CELLS[0] + 1) * (CELLS[1] + 1) * (CELLS[2] + 1);
    let inside = |x: [f64; 3]| {
        x.iter()
            .zip(CELLS)
            .all(|(c, n)| *c > 1e-9 && *c < n as f64 * H_MM - 1e-9)
    };
    let mut moved = 0;
    for n in corners..mesh.nodes.len() {
        let x = mm(&mesh.nodes[n]);
        if inside(x) {
            // A fiftieth of a cell each way (a tenth turns a Kuhn tet inside out), in a direction that
            // changes from node to node.
            let k = n as f64;
            mesh.nodes[n].x = Length::new(x[0] + 0.02 * H_MM * (0.7 * k).sin());
            mesh.nodes[n].y = Length::new(x[1] + 0.02 * H_MM * (1.3 * k).cos());
            mesh.nodes[n].z = Length::new(x[2] + 0.02 * H_MM * (2.1 * k).sin());
            moved += 1;
        }
    }
    assert!(moved > 0, "no interior mid-edge node to move");
    let density = uniform(&mesh);
    for axis in 0..3 {
        let mut unit = [0.0; 3];
        unit[axis] = 1.0;
        let f = times(&mesh, &density, &vec![unit; mesh.nodes.len()]);
        let sum: f64 = f.iter().map(|n| n[axis]).sum();
        assert!(
            (sum - mass).abs() <= MASS_REL * mass,
            "curved Tet10: mass {sum} kg along {axis}, want {mass}"
        );
    }
    println!("curved Tet10 ({moved} interior mid-edge nodes moved): mass {mass} kg kept");
}

/// oracle: property `aᵀ (M b) = bᵀ (M a)` for any two fields, and `aᵀ M a > 0` for a field that is not
/// zero.
#[test]
fn the_mass_matrix_is_symmetric() {
    for (name, mesh) in meshes() {
        let density = uniform(&mesh);
        let n = mesh.nodes.len();
        let (a, b) = (pseudo_random(n, 1), pseudo_random(n, 2));
        let (ma, mb) = (times(&mesh, &density, &a), times(&mesh, &density, &b));
        let (amb, bma) = (dot(&a, &mb), dot(&b, &ma));
        let scale = dot(&a, &ma).max(dot(&b, &mb));
        assert!(scale > 0.0, "{name}: aᵀ M a = {scale}");
        assert!(
            (amb - bma).abs() <= MASS_REL * scale,
            "{name}: aᵀ M b = {amb}, bᵀ M a = {bma}"
        );
        println!(
            "{name}: aᵀ M b − bᵀ M a = {:e} of {scale:e}",
            (amb - bma).abs()
        );
    }
}

/// oracle: property The matrix of a small mesh, built column by column, has a Cholesky factorization
/// with every pivot positive: it is positive definite. One Kuhn cell, 8 nodes as Tet4 and 27 as Tet10.
#[test]
fn the_mass_matrix_is_positive_definite() {
    let cell = kuhn_box([1, 1, 1], H_MM);
    for (name, mesh) in [("Tet4", cell.clone()), ("Tet10", promote_tet10(cell))] {
        let density = uniform(&mesh);
        let n = mesh.nodes.len();
        // The x-x block: the three components do not couple and share one block.
        let mut m = vec![vec![0.0; n]; n];
        for j in 0..n {
            let mut unit = vec![[0.0; 3]; n];
            unit[j][0] = 1.0;
            let col = times(&mesh, &density, &unit);
            for i in 0..n {
                m[i][j] = col[i][0];
                assert_eq!(col[i][1], 0.0, "{name}: x couples to y at ({i}, {j})");
                assert_eq!(col[i][2], 0.0, "{name}: x couples to z at ({i}, {j})");
            }
        }
        let largest = (0..n).map(|i| m[i][i]).fold(0.0, f64::max);
        let mut smallest = f64::INFINITY;
        for j in 0..n {
            for k in 0..j {
                let (ljk, col): (f64, Vec<f64>) = (m[j][k], (j..n).map(|i| m[i][k]).collect());
                for (i, lik) in (j..n).zip(col) {
                    m[i][j] -= lik * ljk;
                }
            }
            let pivot = m[j][j];
            assert!(
                pivot > MASS_REL * largest,
                "{name}: pivot {j} is {pivot} kg, not positive (largest diagonal {largest})"
            );
            smallest = smallest.min(pivot);
            let root = pivot.sqrt();
            for row in m.iter_mut().skip(j) {
                row[j] /= root;
            }
        }
        println!("{name}: {n} pivots positive, smallest {smallest:e} kg of {largest:e}");
    }
}

/// oracle: spec ADR-0066: one density per tet and one acceleration per node; a density that is not
/// positive and finite is refused.
#[test]
fn bad_inputs_are_refused() {
    let mesh = kuhn_box([1, 1, 1], H_MM);
    let zero = vec![[Acceleration::new(0.0); 3]; mesh.nodes.len()];
    let short = vec![Density::new(RHO); mesh.tets.len() - 1];
    assert_eq!(
        inertia_force(&mesh, &short, &zero),
        Err(Error::SourceLength {
            len: mesh.tets.len() - 1,
            nodes: mesh.tets.len()
        })
    );
    let density = uniform(&mesh);
    assert_eq!(
        inertia_force(&mesh, &density, &zero[1..]),
        Err(Error::SourceLength {
            len: mesh.nodes.len() - 1,
            nodes: mesh.nodes.len()
        })
    );
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut density = uniform(&mesh);
        density[2] = Density::new(bad);
        let err = inertia_force(&mesh, &density, &zero).expect_err("a bad density");
        assert!(
            matches!(&err, Error::Material { detail } if detail.contains("tet 2")),
            "{bad}: {err:?}"
        );
    }
}

/// Given one tet of volume V (10 mm legs) and the acceleration 1 m/s² along x at node 0 only; when
/// `inertia_force_with` applies the mass; then the exact rule gives `ρV/10` at node 0 and `ρV/20` at the
/// others (`ρV/20 · (1 + δ_ab)`), the stiffness's rule `ρV/16` at every node (one point at the centroid,
/// `N_a = ¼`), and the exact rule is `inertia_force` bit for bit.
/// oracle: closed-form `∫ N_a N_b dV = V (1 + δ_ab) / 20` and the centroid rule `V N_a N_b = V / 16`
#[test]
fn inertia_force_with_each_rule_on_one_tet() {
    use rumi_core::Point3;
    let p = |x: f64, y: f64, z: f64| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    let mesh = VolumeMesh {
        nodes: vec![
            p(0.0, 0.0, 0.0),
            p(10.0, 0.0, 0.0),
            p(0.0, 10.0, 0.0),
            p(0.0, 0.0, 10.0),
        ],
        tets: vec![[0, 1, 2, 3]],
        regions: vec!["block".into()],
        ..Default::default()
    };
    let rho = [Density::new(RHO)];
    let zero = Acceleration::new(0.0);
    let mut a = vec![[zero; 3]; 4];
    a[0][0] = Acceleration::new(1.0);
    let mass = RHO * 1e-6 / 6.0;
    let exact = inertia_force_with(&mesh, &rho, &a, MassQuadrature::Exact).expect("exact");
    assert_eq!(
        exact,
        inertia_force(&mesh, &rho, &a).expect("inertia_force")
    );
    let reduced =
        inertia_force_with(&mesh, &rho, &a, MassQuadrature::StiffnessRule).expect("one point");
    for n in 0..4 {
        let want_exact = if n == 0 { mass / 10.0 } else { mass / 20.0 };
        for (got, want) in [
            (exact[n][0].value(), want_exact),
            (reduced[n][0].value(), mass / 16.0),
        ] {
            assert!(
                (got - want).abs() <= MASS_REL * want,
                "node {n}: {got} N, want {want}"
            );
        }
        assert_eq!([exact[n][1], exact[n][2]].map(Force::value), [0.0, 0.0]);
    }
}
