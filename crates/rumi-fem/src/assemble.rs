//! Global conduction assembly, Dirichlet by elimination, sparse Cholesky solve and reactions.

use std::collections::BTreeMap;

use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use rumi_core::{Conductivity, HeatFlow, HeatGeneration, Temperature};
use rumi_mesh::VolumeMesh;

use crate::{Conduction, Error, tet4};

/// Solves steady conduction `K T = f` on `mesh` with the conductivity `k` (one value per tet, indexed like
/// `VolumeMesh::tets`, constant in each tet), the heat source `source`
/// (one value per node, interpolated linearly in each tet) and the nodal temperatures in `fixed`
/// (node index → T). Every face not fixed is insulated.
///
/// `f` is the consistent load `f_i = ∫ N_i q dV`: for a tet of volume V, `f_a = V/20 · (q_a + Σ_b q_b)`.
///
/// `reaction[n]` for each fixed node `n` is `(K T - f)_n`: the heat flow that enters the body at `n` to
/// hold its temperature. It is positive where heat flows in (the hot side) and negative where it leaves,
/// and the reactions sum to minus the heat generated, `-∫ q dV`. Summing them over a face gives the heat
/// flow through that face.
///
/// Every connected part of the mesh needs a fixed node and every free node must belong to a tet;
/// otherwise the system is singular and this returns [`Error::Singular`]. A `source` that is not one value
/// per node, or a `k` that is not one value per tet, returns [`Error::SourceLength`] (for `k`, `nodes` is
/// the tet count).
pub fn solve_conduction(
    mesh: &VolumeMesh,
    k: &[Conductivity],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
) -> Result<Conduction, Error> {
    let n = mesh.nodes.len();
    if source.len() != n {
        return Err(Error::SourceLength {
            len: source.len(),
            nodes: n,
        });
    }
    if k.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: k.len(),
            nodes: mesh.tets.len(),
        });
    }
    if let Some((&node, _)) = fixed.range(n..).next() {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    // Free node → equation number.
    let mut eq = vec![None; n];
    let mut n_free = 0;
    for (node, e) in eq.iter_mut().enumerate() {
        if !fixed.contains_key(&node) {
            *e = Some(n_free);
            n_free += 1;
        }
    }

    let xyz: Vec<tet4::Xyz> = mesh
        .nodes
        .iter()
        .map(|p| [p.x.m(), p.y.m(), p.z.m()])
        .collect();
    let mut load = vec![0.0; n];
    let elements: Vec<[[f64; 4]; 4]> = mesh
        .tets
        .iter()
        .zip(k)
        .map(|(t, k)| {
            let (v, ke) = tet4::conduction(t.map(|i| xyz[i]), k.value());
            let q = t.map(|i| source[i].value());
            let sum: f64 = q.iter().sum();
            for (a, &node) in t.iter().enumerate() {
                load[node] += v / 20.0 * (q[a] + sum);
            }
            ke
        })
        .collect();

    let mut triplets = Vec::new();
    let mut rhs = Mat::<f64>::zeros(n_free, 1);
    for (node, e) in eq.iter().enumerate() {
        if let &Some(i) = e {
            rhs[(i, 0)] = load[node];
        }
    }
    for (t, ke) in mesh.tets.iter().zip(&elements) {
        for a in 0..4 {
            let Some(i) = eq[t[a]] else { continue };
            for b in 0..4 {
                match (eq[t[b]], fixed.get(&t[b])) {
                    // Lower triangle only: that is the side the Cholesky reads.
                    (Some(j), _) if j <= i => triplets.push(Triplet::new(i, j, ke[a][b])),
                    (Some(_), _) => {}
                    (None, Some(tb)) => rhs[(i, 0)] -= ke[a][b] * tb.value(),
                    (None, None) => unreachable!("a node is free or fixed"),
                }
            }
        }
    }

    let mut temperature: Vec<Temperature> = (0..n)
        .map(|node| fixed.get(&node).copied().unwrap_or_default())
        .collect();
    if n_free > 0 {
        let k_ff = SparseColMat::<usize, f64>::try_new_from_triplets(n_free, n_free, &triplets)
            .map_err(|e| Error::Singular {
                detail: format!("{e:?}"),
            })?;
        let llt = k_ff.sp_cholesky(Side::Lower).map_err(|e| Error::Singular {
            detail: format!("{e:?}"),
        })?;
        llt.solve_in_place(rhs.as_mut());
        for (node, e) in eq.iter().enumerate() {
            if let &Some(i) = e {
                temperature[node] = Temperature::new(rhs[(i, 0)]);
            }
        }
    }

    let mut reaction: BTreeMap<usize, f64> =
        fixed.keys().map(|&node| (node, -load[node])).collect();
    for (t, ke) in mesh.tets.iter().zip(&elements) {
        for a in 0..4 {
            if let Some(r) = reaction.get_mut(&t[a]) {
                *r += (0..4)
                    .map(|b| ke[a][b] * temperature[t[b]].value())
                    .sum::<f64>();
            }
        }
    }
    Ok(Conduction {
        temperature,
        reaction: reaction
            .into_iter()
            .map(|(node, r)| (node, HeatFlow::new(r)))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{Length, Point3};

    fn point(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    #[test]
    fn wrong_length_conductivity_is_an_error() {
        let mesh = VolumeMesh {
            nodes: vec![
                point(0.0, 0.0, 0.0),
                point(1.0, 0.0, 0.0),
                point(0.0, 1.0, 0.0),
                point(0.0, 0.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3]],
            ..Default::default()
        };
        let source = vec![HeatGeneration::new(0.0); 4];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed),
            Err(Error::SourceLength { len: 2, nodes: 1 })
        );
    }

    #[test]
    fn wrong_length_source_is_an_error() {
        let mesh = VolumeMesh {
            nodes: vec![
                point(0.0, 0.0, 0.0),
                point(1.0, 0.0, 0.0),
                point(0.0, 1.0, 0.0),
                point(0.0, 0.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3]],
            ..Default::default()
        };
        let source = vec![HeatGeneration::new(0.0); 3];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0)], &source, &fixed),
            Err(Error::SourceLength { len: 3, nodes: 4 })
        );
    }
}
