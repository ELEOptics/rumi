//! O1 (plan #25): steady Tet4 conduction converges at the theoretical rate on Gmsh meshes of the bar, for
//! a manufactured T, exact T on every boundary node and the source q = −k∇²T.
//!
//! oracle: property MMS observed order, O(h²) in L2 and O(h) in the H1 seminorm (Brenner and Scott,
//! *The Mathematical Theory of Finite Element Methods*, ch. 4–5).

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::PathBuf;

use common::Xyz;
use rumi_core::{Conductivity, HeatGeneration, Temperature};
use rumi_fem::solve_conduction;

/// Mesh sizes, in mm (plan #25, O1).
const SIZES_MM: [f64; 3] = [5.0, 2.5, 1.25];
/// Conductivity, in W/(m·K).
const K: f64 = 1.0;
/// Base temperature and amplitude of the manufactured field, in K.
const T0: f64 = 300.0;
const AMPLITUDE: f64 = 50.0;
/// Wavenumbers across (x, y) and along (z) the bar, in 1/mm, and the phase, in rad: a quarter wave across
/// the 10 mm section and one full wave along the 100 mm length, offset so no face is at T0.
const KX: f64 = PI / 20.0;
const KZ: f64 = PI / 50.0;
const PHASE: f64 = PI / 6.0;
/// mm⁻² → m⁻², for the Laplacian.
const PER_MM2_IN_PER_M2: f64 = 1e6;

/// The manufactured temperature, in K at a point in mm: a product of sines.
fn exact(p: Xyz) -> f64 {
    T0 + AMPLITUDE
        * (KX * p[0] + PHASE).sin()
        * (KX * p[1] + PHASE).sin()
        * (KZ * p[2] + PHASE).sin()
}

/// Its gradient, in K/mm.
fn exact_grad(p: Xyz) -> Xyz {
    let k = [KX, KX, KZ];
    let s = [0, 1, 2].map(|i| (k[i] * p[i] + PHASE).sin());
    let c = [0, 1, 2].map(|i| (k[i] * p[i] + PHASE).cos());
    [
        AMPLITUDE * k[0] * c[0] * s[1] * s[2],
        AMPLITUDE * k[1] * s[0] * c[1] * s[2],
        AMPLITUDE * k[2] * s[0] * s[1] * c[2],
    ]
}

/// q = −k∇²T = k (2 KX² + KZ²)(T − T0), in W/m³.
fn source(p: Xyz) -> HeatGeneration {
    let laplacian_factor = (2.0 * KX * KX + KZ * KZ) * PER_MM2_IN_PER_M2;
    HeatGeneration::new(K * laplacian_factor * (exact(p) - T0))
}

#[test]
fn conduction_converges() {
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mms_thermal");
    let meshes = common::meshes(&common::bar_step(), &SIZES_MM, &out);

    let mut results = Vec::new();
    for (size, mesh) in SIZES_MM.iter().zip(&meshes) {
        let n = mesh.nodes.len();
        let fixed: BTreeMap<usize, Temperature> = common::boundary_nodes(mesh)
            .into_iter()
            .map(|i| (i, Temperature::new(exact(common::xyz(mesh, i)))))
            .collect();
        let q: Vec<HeatGeneration> = (0..n).map(|i| source(common::xyz(mesh, i))).collect();

        let sol = solve_conduction(
            mesh,
            &vec![Conductivity::new(K); mesh.tets.len()],
            &q,
            &fixed,
        )
        .expect("solve");

        let e = common::errors(mesh, &sol.temperature, exact, exact_grad);
        let t_err: Vec<f64> = (0..n)
            .map(|i| sol.temperature[i].value() - exact(common::xyz(mesh, i)))
            .collect();
        let vtk = out.join(format!("bar_{size}mm.vtk"));
        std::fs::write(&vtk, common::vtk_with_error(mesh, &sol.temperature, &t_err))
            .unwrap_or_else(|e| panic!("{}: {e}", vtk.display()));
        assert!(vtk.is_file(), "{}", vtk.display());
        println!(
            "h = {size} mm: {} tets, L2 = {:.4e} K·mm^1.5, H1 = {:.4e} K·mm^0.5, {}",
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
