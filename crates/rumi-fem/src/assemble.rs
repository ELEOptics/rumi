//! Global conduction assembly, Dirichlet by elimination, sparse Cholesky solve and reactions.

use std::collections::BTreeMap;

use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use rumi_core::{Conductivity, HeatFlow, HeatGeneration, Temperature};
use rumi_mesh::VolumeMesh;

use crate::{Conduction, ConvectiveFace, Error, hex8, tet4, wedge6};

/// Solves steady conduction `K T = f` on `mesh` with the conductivity `k` (one value per cell in ADR-0058's
/// order, tets then hexes then wedges, constant in each cell), the heat source `source`
/// (one value per node, interpolated in each cell with its shape functions) and the nodal temperatures in `fixed`
/// (node index → T). Every face not fixed is insulated: this is [`solve_conduction_with`] with no
/// convective face.
///
/// `f` is the consistent load `f_i = ∫ N_i q dV`: for a tet of volume V, `f_a = V/20 · (q_a + Σ_b q_b)`;
/// for a hex or wedge, by the element's quadrature rule.
///
/// `reaction[n]` for each fixed node `n` is `(K T - f)_n`: the heat flow that enters the body at `n` to
/// hold its temperature. It is positive where heat flows in (the hot side) and negative where it leaves,
/// and the reactions sum to minus the heat generated, `-∫ q dV`. Summing them over a face gives the heat
/// flow through that face.
///
/// Every connected part of the mesh needs a fixed node and every free node must belong to a cell;
/// otherwise the system is singular and this returns [`Error::Singular`]. A `source` that is not one value
/// per node, or a `k` that is not one value per cell, returns [`Error::SourceLength`] (for `k`, `nodes` is
/// the cell count). A hex or wedge corner that is a `tet_mids` node returns [`Error::MidNodeInCell`].
pub fn solve_conduction(
    mesh: &VolumeMesh,
    k: &[Conductivity],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
) -> Result<Conduction, Error> {
    solve_conduction_with(mesh, k, source, fixed, &[])
}

/// [`solve_conduction`] with convective faces: through each [`ConvectiveFace`] the heat flow
/// `h (T∞ − T)` per unit area enters the body (a Robin condition).
///
/// Each face triangle of area A (in m²) adds the consistent Galerkin term `H_ab = h·A/12·(1 + δ_ab)` to K
/// and `h·T∞·A/3` to each of its three nodes in f (Zienkiewicz, Taylor and Zhu, *The Finite Element
/// Method: Its Basis and Fundamentals*, 7th ed., ch. 3). Consistent, not lumped, so that the energy
/// balance below holds to round-off.
///
/// `reaction[n]` holds every fixed node and every node of a convective triangle. Its value is the heat flow
/// entering the body at `n` from outside, `(K_c T − f_q)_n` with `K_c` the conduction matrix and `f_q`
/// the source load alone: at a fixed node the flow that holds its temperature (sign convention:
/// [`solve_conduction`]); at a free convective node its convective heat flow `(f_h − H T)_n`, positive
/// where the ambient heats the body; at a node both fixed and convective, the sum of the two. A node both
/// fixed and convective keeps its fixed temperature. The reactions sum to `-∫ q dV`.
///
/// `convective[i]` holds the `i`-th face's own part: at each node of its triangles, the sum over them of
/// `(f_h − H T)_n`, the heat its convection brings into the body there (positive where the ambient heats
/// the body). At a node both fixed and convective, `reaction` minus the convective parts is the fixed flow.
///
/// Hexes and wedges (Hex8, Wedge6) take no mid-edge nodes and no convective quads: a convective face is
/// still a list of triangles.
///
/// On a Tet10 mesh (`mesh.tet_mids` non-empty) this solves Tet4 on the corner nodes, then sets each mid-edge
/// node to the mean of its edge's corners (a fixed mid-edge node's value is replaced by it); `reaction` and
/// `convective` are on corners only (ADR-0024).
///
/// Convection with `h > 0` holds a part on its own, so a part with a convective face needs no fixed node.
/// A triangle node that is not a mesh node returns [`Error::NodeOutOfRange`]; the other errors are
/// [`solve_conduction`]'s, and a non-empty `tet_mids` that is not one entry per tet returns
/// [`Error::SourceLength`] (as `solve_elastic` does).
pub fn solve_conduction_with(
    mesh: &VolumeMesh,
    k: &[Conductivity],
    source: &[HeatGeneration],
    fixed: &BTreeMap<usize, Temperature>,
    convection: &[ConvectiveFace],
) -> Result<Conduction, Error> {
    let n = mesh.nodes.len();
    if source.len() != n {
        return Err(Error::SourceLength {
            len: source.len(),
            nodes: n,
        });
    }
    let cells = mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len();
    if k.len() != cells {
        return Err(Error::SourceLength {
            len: k.len(),
            nodes: cells,
        });
    }
    if !mesh.tet_mids.is_empty() && mesh.tet_mids.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: mesh.tet_mids.len(),
            nodes: mesh.tets.len(),
        });
    }
    if let Some((&node, _)) = fixed.range(n..).next() {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    if let Some(&node) = convection
        .iter()
        .flat_map(|c| c.triangles.iter().flatten())
        .find(|&&node| node >= n)
    {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    // A Tet10 mesh is solved as Tet4 on its corners (ADR-0024): a mid-edge node has no equation and
    // takes its edge's mean afterwards.
    let mut is_mid = vec![false; n];
    for &m in mesh.tet_mids.iter().flatten() {
        if m >= n {
            return Err(Error::NodeOutOfRange { node: m, nodes: n });
        }
        is_mid[m] = true;
    }
    if let Some(&node) = mesh
        .hexes
        .iter()
        .flatten()
        .chain(mesh.wedges.iter().flatten())
        .find(|&&node| node < n && is_mid[node])
    {
        return Err(Error::MidNodeInCell { node });
    }
    // Free node → equation number.
    let mut eq = vec![None; n];
    let mut n_free = 0;
    for (node, e) in eq.iter_mut().enumerate() {
        if !fixed.contains_key(&node) && !is_mid[node] {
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
    // Every cell as its nodes and its row-major element matrix, tets then hexes then wedges. The source
    // load goes straight into `load`.
    let mut elements: Vec<(Vec<usize>, Vec<f64>)> = Vec::with_capacity(cells);
    let mut ks = k.iter();
    for t in &mesh.tets {
        let (v, ke) = tet4::conduction(
            t.map(|i| xyz[i]),
            ks.next().expect("one k per cell").value(),
        );
        let q = t.map(|i| source[i].value());
        let sum: f64 = q.iter().sum();
        for (a, &node) in t.iter().enumerate() {
            load[node] += v / 20.0 * (q[a] + sum);
        }
        elements.push((t.to_vec(), ke.concat()));
    }
    for h in &mesh.hexes {
        let k = ks.next().expect("one k per cell").value();
        let ke = quadrature_cell(
            h,
            &xyz,
            k,
            source,
            &mut load,
            &hex8::GAUSS_2X2X2.points,
            &hex8::GAUSS_2X2X2.weights,
            hex8::shape,
            hex8::shape_ref_gradients,
        )?;
        elements.push((h.to_vec(), ke));
    }
    for w in &mesh.wedges {
        let k = ks.next().expect("one k per cell").value();
        let ke = quadrature_cell(
            w,
            &xyz,
            k,
            source,
            &mut load,
            &wedge6::RULE.points,
            &wedge6::RULE.weights,
            wedge6::shape,
            wedge6::shape_ref_gradients,
        )?;
        elements.push((w.to_vec(), ke));
    }
    // The convective load f_h, apart from the source load so the reactions can leave it out.
    let mut load_h = vec![0.0; n];
    // Per triangle: its face's index, its nodes and h·A. Its Robin matrix is `h·A/12·(1 + δ_ab)`.
    let robin: Vec<(usize, [usize; 3], f64)> = convection
        .iter()
        .enumerate()
        .flat_map(|(i, c)| c.triangles.iter().map(move |&t| (i, c, t)))
        .map(|(i, c, t)| {
            let ha = c.h.value() * triangle_area(t.map(|i| xyz[i]));
            for &node in &t {
                load_h[node] += ha * c.t_inf.value() / 3.0;
            }
            (i, t, ha)
        })
        .collect();
    let robin_ab = |ha: f64, a: usize, b: usize| ha / 12.0 * if a == b { 2.0 } else { 1.0 };

    let mut triplets = Vec::new();
    let mut rhs = Mat::<f64>::zeros(n_free, 1);
    for (node, e) in eq.iter().enumerate() {
        if let &Some(i) = e {
            rhs[(i, 0)] = load[node] + load_h[node];
        }
    }
    // The one scatter: the lower triangle of `ke(a, b)` over `nodes` into the triplets, the fixed
    // columns into the right-hand side.
    let mut scatter = |nodes: &[usize], ke: &dyn Fn(usize, usize) -> f64| {
        for (a, &na) in nodes.iter().enumerate() {
            let Some(i) = eq[na] else { continue };
            for (b, &nb) in nodes.iter().enumerate() {
                match (eq[nb], fixed.get(&nb)) {
                    // Lower triangle only: that is the side the Cholesky reads.
                    (Some(j), _) if j <= i => triplets.push(Triplet::new(i, j, ke(a, b))),
                    (Some(_), _) => {}
                    (None, Some(tb)) => rhs[(i, 0)] -= ke(a, b) * tb.value(),
                    (None, None) => unreachable!("a node is free or fixed"),
                }
            }
        }
    };
    for (nodes, ke) in &elements {
        let m = nodes.len();
        scatter(nodes, &|a, b| ke[a * m + b]);
    }
    for &(_, t, ha) in &robin {
        scatter(&t, &|a, b| robin_ab(ha, a, b));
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

    for (t, mids) in mesh.tets.iter().zip(&mesh.tet_mids) {
        for (&m, [a, b]) in mids
            .iter()
            .zip([[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]])
        {
            temperature[m] =
                Temperature::new(0.5 * (temperature[t[a]].value() + temperature[t[b]].value()));
        }
    }

    let mut reaction: BTreeMap<usize, f64> = fixed
        .keys()
        .copied()
        .filter(|&node| !is_mid[node])
        .chain(robin.iter().flat_map(|&(_, t, _)| t))
        .map(|node| (node, -load[node]))
        .collect();
    for (nodes, ke) in &elements {
        let m = nodes.len();
        for (a, na) in nodes.iter().enumerate() {
            if let Some(r) = reaction.get_mut(na) {
                *r += (0..m)
                    .map(|b| ke[a * m + b] * temperature[nodes[b]].value())
                    .sum::<f64>();
            }
        }
    }
    let mut convective = vec![BTreeMap::<usize, f64>::new(); convection.len()];
    for &(i, t, ha) in &robin {
        let t_inf = convection[i].t_inf.value();
        for (a, &na) in t.iter().enumerate() {
            let h_t: f64 = (0..3)
                .map(|b| robin_ab(ha, a, b) * temperature[t[b]].value())
                .sum();
            *convective[i].entry(na).or_default() += ha * t_inf / 3.0 - h_t;
        }
    }
    Ok(Conduction {
        temperature,
        reaction: reaction
            .into_iter()
            .map(|(node, r)| (node, HeatFlow::new(r)))
            .collect(),
        convective: convective
            .into_iter()
            .map(|face| {
                face.into_iter()
                    .map(|(node, q)| (node, HeatFlow::new(q)))
                    .collect()
            })
            .collect(),
    })
}

/// A hex or wedge by quadrature: returns its row-major `k ∫ ∇Nᵀ ∇N dV` (`N × N`, k in W/(m·K), coordinates in
/// m) and adds the consistent source load `∫ N_i q dV` to `load`. `points` and `weights` are the element's
/// rule on its reference cell (weights summing to the reference volume), `shape` and `dshape` its shape
/// functions and their reference gradients. A cell whose Jacobian is not positive at a point is
/// [`Error::Singular`].
#[allow(clippy::too_many_arguments)]
fn quadrature_cell<const N: usize>(
    nodes: &[usize; N],
    xyz: &[tet4::Xyz],
    k: f64,
    source: &[HeatGeneration],
    load: &mut [f64],
    points: &[[f64; 3]],
    weights: &[f64],
    shape: fn([f64; 3]) -> [f64; N],
    dshape: fn([f64; 3]) -> [[f64; 3]; N],
) -> Result<Vec<f64>, Error> {
    let x = nodes.map(|i| xyz[i]);
    let q = nodes.map(|i| source[i].value());
    let mut ke = vec![0.0; N * N];
    for (&r, &w) in points.iter().zip(weights) {
        let (det, g) = hex8::jacobian_gradients(&x, &dshape(r)).ok_or_else(|| Error::Singular {
            detail: format!("cell {nodes:?} has a non-positive Jacobian"),
        })?;
        let n = shape(r);
        let q_r: f64 = n.iter().zip(&q).map(|(n, q)| n * q).sum();
        for a in 0..N {
            load[nodes[a]] += w * det * n[a] * q_r;
            for b in 0..N {
                ke[a * N + b] +=
                    w * det * k * g[a].iter().zip(&g[b]).map(|(u, v)| u * v).sum::<f64>();
            }
        }
    }
    Ok(ke)
}

/// Area of the triangle `x` (m² for `x` in m).
fn triangle_area(x: [tet4::Xyz; 3]) -> f64 {
    let [u, v] = [1, 2].map(|i| [0, 1, 2].map(|c| x[i][c] - x[0][c]));
    let w = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    0.5 * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{HeatTransferCoeff, Length, Point3};
    use rumi_predicates::{Orientation, orient3d};

    /// `nx` cubes of side `side` mm stacked along x from the origin, each split into the 6 Kuhn tets along its (0,0,0)-(1,1,1)
    /// diagonal and made positive. Node `(i, j, k)` is `(k · 2 + j) (nx + 1) + i`.
    fn stacked_cubes(nx: usize, side: f64) -> VolumeMesh {
        let node = |i: usize, j: usize, k: usize| (k * 2 + j) * (nx + 1) + i;
        let mut nodes = Vec::new();
        for k in 0..=1 {
            for j in 0..=1 {
                for i in 0..=nx {
                    nodes.push(Point3 {
                        x: Length::new(i as f64 * side),
                        y: Length::new(j as f64 * side),
                        z: Length::new(k as f64 * side),
                    });
                }
            }
        }
        let perms = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut tets = Vec::new();
        for i in 0..nx {
            for perm in perms {
                let mut c = [i, 0, 0];
                let mut tet = [node(i, 0, 0); 4];
                for (step, &a) in perm.iter().enumerate() {
                    c[a] += 1;
                    tet[step + 1] = node(c[0], c[1], c[2]);
                }
                let o =
                    |t: [usize; 4]| orient3d(nodes[t[0]], nodes[t[1]], nodes[t[2]], nodes[t[3]]);
                if o(tet) == Orientation::Negative {
                    tet.swap(2, 3);
                }
                assert_eq!(o(tet), Orientation::Positive);
                tets.push(tet);
            }
        }
        VolumeMesh {
            nodes,
            tets,
            ..Default::default()
        }
    }

    /// The tet faces that belong to one tet only: the mesh's boundary triangles.
    fn boundary_triangles(mesh: &VolumeMesh) -> Vec<[usize; 3]> {
        let mut count: BTreeMap<[usize; 3], usize> = BTreeMap::new();
        for t in &mesh.tets {
            for skip in 0..4 {
                let mut f = [0; 3];
                let mut m = 0;
                for (a, &n) in t.iter().enumerate() {
                    if a != skip {
                        f[m] = n;
                        m += 1;
                    }
                }
                f.sort_unstable();
                *count.entry(f).or_default() += 1;
            }
        }
        count
            .into_iter()
            .filter(|&(_, c)| c == 1)
            .map(|(f, _)| f)
            .collect()
    }

    #[test]
    fn convective_wall_matches_closed_form() {
        // Plane wall of length L = 1 mm along x: T0 fixed on x = 0, h to T∞ on x = L, insulated
        // elsewhere. T is linear with T(L) = (k T0/L + h T∞)/(k/L + h) (Incropera, ch. 3). Tet4 holds a
        // linear field and the consistent Robin term integrates h T v exactly, so only round-off remains.
        let side_mm = 0.5;
        let mesh = stacked_cubes(2, side_mm);
        let (k, h, t0, t_inf) = (1.0, 1000.0, 400.0, 300.0);
        let l_mm = 1.0;
        let l_m = Length::new(l_mm).m();
        let t_l = (k * t0 / l_m + h * t_inf) / (k / l_m + h);
        // The node coordinates are multiples of 0.5 mm, exact in binary, so x compares exactly.
        let on = |n: usize, x: f64| mesh.nodes[n].x.value() == x;
        let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
            .filter(|&n| on(n, 0.0))
            .map(|n| (n, Temperature::new(t0)))
            .collect();
        let face = ConvectiveFace {
            triangles: boundary_triangles(&mesh)
                .into_iter()
                .filter(|f| f.iter().all(|&n| on(n, l_mm)))
                .collect(),
            h: HeatTransferCoeff::new(h),
            t_inf: Temperature::new(t_inf),
        };
        assert_eq!(face.triangles.len(), 2);
        let sol = solve_conduction_with(
            &mesh,
            &vec![Conductivity::new(k); mesh.tets.len()],
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &fixed,
            std::slice::from_ref(&face),
        )
        .expect("solve");
        for (n, (t, p)) in sol.temperature.iter().zip(&mesh.nodes).enumerate() {
            let want = t0 + (t_l - t0) * p.x.value() / l_mm;
            assert!(
                (t.value() - want).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {want} K",
                t.value()
            );
        }
        // Q = k A (T0 − T(L)) / L enters at x = 0 and leaves by convection at x = L.
        let area_m2 = Length::new(side_mm).m().powi(2);
        let want_q = k * area_m2 * (t0 - t_l) / l_m;
        let q = |x: f64| -> f64 {
            sol.reaction
                .iter()
                .filter(|&(&n, _)| on(n, x))
                .map(|(_, r)| r.value())
                .sum()
        };
        let rel = crate::tolerances::HEAT_FLOW_REL;
        assert!(
            (q(0.0) - want_q).abs() <= rel * want_q,
            "Q in = {} W, want {want_q} W",
            q(0.0)
        );
        assert!(
            (q(l_mm) + want_q).abs() <= rel * want_q,
            "Q conv = {} W, want {} W",
            q(l_mm),
            -want_q
        );
    }

    #[test]
    fn convective_flow_is_the_robin_flux() {
        // #175's set-up: node 0 fixed at 400 K and on the convective triangle [0, 1, 2], with a source.
        // T is linear on the triangle, so the consistent Robin terms integrate h (T∞ − T) exactly: the
        // face's flow is h·A·(T∞ − T̄), T̄ the mean of its three nodal temperatures, and its flow at node a
        // is h·A·(T∞/3 − (2 T_a + Σ_{b≠a} T_b)/12). Neither holds the fixed node's flow.
        let mesh = crate::one_tet();
        let (h, t_inf) = (1000.0, 300.0);
        let tri = [0, 1, 2];
        let face = ConvectiveFace {
            triangles: vec![tri],
            h: HeatTransferCoeff::new(h),
            t_inf: Temperature::new(t_inf),
        };
        let sol = solve_conduction_with(
            &mesh,
            &[Conductivity::new(1.0)],
            &[HeatGeneration::new(1e8); 4],
            &BTreeMap::from([(0, Temperature::new(400.0))]),
            std::slice::from_ref(&face),
        )
        .expect("solve");
        assert_eq!(sol.convective.len(), 1);
        let t = tri.map(|n| sol.temperature[n].value());
        let ha = h * Length::new(1.0).m().powi(2) / 2.0;
        let rel = crate::tolerances::HEAT_FLOW_REL;
        for (a, n) in tri.into_iter().enumerate() {
            let want = ha * (t_inf / 3.0 - (t[0] + t[1] + t[2] + t[a]) / 12.0);
            let got = sol.convective[0].get(&n).map(|q| q.value());
            assert!(
                got.is_some_and(|got| (got - want).abs() <= rel * want.abs()),
                "node {n}: flow {got:?} W, want {want} W"
            );
        }
        let want = ha * (t_inf - (t[0] + t[1] + t[2]) / 3.0);
        let got: f64 = sol.convective[0].values().map(|q| q.value()).sum();
        assert!(
            (got - want).abs() <= rel * want.abs(),
            "face flow {got} W, want {want} W"
        );
    }

    #[test]
    fn tet10_mesh_linear_t_at_every_node() {
        // oracle: closed-form. A bar of length L with T0 fixed at x = 0 and T1 at x = L, insulated
        // elsewhere, has T = T0 + (T1 - T0) x / L. Tet4 on the corners holds it exactly and a mid-edge
        // node takes its edge's mean, which a linear T makes the value at the node itself.
        let (side_mm, t0, t1) = (0.5, 400.0, 300.0);
        let l_mm = 1.0;
        let mesh = crate::promote_tet10(stacked_cubes(2, side_mm));
        let corners = 12;
        assert!(mesh.nodes.len() > corners);
        let on = |n: usize, x: f64| mesh.nodes[n].x.value() == x;
        let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
            .filter_map(|n| {
                if on(n, 0.0) {
                    Some((n, Temperature::new(t0)))
                } else if on(n, l_mm) {
                    Some((n, Temperature::new(t1)))
                } else {
                    None
                }
            })
            .collect();
        let sol = solve_conduction(
            &mesh,
            &vec![Conductivity::new(1.0); mesh.tets.len()],
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &fixed,
        )
        .expect("solve");
        for (n, (t, p)) in sol.temperature.iter().zip(&mesh.nodes).enumerate() {
            let want = t0 + (t1 - t0) * p.x.value() / l_mm;
            assert!(
                (t.value() - want).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {want} K",
                t.value()
            );
        }
        assert!(
            sol.reaction.keys().all(|&n| n < corners),
            "reactions stay on corners: {:?}",
            sol.reaction.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn convection_alone_holds_a_part() {
        let mesh = stacked_cubes(2, 0.5);
        let t_inf = 293.15;
        let face = ConvectiveFace {
            triangles: boundary_triangles(&mesh),
            h: HeatTransferCoeff::new(10.0),
            t_inf: Temperature::new(t_inf),
        };
        let sol = solve_conduction_with(
            &mesh,
            &vec![Conductivity::new(1.0); mesh.tets.len()],
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &BTreeMap::new(),
            &[face],
        )
        .expect("solve");
        for (n, t) in sol.temperature.iter().enumerate() {
            assert!(
                (t.value() - t_inf).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {t_inf} K",
                t.value()
            );
        }
    }

    #[test]
    fn wrong_length_conductivity_is_an_error() {
        let mesh = crate::one_tet();
        let source = vec![HeatGeneration::new(0.0); 4];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed),
            Err(Error::SourceLength { len: 2, nodes: 1 })
        );
    }

    #[test]
    fn wrong_length_source_is_an_error() {
        let mesh = crate::one_tet();
        let source = vec![HeatGeneration::new(0.0); 3];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0)], &source, &fixed),
            Err(Error::SourceLength { len: 3, nodes: 4 })
        );
    }

    #[test]
    fn tet10_mids_length_mismatch_is_an_error() {
        // oracle: spec ADR-0024, tet_mids parallel to tets (as solve_elastic checks)
        let mut mesh = crate::promote_tet10(crate::one_tet());
        mesh.tets.push(mesh.tets[0]);
        assert_eq!(mesh.tet_mids.len(), 1);
        let source = vec![HeatGeneration::new(0.0); mesh.nodes.len()];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction_with(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed, &[]),
            Err(Error::SourceLength { len: 1, nodes: 2 })
        );
    }

    /// Unit-side (1 mm) bricks stacked along z (`layers` of them) as hexes, or as `2 · layers` wedges (each
    /// unit square split along its diagonal). Layer `l`'s four corners are nodes `4 l .. 4 l + 4`.
    fn column(layers: usize, wedges: bool) -> VolumeMesh {
        let p = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let nodes = (0..=layers)
            .flat_map(|l| corners.map(|(x, y)| p(x, y, l as f64)))
            .collect();
        let mut mesh = VolumeMesh {
            nodes,
            ..Default::default()
        };
        for l in 0..layers {
            let (b, t) = (4 * l, 4 * (l + 1));
            if wedges {
                mesh.wedges.push([b, b + 1, b + 2, t, t + 1, t + 2]);
                mesh.wedges.push([b, b + 2, b + 3, t, t + 2, t + 3]);
            } else {
                mesh.hexes
                    .push([b, b + 1, b + 2, b + 3, t, t + 1, t + 2, t + 3]);
            }
        }
        mesh
    }

    /// Oracle: closed form. A bar with T0 on its bottom and T1 on its top, insulated elsewhere, has T
    /// linear in z; the trilinear and linear-wedge fields hold it exactly.
    fn linear_t(mesh: &VolumeMesh, layers: usize) {
        let (t0, t1) = (400.0, 300.0);
        let top = 4 * layers;
        let fixed: BTreeMap<usize, Temperature> = (0..4)
            .map(|n| (n, Temperature::new(t0)))
            .chain((top..top + 4).map(|n| (n, Temperature::new(t1))))
            .collect();
        let cells = mesh.hexes.len() + mesh.wedges.len();
        let sol = solve_conduction(
            mesh,
            &vec![Conductivity::new(1.0); cells],
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &fixed,
        )
        .expect("solve");
        for (n, (t, p)) in sol.temperature.iter().zip(&mesh.nodes).enumerate() {
            let want = t0 + (t1 - t0) * p.z.value() / layers as f64;
            assert!(
                (t.value() - want).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {want} K",
                t.value()
            );
        }
    }

    #[test]
    fn one_hex_linear_t() {
        linear_t(&column(2, false), 2);
    }

    #[test]
    fn one_wedge_linear_t() {
        linear_t(&column(2, true), 2);
    }

    #[test]
    fn cell_count_mismatch_is_source_length() {
        // oracle: spec ADR-0058, `k` one value per cell (tets, hexes, wedges).
        let mesh = column(1, false);
        let source = vec![HeatGeneration::default(); 8];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed),
            Err(Error::SourceLength { len: 2, nodes: 1 })
        );
    }

    #[test]
    fn hex_reactions_sum_to_minus_source() {
        // oracle: closed form, the reactions sum to -∫ q dV; a 1 mm cube is 1e-9 m³.
        let mesh = column(1, false);
        let q = 1e6;
        let fixed: BTreeMap<usize, Temperature> =
            (0..4).map(|n| (n, Temperature::new(300.0))).collect();
        let sol = solve_conduction(
            &mesh,
            &[Conductivity::new(1.0)],
            &[HeatGeneration::new(q); 8],
            &fixed,
        )
        .expect("solve");
        let sum: f64 = sol.reaction.values().map(|r| r.value()).sum();
        let want = -q * 1e-9;
        assert!(
            (sum - want).abs() <= crate::tolerances::HEAT_FLOW_REL * want.abs(),
            "Σ reaction = {sum} W, want {want} W"
        );
    }

    #[test]
    fn mixed_tet_hex_wedge_series_bar() {
        // oracle: closed form. A bar of 1 mm² section, T0 = 400 K at x = 0 and T1 = 300 K at its far end,
        // insulated elsewhere: heat Q = (T0 - T1) / Σ R with R = L / (k A) and T piecewise linear.
        // Series: a tet segment (k = 2) then two wedges (k = 0.5), each 1 mm, the tets' end face split along
        // the same diagonal as the wedges' end triangles so the interface nodes take equal shares. A hex
        // cannot meet a triangle-faced cell in a straight series bar (its face shares are 1/4, theirs are
        // 1/3 and 1/6), so the hex (k = 5) is a separate 1 mm bar in the same mesh, at y = 2 mm.
        let mut mesh = stacked_cubes(2, 1.0);
        mesh.tets.truncate(6);
        // stacked_cubes indexes node (i, j, k) as (k · 2 + j) · 3 + i, with (j, k) the section in (y, z).
        let n = |i: usize, j: usize, k: usize| (k * 2 + j) * 3 + i;
        let ring = |i: usize| [n(i, 0, 0), n(i, 1, 0), n(i, 1, 1), n(i, 0, 1)];
        let (a, b) = (ring(1), ring(2));
        mesh.wedges.push([a[0], a[1], a[2], b[0], b[1], b[2]]);
        mesh.wedges.push([a[0], a[2], a[3], b[0], b[2], b[3]]);
        let hex_base = mesh.nodes.len();
        for (x, y, z) in [
            (0.0, 2.0, 0.0),
            (1.0, 2.0, 0.0),
            (1.0, 3.0, 0.0),
            (0.0, 3.0, 0.0),
            (0.0, 2.0, 1.0),
            (1.0, 2.0, 1.0),
            (1.0, 3.0, 1.0),
            (0.0, 3.0, 1.0),
        ] {
            mesh.nodes.push(Point3 {
                x: Length::new(x),
                y: Length::new(y),
                z: Length::new(z),
            });
        }
        // Bottom face (z = 0) runs (0,0), (1,0), (1,1), (0,1) in (x, y), counter-clockwise from above.
        mesh.hexes.push(std::array::from_fn(|i| hex_base + i));
        let ks = [2.0, 5.0, 0.5];
        let k: Vec<Conductivity> = [ks[0]; 6]
            .into_iter()
            .chain([ks[1]])
            .chain([ks[2]; 2])
            .map(Conductivity::new)
            .collect();
        let (t0, t1) = (400.0, 300.0);
        let (x_of, in_hex) = (|n: usize| mesh.nodes[n].x.value(), |n: usize| n >= hex_base);
        let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
            .filter_map(|n| match (in_hex(n), x_of(n)) {
                (_, 0.0) => Some((n, Temperature::new(t0))),
                (false, 2.0) => Some((n, Temperature::new(t1))),
                (true, 1.0) => Some((n, Temperature::new(t1))),
                _ => None,
            })
            .collect();
        let sol = solve_conduction(
            &mesh,
            &k,
            &vec![HeatGeneration::default(); mesh.nodes.len()],
            &fixed,
        )
        .expect("solve");
        let (l_m, a_m2) = (1e-3, 1e-6);
        let r_series = [ks[0], ks[2]].map(|k| l_m / (k * a_m2));
        let q_series = (t0 - t1) / r_series.iter().sum::<f64>();
        let q_hex = ks[1] * a_m2 * (t0 - t1) / l_m;
        for (n, t) in sol.temperature.iter().enumerate() {
            let x = x_of(n);
            let want = if in_hex(n) {
                t0 - (t0 - t1) * x
            } else if x <= 1.0 {
                t0 - q_series * r_series[0] * x
            } else {
                t0 - q_series * (r_series[0] + r_series[1] * (x - 1.0))
            };
            assert!(
                (t.value() - want).abs() <= crate::tolerances::TEMPERATURE_K,
                "node {n}: T = {} K, want {want} K",
                t.value()
            );
        }
        let q_in = |hex: bool| -> f64 {
            sol.reaction
                .iter()
                .filter(|&(&n, _)| x_of(n) == 0.0 && in_hex(n) == hex)
                .map(|(_, r)| r.value())
                .sum()
        };
        for (got, want) in [(q_in(false), q_series), (q_in(true), q_hex)] {
            assert!(
                (got - want).abs() <= crate::tolerances::HEAT_FLOW_REL * want,
                "Q in = {got} W, want {want} W"
            );
        }
    }

    #[test]
    fn hex_node_in_tet_mids_is_an_error() {
        let mut mesh = crate::promote_tet10(crate::one_tet());
        // Node 4 is the first tet's first mid-edge node.
        mesh.hexes.push([0, 1, 2, 3, 4, 5, 6, 7]);
        let source = vec![HeatGeneration::default(); mesh.nodes.len()];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed),
            Err(Error::MidNodeInCell { node: 4 })
        );
    }
}
