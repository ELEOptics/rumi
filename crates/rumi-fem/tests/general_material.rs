//! oracle: closed-form free expansion per material axis (strain α_i ΔT along axis i, no stress), the
//! compliance matrix of an orthotropic solid under a uniaxial stress (σ/E_1, −ν_12 σ/E_1, −ν_13 σ/E_1, and
//! τ = G γ in each shear plane) and the transformation law of a fourth-order tensor
//! (C'_ijkl = R_ia R_jb R_kc R_ld C_abcd); property an isotropic stiffness given as a general material is
//! the isotropic solve, and turning the part and its material frame together changes nothing.
//!
//! Roadmap row `materials-2` (R14), ADR-0065. Every field here is linear in x, which Tet4 and Tet10 hold
//! exactly, so each check bounds round-off only.

mod blocks;
mod tolerances;

use blocks::{
    M3, PAIRS, apply, kuhn_box, mm, mul, promote_tet10, rotation, tensor, transpose, voigt,
};
use rumi_core::{BodyForce, Cte, Force, Length, Ratio, Stress, Temperature};
use rumi_fem::{
    ElasticMaterial, EngineeringConstants, Expansion, ExtraLoads, GeneralMaterial, Loads,
    MaterialFrame, PressureFace, element_stress, element_stress_general, pressure_load, reactions,
    reactions_general, solve_elastic, solve_elastic_general, stress_at_nodes,
    stress_at_nodes_general,
};
use rumi_mesh::{Axis, VolumeMesh};
use tolerances::{DISPLACEMENT_REL, FORCE_REL, STRESS_REL};

/// Cells per side and the cell's side in mm: a 20 mm cube.
const CELLS: usize = 2;
const H_MM: f64 = 10.0;
const SIDE_MM: f64 = CELLS as f64 * H_MM;
const T_REF: f64 = 293.15;

/// A carbon-fibre-like orthotropic solid, stiff along its axis 1: moduli in Pa, with three different
/// expansion coefficients (1/K), one of them negative as a fibre direction's is.
const E: [f64; 3] = [130e9, 10e9, 8e9];
const NU12: f64 = 0.28;
const NU13: f64 = 0.30;
const NU23: f64 = 0.40;
const G12: f64 = 5e9;
const G23: f64 = 3.5e9;
const G31: f64 = 4.5e9;
const ALPHA: [f64; 3] = [-0.5e-6, 28e-6, 35e-6];

const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

fn constants() -> EngineeringConstants {
    EngineeringConstants {
        e: E.map(Stress::new),
        nu12: Ratio::new(NU12),
        nu13: Ratio::new(NU13),
        nu23: Ratio::new(NU23),
        g12: Stress::new(G12),
        g23: Stress::new(G23),
        g31: Stress::new(G31),
    }
}

/// The frame whose axes are the columns of `r`.
fn frame(r: &M3) -> MaterialFrame {
    let axis = |a: usize| [0, 1, 2].map(|i| Ratio::new(r[i][a]));
    MaterialFrame {
        x: axis(0),
        y: axis(1),
        z: axis(2),
    }
}

fn identity() -> M3 {
    rotation([0.0, 0.0, 1.0], 0.0)
}

/// The orthotropic solid in the frame whose axes are the columns of `r`.
fn orthotropic(r: &M3) -> GeneralMaterial {
    GeneralMaterial {
        stiffness: constants().stiffness().expect("physical constants"),
        expansion: Expansion::principal(ALPHA.map(Cte::new)),
        frame: frame(r),
    }
}

/// Both element orders of the cube.
fn cubes() -> [(&'static str, VolumeMesh); 2] {
    let tet4 = kuhn_box([CELLS; 3], H_MM);
    [("Tet4", tet4.clone()), ("Tet10", promote_tet10(tet4))]
}

fn uniform(mesh: &VolumeMesh, t: f64) -> Vec<Temperature> {
    vec![Temperature::new(t); mesh.nodes.len()]
}

fn no_body(mesh: &VolumeMesh) -> Vec<[BodyForce; 3]> {
    vec![[BodyForce::default(); 3]; mesh.nodes.len()]
}

/// The node at `at` mm.
fn node_at(mesh: &VolumeMesh, at: [f64; 3]) -> usize {
    mesh.nodes
        .iter()
        .position(|p| mm(p) == at)
        .expect("a grid node")
}

/// Whether `p` lies on the cube's surface (grid coordinates are exact).
fn on_surface(p: [f64; 3]) -> bool {
    p.iter().any(|&c| c == 0.0 || c == SIDE_MM)
}

/// Rollers on the three coordinate planes through the origin.
fn rollers(mesh: &VolumeMesh) -> Vec<(usize, Axis, Length)> {
    let mut fixed = Vec::new();
    for (n, p) in mesh.nodes.iter().enumerate() {
        for (c, axis) in AXES.into_iter().enumerate() {
            if mm(p)[c] == 0.0 {
                fixed.push((n, axis, Length::new(0.0)));
            }
        }
    }
    fixed
}

/// The largest |u − want(x)| over the nodes, in mm.
fn field_error(mesh: &VolumeMesh, u: &[[Length; 3]], want: impl Fn([f64; 3]) -> [f64; 3]) -> f64 {
    let mut worst = 0.0_f64;
    for (un, p) in u.iter().zip(&mesh.nodes) {
        let w = want(mm(p));
        for c in 0..3 {
            worst = worst.max((un[c].value() - w[c]).abs());
        }
    }
    worst
}

/// The largest |σ − want| over the tets and the six components, in Pa.
fn stress_error(sigma: &[[Stress; 6]], want: [f64; 6]) -> f64 {
    sigma
        .iter()
        .flat_map(|s| s.iter().zip(want).map(|(s, w)| (s.value() - w).abs()))
        .fold(0.0, f64::max)
}

/// The same over a nodal stress.
fn nodal_stress_error(nodal: &rumi_fem::NodalStress, want: [f64; 6]) -> f64 {
    let all: Vec<[Stress; 6]> = nodal
        .values()
        .flat_map(|list| list.iter().map(|&(_, s)| s))
        .collect();
    stress_error(&all, want)
}

/// A free block with three expansion coefficients along its material axes, heated uniformly: the strain
/// is `α_i ΔT` along material axis `i` and nothing else, so in the part's frame `ε = R diag(α ΔT) Rᵀ`, and
/// there is no stress. Held statically determinate at three nodes (u = 0 at the origin, u_y = u_z = 0 at
/// (L, 0, 0), u_z = 0 at (0, L, 0)), the displacement is `u = H x` with `H` the upper-triangular matrix
/// whose symmetric part is ε: `H = [[ε_xx, 2 ε_xy, 2 ε_xz], [0, ε_yy, 2 ε_yz], [0, 0, ε_zz]]`.
#[test]
fn free_expansion_follows_each_material_axis() {
    const DT: f64 = 40.0;
    let third = std::f64::consts::PI / 6.0;
    let frames = [
        ("the part's axes", identity()),
        ("30 degrees about z", rotation([0.0, 0.0, 1.0], third)),
        ("30 degrees about x", rotation([1.0, 0.0, 0.0], third)),
        (
            "30 degrees about (1, 2, 3)",
            rotation([1.0, 2.0, 3.0], third),
        ),
    ];
    for (order, mesh) in cubes() {
        for (name, r) in &frames {
            let material = orthotropic(r);
            let per_tet = vec![&material; mesh.tets.len()];
            let loads = Loads {
                temperature: &uniform(&mesh, T_REF + DT),
                t_ref: Temperature::new(T_REF),
                body_force: &no_body(&mesh),
            };
            let zero = Length::new(0.0);
            let (o, px, py) = (
                node_at(&mesh, [0.0; 3]),
                node_at(&mesh, [SIDE_MM, 0.0, 0.0]),
                node_at(&mesh, [0.0, SIDE_MM, 0.0]),
            );
            let fixed = [
                (o, Axis::X, zero),
                (o, Axis::Y, zero),
                (o, Axis::Z, zero),
                (px, Axis::Y, zero),
                (px, Axis::Z, zero),
                (py, Axis::Z, zero),
            ];
            let extra = ExtraLoads::default();
            let u = solve_elastic_general(&mesh, &per_tet, &loads, &extra, &fixed).expect("solve");

            // ε = R diag(α ΔT) Rᵀ, by 3 × 3 products.
            let principal: M3 = std::array::from_fn(|i| {
                std::array::from_fn(|j| if i == j { ALPHA[i] * DT } else { 0.0 })
            });
            let eps = mul(&mul(r, &principal), &transpose(r));
            let h: M3 = [
                [eps[0][0], 2.0 * eps[0][1], 2.0 * eps[0][2]],
                [0.0, eps[1][1], 2.0 * eps[1][2]],
                [0.0, 0.0, eps[2][2]],
            ];
            let scale = ALPHA[2] * DT * SIDE_MM;
            let du = field_error(&mesh, &u, |x| apply(&h, x));
            let sigma = element_stress_general(&mesh, &per_tet, &loads, &u).expect("stress");
            let at_nodes =
                stress_at_nodes_general(&mesh, &per_tet, &loads, &u).expect("nodal stress");
            let force = reactions_general(&mesh, &per_tet, &loads, &extra, &u).expect("reactions");
            let stress_scale = E[0] * ALPHA[2] * DT;
            let ds = stress_error(&sigma, [0.0; 6]).max(nodal_stress_error(&at_nodes, [0.0; 6]));
            let df = force
                .iter()
                .flatten()
                .map(|f| f.value().abs())
                .fold(0.0, f64::max);
            let force_scale = stress_scale * (SIDE_MM * 1e-3).powi(2);
            println!(
                "free expansion, {order}, frame {name}: max |u − Hx| = {:.2e} of α₃ΔT·L, max |σ| = {:.2e} \
                 of E₁α₃ΔT, max |reaction| = {:.2e} of E₁α₃ΔT·L²",
                du / scale,
                ds / stress_scale,
                df / force_scale
            );
            assert!(
                du <= DISPLACEMENT_REL * scale,
                "{order}, {name}: u off by {du} mm"
            );
            assert!(
                ds <= STRESS_REL * stress_scale,
                "{order}, {name}: stress {ds} Pa"
            );
            assert!(
                df <= FORCE_REL * force_scale,
                "{order}, {name}: reaction {df} N"
            );
        }
    }
}

/// A uniaxial stress σ along material axis `a` of an orthotropic solid strains it by the column `a` of
/// the compliance matrix: `σ/E_a` along `a` and `−ν_ab σ/E_a` along each other axis `b`, with
/// `ν_21 = ν_12 E_2/E_1`, `ν_31 = ν_13 E_3/E_1`, `ν_32 = ν_23 E_3/E_2` (the compliance is symmetric), and no
/// shear. Rollers on the three planes through the origin and the traction on the far face give
/// `u = (ε_x x, ε_y y, ε_z z)` and the stress σ along the pull alone. In the second frame the material's
/// axis 1 lies along the part's y and its axis 2 along −x, so the part's axes read the material's 2, 1, 3.
#[test]
fn uniaxial_pull_strains_as_the_compliance_matrix() {
    const SIGMA: f64 = 50e6;
    // nu[a][b] = −ε_b / ε_a under a stress along a.
    let nu = [
        [0.0, NU12, NU13],
        [NU12 * E[1] / E[0], 0.0, NU23],
        [NU13 * E[2] / E[0], NU23 * E[2] / E[1], 0.0],
    ];
    let quarter = rotation([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2);
    // Part axis → material axis, for each frame.
    let frames = [
        ("the part's axes", identity(), [0, 1, 2]),
        ("90 degrees about z", quarter, [1, 0, 2]),
    ];
    for (order, mesh) in cubes() {
        for (name, r, material_axis) in &frames {
            let material = orthotropic(r);
            let per_tet = vec![&material; mesh.tets.len()];
            let loads = Loads {
                temperature: &uniform(&mesh, T_REF),
                t_ref: Temperature::new(T_REF),
                body_force: &no_body(&mesh),
            };
            for pull in 0..3 {
                let face = ["x1", "y1", "z1"][pull];
                let pulled = pressure_load(
                    &mesh,
                    &[PressureFace {
                        triangles: mesh.boundary[face].clone(),
                        p: Stress::new(-SIGMA),
                    }],
                )
                .expect("traction");
                let extra = ExtraLoads {
                    nodal_force: &pulled,
                    tet_body_force: &[],
                };
                let u = solve_elastic_general(&mesh, &per_tet, &loads, &extra, &rollers(&mesh))
                    .expect("solve");
                let a = material_axis[pull];
                let strain: [f64; 3] = std::array::from_fn(|c| {
                    let b = material_axis[c];
                    if b == a {
                        SIGMA / E[a]
                    } else {
                        -nu[a][b] * SIGMA / E[a]
                    }
                });
                let scale = SIGMA / E[2] * SIDE_MM;
                let du = field_error(&mesh, &u, |x| std::array::from_fn(|c| strain[c] * x[c]));
                let mut want = [0.0; 6];
                want[pull] = SIGMA;
                let sigma = element_stress_general(&mesh, &per_tet, &loads, &u).expect("stress");
                let at_nodes =
                    stress_at_nodes_general(&mesh, &per_tet, &loads, &u).expect("nodal stress");
                let ds = stress_error(&sigma, want).max(nodal_stress_error(&at_nodes, want));
                // The rollers on the plane facing the pull carry σ A between them.
                let force =
                    reactions_general(&mesh, &per_tet, &loads, &extra, &u).expect("reactions");
                let carried: f64 = mesh
                    .nodes
                    .iter()
                    .zip(&force)
                    .filter(|(p, _)| mm(p)[pull] == 0.0)
                    .map(|(_, f)| f[pull].value())
                    .sum();
                let area = (SIDE_MM * 1e-3).powi(2);
                let df = (carried + SIGMA * area).abs();
                println!(
                    "uniaxial pull along {face}, {order}, frame {name}: strains ({:.6e}, {:.6e}, {:.6e}); \
                     max |u − εx| = {:.2e} of σL/E₃, max |σ − σ₀| = {:.2e} of σ₀, reaction off by {:.2e} of σ₀A",
                    strain[0],
                    strain[1],
                    strain[2],
                    du / scale,
                    ds / SIGMA,
                    df / (SIGMA * area)
                );
                assert!(
                    du <= DISPLACEMENT_REL * scale,
                    "{order}, {name}, {face}: u off by {du} mm"
                );
                assert!(
                    ds <= STRESS_REL * SIGMA,
                    "{order}, {name}, {face}: stress off by {ds} Pa"
                );
                assert!(
                    df <= FORCE_REL * SIGMA * area,
                    "{order}, {name}, {face}: reaction off by {df} N"
                );
            }
        }
    }
}

/// A simple shear γ in one coordinate plane of an orthotropic solid in the part's axes gives the shear
/// stress `G γ` of that plane and no other stress: `G_12` for xy, `G_23` for yz, `G_31` for zx, which is
/// also the Voigt order `[xx, yy, zz, xy, yz, zx]` with engineering shear strains. The displacement is
/// prescribed on the surface; the interior nodes are solved.
#[test]
fn simple_shear_reads_each_shear_modulus() {
    const GAMMA: f64 = 1e-4;
    let r = identity();
    let material = orthotropic(&r);
    // (moved component, along, modulus, Voigt index)
    let planes = [(0, 1, G12, 3), (1, 2, G23, 4), (2, 0, G31, 5)];
    for (order, mesh) in cubes() {
        let per_tet = vec![&material; mesh.tets.len()];
        let loads = Loads {
            temperature: &uniform(&mesh, T_REF),
            t_ref: Temperature::new(T_REF),
            body_force: &no_body(&mesh),
        };
        for (moved, along, g, index) in planes {
            let field = |x: [f64; 3]| {
                let mut u = [0.0; 3];
                u[moved] = GAMMA * x[along];
                u
            };
            let fixed = prescribed_on_surface(&mesh, field);
            let u = solve_elastic_general(&mesh, &per_tet, &loads, &ExtraLoads::default(), &fixed)
                .expect("solve");
            let du = field_error(&mesh, &u, field);
            let mut want = [0.0; 6];
            want[index] = g * GAMMA;
            let sigma = element_stress_general(&mesh, &per_tet, &loads, &u).expect("stress");
            let ds = stress_error(&sigma, want);
            println!(
                "simple shear, {order}, Voigt entry {index}: τ = {:.6e} Pa; max |u − γx| = {:.2e} of γL, \
                 max |σ − Gγ| = {:.2e} of Gγ",
                g * GAMMA,
                du / (GAMMA * SIDE_MM),
                ds / (g * GAMMA)
            );
            assert!(
                du <= DISPLACEMENT_REL * GAMMA * SIDE_MM,
                "{order}, entry {index}: u off by {du}"
            );
            assert!(
                ds <= STRESS_REL * E[0] * GAMMA,
                "{order}, entry {index}: stress off by {ds}"
            );
        }
    }
}

/// `field` prescribed at every node on the cube's surface, all three components.
fn prescribed_on_surface(
    mesh: &VolumeMesh,
    field: impl Fn([f64; 3]) -> [f64; 3],
) -> Vec<(usize, Axis, Length)> {
    let mut fixed = Vec::new();
    for (n, p) in mesh.nodes.iter().enumerate() {
        if on_surface(mm(p)) {
            let u = field(mm(p));
            for (c, axis) in AXES.into_iter().enumerate() {
                fixed.push((n, axis, Length::new(u[c])));
            }
        }
    }
    fixed
}

/// A stiffness with all 21 constants, in Pa: the orthotropic one with every coupling filled in.
fn anisotropic_stiffness() -> [[Stress; 6]; 6] {
    let mut c = constants().stiffness().expect("physical constants");
    let couplings = [
        (0, 3, 2.0e9),
        (0, 4, -0.6e9),
        (0, 5, 0.7e9),
        (1, 3, 0.4e9),
        (1, 4, 1.0e9),
        (1, 5, -0.3e9),
        (2, 3, 0.2e9),
        (2, 4, 0.5e9),
        (2, 5, -1.5e9),
        (3, 4, 0.5e9),
        (3, 5, -0.4e9),
        (4, 5, 0.3e9),
    ];
    for (i, j, v) in couplings {
        c[i][j] = Stress::new(v);
        c[j][i] = Stress::new(v);
    }
    c
}

/// The stress `σ'_ij = C'_ijkl ε'_kl` in the part's frame of a material whose stiffness `c` (Voigt, in
/// its own frame) is turned by `r`, by the transformation law of a fourth-order tensor,
/// `C'_ijkl = R_ia R_jb R_kc R_ld C_abcd`, with no Voigt matrix of the rotation: the route that does not
/// share the solver's 6 × 6 transformation. `C_abcd` is the Voigt entry of the pairs (a, b) and (c, d);
/// with engineering shear strains that entry carries no factor.
fn stress_by_the_tensor_law(c: &[[Stress; 6]; 6], r: &M3, strain: &M3) -> [f64; 6] {
    let index = |a: usize, b: usize| {
        PAIRS
            .iter()
            .position(|&[p, q]| (p, q) == (a, b) || (p, q) == (b, a))
            .expect("a pair")
    };
    let mut sigma = [[0.0; 3]; 3];
    for (i, row) in sigma.iter_mut().enumerate() {
        for (j, s) in row.iter_mut().enumerate() {
            for k in 0..3 {
                for l in 0..3 {
                    let mut turned = 0.0;
                    for a in 0..3 {
                        for b in 0..3 {
                            for cc in 0..3 {
                                for d in 0..3 {
                                    turned += r[i][a]
                                        * r[j][b]
                                        * r[k][cc]
                                        * r[l][d]
                                        * c[index(a, b)][index(cc, d)].value();
                                }
                            }
                        }
                    }
                    *s += turned * strain[k][l];
                }
            }
        }
    }
    voigt(&sigma)
}

/// A solid with all 21 constants in a frame turned about a skew axis, under a displacement `u = H x`
/// prescribed on the surface: the interior nodes take `H x` (a uniform strain is in equilibrium in a
/// homogeneous solid) and every tet's stress is the fourth-order tensor law's.
#[test]
fn turned_stiffness_is_the_fourth_order_tensor_law() {
    let h: M3 = [
        [1.0e-4, 0.6e-4, -0.2e-4],
        [-0.3e-4, -0.8e-4, 0.5e-4],
        [0.4e-4, 0.1e-4, 0.7e-4],
    ];
    let strain: M3 = std::array::from_fn(|i| std::array::from_fn(|j| 0.5 * (h[i][j] + h[j][i])));
    let stiffness = anisotropic_stiffness();
    for (name, r) in [
        ("the part's axes", identity()),
        (
            "25 degrees about z",
            rotation([0.0, 0.0, 1.0], 25.0_f64.to_radians()),
        ),
        (
            "70 degrees about (2, −1, 3)",
            rotation([2.0, -1.0, 3.0], 70.0_f64.to_radians()),
        ),
    ] {
        let material = GeneralMaterial {
            stiffness,
            expansion: Expansion::principal(ALPHA.map(Cte::new)),
            frame: frame(&r),
        };
        let want = stress_by_the_tensor_law(&stiffness, &r, &strain);
        let scale = want.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        for (order, mesh) in cubes() {
            let per_tet = vec![&material; mesh.tets.len()];
            let loads = Loads {
                temperature: &uniform(&mesh, T_REF),
                t_ref: Temperature::new(T_REF),
                body_force: &no_body(&mesh),
            };
            let fixed = prescribed_on_surface(&mesh, |x| apply(&h, x));
            let u = solve_elastic_general(&mesh, &per_tet, &loads, &ExtraLoads::default(), &fixed)
                .expect("solve");
            let du = field_error(&mesh, &u, |x| apply(&h, x));
            let sigma = element_stress_general(&mesh, &per_tet, &loads, &u).expect("stress");
            let at_nodes =
                stress_at_nodes_general(&mesh, &per_tet, &loads, &u).expect("nodal stress");
            let ds = stress_error(&sigma, want).max(nodal_stress_error(&at_nodes, want));
            println!(
                "21 constants, {order}, frame {name}: σ = {want:?} Pa; max |u − Hx| = {:.2e} of 1e-4·L, \
                 max |σ − C'ε| = {:.2e} of max |σ|",
                du / (1e-4 * SIDE_MM),
                ds / scale
            );
            assert!(
                du <= DISPLACEMENT_REL * 1e-4 * SIDE_MM,
                "{order}, {name}: u off by {du} mm"
            );
            assert!(
                ds <= STRESS_REL * scale,
                "{order}, {name}: stress off by {ds} Pa"
            );
        }
    }
}

/// A loaded, clamped block: a temperature that varies through it, a body force, and the face z = 0 held.
struct Clamped {
    temperature: Vec<Temperature>,
    body: Vec<[BodyForce; 3]>,
    fixed: Vec<(usize, Axis, Length)>,
}

/// The temperature and body force are given in the block's own (unturned) coordinates `x0`, the body
/// force as a vector turned by `q` with the part.
fn clamped(mesh0: &VolumeMesh, q: &M3) -> Clamped {
    let temperature = mesh0
        .nodes
        .iter()
        .map(|p| {
            let [x, y, z] = mm(p);
            Temperature::new(T_REF + 1.5 * x - 0.5 * y + 0.04 * z * z)
        })
        .collect();
    let body = mesh0
        .nodes
        .iter()
        .map(|p| {
            let [x, _, z] = mm(p);
            apply(q, [2.0e6 + 1.0e5 * z, -1.0e6, 3.0e6 - 2.0e5 * x]).map(BodyForce::new)
        })
        .collect();
    let mut fixed = Vec::new();
    for (n, p) in mesh0.nodes.iter().enumerate() {
        if mm(p)[2] == 0.0 {
            fixed.extend(AXES.map(|axis| (n, axis, Length::new(0.0))));
        }
    }
    Clamped {
        temperature,
        body,
        fixed,
    }
}

/// An isotropic stiffness given as a general material is the isotropic solve: the two assemble the same
/// K and differ only in how the thermal load's products are grouped (`α ΔT (C₁₁ + C₁₂ + C₁₃)` against
/// `C · α ΔT [1, 1, 1, 0, 0, 0]`), so u, the stresses and the reactions agree to round-off:
/// `DISPLACEMENT_REL`, `STRESS_REL` and `FORCE_REL` of the largest value of each.
#[test]
fn isotropic_stiffness_as_a_general_material_is_the_isotropic_solve() {
    let isotropic = ElasticMaterial {
        e: Stress::new(70e9),
        nu: Ratio::new(0.33),
        alpha: Cte::new(23e-6),
    };
    let general = GeneralMaterial::isotropic(isotropic);
    for (order, mesh) in cubes() {
        let case = clamped(&mesh, &identity());
        let loads = Loads {
            temperature: &case.temperature,
            t_ref: Temperature::new(T_REF),
            body_force: &case.body,
        };
        let iso = vec![isotropic; mesh.tets.len()];
        let gen_ = vec![&general; mesh.tets.len()];
        let extra = ExtraLoads::default();
        let u_iso = solve_elastic(&mesh, &iso, &loads, &case.fixed).expect("isotropic solve");
        let u_gen = solve_elastic_general(&mesh, &gen_, &loads, &extra, &case.fixed)
            .expect("general solve");
        let max = |v: &[[f64; 3]]| v.iter().flatten().fold(0.0_f64, |m, c| m.max(c.abs()));
        let lengths = |u: &[[Length; 3]]| -> Vec<[f64; 3]> {
            u.iter().map(|n| n.map(|c| c.value())).collect()
        };
        let forces = |f: &[[Force; 3]]| -> Vec<[f64; 3]> {
            f.iter().map(|n| n.map(|c| c.value())).collect()
        };
        let diff = |a: &[[f64; 3]], b: &[[f64; 3]]| {
            a.iter()
                .flatten()
                .zip(b.iter().flatten())
                .fold(0.0_f64, |m, (x, y)| m.max((x - y).abs()))
        };
        let (a, b) = (lengths(&u_iso), lengths(&u_gen));
        let du = diff(&a, &b) / max(&a);

        let s_iso = element_stress(&mesh, &iso, &loads, &u_iso).expect("stress");
        let s_gen = element_stress_general(&mesh, &gen_, &loads, &u_gen).expect("stress");
        let s_max = s_iso
            .iter()
            .flatten()
            .fold(0.0_f64, |m, s| m.max(s.value().abs()));
        let mut ds = s_iso
            .iter()
            .flatten()
            .zip(s_gen.iter().flatten())
            .fold(0.0_f64, |m, (x, y)| m.max((x.value() - y.value()).abs()));
        let n_iso = stress_at_nodes(&mesh, &iso, &loads, &u_iso).expect("nodal stress");
        let n_gen = stress_at_nodes_general(&mesh, &gen_, &loads, &u_gen).expect("nodal stress");
        assert_eq!(
            n_iso.keys().collect::<Vec<_>>(),
            n_gen.keys().collect::<Vec<_>>()
        );
        for (list_iso, list_gen) in n_iso.values().zip(n_gen.values()) {
            assert_eq!(list_iso.len(), list_gen.len());
            for ((ni, si), (ng, sg)) in list_iso.iter().zip(list_gen) {
                assert_eq!(ni, ng);
                for (x, y) in si.iter().zip(sg) {
                    ds = ds.max((x.value() - y.value()).abs());
                }
            }
        }
        let r_iso = forces(&reactions(&mesh, &iso, &loads, &u_iso).expect("reactions"));
        let r_gen =
            forces(&reactions_general(&mesh, &gen_, &loads, &extra, &u_gen).expect("reactions"));
        let dr = diff(&r_iso, &r_gen) / max(&r_iso);
        println!(
            "isotropic as general, {order}: u differs by {du:.2e} of max |u|, stress by {:.2e} of max |σ|, \
             reactions by {dr:.2e} of the largest",
            ds / s_max
        );
        assert!(du <= DISPLACEMENT_REL, "{order}: u differs by {du}");
        assert!(
            ds <= STRESS_REL * s_max,
            "{order}: stress differs by {ds} Pa"
        );
        assert!(dr <= FORCE_REL, "{order}: reactions differ by {dr}");
    }
}

/// Turning the part and its material frame together changes nothing: with the nodes, the frame's axes
/// and the body force all turned by Q (the clamp holds all three components, so it turns into itself, and
/// the temperature is a scalar carried by the nodes), the displacement is Q u, and the stress read in the
/// material frame is the same six numbers.
#[test]
fn turning_the_part_and_the_frame_together_changes_nothing() {
    let r0 = rotation([1.0, 1.0, 0.0], 20.0_f64.to_radians());
    let q = rotation([0.3, -1.0, 0.5], 110.0_f64.to_radians());
    for (order, mesh0) in cubes() {
        let material0 = orthotropic(&r0);
        let solve = |mesh: &VolumeMesh, material: &GeneralMaterial, turn: &M3| {
            let case = clamped(&mesh0, turn);
            let loads = Loads {
                temperature: &case.temperature,
                t_ref: Temperature::new(T_REF),
                body_force: &case.body,
            };
            let per_tet = vec![material; mesh.tets.len()];
            let u =
                solve_elastic_general(mesh, &per_tet, &loads, &ExtraLoads::default(), &case.fixed)
                    .expect("solve");
            let sigma = element_stress_general(mesh, &per_tet, &loads, &u).expect("stress");
            let in_frame: Vec<[f64; 6]> = sigma
                .iter()
                .map(|&s| material.frame.stress_in_frame(s).map(|c| c.value()))
                .collect();
            let at_nodes =
                stress_at_nodes_general(mesh, &per_tet, &loads, &u).expect("nodal stress");
            let nodal_in_frame: Vec<[f64; 6]> = at_nodes
                .values()
                .flatten()
                .map(|&(_, s)| material.frame.stress_in_frame(s).map(|c| c.value()))
                .collect();
            (u, in_frame, nodal_in_frame)
        };
        let (u0, s0, n0) = solve(&mesh0, &material0, &identity());
        let material1 = orthotropic(&mul(&q, &r0));
        let (u1, s1, n1) = solve(&blocks::turned(&mesh0, &q), &material1, &q);

        let u_max = u0
            .iter()
            .flatten()
            .fold(0.0_f64, |m, c| m.max(c.value().abs()));
        let mut du = 0.0_f64;
        for (a, b) in u0.iter().zip(&u1) {
            let want = apply(&q, a.map(|c| c.value()));
            for c in 0..3 {
                du = du.max((b[c].value() - want[c]).abs());
            }
        }
        let s_max = s0.iter().flatten().fold(0.0_f64, |m, c| m.max(c.abs()));
        let differ = |a: &[[f64; 6]], b: &[[f64; 6]]| {
            a.iter()
                .flatten()
                .zip(b.iter().flatten())
                .fold(0.0_f64, |m, (x, y)| m.max((x - y).abs()))
        };
        let ds = differ(&s0, &s1).max(differ(&n0, &n1));
        println!(
            "frame property, {order}: max |u' − Qu| = {:.2e} of max |u| ({u_max:.3e} mm), stress in the \
             material frame differs by {:.2e} of max |σ| ({s_max:.3e} Pa)",
            du / u_max,
            ds / s_max
        );
        assert!(u_max > 1e-4 && s_max > 1e6, "the case is loaded");
        assert!(
            du <= DISPLACEMENT_REL * u_max,
            "{order}: u differs by {du} mm"
        );
        assert!(
            ds <= STRESS_REL * s_max,
            "{order}: stress differs by {ds} Pa"
        );
    }
}

/// `stress_in_frame` is `Rᵀ σ R`: a uniaxial stress along the frame's own x axis reads `(s, 0, 0, 0, 0, 0)`
/// in the frame, whatever the frame.
#[test]
fn stress_in_frame_reads_a_stress_along_the_frames_axis() {
    const S: f64 = 3.0e7;
    let r = rotation([1.0, -2.0, 0.5], 1.1);
    // σ = s n nᵀ with n the frame's x axis.
    let n = [r[0][0], r[1][0], r[2][0]];
    let sigma: M3 = std::array::from_fn(|i| std::array::from_fn(|j| S * n[i] * n[j]));
    let got = frame(&r).stress_in_frame(voigt(&sigma).map(Stress::new));
    let want = [S, 0.0, 0.0, 0.0, 0.0, 0.0];
    for (g, w) in got.iter().zip(want) {
        assert!((g.value() - w).abs() <= STRESS_REL * S, "{got:?}");
    }
    // And back: the tensor of the Voigt vector is symmetric with the shear entries where `tensor` puts them.
    assert_eq!(voigt(&tensor(want)), want);
}

/// What `GeneralMaterial::check` refuses: an asymmetric stiffness, one that is not positive definite, an
/// asymmetric expansion, a frame that is not orthonormal, a left-handed frame, a non-finite entry.
#[test]
fn a_bad_material_is_refused_naming_what_is_wrong() {
    let good = orthotropic(&identity());
    good.check().expect("the orthotropic solid is a material");
    let refused = |m: &GeneralMaterial, word: &str| match m.check() {
        Err(rumi_fem::Error::Material { detail }) => {
            assert!(detail.contains(word), "want {word:?} in {detail:?}")
        }
        other => panic!("want a refusal naming {word:?}, got {other:?}"),
    };
    let mut asymmetric = good.clone();
    asymmetric.stiffness[0][1] = Stress::new(asymmetric.stiffness[0][1].value() * 1.001);
    refused(&asymmetric, "symmetric");

    let mut indefinite = good.clone();
    indefinite.stiffness[3][3] = Stress::new(-G12);
    refused(&indefinite, "positive definite");

    let mut skew = good.clone();
    skew.expansion = Expansion::Constant([
        [Cte::new(1e-6), Cte::new(2e-6), Cte::new(0.0)],
        [Cte::new(1e-6), Cte::new(1e-6), Cte::new(0.0)],
        [Cte::new(0.0), Cte::new(0.0), Cte::new(1e-6)],
    ]);
    refused(&skew, "symmetric");

    let mut stretched = good.clone();
    stretched.frame.x = [Ratio::new(1.001), Ratio::new(0.0), Ratio::new(0.0)];
    refused(&stretched, "orthonormal");

    let mut sheared = good.clone();
    sheared.frame.y = [Ratio::new(1e-3), Ratio::new(1.0), Ratio::new(0.0)];
    refused(&sheared, "orthonormal");

    let mut left = good.clone();
    left.frame.z = [Ratio::new(0.0), Ratio::new(0.0), Ratio::new(-1.0)];
    refused(&left, "right-handed");

    let mut nan = good.clone();
    nan.stiffness[2][2] = Stress::new(f64::NAN);
    refused(&nan, "finite");

    // The solve makes the same check, before anything is assembled.
    let mesh = kuhn_box([1; 3], H_MM);
    let per_tet = vec![&asymmetric; mesh.tets.len()];
    let loads = Loads {
        temperature: &uniform(&mesh, T_REF),
        t_ref: Temperature::new(T_REF),
        body_force: &no_body(&mesh),
    };
    let err = solve_elastic_general(
        &mesh,
        &per_tet,
        &loads,
        &ExtraLoads::default(),
        &rollers(&mesh),
    )
    .expect_err("an asymmetric stiffness");
    assert!(matches!(err, rumi_fem::Error::Material { .. }), "{err:?}");

    // Constants that are not a solid's: ν₁₂ so large that the compliance is indefinite.
    let mut unphysical = constants();
    unphysical.nu12 = Ratio::new(4.0);
    assert!(matches!(
        unphysical.stiffness(),
        Err(rumi_fem::Error::Material { .. })
    ));
}
