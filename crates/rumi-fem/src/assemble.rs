//! Global conduction assembly, Dirichlet by elimination, sparse Cholesky solve and reactions.

use std::collections::BTreeMap;

use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use rumi_core::{Conductivity, HeatFlow, Temperature};
use rumi_mesh::VolumeMesh;

use crate::{Conduction, Error, tet4};

/// Solves steady conduction `K T = 0` on `mesh` with uniform conductivity `k` and the nodal temperatures
/// in `fixed` (node index → T). No heat source; every face not fixed is insulated.
///
/// `reaction[n]` for each fixed node `n` is `(K T)_n`: the heat flow that enters the body at `n` to hold
/// its temperature. It is positive where heat flows in (the hot side) and negative where it leaves, and
/// the reactions sum to zero. Summing them over a face gives the heat flow through that face.
///
/// Every connected part of the mesh needs a fixed node and every free node must belong to a tet;
/// otherwise the system is singular and this returns [`Error::Singular`].
pub fn solve_conduction(
    mesh: &VolumeMesh,
    k: Conductivity,
    fixed: &BTreeMap<usize, Temperature>,
) -> Result<Conduction, Error> {
    let n = mesh.nodes.len();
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
    let elements: Vec<[[f64; 4]; 4]> = mesh
        .tets
        .iter()
        .map(|t| tet4::conduction(t.map(|i| xyz[i]), k.value()))
        .collect();

    let mut triplets = Vec::new();
    let mut rhs = Mat::<f64>::zeros(n_free, 1);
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

    let mut reaction: BTreeMap<usize, f64> = fixed.keys().map(|&node| (node, 0.0)).collect();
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
