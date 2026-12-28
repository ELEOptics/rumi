//! Interface layers on node-matched face pairs (ADR-0067): a joint's conductance between two sides of a split
//! interface, and a bond's normal and shear stiffness with its own expansion across its thickness.
//!
//! The pairs (`rumi_mesh::Interface`) become **interface points**: at each quadrature point of side a's
//! triangle, a's nodes with their shape-function values, b's nodes with their weights, the area the point
//! stands for and the unit normal from a to b. The layer's matrices are assembled from those points alone,
//! so a source of pairs whose b side is interpolated (the tie of two non-matching faces, roadmap row AU) adds
//! a builder of points and changes nothing below it. SI inside: m, Pa, N, W.

use std::collections::HashMap;

use rumi_core::{
    Cte, HeatFlow, HeatTransferCoeff, Length, Ratio, StiffnessPerArea, Stress, Temperature,
};
use rumi_mesh::{Interface, VolumeMesh};

use crate::Error;
use crate::elastic::ElementSystem;
use crate::pressure::{OUTWARD, POINTS, WEIGHTS, cross, shape6, shape6_gradients};
use crate::tet4::Xyz;

/// A thermal joint: the conductance `h` across the pairs of `pairs` (ADR-0067). The heat flow per unit area
/// from side a to side b is `h (T_a − T_b)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Joint<'a> {
    /// The node-matched pairs, from `rumi_mesh::split_interface`.
    pub pairs: &'a Interface,
    /// The joint's conductance, W/(m²·K).
    pub h: HeatTransferCoeff,
}

/// A bond layer's constants (ADR-0067): normal and shear stiffness per unit area, thickness and expansion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BondLayer {
    /// The traction along the normal per metre of opening, Pa/m.
    pub k_n: StiffnessPerArea,
    /// The traction across the normal per metre of sliding, Pa/m.
    pub k_s: StiffnessPerArea,
    /// The layer's thickness: its free growth across it is `alpha t ΔT`.
    pub thickness: Length,
    /// The layer's own coefficient of expansion.
    pub alpha: Cte,
}

/// A bond: the layer `layer` across the pairs of `pairs` (ADR-0067).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bond<'a> {
    /// The node-matched pairs, from `rumi_mesh::split_interface`.
    pub pairs: &'a Interface,
    /// The layer's constants.
    pub layer: BondLayer,
}

/// How compressible a bonded elastomer is, for [`BondLayer::disc`]: its bulk modulus, or its Poisson's
/// ratio (from which `K = E / (3 (1 − 2ν))`; ν = 0.5 is incompressible).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Compressibility {
    /// The bulk modulus K.
    Bulk(Stress),
    /// Poisson's ratio ν.
    Poisson(Ratio),
}

impl BondLayer {
    /// The layer of a disc of radius `radius` and thickness `thickness` of an elastomer of Young's modulus
    /// `e` and compressibility `bulk`, bonded on both flat faces, with expansion `alpha`:
    /// `k_n = E_a' / t` and `k_s = G / t` ([`apparent_modulus`]; `G = E / (2 (1 + ν))`, ν from K as
    /// `½ − E / (6K)` when K is given, so an infinite K is the incompressible ν = ½). `k_n` is Gent and
    /// Lindley's form (1959, pp. 111–122, doi:10.1243/PIME_PROC_1959_173_022_02, read through Koblar et
    /// al. 2014, eq. (2), a secondary source quoting it; [`apparent_modulus`] has the limits), `k_s` the
    /// simple shear of a bonded layer (no source looked for beyond that).
    pub fn disc(
        e: Stress,
        bulk: Compressibility,
        radius: Length,
        thickness: Length,
        alpha: Cte,
    ) -> BondLayer {
        let nu = match bulk {
            Compressibility::Poisson(nu) => nu.value(),
            // (3K − E) / (6K) written as ½ − E / (6K), so an infinite K is ν = ½, not ∞ / ∞.
            Compressibility::Bulk(k) => 0.5 - e.value() / (6.0 * k.value()),
        };
        let t = thickness.m();
        let g = e.value() / (2.0 * (1.0 + nu));
        BondLayer {
            k_n: StiffnessPerArea::new(apparent_modulus(e, bulk, radius, thickness).value() / t),
            k_s: StiffnessPerArea::new(g / t),
            thickness,
            alpha,
        }
    }

    /// Checks the layer (ADR-0067): `k_n` positive and finite (a bond that does not hold along the normal
    /// leaves the two sides free to pass through each other), `k_s` and `thickness` zero or positive and
    /// finite, `alpha` finite. [`Error::Material`] naming what failed. Every bonded solve makes this
    /// check; a caller makes it first to refuse a request early.
    pub fn check(&self) -> Result<(), Error> {
        let bad = |v: f64, zero_ok: bool| !v.is_finite() || v < 0.0 || (!zero_ok && v == 0.0);
        let detail = if bad(self.k_n.value(), false) {
            format!("k_n = {} Pa/m is not positive and finite", self.k_n.value())
        } else if bad(self.k_s.value(), true) {
            format!("k_s = {} Pa/m is negative or not finite", self.k_s.value())
        } else if bad(self.thickness.value(), true) {
            format!(
                "thickness {} mm is negative or not finite",
                self.thickness.value()
            )
        } else if !self.alpha.value().is_finite() {
            format!("alpha = {} 1/K is not finite", self.alpha.value())
        } else {
            return Ok(());
        };
        Err(Error::Material { detail })
    }
}

/// Gent and Lindley's apparent compression modulus of a disc of radius `radius` and thickness `thickness`
/// bonded between rigid plates (A. N. Gent and P. B. Lindley, "The compression of bonded rubber blocks",
/// Proc. Instn Mech. Engrs 173(1) (1959) 111–122, doi:10.1243/PIME_PROC_1959_173_022_02):
/// `E_a = E (1 + β S²)` with β = 2 and the shape factor `S = a / (2 t)` (one loaded area over the
/// force-free area) for an incompressible material, and with the bulk modulus K
/// `1 / E_a' = 1 / E_a + 1 / K`, the form Gent and Lindley published. The original was not read: the
/// source read is J. Koblar, T. Škofic and M. Boltežar, Strojniški vestnik – J. Mech. Eng. 60(7-8) (2014)
/// 506–511, doi:10.5545/sv-jme.2013.1510, eqs. (1) and (2), a secondary source quoting it.
///
/// Its limits, from secondary sources quoting the originals:
/// - β = 2 is for unfilled rubber of square, circular or moderately rectangular section; filled rubber
///   takes a smaller β (Koblar 2014, eq. (1)): [`apparent_modulus_with`] takes the caller's.
/// - It over-predicts against a finite-element model (ν = 0.4999) by about 3.7 % at S = 1, 9 % at S = 2
///   and 29 % at S = 4 (Koblar 2014, Table 2): the `1 +` term stands for the unconstrained part, so the
///   formula is best where `2 S²` dominates and K does not (ADR-0067).
/// - The exact pressure solution for a disc (J. M. Kelly and J.-W. Lai, Seismic Isolation and Protection
///   Systems 2(1) (2011) 21–34, eq. (3-4): `E_c = K (1 − 2 I1(λR) / (λR I0(λR)))`, `(λR)² = 48 G S² / K`)
///   tends to `1 / E_c = 1 / (6 G S²) + 4 / (3 K)` while `6 G S² / K` is small (its series; no source
///   prints the 4/3), so `1 / K` in place of `4 / (3 K)` reads stiff, and more so as `6 G S² / K` grows. On
///   the test disc (E = 1 MPa, ν = 0.499, S = 2: K = 166.7 MPa) it reads 1.5 % stiff of the exact solution
///   on the same `6 G S²` base (7.639 against 7.524 MPa), and this function's value with `1 / K` is 1.7 %
///   above the same form with `4 / (3 K)` (8.539 against 8.396 MPa). No value here changes for it: the
///   published form is kept.
pub fn apparent_modulus(
    e: Stress,
    bulk: Compressibility,
    radius: Length,
    thickness: Length,
) -> Stress {
    apparent_modulus_with(UNFILLED_BETA, e, bulk, radius, thickness)
}

/// The factor β of Gent and Lindley's `E_a = E (1 + β S²)` that [`apparent_modulus`] takes: 2 (ratio), unfilled rubber of
/// square, circular or moderately rectangular section (the sources there).
pub const UNFILLED_BETA: Ratio = Ratio::new(2.0);

/// [`apparent_modulus`] with the caller's factor `beta` in place of [`UNFILLED_BETA`], for a filled rubber, whose β is smaller: take
/// it from the rubber's data sheet or a test. Any finite value from 0 up has a meaning (0 is a disc that slips freely); a value too
/// large makes the pad too stiff.
pub fn apparent_modulus_with(
    beta: Ratio,
    e: Stress,
    bulk: Compressibility,
    radius: Length,
    thickness: Length,
) -> Stress {
    let e = e.value();
    let k = match bulk {
        Compressibility::Bulk(k) => k.value(),
        Compressibility::Poisson(nu) => e / (3.0 * (1.0 - 2.0 * nu.value())),
    };
    let s = radius.value() / (2.0 * thickness.value());
    let e_a = e * (1.0 + beta.value() * s * s);
    Stress::new(1.0 / (1.0 / e_a + 1.0 / k))
}

/// One interface point: side a's nodes and shape-function values, side b's nodes and weights, the area it
/// stands for (m²) and the unit normal from a to b.
pub(crate) struct Point {
    a: Vec<(usize, f64)>,
    b: Vec<(usize, f64)>,
    da: f64,
    n: Xyz,
}

/// The sorted corners of every tet face → the tets that have it, with the local opposite corner.
fn face_owners(mesh: &VolumeMesh) -> HashMap<[usize; 3], Vec<(usize, usize)>> {
    let mut owners: HashMap<[usize; 3], Vec<(usize, usize)>> = HashMap::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        for (opposite, local) in OUTWARD.iter().enumerate() {
            let mut key = local.map(|i| t[i]);
            key.sort_unstable();
            owners.entry(key).or_default().push((e, opposite));
        }
    }
    owners
}

/// `+1` when `tri` runs as the owning tet's outward face does (a cyclic shift of it), `−1` when reversed.
/// The owner is the one tet of `mesh` that has `tri` as a face ([`Error::NotBoundaryFace`] otherwise).
fn outward_sign(
    mesh: &VolumeMesh,
    owners: &HashMap<[usize; 3], Vec<(usize, usize)>>,
    tri: [usize; 3],
) -> Result<f64, Error> {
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
    let out = OUTWARD[opposite].map(|i| mesh.tets[e][i]);
    let same = (0..3).any(|r| (0..3).all(|i| out[(i + r) % 3] == tri[i]));
    Ok(if same { 1.0 } else { -1.0 })
}

/// The interface points of `pairs` on `mesh` (its node coordinates `xyz` in m), per pair: Tri6 of both sides
/// when `quadratic` (the pairs' mid-edge nodes), else the corner Tri3. The normal's side comes from a's
/// owning tet ([`outward_sign`]); the area element and the normal's direction from the isoparametric
/// tangents, so a curved Tri6 is honoured. The rule is `pressure_load`'s 6-point degree-4 rule.
fn points(
    mesh: &VolumeMesh,
    xyz: &[Xyz],
    pairs: &Interface,
    quadratic: bool,
) -> Result<Vec<Vec<Point>>, Error> {
    let n = xyz.len();
    let count = pairs.a_side.len();
    // The first list parallel to `a_side` whose length differs: b's corners, then on Tet10 the mid-edge
    // nodes of a and of b.
    let lists = [&pairs.b_side, &pairs.a_mids, &pairs.b_mids];
    let parallel = if quadratic { &lists[..] } else { &lists[..1] };
    if let Some(list) = parallel.iter().find(|l| l.len() != count) {
        return Err(Error::SourceLength {
            len: list.len(),
            nodes: count,
        });
    }
    if let Some(&node) = pairs
        .a_side
        .iter()
        .chain(&pairs.b_side)
        .chain(&pairs.a_mids)
        .chain(&pairs.b_mids)
        .flatten()
        .find(|&&i| i >= n)
    {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    let owners = face_owners(mesh);
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let sign = outward_sign(mesh, &owners, pairs.a_side[i])?;
        let (a, b): (Vec<usize>, Vec<usize>) = if quadratic {
            (
                pairs.a_side[i]
                    .iter()
                    .chain(&pairs.a_mids[i])
                    .copied()
                    .collect(),
                pairs.b_side[i]
                    .iter()
                    .chain(&pairs.b_mids[i])
                    .copied()
                    .collect(),
            )
        } else {
            (pairs.a_side[i].to_vec(), pairs.b_side[i].to_vec())
        };
        let x: Vec<Xyz> = a.iter().map(|&j| xyz[j]).collect();
        let mut pts = Vec::with_capacity(POINTS.len());
        for (l, w) in POINTS.into_iter().zip(WEIGHTS) {
            let (shape, tangent): (Vec<f64>, [Xyz; 2]) = if quadratic {
                let dn = shape6_gradients(l);
                let mut tangent = [[0.0; 3]; 2];
                for (xa, da) in x.iter().zip(&dn) {
                    for (t, d) in tangent.iter_mut().zip(da) {
                        for c in 0..3 {
                            t[c] += d * xa[c];
                        }
                    }
                }
                (shape6(l).to_vec(), tangent)
            } else {
                let edge = |k: usize| std::array::from_fn(|c| x[k][c] - x[0][c]);
                (l.to_vec(), [edge(1), edge(2)])
            };
            let normal = cross(tangent[0], tangent[1]);
            let jac = normal.iter().map(|c| c * c).sum::<f64>().sqrt();
            pts.push(Point {
                a: a.iter().copied().zip(shape.iter().copied()).collect(),
                b: b.iter().copied().zip(shape.iter().copied()).collect(),
                da: w * jac,
                n: normal.map(|c| sign * c / jac),
            });
        }
        out.push(pts);
    }
    Ok(out)
}

/// One joint pair's nodes and conductance matrix (W/K, row-major), [`joint_matrices`].
pub(crate) type JointMatrix = (Vec<usize>, Vec<f64>);

/// The nodes of a pair's points (a's, then b's) and the jump operator `g` at each point: `−N` on a's
/// nodes, `+w` on b's, so `g · T` is `T_b − T_a` there.
fn jump(pts: &[Point]) -> (Vec<usize>, Vec<Vec<f64>>) {
    let nodes: Vec<usize> = pts[0].a.iter().chain(&pts[0].b).map(|&(i, _)| i).collect();
    let g = pts
        .iter()
        .map(|p| {
            p.a.iter()
                .map(|&(_, v)| -v)
                .chain(p.b.iter().map(|&(_, v)| v))
                .collect()
        })
        .collect();
    (nodes, g)
}

/// The joints' conductance matrices on `mesh`, one per pair: its nodes (a's corners, then b's) and the
/// matrix `h ∫ g gᵀ dA` (W/K, row-major). Corner triangles (Tri3) on a Tet10 mesh too: conduction solves
/// the corners there (ADR-0024).
pub(crate) fn joint_matrices(
    mesh: &VolumeMesh,
    xyz: &[Xyz],
    joints: &[Joint<'_>],
) -> Result<Vec<JointMatrix>, Error> {
    let mut out = Vec::new();
    for joint in joints {
        let h = joint.h.value();
        for pts in points(mesh, xyz, joint.pairs, false)? {
            let (nodes, g) = jump(&pts);
            let m = nodes.len();
            let mut ke = vec![0.0; m * m];
            for (p, gp) in pts.iter().zip(&g) {
                for r in 0..m {
                    for c in 0..m {
                        ke[r * m + c] += h * p.da * gp[r] * gp[c];
                    }
                }
            }
            out.push((nodes, ke));
        }
    }
    Ok(out)
}

/// The heat flow through `joint` from side a to side b, `∫ h (T_a − T_b) dA`, in W, for the nodal
/// `temperature` of a solve on `mesh` (indexed like `mesh.nodes`). Errors as the solve's; a joint on a
/// mesh with hexes or wedges is [`Error::NotImplemented`], as [`crate::solve_conduction_joined`] refuses it.
pub fn joint_heat_flow(
    mesh: &VolumeMesh,
    joint: &Joint<'_>,
    temperature: &[Temperature],
) -> Result<HeatFlow, Error> {
    crate::tets_only(mesh, "a joint on a mesh with hexes or wedges")?;
    if temperature.len() != mesh.nodes.len() {
        return Err(Error::SourceLength {
            len: temperature.len(),
            nodes: mesh.nodes.len(),
        });
    }
    let xyz = crate::elastic::nodes_m(mesh);
    let mut q = 0.0;
    for pts in points(mesh, &xyz, joint.pairs, false)? {
        let (nodes, g) = jump(&pts);
        for (p, gp) in pts.iter().zip(&g) {
            let jump: f64 = nodes
                .iter()
                .zip(gp)
                .map(|(&i, v)| v * temperature[i].value())
                .sum();
            q -= joint.h.value() * p.da * jump;
        }
    }
    Ok(HeatFlow::new(q))
}

/// The bonds' element systems on `mesh`, one per pair, as `elastic`'s assembly takes a tet's: the nodes
/// (a's, then b's; Tri6 on a Tet10 mesh), the stiffness `∫ (g gᵀ) ⊗ (k_n n nᵀ + k_s (I − n nᵀ)) dA` (N/m,
/// row-major, local dof `3 a + c`) and the expansion load `∫ g k_n α t ΔT n dA` (N), ΔT the mean of the two
/// sides' interpolated temperatures against `t_ref` at each point.
pub(crate) fn bond_systems(
    mesh: &VolumeMesh,
    xyz: &[Xyz],
    bonds: &[Bond<'_>],
    temperature: &[Temperature],
    t_ref: Temperature,
) -> Result<Vec<ElementSystem>, Error> {
    let quadratic = !mesh.tet_mids.is_empty();
    let mut out = Vec::new();
    for bond in bonds {
        bond.layer.check()?;
        let BondLayer {
            k_n,
            k_s,
            thickness,
            alpha,
        } = bond.layer;
        let (k_n, k_s) = (k_n.value(), k_s.value());
        let growth = alpha.value() * thickness.m();
        for pts in points(mesh, xyz, bond.pairs, quadratic)? {
            let (nodes, g) = jump(&pts);
            let m = nodes.len();
            let nd = 3 * m;
            let mut ke = vec![0.0; nd * nd];
            let mut fe = vec![0.0; nd];
            for (p, gp) in pts.iter().zip(&g) {
                let d: [[f64; 3]; 3] = std::array::from_fn(|r| {
                    std::array::from_fn(|c| {
                        let id = if r == c { 1.0 } else { 0.0 };
                        k_n * p.n[r] * p.n[c] + k_s * (id - p.n[r] * p.n[c])
                    })
                });
                let mean_t = 0.5
                    * p.a
                        .iter()
                        .chain(&p.b)
                        .map(|&(i, v)| v * temperature[i].value())
                        .sum::<f64>();
                let open = k_n * growth * (mean_t - t_ref.value());
                for i in 0..m {
                    for c in 0..3 {
                        fe[3 * i + c] += p.da * gp[i] * open * p.n[c];
                        for j in 0..m {
                            for e in 0..3 {
                                ke[(3 * i + c) * nd + 3 * j + e] += p.da * gp[i] * gp[j] * d[c][e];
                            }
                        }
                    }
                }
            }
            out.push((nodes, ke, fe));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form a pair's matrices do not depend on which way its triangle is listed: the normal's
    //! side comes from a's owning tet (`outward_sign`), so a pair listed reversed (corners and mid-edge
    //! nodes) gives the same joint and bond matrices, node for node, its sign `-1` against `+1`.
    //! oracle: spec ADR-0067: pairs whose lists are not parallel are `SourceLength` naming the length of the
    //! first list (b's corners, a's mid-edge nodes, b's mid-edge nodes) that does not match `a_side`'s.

    use std::collections::BTreeMap;

    use rumi_core::Point3;
    use rumi_predicates::{Orientation, orient3d};

    use super::*;
    use crate::elastic::nodes_m;
    use crate::tolerances::LAYER_MATRIX_REL;

    /// Two tets sharing the face (1, 2, 3): `a` with the apex at the origin, `b` with the apex at
    /// (1, 1, 1) mm, both positive; Tet10 with chord-midpoint mid-edge nodes when `quadratic`.
    fn two_tets(quadratic: bool) -> VolumeMesh {
        let p = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mut nodes = vec![
            p(0.0, 0.0, 0.0),
            p(1.0, 0.0, 0.0),
            p(0.0, 1.0, 0.0),
            p(0.0, 0.0, 1.0),
            p(1.0, 1.0, 1.0),
        ];
        let mut tets = vec![[0, 1, 2, 3], [4, 1, 2, 3]];
        for t in &mut tets {
            let o = orient3d(nodes[t[0]], nodes[t[1]], nodes[t[2]], nodes[t[3]]);
            if o == Orientation::Negative {
                t.swap(2, 3);
            }
        }
        let mut tet_mids = Vec::new();
        if quadratic {
            let mut mids: BTreeMap<(usize, usize), usize> = BTreeMap::new();
            for t in &tets {
                tet_mids.push(
                    [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]].map(|[i, j]| {
                        let (u, v) = (t[i].min(t[j]), t[i].max(t[j]));
                        *mids.entry((u, v)).or_insert_with(|| {
                            let h =
                                |s: Length, t: Length| Length::new(0.5 * (s.value() + t.value()));
                            let (a, b) = (nodes[u], nodes[v]);
                            nodes.push(Point3 {
                                x: h(a.x, b.x),
                                y: h(a.y, b.y),
                                z: h(a.z, b.z),
                            });
                            nodes.len() - 1
                        })
                    }),
                );
            }
        }
        VolumeMesh {
            nodes,
            tets,
            regions: vec!["a".into(), "b".into()],
            tet_mids,
            ..Default::default()
        }
    }

    /// `pairs` with every pair listed the other way round: corners `[p, r, q]` for `[p, q, r]`, and the
    /// mid-edge nodes of its edges p-r, r-q, q-p.
    fn reversed(pairs: &Interface) -> Interface {
        let corners = |t: &[usize; 3]| [t[0], t[2], t[1]];
        let mids = |m: &[usize; 3]| [m[2], m[1], m[0]];
        Interface {
            a_side: pairs.a_side.iter().map(corners).collect(),
            b_side: pairs.b_side.iter().map(corners).collect(),
            a_mids: pairs.a_mids.iter().map(mids).collect(),
            b_mids: pairs.b_mids.iter().map(mids).collect(),
            ..pairs.clone()
        }
    }

    /// The sum of each entry of `systems` by global dof (`3 node + c`, or the node for a scalar), so two
    /// listings of the same pairs compare whatever their local order.
    fn by_dof(
        systems: &[(Vec<usize>, Vec<f64>)],
        per_node: usize,
    ) -> BTreeMap<(usize, usize), f64> {
        let mut out = BTreeMap::new();
        for (nodes, k) in systems {
            let nd = per_node * nodes.len();
            let dof = |p: usize| per_node * nodes[p / per_node] + p % per_node;
            for r in 0..nd {
                for c in 0..nd {
                    *out.entry((dof(r), dof(c))).or_insert(0.0) += k[r * nd + c];
                }
            }
        }
        out
    }

    /// The bond systems' loads summed by global dof, keyed `(dof, 0)` to compare as [`by_dof`]'s.
    fn load_by_dof(systems: &[ElementSystem]) -> BTreeMap<(usize, usize), f64> {
        let mut out = BTreeMap::new();
        for (nodes, _, fe) in systems {
            for (p, f) in fe.iter().enumerate() {
                *out.entry((3 * nodes[p / 3] + p % 3, 0)).or_insert(0.0) += f;
            }
        }
        out
    }

    fn assert_same(got: &BTreeMap<(usize, usize), f64>, want: &BTreeMap<(usize, usize), f64>) {
        assert_eq!(
            got.keys().collect::<Vec<_>>(),
            want.keys().collect::<Vec<_>>()
        );
        let scale = want.values().fold(0.0_f64, |m, v| m.max(v.abs()));
        assert!(scale > 0.0);
        for (k, v) in want {
            assert!(
                (got[k] - v).abs() <= LAYER_MATRIX_REL * scale,
                "{k:?}: {} against {v}",
                got[k]
            );
        }
    }

    fn reversed_pair_gives_the_same_layer(quadratic: bool) {
        let (mesh, pairs) =
            rumi_mesh::split_interface(&two_tets(quadratic), "a", "b").expect("split");
        let back = reversed(&pairs);
        // The reversed triangle runs against a's outward face: the `-1` branch.
        let owners = face_owners(&mesh);
        assert_eq!(
            outward_sign(&mesh, &owners, pairs.a_side[0]).expect("sign"),
            1.0
        );
        assert_eq!(
            outward_sign(&mesh, &owners, back.a_side[0]).expect("sign"),
            -1.0
        );
        let xyz = nodes_m(&mesh);
        let h = HeatTransferCoeff::new(250.0);
        let joint = |pairs| joint_matrices(&mesh, &xyz, &[Joint { pairs, h }]).expect("joint");
        assert_same(&by_dof(&joint(&back), 1), &by_dof(&joint(&pairs), 1));
        // A bond with k_n ≠ k_s and a heated layer, so the expansion load (along n) is not zero and a
        // normal of the wrong side would flip it.
        let layer = BondLayer {
            k_n: StiffnessPerArea::new(3e12),
            k_s: StiffnessPerArea::new(7e11),
            thickness: Length::new(0.2),
            alpha: Cte::new(1e-4),
        };
        let temperature: Vec<Temperature> = (0..mesh.nodes.len())
            .map(|i| Temperature::new(300.0 + 10.0 * i as f64))
            .collect();
        let bond = |pairs| {
            bond_systems(
                &mesh,
                &xyz,
                &[Bond { pairs, layer }],
                &temperature,
                Temperature::new(293.15),
            )
            .expect("bond")
        };
        let (back, want) = (bond(&back), bond(&pairs));
        let stiffness = |s: &[ElementSystem]| -> Vec<(Vec<usize>, Vec<f64>)> {
            s.iter()
                .map(|(nodes, ke, _)| (nodes.clone(), ke.clone()))
                .collect()
        };
        assert_same(&by_dof(&stiffness(&back), 3), &by_dof(&stiffness(&want), 3));
        assert_same(&load_by_dof(&back), &load_by_dof(&want));
    }

    #[test]
    fn a_reversed_pair_gives_the_same_layer_tet4() {
        reversed_pair_gives_the_same_layer(false);
    }

    #[test]
    fn a_reversed_pair_gives_the_same_layer_tet10() {
        reversed_pair_gives_the_same_layer(true);
    }

    #[test]
    fn lists_not_parallel_name_the_first_that_differs() {
        let length = |mesh: &VolumeMesh, pairs: &Interface, quadratic: bool| match points(
            mesh,
            &nodes_m(mesh),
            pairs,
            quadratic,
        ) {
            Err(Error::SourceLength { len, nodes }) => (len, nodes),
            Err(e) => panic!("want SourceLength, got {e}"),
            Ok(_) => panic!("want SourceLength, got points"),
        };
        // Tet4: two pairs on a's side, one on b's.
        let (mesh, mut pairs) =
            rumi_mesh::split_interface(&two_tets(false), "a", "b").expect("split");
        pairs.a_side.push(pairs.a_side[0]);
        assert_eq!(length(&mesh, &pairs, false), (1, 2));
        // Tet10: corners and a's mid-edge nodes for two pairs, b's mid-edge nodes for one.
        let (mesh, mut pairs) =
            rumi_mesh::split_interface(&two_tets(true), "a", "b").expect("split");
        pairs.a_side.push(pairs.a_side[0]);
        pairs.b_side.push(pairs.b_side[0]);
        pairs.a_mids.push(pairs.a_mids[0]);
        assert_eq!(length(&mesh, &pairs, true), (1, 2));
    }
}
