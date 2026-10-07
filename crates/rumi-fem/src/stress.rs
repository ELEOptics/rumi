//! Scalar measures of a Voigt stress `[xx, yy, zz, xy, yz, zx]` (the order [`crate::element_stress`]
//! returns): von Mises equivalent stress and the principal stresses.

use faer::{Mat, Side};
use rumi_core::Stress;

/// Von Mises equivalent stress of the Voigt stress `s` `[xx, yy, zz, xy, yz, zx]`:
/// `√(½ ((σxx − σyy)² + (σyy − σzz)² + (σzz − σxx)²) + 3 (τxy² + τyz² + τzx²))`.
pub fn von_mises(s: [Stress; 6]) -> Stress {
    let [xx, yy, zz, xy, yz, zx] = s.map(Stress::value);
    let normal = (xx - yy).powi(2) + (yy - zz).powi(2) + (zz - xx).powi(2);
    let shear = xy * xy + yz * yz + zx * zx;
    Stress::new((0.5 * normal + 3.0 * shear).sqrt())
}

/// Principal stresses of the Voigt stress `s` `[xx, yy, zz, xy, yz, zx]`, ascending: the eigenvalues of the
/// symmetric 3×3 stress tensor, from faer's self-adjoint eigensolver, which handles repeated roots.
/// A non-finite component, or a solver that does not converge, gives three NaN. Non-finite input is
/// checked before the solver, which can otherwise return a partial result with some entries finite.
pub fn principal_stresses(s: [Stress; 6]) -> [Stress; 3] {
    let [xx, yy, zz, xy, yz, zx] = s.map(Stress::value);
    if ![xx, yy, zz, xy, yz, zx].iter().all(|v| v.is_finite()) {
        return [Stress::new(f64::NAN); 3];
    }
    let tensor = [[xx, xy, zx], [xy, yy, yz], [zx, yz, zz]];
    let m = Mat::from_fn(3, 3, |i, j| tensor[i][j]);
    match m.self_adjoint_eigenvalues(Side::Lower) {
        Ok(ev) => [ev[0], ev[1], ev[2]].map(Stress::new),
        Err(_) => [Stress::new(f64::NAN); 3],
    }
}

#[cfg(test)]
#[allow(clippy::duplicate_mod)]
#[path = "../tests/tolerances.rs"]
mod tolerances;

#[cfg(test)]
mod tests {
    use super::*;

    fn voigt(v: [f64; 6]) -> [Stress; 6] {
        v.map(Stress::new)
    }

    fn close(got: Stress, want: f64, scale: f64, what: &str) {
        assert!(
            (got.value() - want).abs() <= tolerances::STRESS_REL * scale,
            "{what} = {} Pa, want {want} Pa",
            got.value()
        );
    }

    fn principal_close(got: [Stress; 3], want: [f64; 3], scale: f64, what: &str) {
        for (k, (g, w)) in got.into_iter().zip(want).enumerate() {
            close(g, w, scale, &format!("{what} σ{}", k + 1));
        }
    }

    #[test]
    fn von_mises_and_principal_closed_forms() {
        // oracle: closed-form. Uniaxial σxx = s has principal stresses (0, 0, s) and von Mises |s|; pure
        // shear τxy = τ has (−τ, 0, τ) and √3 τ; hydrostatic p has (p, p, p) and 0 (a triple root).
        let s = -12.5e6;
        let uniaxial = voigt([s, 0.0, 0.0, 0.0, 0.0, 0.0]);
        principal_close(
            principal_stresses(uniaxial),
            [s, 0.0, 0.0],
            s.abs(),
            "uniaxial",
        );
        close(von_mises(uniaxial), s.abs(), s.abs(), "uniaxial von Mises");

        let s = 12.5e6;
        let uniaxial_z = voigt([0.0, 0.0, s, 0.0, 0.0, 0.0]);
        principal_close(
            principal_stresses(uniaxial_z),
            [0.0, 0.0, s],
            s,
            "uniaxial z",
        );
        close(von_mises(uniaxial_z), s, s, "uniaxial z von Mises");

        let tau = 3.0e6;
        for (i, what) in [(3, "τxy"), (4, "τyz"), (5, "τzx")] {
            let mut v = [0.0; 6];
            v[i] = tau;
            let shear = voigt(v);
            principal_close(principal_stresses(shear), [-tau, 0.0, tau], tau, what);
            close(von_mises(shear), 3f64.sqrt() * tau, tau, what);
        }

        let p = -0.1e6;
        let hydro = voigt([p, p, p, 0.0, 0.0, 0.0]);
        principal_close(principal_stresses(hydro), [p, p, p], p.abs(), "hydrostatic");
        close(von_mises(hydro), 0.0, p.abs(), "hydrostatic von Mises");
    }

    #[test]
    fn non_finite_component_gives_three_nan() {
        // oracle: spec, `principal_stresses`' rustdoc: a non-finite component gives three NaN (Pa).
        for v in [
            [1e6, 1e6, 1e6, f64::NAN, 1e6, 1e6],
            [f64::INFINITY, 0.0, 0.0, 0.0, 0.0, 0.0],
        ] {
            let got = principal_stresses(voigt(v)).map(Stress::value);
            assert!(
                got.iter().all(|x| x.is_nan()),
                "{v:?} gives {got:?}, want three NaN"
            );
        }
    }
}
