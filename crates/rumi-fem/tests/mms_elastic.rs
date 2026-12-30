//! O3 (plan #25): static Tet4 linear elasticity converges at the theoretical rate on Gmsh meshes of the
//! bar, for a manufactured u (all three components non-linear), exact u on every boundary node and the
//! body force b = −∇·σ(u).
//!
//! oracle: property MMS observed order, O(h²) in L2 and O(h) in the H1 seminorm (Brenner and Scott,
//! *The Mathematical Theory of Finite Element Methods*, ch. 4–5).

mod common;
mod tolerances;

use std::f64::consts::PI;
use std::fmt::Write;
use std::path::PathBuf;

use common::Xyz;
use rumi_core::{BodyForce, Cte, Length, Ratio, Stress, Temperature};
use rumi_fem::{ElasticMaterial, Loads, solve_elastic};
use rumi_mesh::Axis;

/// Mesh sizes, in mm (plan #25, O1 and O3).
const SIZES_MM: [f64; 3] = [5.0, 2.5, 1.25];
/// Young's modulus, in Pa, and Poisson's ratio: aluminium-like, away from incompressibility.
const E_PA: f64 = 70e9;
const NU: f64 = 0.3;
/// Amplitude of the manufactured displacement, in mm.
const AMPLITUDE: f64 = 0.01;
/// Wavenumbers across (x, y) and along (z) the bar, in 1/mm, as in O1: a quarter wave across the 10 mm
/// section and one full wave along the 100 mm length.
const K: Xyz = [PI / 20.0, PI / 20.0, PI / 50.0];
/// Phase of each factor, in rad, per component `[u_x, u_y, u_z]`: different per component so the three
/// fields differ, and none is a multiple of π/2, so no face has u = 0 or a zero gradient.
const PHASE: [Xyz; 3] = [
    [PI / 6.0, PI / 5.0, PI / 7.0],
    [PI / 5.0, PI / 7.0, PI / 6.0],
    [PI / 7.0, PI / 6.0, PI / 5.0],
];
/// Pa/mm → Pa/m (= N/m³), for the divergence of the stress.
const PER_MM_IN_PER_M: f64 = 1e3;
/// Reference temperature, in K. Every node sits at it, so there is no thermal load.
const T_REF: f64 = 293.15;

/// The sines and cosines of each factor of component `c` at `p` (mm).
fn factors(c: usize, p: Xyz) -> (Xyz, Xyz) {
    let arg = [0, 1, 2].map(|i| K[i] * p[i] + PHASE[c][i]);
    (arg.map(f64::sin), arg.map(f64::cos))
}

/// Component `c` of the manufactured displacement, in mm: a product of sines.
fn exact(c: usize, p: Xyz) -> f64 {
    let (s, _) = factors(c, p);
    AMPLITUDE * s[0] * s[1] * s[2]
}

/// The gradient of component `c`, dimensionless (mm/mm).
fn exact_grad(c: usize, p: Xyz) -> Xyz {
    let (s, co) = factors(c, p);
    [0, 1, 2].map(|i| {
        let others: f64 = (0..3).filter(|&j| j != i).map(|j| s[j]).product();
        AMPLITUDE * K[i] * co[i] * others
    })
}

/// The Hessian of component `c`, in 1/mm.
fn exact_hessian(c: usize, p: Xyz) -> [Xyz; 3] {
    let (s, co) = factors(c, p);
    [0, 1, 2].map(|i| {
        [0, 1, 2].map(|j| {
            if i == j {
                -K[i] * K[i] * exact(c, p)
            } else {
                let l = 3 - i - j;
                AMPLITUDE * K[i] * K[j] * co[i] * co[j] * s[l]
            }
        })
    })
}

/// b = −∇·σ(u) = −(μ ∇²u + (λ + μ) ∇(∇·u)), in N/m³.
fn body_force(p: Xyz) -> [BodyForce; 3] {
    let lambda = E_PA * NU / ((1.0 + NU) * (1.0 - 2.0 * NU));
    let mu = E_PA / (2.0 * (1.0 + NU));
    let h = [0, 1, 2].map(|c| exact_hessian(c, p));
    [0, 1, 2].map(|i| {
        let laplacian: f64 = (0..3).map(|j| h[i][j][j]).sum();
        let grad_div: f64 = (0..3).map(|c| h[c][c][i]).sum();
        BodyForce::new(-(mu * laplacian + (lambda + mu) * grad_div) * PER_MM_IN_PER_M)
    })
}

#[test]
fn elastic_converges() {
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mms_elastic");
    let meshes = common::meshes(&common::bar_step(), &SIZES_MM, &out);
    let t_ref = Temperature::new(T_REF);

    let mut results = Vec::new();
    for (size, mesh) in SIZES_MM.iter().zip(&meshes) {
        let n = mesh.nodes.len();
        let fixed: Vec<(usize, Axis, Length)> = common::boundary_nodes(mesh)
            .into_iter()
            .flat_map(|i| {
                let p = common::xyz(mesh, i);
                [Axis::X, Axis::Y, Axis::Z]
                    .into_iter()
                    .enumerate()
                    .map(move |(c, a)| (i, a, Length::new(exact(c, p))))
            })
            .collect();
        let b: Vec<[BodyForce; 3]> = (0..n).map(|i| body_force(common::xyz(mesh, i))).collect();

        let material = ElasticMaterial {
            e: Stress::new(E_PA),
            nu: Ratio::new(NU),
            alpha: Cte::new(0.0),
        };
        let loads = Loads {
            temperature: &vec![t_ref; n],
            t_ref,
            body_force: &b,
        };
        let u =
            solve_elastic(mesh, &vec![material; mesh.tets.len()], &loads, &fixed).expect("solve");

        // Each component goes through the scalar helper as its value in mm; the vector norms are the root
        // sum of squares of the components'.
        let (mut l2, mut h1) = (0.0, 0.0);
        for c in 0..3 {
            let u_c: Vec<f64> = u.iter().map(|ui| ui[c].value()).collect();
            let e = common::errors(mesh, &u_c, |p| exact(c, p), |p| exact_grad(c, p));
            l2 += e.l2 * e.l2;
            h1 += e.h1 * e.h1;
        }
        let e = common::Errors {
            l2: l2.sqrt(),
            h1: h1.sqrt(),
        };

        // write_vtk's output with the nodal error appended as the point vector u_err_mm.
        let mut vtk_text = rumi_mesh::write_vtk(mesh, None, Some(&u));
        vtk_text.push_str("VECTORS u_err_mm double\n");
        for (i, ui) in u.iter().enumerate() {
            let p = common::xyz(mesh, i);
            let err = [0, 1, 2].map(|c| ui[c].value() - exact(c, p));
            // Writing to a String cannot fail.
            let _ = writeln!(vtk_text, "{} {} {}", err[0], err[1], err[2]);
        }
        let vtk = out.join(format!("bar_{size}mm.vtk"));
        std::fs::write(&vtk, vtk_text).unwrap_or_else(|e| panic!("{}: {e}", vtk.display()));
        assert!(vtk.is_file(), "{}", vtk.display());
        println!(
            "h = {size} mm: {} tets, L2 = {:.4e} mm·mm^1.5, H1 = {:.4e} mm·mm^0.5, {}",
            mesh.tets.len(),
            e.l2,
            e.h1,
            vtk.display()
        );
        results.push((mesh.tets.len(), e));
    }

    for pair in results.windows(2) {
        let [(n_c, e_c), (n_f, e_f)] = [pair[0], pair[1]];
        let l2 = common::observed_order(e_c.l2, n_c, e_f.l2, n_f);
        let h1 = common::observed_order(e_c.h1, n_c, e_f.h1, n_f);
        println!("{n_c} → {n_f} tets: L2 order {l2:.3}, H1 order {h1:.3}");
        assert!(
            l2 >= tolerances::L2_ORDER_MIN,
            "L2 order {l2} between {n_c} and {n_f} tets"
        );
        assert!(
            h1 >= tolerances::H1_ORDER_MIN,
            "H1 order {h1} between {n_c} and {n_f} tets"
        );
    }
}
