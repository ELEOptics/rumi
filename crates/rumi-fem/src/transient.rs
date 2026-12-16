//! Transient conduction: implicit Euler at a fixed step with a lumped capacity matrix (spec E5-06).

use std::collections::BTreeMap;

use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use rumi_core::{Conductivity, Density, HeatGeneration, SpecificHeat, Temperature, Time};
use rumi_mesh::VolumeMesh;

use crate::assemble::{Boundary, System, assemble_system};
use crate::{ConvectiveFace, Error, tet4, tets_only};

/// What [`solve_transient`] steps: the inputs of [`crate::solve_conduction_with`] plus the capacity of each
/// tet, the uniform initial temperature and the step.
#[derive(Debug, Clone, Copy)]
pub struct TransientInput<'a> {
    /// Conductivity, one per tet.
    pub k: &'a [Conductivity],
    /// Density, one per tet.
    pub rho: &'a [Density],
    /// Specific heat, one per tet.
    pub cp: &'a [SpecificHeat],
    /// Heat generation, one per node.
    pub source: &'a [HeatGeneration],
    /// Fixed nodal temperatures, held from the first step on.
    pub fixed: &'a BTreeMap<usize, Temperature>,
    /// Convective faces.
    pub convection: &'a [ConvectiveFace],
    /// The initial temperature of every node.
    pub t0: Temperature,
    /// The step.
    pub dt: Time,
}

/// The fields [`solve_transient`] stored, and what it cost.
#[derive(Debug, Clone, PartialEq)]
pub struct Transient {
    /// One field per requested step count, each indexed like `VolumeMesh::nodes`.
    pub temperature: Vec<Vec<Temperature>>,
    /// How many sparse Cholesky factorizations the run made: 1 whatever the step count.
    pub factorizations: usize,
}

/// Steps `(C/dt + K + H) T_{n+1} = (C/dt) T_n + f` (implicit Euler; Hughes, *The Finite Element Method*,
/// ch. 8) from `T_0 = t0` at every node, and returns the field after each step count in `steps`
/// (ascending; 0 is the initial field). `K`, `H` and `f` are the steady solve's; `C` is lumped, each tet
/// adding `rho cp V / 4` to each corner (J/K). The fixed nodes hold their value from step 1 on. The matrix
/// is the same at every step, so it is factorized once. On a Tet10 mesh a mid-edge node takes the mean of
/// its edge's corners (ADR-0024).
///
/// A mesh with hexes or wedges is [`Error::NotImplemented`]; a non-positive or non-finite `dt`, `rho` or
/// `cp`, or `steps` not ascending, is [`Error::Material`]; a `rho` or `cp` that is not one per tet is
/// [`Error::SourceLength`]; the other errors are [`crate::solve_conduction_with`]'s.
pub fn solve_transient(
    mesh: &VolumeMesh,
    input: &TransientInput<'_>,
    steps: &[usize],
) -> Result<Transient, Error> {
    tets_only(mesh, "transient conduction on a mesh with hexes or wedges")?;
    let tets = mesh.tets.len();
    for len in [input.rho.len(), input.cp.len()] {
        if len != tets {
            return Err(Error::SourceLength { len, nodes: tets });
        }
    }
    let positive = |x: f64| x.is_finite() && x > 0.0;
    let dt = input.dt.value();
    if !positive(dt)
        || !input.rho.iter().all(|r| positive(r.value()))
        || !input.cp.iter().all(|c| positive(c.value()))
        || !steps.windows(2).all(|w| w[0] < w[1])
    {
        return Err(Error::Material {
            detail: format!(
                "transient: dt {dt} s, density and specific heat must be positive and finite, and steps ascending"
            ),
        });
    }
    let boundary = Boundary {
        fixed: input.fixed,
        convection: input.convection,
        flux: &[],
        joints: &[],
        rows: &[],
    };
    let System {
        n,
        eq,
        n_free,
        mut triplets,
        rhs,
        ..
    } = assemble_system(
        mesh,
        input.k.len(),
        input.source,
        &boundary,
        |e, x| tet4::conduction(x, input.k[e].value()),
        &[],
    )?;
    // The lumped capacity over C/dt, per free node.
    let mut c_dt = vec![0.0; n_free];
    for (e, t) in mesh.tets.iter().enumerate() {
        let x = t.map(|i| {
            let p = mesh.nodes[i];
            [p.x.m(), p.y.m(), p.z.m()]
        });
        let v = tet4::volume_and_gradients(x).0;
        let c = input.rho[e].value() * input.cp[e].value() * v / 4.0 / dt;
        for i in t.iter().filter_map(|&node| eq[node]) {
            c_dt[i] += c;
        }
    }
    triplets.extend(c_dt.iter().enumerate().map(|(i, &c)| Triplet::new(i, i, c)));

    // The field at a step: free nodes from `x`, fixed nodes at their value (from step 1), mid-edge nodes
    // the edge mean.
    let field = |x: &Mat<f64>, step: usize| -> Vec<Temperature> {
        let mut t: Vec<f64> = (0..n)
            .map(|node| match (eq[node], input.fixed.get(&node)) {
                (Some(i), _) => x[(i, 0)],
                (None, Some(v)) if step > 0 => v.value(),
                _ => input.t0.value(),
            })
            .collect();
        for (tet, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
            for (&m, [a, b]) in mids
                .iter()
                .zip([[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]])
            {
                t[m] = 0.5 * (t[tet[a]] + t[tet[b]]);
            }
        }
        t.into_iter().map(Temperature::new).collect()
    };

    let mut x = Mat::<f64>::from_fn(n_free, 1, |_, _| input.t0.value());
    let mut out = Vec::with_capacity(steps.len());
    let mut factorizations = 0;
    let llt = if n_free > 0 && steps.last().is_some_and(|&last| last > 0) {
        let a = SparseColMat::<usize, f64>::try_new_from_triplets(n_free, n_free, &triplets)
            .map_err(|e| Error::Singular {
                detail: format!("{e:?}"),
            })?;
        factorizations += 1;
        Some(a.sp_cholesky(Side::Lower).map_err(|e| Error::Singular {
            detail: format!("{e:?}"),
        })?)
    } else {
        None
    };
    let mut done = 0;
    for &step in steps {
        while done < step {
            if let Some(llt) = &llt {
                let mut b = rhs.clone();
                for i in 0..n_free {
                    b[(i, 0)] += c_dt[i] * x[(i, 0)];
                }
                llt.solve_in_place(b.as_mut());
                x = b;
            }
            done += 1;
        }
        out.push(field(&x, step));
    }
    Ok(Transient {
        temperature: out,
        factorizations,
    })
}
