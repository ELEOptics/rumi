//! Linear tetrahedron (Tet4) kernels, in SI: coordinates in m.

/// A point in m.
pub(crate) type Xyz = [f64; 3];

fn sub(a: Xyz, b: Xyz) -> Xyz {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Xyz, b: Xyz) -> Xyz {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Xyz, b: Xyz) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Volume (m³) and the constant shape-function gradients (1/m) of a positively oriented Tet4.
///
/// With `e_i = x_i - x_0`, `det = e_1 · (e_2 × e_3) = 6 V`, and the gradients of `N_1..N_3` are the rows of
/// the inverse Jacobian: `(e_2 × e_3) / det`, `(e_3 × e_1) / det`, `(e_1 × e_2) / det`; `∇N_0 = -Σ ∇N_i`.
pub(crate) fn volume_and_gradients(x: [Xyz; 4]) -> (f64, [Xyz; 4]) {
    let [e1, e2, e3] = [sub(x[1], x[0]), sub(x[2], x[0]), sub(x[3], x[0])];
    let det = dot(e1, cross(e2, e3));
    let g = [cross(e2, e3), cross(e3, e1), cross(e1, e2)].map(|v| v.map(|c| c / det));
    let g0 = [0, 1, 2].map(|c| -(g[0][c] + g[1][c] + g[2][c]));
    (det / 6.0, [g0, g[0], g[1], g[2]])
}

/// Volume (m³) and conduction stiffness `K_ij = k V ∇N_i · ∇N_j`, in W/K for `k` in W/(m·K) and `x` in m.
pub(crate) fn conduction(x: [Xyz; 4], k: f64) -> (f64, [[f64; 4]; 4]) {
    let (v, g) = volume_and_gradients(x);
    (v, g.map(|gi| g.map(|gj| k * v * dot(gi, gj))))
}

/// Volume (m³) and conduction stiffness `K_ij = V ∇N_i · k ∇N_j` for a conductivity tensor `k`
/// (W/(m·K), symmetric, in the frame of `x`), in W/K: [`conduction`] for an anisotropic solid (ADR-0065).
pub(crate) fn conduction_tensor(x: [Xyz; 4], k: &[[f64; 3]; 3]) -> (f64, [[f64; 4]; 4]) {
    let (v, g) = volume_and_gradients(x);
    let kg = g.map(|gj| [0, 1, 2].map(|c| dot(k[c], gj)));
    (v, g.map(|gi| kg.map(|kgj| v * dot(gi, kgj))))
}

#[cfg(test)]
mod tests {
    //! oracle: property the volume `conduction` returns is the one `volume_and_gradients` computes
    //! (1/6 on the unit tet, exactly), and each row of K sums to zero because `Σ_j ∇N_j = 0`, so a
    //! uniform temperature drives no heat flow.

    use super::*;

    const UNIT: [Xyz; 4] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    const SKEWED: [Xyz; 4] = [
        [0.1, 0.2, 0.0],
        [1.3, 0.1, 0.2],
        [0.4, 1.1, 0.3],
        [0.2, 0.5, 0.9],
    ];

    #[test]
    fn conduction_returns_the_volume() {
        assert_eq!(conduction(UNIT, 2.0).0, 1.0 / 6.0);
        assert_eq!(conduction(SKEWED, 2.0).0, volume_and_gradients(SKEWED).0);
    }

    #[test]
    fn conduction_rows_sum_to_zero() {
        // On the unit tet with k = 6 W/(m·K), k·V is exactly 1 and the gradients are 0 or ±1, so every
        // entry of K is a small integer and the row sums are exactly zero: no tolerance is needed.
        let (_, ke) = conduction(UNIT, 6.0);
        for row in ke {
            assert_eq!(row.iter().sum::<f64>(), 0.0, "row {row:?}");
        }
    }
}
