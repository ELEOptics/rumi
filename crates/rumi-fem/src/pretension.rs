//! Bolt pretension rows (ADR-0079): the constraint rows of a pretension section on a split interface, and
//! the section's normal.
//!
//! A pretension section is a cut through a bolt's shank, split so each node on it has a copy
//! (`rumi_mesh::split_interface`), the copy on region b's side. The copies are held to their originals
//! with one extra retained dof `g`, the opening along the cut's normal: `u_copy,c = u_orig,c + n_c g`. A
//! force `F` of tension through the cut is the generalized force `−F` on `g` (`g` < 0). The rows serve any
//! pairs of nodes and a normal, so a tet interface and a layer of duplicated hex nodes use the same function.

use std::collections::HashMap;

use rumi_core::Ratio;
use rumi_mesh::{Interface, VolumeMesh};

use crate::pressure::{OUTWARD, cross};
use crate::{Constraint, Error};

/// The rows `u_copy,c = u_orig,c + n_c g` for each `(copy, original)` pair of `pairs` and each component
/// `c` of the unit `normal`: three rows per pair, the extra dof `g` being `gap` among the model's extras,
/// in the pairs' order and components x, y, z. The copy is the slave. A component with `n_c` = 0 is still a
/// row (`c_g` = 0), so every copy is tied in every direction.
#[must_use]
pub fn pretension_rows(
    pairs: &[(usize, usize)],
    normal: [Ratio; 3],
    gap: usize,
) -> Vec<Constraint> {
    pairs
        .iter()
        .flat_map(|&(copy, original)| {
            (0..3).map(move |c| Constraint {
                slave: (copy, c),
                terms: vec![((original, c), 1.0)],
                gap: Some((gap, normal[c].value())),
                b: 0.0,
            })
        })
        .collect()
}

/// The unit normal of `interface`'s cut: the sum of the area vectors of a's triangles, each taken on the
/// side the owning tet's outward face runs (counter-clockwise seen from outside the tet), so it points out of region a, from a to b; a
/// plane's triangles all agree, whichever way `a_side` lists them. `mesh` is the mesh a's triangles are
/// faces of (the split mesh: a's tets keep the original nodes). A triangle that is not a face of exactly
/// one tet is [`Error::NotBoundaryFace`]; no triangles, or area vectors that cancel, is [`Error::NotImplemented`].
pub fn cut_normal(mesh: &VolumeMesh, interface: &Interface) -> Result<[Ratio; 3], Error> {
    let mut owners: HashMap<[usize; 3], Vec<(usize, usize)>> = HashMap::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        for (opposite, local) in OUTWARD.iter().enumerate() {
            let mut key = local.map(|i| t[i]);
            key.sort_unstable();
            owners.entry(key).or_default().push((e, opposite));
        }
    }
    let xyz = |n: usize| {
        let p = &mesh.nodes[n];
        [p.x.value(), p.y.value(), p.z.value()]
    };
    let mut sum = [0.0; 3];
    for &tri in &interface.a_side {
        let mut key = tri;
        key.sort_unstable();
        let (e, opposite) = match owners.get(&key).map(Vec::as_slice) {
            Some(&[one]) => one,
            other => {
                return Err(Error::NotBoundaryFace {
                    triangle: tri,
                    tets: other.map_or(0, <[_]>::len),
                });
            }
        };
        let [p, q, r] = OUTWARD[opposite].map(|i| xyz(mesh.tets[e][i]));
        let w = cross(
            std::array::from_fn(|c| q[c] - p[c]),
            std::array::from_fn(|c| r[c] - p[c]),
        );
        for c in 0..3 {
            sum[c] += 0.5 * w[c];
        }
    }
    let len = sum.iter().map(|v| v * v).sum::<f64>().sqrt();
    if interface.a_side.is_empty() || len == 0.0 {
        return Err(Error::NotImplemented {
            what: "a pretension cut with no area",
        });
    }
    Ok(sum.map(|v| Ratio::new(v / len)))
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form a bar of length `L` and section `A`, split across its middle and pretensioned by
    //! `F` (gap force −F, both ends held axially): the opening `g = −F L / (E A)`, the section stress
    //! `F / A` and no other stress component, within `MPC_ROUND_OFF_REL`. The rows are the ADR-0079 form.

    use std::collections::BTreeMap;

    use rumi_core::tolerance::MPC_ROUND_OFF_REL;
    use rumi_core::{BodyForce, Cte, Force, Length, Stress, Temperature};
    use rumi_mesh::{Axis, split_interface};

    use super::*;
    use crate::elastic::tests::kuhn_box;
    use crate::{
        ElasticMaterial, ElasticOptions, ExtraLoads, Loads, element_stress,
        solve_elastic_constrained,
    };

    const E_PA: f64 = 2e11;
    const NU: f64 = 0.3;
    const F_N: f64 = 1000.0;
    /// 10 x 10 x 20 mm: 2 x 2 x 4 Kuhn cells of 5 mm.
    const AREA_M2: f64 = 1e-4;
    const LENGTH_M: f64 = 0.02;

    fn r(v: [f64; 3]) -> [Ratio; 3] {
        v.map(Ratio::new)
    }

    #[test]
    fn rows_join_each_copy_to_its_original() {
        let rows = pretension_rows(&[(7, 2), (8, 3)], r([0.0, 0.6, 0.8]), 1);
        assert_eq!(rows.len(), 6);
        for (i, row) in rows.iter().enumerate() {
            let (copy, original) = [(7, 2), (8, 3)][i / 3];
            let c = i % 3;
            assert_eq!(row.slave, (copy, c));
            assert_eq!(row.terms, vec![((original, c), 1.0)]);
            assert_eq!(row.gap, Some((1, [0.0, 0.6, 0.8][c])));
            assert_eq!(row.b, 0.0);
        }
        assert!(pretension_rows(&[], r([0.0, 0.0, 1.0]), 0).is_empty());
    }

    #[test]
    fn split_bar_hits_the_closed_form() {
        let mut mesh = kuhn_box([2, 2, 4], 5.0);
        mesh.regions = mesh
            .tets
            .iter()
            .map(|t| {
                let z: f64 = t.iter().map(|&n| mesh.nodes[n].z.value()).sum::<f64>() / 4.0;
                if z < 10.0 { "a" } else { "b" }.to_string()
            })
            .collect();
        mesh.boundary = BTreeMap::new();
        let (split, iface) = split_interface(&mesh, "a", "b").expect("split");
        let n = split.nodes.len();

        let normal = cut_normal(&split, &iface).expect("normal");
        let want = [0.0, 0.0, 1.0];
        for c in 0..3 {
            assert!(
                (normal[c].value() - want[c]).abs() <= MPC_ROUND_OFF_REL.ratio().value(),
                "{normal:?}"
            );
        }
        let pairs: Vec<(usize, usize)> = iface
            .copied
            .iter()
            .enumerate()
            .map(|(i, &o)| (iface.first + i, o))
            .collect();
        assert_eq!(pairs.len(), 9);
        let rows = pretension_rows(&pairs, normal, 0);

        let t_ref = Temperature::new(293.15);
        let temperature = vec![t_ref; n];
        let body_force = vec![[BodyForce::default(); 3]; n];
        let loads = Loads {
            temperature: &temperature,
            t_ref,
            body_force: &body_force,
        };
        let material = vec![
            ElasticMaterial {
                e: Stress::new(E_PA),
                nu: Ratio::new(NU),
                alpha: Cte::new(0.0),
            };
            split.tets.len()
        ];
        // Both ends held axially; the z = 0 corner (0, 0) in x and y, the corner (10, 0) in y.
        let zero = Length::new(0.0);
        let mut fixed = Vec::new();
        for (i, p) in split.nodes.iter().enumerate() {
            let (x, y, z) = (p.x.value(), p.y.value(), p.z.value());
            if z == 0.0 || z == 20.0 {
                fixed.push((i, Axis::Z, zero));
            }
            if z == 0.0 && y == 0.0 && (x == 0.0 || x == 10.0) {
                fixed.push((i, Axis::Y, zero));
                if x == 0.0 {
                    fixed.push((i, Axis::X, zero));
                }
            }
        }
        let got = solve_elastic_constrained(
            &split,
            &material,
            &loads,
            &ExtraLoads::default(),
            &[],
            &fixed,
            &rows,
            &[Force::new(-F_N)],
            &ElasticOptions::default(),
        )
        .expect("solve");

        let tol = MPC_ROUND_OFF_REL.ratio().value();
        let g = -F_N * LENGTH_M / (E_PA * AREA_M2);
        assert_eq!(got.gap.len(), 1);
        assert!(
            (got.gap[0].m() - g).abs() <= tol * g.abs(),
            "g {} m, want {g} m",
            got.gap[0].m()
        );
        let sigma = element_stress(&split, &material, &loads, &got.u).expect("stress");
        let s = F_N / AREA_M2;
        for (e, st) in sigma.iter().enumerate() {
            for (c, v) in st.iter().enumerate() {
                let want = if c == 2 { s } else { 0.0 };
                assert!(
                    (v.value() - want).abs() <= tol * s,
                    "tet {e} component {c}: {} Pa, want {want} Pa",
                    v.value()
                );
            }
        }
    }
}
