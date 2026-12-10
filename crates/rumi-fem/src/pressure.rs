//! A pressure on boundary triangles as consistent nodal forces: Tri3 on a Tet4 mesh, the isoparametric
//! Tri6 of the owning tet on a Tet10 mesh. SI inside: m, Pa, N.
//!
//! Tri6 node order is VTK_QUADRATIC_TRIANGLE (`CONVENTIONS.md`): corners 0..2, then the mid-edge nodes of
//! edges 0-1, 1-2, 2-0. Points are area coordinates `[L0, L1, L2]`; the reference coordinates are
//! `(ξ, η) = (L1, L2)`. Shape functions: Zienkiewicz, Taylor and Zhu, *The Finite Element Method: Its
//! Basis and Fundamentals*, 7th ed., ch. 6.

use std::collections::HashMap;

use rumi_core::{Force, Stress};
use rumi_mesh::VolumeMesh;

use crate::Error;
use crate::elastic::nodes_m;
use crate::tet4::Xyz;

/// A pressure boundary: the pressure `p` acts on `triangles`, pushing into the body (see
/// [`pressure_load`]); a negative `p` pulls outward.
#[derive(Debug, Clone, PartialEq)]
pub struct PressureFace {
    /// The face's boundary triangles, as mesh corner node indices (`VolumeMesh::boundary`'s Tri3). The
    /// order of a triangle's nodes is not used: the outward side is the one away from the tet it bounds.
    pub triangles: Vec<[usize; 3]>,
    /// The pressure, positive pushing into the body.
    pub p: Stress,
}

/// The local corners of the face opposite each corner of a positively oriented tet (VTK_TETRA), ordered
/// counter-clockwise seen from outside: on the unit tet, face `[1, 2, 3]` has the normal (1, 1, 1) and
/// face `[0, 2, 1]` the normal −z. The mesh's orientation invariant (`CONVENTIONS.md`, Meshes: signed
/// volume > 0) gives the outward side, so no sign is computed here.
pub(crate) const OUTWARD: [[usize; 3]; 4] = [[1, 2, 3], [2, 0, 3], [0, 1, 3], [0, 2, 1]];

/// The index in `VolumeMesh::tet_mids` (edges 0-1, 1-2, 2-0, 0-3, 1-3, 2-3) of the edge between the
/// local corners `a` and `b`.
fn edge_slot(a: usize, b: usize) -> usize {
    match (a.min(b), a.max(b)) {
        (0, 1) => 0,
        (1, 2) => 1,
        (0, 2) => 2,
        (0, 3) => 3,
        (1, 3) => 4,
        _ => 5,
    }
}

/// A 6-point rule of degree 4 on the reference triangle: area coordinates and weights summing to its
/// area, 1/2. G. R. Cowper, "Gaussian quadrature formulas for triangles", Int. J. Numer. Methods Eng. 7
/// (1973) 405–408; also D. A. Dunavant, "High degree efficient symmetrical Gaussian quadrature rules for
/// the triangle", Int. J. Numer. Methods Eng. 21 (1985) 1129–1148, table of degree 4. All weights are
/// positive. A Tri6's `N_a (x_ξ × x_η)` has degree 2 on a straight-sided triangle and degree 4 on a curved
/// one (N quadratic, each tangent linear), so the rule integrates both exactly.
pub(crate) const POINTS: [[f64; 3]; 6] = [
    [B1, A1, A1],
    [A1, B1, A1],
    [A1, A1, B1],
    [B2, A2, A2],
    [A2, B2, A2],
    [A2, A2, B2],
];
pub(crate) const WEIGHTS: [f64; 6] = [W1 / 2.0, W1 / 2.0, W1 / 2.0, W2 / 2.0, W2 / 2.0, W2 / 2.0];
const A1: f64 = 0.445_948_490_915_965;
const B1: f64 = 0.108_103_018_168_070;
const W1: f64 = 0.223_381_589_678_011;
const A2: f64 = 0.091_576_213_509_771;
const B2: f64 = 0.816_847_572_980_459;
const W2: f64 = 0.109_951_743_655_322;

/// The six Tri6 shape functions at area coordinates `l`.
pub(crate) fn shape6(l: [f64; 3]) -> [f64; 6] {
    [
        l[0] * (2.0 * l[0] - 1.0),
        l[1] * (2.0 * l[1] - 1.0),
        l[2] * (2.0 * l[2] - 1.0),
        4.0 * l[0] * l[1],
        4.0 * l[1] * l[2],
        4.0 * l[2] * l[0],
    ]
}

/// `∂N_a/∂(ξ, η)` at `l`, with `ξ = L1`, `η = L2` and `L0 = 1 − ξ − η`.
pub(crate) fn shape6_gradients(l: [f64; 3]) -> [[f64; 2]; 6] {
    let d0 = 4.0 * l[0] - 1.0;
    [
        [-d0, -d0],
        [4.0 * l[1] - 1.0, 0.0],
        [0.0, 4.0 * l[2] - 1.0],
        [4.0 * (l[0] - l[1]), -4.0 * l[1]],
        [4.0 * l[2], 4.0 * l[1]],
        [-4.0 * l[2], 4.0 * (l[0] - l[2])],
    ]
}

pub(crate) fn cross(a: Xyz, b: Xyz) -> Xyz {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `∫ N_a n dA` over the Tri6 with node coordinates `x` (m), for each node: the area vector's share,
/// along the normal that `(x_ξ × x_η)` gives (outward when the corners run counter-clockwise seen from
/// outside). In m².
fn tri6_area_vectors(x: &[Xyz; 6]) -> [Xyz; 6] {
    let mut out = [[0.0; 3]; 6];
    for (l, w) in POINTS.into_iter().zip(WEIGHTS) {
        let dn = shape6_gradients(l);
        let mut tangent = [[0.0; 3]; 2];
        for (xa, da) in x.iter().zip(&dn) {
            for (t, d) in tangent.iter_mut().zip(da) {
                for c in 0..3 {
                    t[c] += d * xa[c];
                }
            }
        }
        let normal = cross(tangent[0], tangent[1]);
        for (o, n) in out.iter_mut().zip(shape6(l)) {
            for c in 0..3 {
                o[c] += w * n * normal[c];
            }
        }
    }
    out
}

/// The consistent nodal forces of the pressures `faces` on `mesh`, in N, `[x, y, z]` per node indexed
/// like `mesh.nodes`: `f_a = −p ∫ N_a n dA` over each triangle, `n` the outward normal, so a positive
/// pressure pushes into the body. Pass the result as [`crate::ExtraLoads::nodal_force`].
///
/// Each triangle must be a face of exactly one tet (a boundary face); the outward side is the one away
/// from that tet's fourth corner, taken from the tet's positive orientation, whatever the order of the
/// triangle's nodes. On a Tet4 mesh the triangle is a Tri3 of area A and each corner gets `−p A n / 3`.
/// On a Tet10 mesh (`mesh.tet_mids` non-empty) it is the Tri6 of the owning tet, its three mid-edge nodes
/// from `tet_mids`, integrated on the isoparametric (possibly curved) surface by a 6-point rule of degree
/// 4 (Cowper 1973), exact for a straight-sided and for a curved Tri6: a straight-sided one gets nothing
/// at its corners and `−p A n / 3` at each mid-edge node. The forces of a closed surface under one
/// pressure sum to zero, and so do their moments.
///
/// A triangle that no tet has as a face, or that two tets share (an interior face has no outward side),
/// returns [`Error::NotBoundaryFace`] naming it. A non-empty `tet_mids` that is not one entry per tet
/// returns [`Error::SourceLength`]; a tet or mid-edge node that is not a mesh node,
/// [`Error::NodeOutOfRange`]. A triangle listed in two faces, or twice in one, loads twice. A pressure
/// face is built on tets: a mesh with hexes or wedges is [`Error::NotImplemented`], before any other check.
pub fn pressure_load(mesh: &VolumeMesh, faces: &[PressureFace]) -> Result<Vec<[Force; 3]>, Error> {
    crate::tets_only(mesh, "a pressure face on a mesh with hexes or wedges")?;
    let n = mesh.nodes.len();
    let quadratic = !mesh.tet_mids.is_empty();
    if quadratic && mesh.tet_mids.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: mesh.tet_mids.len(),
            nodes: mesh.tets.len(),
        });
    }
    if let Some(&node) = mesh
        .tets
        .iter()
        .flatten()
        .chain(mesh.tet_mids.iter().flatten())
        .find(|&&i| i >= n)
    {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    let mut force = vec![[0.0; 3]; n];
    if faces.iter().all(|f| f.triangles.is_empty()) {
        return Ok(force.into_iter().map(|f| f.map(Force::new)).collect());
    }
    // Sorted corner triple → how many tets have it as a face, and one of them with the corner opposite.
    let mut owner: HashMap<[usize; 3], (usize, usize, usize)> = HashMap::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        for (opposite, local) in OUTWARD.iter().enumerate() {
            let mut key = local.map(|a| t[a]);
            key.sort_unstable();
            let entry = owner.entry(key).or_insert((0, e, opposite));
            entry.0 += 1;
        }
    }
    let xyz = nodes_m(mesh);
    for face in faces {
        let p = face.p.value();
        for &triangle in &face.triangles {
            let mut key = triangle;
            key.sort_unstable();
            let (e, opposite) = match owner.get(&key) {
                Some(&(1, e, opposite)) => (e, opposite),
                other => {
                    return Err(Error::NotBoundaryFace {
                        triangle,
                        tets: other.map_or(0, |o| o.0),
                    });
                }
            };
            let local = OUTWARD[opposite];
            let corners = local.map(|a| mesh.tets[e][a]);
            if quadratic {
                let mids = [[0, 1], [1, 2], [2, 0]]
                    .map(|[a, b]| mesh.tet_mids[e][edge_slot(local[a], local[b])]);
                let nodes = [
                    corners[0], corners[1], corners[2], mids[0], mids[1], mids[2],
                ];
                let shares = tri6_area_vectors(&nodes.map(|i| xyz[i]));
                for (node, share) in nodes.into_iter().zip(shares) {
                    for c in 0..3 {
                        force[node][c] -= p * share[c];
                    }
                }
            } else {
                let [a, b, c] = corners.map(|i| xyz[i]);
                let edge = |q: Xyz| [q[0] - a[0], q[1] - a[1], q[2] - a[2]];
                // (b − a) × (c − a) is twice the area times the outward normal.
                let area_vector = cross(edge(b), edge(c));
                for node in corners {
                    for c in 0..3 {
                        force[node][c] -= p * area_vector[c] / 6.0;
                    }
                }
            }
        }
    }
    Ok(force.into_iter().map(|f| f.map(Force::new)).collect())
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form statics of a uniform pressure: a closed surface carries no net force and no
    //! net moment (∮ n dA = 0, ∮ x × n dA = 0); a flat face carries −p A n; the consistent Tri6 load of a
    //! uniform pressure is nothing at the corners and a third at each mid-edge node (∫ N_a dA over a
    //! straight Tri6; Zienkiewicz, Taylor and Zhu, 7th ed., ch. 6); a bar under an end pressure is in
    //! uniaxial compression σ = −p with u = (ν p x, ν p y, −p z)/E (Timoshenko and Goodier, *Theory of
    //! Elasticity*, simple compression); a column's supports carry its weight, Σ b_i V_i.

    use std::collections::BTreeMap;

    use rumi_core::{BodyForce, Cte, Length, Ratio, Temperature};
    use rumi_mesh::Axis;

    use super::*;
    use crate::elastic::tests::kuhn_box;
    use crate::tolerances::{DISPLACEMENT_REL, FORCE_REL, QUADRATURE_REL, STRESS_REL};
    use crate::{
        ElasticMaterial, ElasticOptions, ExtraLoads, Loads, element_stress, promote_tet10,
        reactions_with, solve_elastic_bonded,
    };

    /// The tet faces that belong to one tet only: the mesh's boundary triangles, corners ascending.
    fn boundary_triangles(mesh: &VolumeMesh) -> Vec<[usize; 3]> {
        let mut count: BTreeMap<[usize; 3], usize> = BTreeMap::new();
        for t in &mesh.tets {
            for local in OUTWARD {
                let mut f = local.map(|a| t[a]);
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

    fn mm(mesh: &VolumeMesh, n: usize) -> [f64; 3] {
        let p = mesh.nodes[n];
        [p.x.value(), p.y.value(), p.z.value()]
    }

    /// The boundary triangles of `mesh` whose three corners have coordinate `axis` equal to `at` (mm;
    /// the meshes here have coordinates exact in binary).
    fn face_at(mesh: &VolumeMesh, axis: usize, at: f64) -> Vec<[usize; 3]> {
        boundary_triangles(mesh)
            .into_iter()
            .filter(|t| t.iter().all(|&n| mm(mesh, n)[axis] == at))
            .collect()
    }

    /// The sum of `force` and of its moment about the origin, in N and N·m.
    fn resultant(mesh: &VolumeMesh, force: &[[Force; 3]]) -> ([f64; 3], [f64; 3]) {
        let (mut total, mut moment) = ([0.0; 3], [0.0; 3]);
        for (n, f) in force.iter().enumerate() {
            let f = f.map(|c| c.value());
            let x = mm(mesh, n).map(|c| Length::new(c).m());
            let m = cross(x, f);
            for c in 0..3 {
                total[c] += f[c];
                moment[c] += m[c];
            }
        }
        (total, moment)
    }

    fn factorial(n: usize) -> f64 {
        (1..=n).map(|k| k as f64).product()
    }

    #[test]
    fn rule_integrates_monomials_to_degree_4() {
        // oracle: closed-form ∫ ξᵃ ηᵇ over the unit triangle is a! b! / (a + b + 2)!.
        for a in 0..=4 {
            for b in 0..=4 - a {
                let got: f64 = POINTS
                    .iter()
                    .zip(WEIGHTS)
                    .map(|(l, w)| w * l[1].powi(a as i32) * l[2].powi(b as i32))
                    .sum();
                let want = factorial(a) * factorial(b) / factorial(a + b + 2);
                assert!(
                    (got - want).abs() <= QUADRATURE_REL * want,
                    "ξ^{a} η^{b}: {got}, want {want}"
                );
            }
        }
    }

    #[test]
    fn tri6_shape_functions_are_nodal_and_sum_to_one() {
        // oracle: property N_a(node b) = δ_ab, Σ N_a = 1 and Σ ∂N_a = 0 anywhere on the triangle.
        let nodes = [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.5, 0.5, 0.0],
            [0.0, 0.5, 0.5],
            [0.5, 0.0, 0.5],
        ];
        for (b, l) in nodes.into_iter().enumerate() {
            for (a, n) in shape6(l).into_iter().enumerate() {
                let want = if a == b { 1.0 } else { 0.0 };
                assert!(
                    (n - want).abs() <= QUADRATURE_REL,
                    "N_{a} at node {b} = {n}"
                );
            }
        }
        for l in [[0.2, 0.3, 0.5], [0.7, 0.1, 0.2], [1.0 / 3.0; 3]] {
            let sum: f64 = shape6(l).iter().sum();
            assert!((sum - 1.0).abs() <= QUADRATURE_REL, "ΣN = {sum} at {l:?}");
            for c in 0..2 {
                let s: f64 = shape6_gradients(l).iter().map(|g| g[c]).sum();
                assert!(s.abs() <= QUADRATURE_REL, "Σ∂N/∂{c} = {s} at {l:?}");
            }
        }
    }

    #[test]
    fn flat_face_carries_minus_p_a_n() {
        // The unit tet's face z = 0 (outward normal −z, area 1/2 mm²), its nodes listed the inward way
        // round: the force is +z, into the body, p A / 3 at each corner.
        let mesh = crate::one_tet();
        let p = 2.0e5;
        let face = PressureFace {
            triangles: vec![[0, 1, 2]],
            p: Stress::new(p),
        };
        let force = pressure_load(&mesh, &[face]).expect("load");
        let area = Length::new(1.0).m().powi(2) / 2.0;
        for (n, f) in force.iter().enumerate() {
            let want = if n < 3 { p * area / 3.0 } else { 0.0 };
            for (c, want) in [0.0, 0.0, want].into_iter().enumerate() {
                assert!(
                    (f[c].value() - want).abs() <= FORCE_REL * p * area,
                    "node {n} component {c}: {} N, want {want} N",
                    f[c].value()
                );
            }
        }
    }

    #[test]
    fn straight_tri6_loads_its_mid_edge_nodes_only() {
        // The same face on the Tet10 of the unit tet: nothing at the corners, p A / 3 at each of the
        // face's three mid-edge nodes (4, 5, 6: edges 0-1, 1-2, 2-0), nothing elsewhere.
        let mesh = promote_tet10(crate::one_tet());
        let p = 2.0e5;
        let face = PressureFace {
            triangles: vec![[0, 1, 2]],
            p: Stress::new(p),
        };
        let force = pressure_load(&mesh, &[face]).expect("load");
        let area = Length::new(1.0).m().powi(2) / 2.0;
        for (n, f) in force.iter().enumerate() {
            let want = if (4..=6).contains(&n) {
                p * area / 3.0
            } else {
                0.0
            };
            for (c, want) in [0.0, 0.0, want].into_iter().enumerate() {
                assert!(
                    (f[c].value() - want).abs() <= FORCE_REL * p * area,
                    "node {n} component {c}: {} N, want {want} N",
                    f[c].value()
                );
            }
        }
    }

    #[test]
    fn curved_tri6_loads_each_node_as_the_paraboloid_does() {
        // The face z = 0 of the unit Tet10, bent onto the paraboloid z = c (x² + y²): a Tri6 holds that
        // surface exactly (its sides stay straight in x, y and its mid-edge nodes sit at their mid-points),
        // so the consistent load has a closed form. The outward normal times the area is
        // (2 c x, 2 c y, −1) dx dy, so node a carries p ∫ N_a (−2 c x, −2 c y, 1) dx dy over the flat
        // triangle of area A. With x = Σ L_j x_j and ∫ L1^i L2^j L3^k dA = 2 A i! j! k! / (i + j + k + 2)!:
        // ∫ N_a L_j dA is A/30 (j = a) and −A/60 (j ≠ a) for the corner N_a = L_a (2 L_a − 1), 2A/15 (j an
        // end of the edge) and A/15 (the third corner) for the mid-edge N = 4 L_i L_k; ∫ N_a dA is 0 and
        // A/3. Corners (0,0), (1,0), (0,1); mid-edge nodes 4 (0-1), 5 (1-2), 6 (2-0). The mid-edge
        // weights differ from node to node here, which a resultant alone does not see.
        let c = 0.2; // 1/mm
        let mut mesh = promote_tet10(crate::one_tet());
        for n in [1, 2, 4, 5, 6] {
            let (x, y) = (mesh.nodes[n].x.value(), mesh.nodes[n].y.value());
            mesh.nodes[n].z = Length::new(c * (x * x + y * y));
        }
        let p = 2.0e5;
        let face = PressureFace {
            triangles: vec![[0, 1, 2]],
            p: Stress::new(p),
        };
        let force = pressure_load(&mesh, &[face]).expect("load");
        let area = Length::new(1.0).m().powi(2) / 2.0;
        // (∫ N_a x dA, ∫ N_a y dA, ∫ N_a dA) / A, x and y in mm.
        let integrals: [(usize, [f64; 3]); 6] = [
            (0, [-1.0 / 60.0, -1.0 / 60.0, 0.0]),
            (1, [1.0 / 30.0, -1.0 / 60.0, 0.0]),
            (2, [-1.0 / 60.0, 1.0 / 30.0, 0.0]),
            (4, [2.0 / 15.0, 1.0 / 15.0, 1.0 / 3.0]),
            (5, [2.0 / 15.0, 2.0 / 15.0, 1.0 / 3.0]),
            (6, [1.0 / 15.0, 2.0 / 15.0, 1.0 / 3.0]),
        ];
        for (n, f) in force.iter().enumerate() {
            let [ix, iy, i1] = integrals
                .iter()
                .find(|(node, _)| *node == n)
                .map_or([0.0; 3], |(_, i)| *i);
            let want = [-2.0 * c * ix, -2.0 * c * iy, i1].map(|w| p * area * w);
            for (k, want) in want.into_iter().enumerate() {
                assert!(
                    (f[k].value() - want).abs() <= FORCE_REL * p * area,
                    "node {n} component {k}: {} N, want {want} N",
                    f[k].value()
                );
            }
        }
    }

    #[test]
    fn closed_box_carries_no_net_force_or_moment() {
        // A 3 × 2 × 1 box of 2 mm cells, every boundary triangle under one pressure, as Tet4, as
        // straight Tet10, and as Tet10 with a boundary mid-edge node and an interior one moved off their
        // chords (curved faces: the surface stays closed, since two Tri6 share an edge's three nodes).
        let p = 3.0e5;
        let tet4 = kuhn_box([3, 2, 1], 2.0);
        let tet10 = promote_tet10(tet4.clone());
        let mut curved = tet10.clone();
        let corners = tet4.nodes.len();
        for n in [corners, corners + 7, corners + 20] {
            curved.nodes[n].x = Length::new(curved.nodes[n].x.value() + 0.3);
            curved.nodes[n].z = Length::new(curved.nodes[n].z.value() - 0.2);
        }
        // The scale of one face's force and of its moment: p times the largest face, times the box.
        let (area, arm) = (
            Length::new(6.0).m() * Length::new(4.0).m(),
            Length::new(6.0).m(),
        );
        for (what, mesh) in [
            ("Tet4", &tet4),
            ("Tet10", &tet10),
            ("curved Tet10", &curved),
        ] {
            let face = PressureFace {
                triangles: boundary_triangles(&tet4),
                p: Stress::new(p),
            };
            let force = pressure_load(mesh, &[face]).expect("load");
            let (total, moment) = resultant(mesh, &force);
            for c in 0..3 {
                assert!(
                    total[c].abs() <= FORCE_REL * p * area,
                    "{what}: net force[{c}] = {} N",
                    total[c]
                );
                assert!(
                    moment[c].abs() <= FORCE_REL * p * area * arm,
                    "{what}: net moment[{c}] = {} N·m",
                    moment[c]
                );
            }
            // Not trivially zero: the face x = 0 alone carries +p A along x.
            let face = PressureFace {
                triangles: face_at(&tet4, 0, 0.0),
                p: Stress::new(p),
            };
            let side = Length::new(4.0).m() * Length::new(2.0).m();
            if what != "curved Tet10" {
                let (total, _) = resultant(mesh, &pressure_load(mesh, &[face]).expect("load"));
                assert!(
                    (total[0] - p * side).abs() <= FORCE_REL * p * side,
                    "{what}: the x = 0 face carries {} N, want {} N",
                    total[0],
                    p * side
                );
            }
        }
    }

    #[test]
    fn a_triangle_that_bounds_no_tet_or_two_is_an_error_naming_it() {
        let mesh = kuhn_box([1, 1, 1], 1.0);
        // Nodes 0, 1 and 6 are corners of the cube that no Kuhn tet joins as a face.
        let face = |triangle| PressureFace {
            triangles: vec![triangle],
            p: Stress::new(1.0),
        };
        let all: std::collections::BTreeSet<[usize; 3]> = mesh
            .tets
            .iter()
            .flat_map(|t| {
                OUTWARD.map(|local| {
                    let mut f = local.map(|a| t[a]);
                    f.sort_unstable();
                    f
                })
            })
            .collect();
        assert!(!all.contains(&[0, 1, 6]));
        assert_eq!(
            pressure_load(&mesh, &[face([6, 0, 1])]),
            Err(Error::NotBoundaryFace {
                triangle: [6, 0, 1],
                tets: 0
            })
        );
        // An interior face: every Kuhn tet has the diagonal 0-7, and two tets share each face on it.
        let boundary = boundary_triangles(&mesh);
        let interior = all
            .iter()
            .find(|f| !boundary.contains(f))
            .expect("an interior face");
        let e = pressure_load(&mesh, &[face(*interior)]).expect_err("an interior face");
        assert_eq!(
            e,
            Error::NotBoundaryFace {
                triangle: *interior,
                tets: 2
            }
        );
        assert!(e.to_string().contains(&format!("{interior:?}")), "{e}");
    }

    const E_PA: f64 = 70e9;
    const NU: f64 = 0.33;

    fn material(mesh: &VolumeMesh, nu: f64) -> Vec<ElasticMaterial> {
        let m = ElasticMaterial {
            e: Stress::new(E_PA),
            nu: Ratio::new(nu),
            alpha: Cte::new(23e-6),
        };
        vec![m; mesh.tets.len()]
    }

    /// Rollers on the three coordinate planes through the origin.
    fn rollers(mesh: &VolumeMesh) -> Vec<(usize, Axis, Length)> {
        let mut fixed = Vec::new();
        for n in 0..mesh.nodes.len() {
            for (c, axis) in [Axis::X, Axis::Y, Axis::Z].into_iter().enumerate() {
                if mm(mesh, n)[c] == 0.0 {
                    fixed.push((n, axis, Length::new(0.0)));
                }
            }
        }
        fixed
    }

    #[test]
    fn end_pressure_compresses_a_bar_uniaxially() {
        // A 10 × 10 × 20 mm bar on rollers at x = 0, y = 0 and z = 0, the pressure p on its top: a linear
        // field, which Tet4 and Tet10 both hold to round-off. The base carries p A along +z.
        let (side, height, p) = (10.0, 20.0, 5.0e6);
        let tet4 = kuhn_box([2, 2, 4], 5.0);
        let tet10 = promote_tet10(tet4.clone());
        for (what, mesh) in [("Tet4", &tet4), ("Tet10", &tet10)] {
            let n = mesh.nodes.len();
            let t_ref = Temperature::new(293.15);
            let loads = Loads {
                temperature: &vec![t_ref; n],
                t_ref,
                body_force: &vec![[BodyForce::default(); 3]; n],
            };
            let top = PressureFace {
                triangles: face_at(&tet4, 2, height),
                p: Stress::new(p),
            };
            let nodal_force = pressure_load(mesh, &[top]).expect("load");
            let extra = ExtraLoads {
                nodal_force: &nodal_force,
                tet_body_force: &[],
            };
            let material = material(mesh, NU);
            let fixed = rollers(mesh);
            let u = solve_elastic_bonded(
                mesh,
                &material,
                &loads,
                &extra,
                &[],
                &fixed,
                &ElasticOptions::default(),
            )
            .expect("solve");
            let scale = p * height / E_PA;
            for (i, un) in u.iter().enumerate() {
                let x = mm(mesh, i);
                let want = [NU * p * x[0] / E_PA, NU * p * x[1] / E_PA, -p * x[2] / E_PA];
                for c in 0..3 {
                    assert!(
                        (un[c].value() - want[c]).abs() <= DISPLACEMENT_REL * scale,
                        "{what} node {i} u[{c}] = {} mm, want {} mm",
                        un[c].value(),
                        want[c]
                    );
                }
            }
            for (t, sigma) in element_stress(mesh, &material, &loads, &u)
                .expect("stress")
                .iter()
                .enumerate()
            {
                let want = [0.0, 0.0, -p, 0.0, 0.0, 0.0];
                for k in 0..6 {
                    assert!(
                        (sigma[k].value() - want[k]).abs() <= STRESS_REL * p,
                        "{what} tet {t} σ[{k}] = {} Pa",
                        sigma[k].value()
                    );
                }
            }
            let r = reactions_with(mesh, &material, &loads, &extra, &u).expect("reactions");
            let push = p * Length::new(side).m().powi(2);
            let base: f64 = (0..n)
                .filter(|&i| mm(mesh, i)[2] == 0.0)
                .map(|i| r[i][2].value())
                .sum();
            assert!(
                (base - push).abs() <= FORCE_REL * push,
                "{what}: the base carries {base} N, want {push} N"
            );
            // The supports balance the pressure: every component of the total is zero but z.
            let (total, _) = resultant(mesh, &r);
            for (c, want) in [0.0, 0.0, push].into_iter().enumerate() {
                assert!(
                    (total[c] - want).abs() <= FORCE_REL * push,
                    "{what}: total reaction[{c}] = {} N",
                    total[c]
                );
            }
        }
    }

    #[test]
    fn tet_body_force_weighs_each_tet_by_its_own_value() {
        // A 1 × 1 × 4 mm column fixed at every node of its base, the lower two cells at b1 and the upper
        // two at b2 along z, on top of a nodal body force b0 everywhere: the supports carry
        // −(b0 V + b1 V1 + b2 V2), on Tet4 and on Tet10.
        let (b0, b1, b2) = (-1.0e4, -2.0e4, -7.0e4);
        let tet4 = kuhn_box([1, 1, 4], 1.0);
        let tet10 = promote_tet10(tet4.clone());
        let cell = Length::new(1.0).m().powi(3);
        let weight = -(b0 * 4.0 * cell + b1 * 2.0 * cell + b2 * 2.0 * cell);
        for (what, mesh) in [("Tet4", &tet4), ("Tet10", &tet10)] {
            let n = mesh.nodes.len();
            let t_ref = Temperature::new(293.15);
            let loads = Loads {
                temperature: &vec![t_ref; n],
                t_ref,
                body_force: &vec![
                    [BodyForce::new(0.0), BodyForce::new(0.0), BodyForce::new(b0)];
                    n
                ],
            };
            // A tet is in the lower half when all four corners have z <= 2 mm.
            let tet_body_force: Vec<[BodyForce; 3]> = mesh
                .tets
                .iter()
                .map(|t| {
                    let lower = t.iter().all(|&i| mm(mesh, i)[2] <= 2.0);
                    let b = if lower { b1 } else { b2 };
                    [BodyForce::new(0.0), BodyForce::new(0.0), BodyForce::new(b)]
                })
                .collect();
            let extra = ExtraLoads {
                nodal_force: &[],
                tet_body_force: &tet_body_force,
            };
            let material = material(mesh, 0.0);
            let fixed: Vec<_> = (0..n)
                .filter(|&i| mm(mesh, i)[2] == 0.0)
                .flat_map(|i| [Axis::X, Axis::Y, Axis::Z].map(|a| (i, a, Length::new(0.0))))
                .collect();
            let u = solve_elastic_bonded(
                mesh,
                &material,
                &loads,
                &extra,
                &[],
                &fixed,
                &ElasticOptions::default(),
            )
            .expect("solve");
            let r = reactions_with(mesh, &material, &loads, &extra, &u).expect("reactions");
            let (total, _) = resultant(mesh, &r);
            for (c, want) in [0.0, 0.0, weight].into_iter().enumerate() {
                assert!(
                    (total[c] - want).abs() <= FORCE_REL * weight,
                    "{what}: total reaction[{c}] = {} N, want {want} N",
                    total[c]
                );
            }
        }
    }

    #[test]
    fn uniform_tet_body_force_is_the_gravity_column() {
        // The column of `tet10_gravity_column_is_exact` (ν = 0, rollers, free top) with its weight given
        // per tet instead of per node: u_z = −ρ|g| (L z − z²/2) / E, which Tet10 holds to round-off.
        let (lz, rho_g): (f64, f64) = (4.0, 2700.0 * 9.81);
        let mesh = promote_tet10(kuhn_box([1, 1, 4], 1.0));
        let n = mesh.nodes.len();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![t_ref; n],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; n],
        };
        let weight = [
            BodyForce::new(0.0),
            BodyForce::new(0.0),
            BodyForce::new(-rho_g),
        ];
        let extra = ExtraLoads {
            nodal_force: &[],
            tet_body_force: &vec![weight; mesh.tets.len()],
        };
        let material = material(&mesh, 0.0);
        let u = solve_elastic_bonded(
            &mesh,
            &material,
            &loads,
            &extra,
            &[],
            &rollers(&mesh),
            &ElasticOptions::default(),
        )
        .expect("solve");
        let m = 1e-3;
        let scale = rho_g * (lz * m).powi(2) / (2.0 * E_PA) / m;
        for (i, un) in u.iter().enumerate() {
            let z = mm(&mesh, i)[2] * m;
            let want = [0.0, 0.0, -rho_g * (lz * m * z - z * z / 2.0) / E_PA / m];
            for c in 0..3 {
                assert!(
                    (un[c].value() - want[c]).abs() <= DISPLACEMENT_REL * scale,
                    "node {i} u[{c}] = {} mm, want {} mm",
                    un[c].value(),
                    want[c]
                );
            }
        }
    }

    #[test]
    fn extra_loads_of_the_wrong_length_are_errors() {
        let mesh = kuhn_box([1, 1, 1], 1.0);
        let n = mesh.nodes.len();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![t_ref; n],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; n],
        };
        let material = material(&mesh, NU);
        let short_force = ExtraLoads {
            nodal_force: &vec![[Force::default(); 3]; n - 1],
            tet_body_force: &[],
        };
        let short_body = ExtraLoads {
            nodal_force: &[],
            tet_body_force: &[[BodyForce::default(); 3]; 2],
        };
        let u = vec![[Length::new(0.0); 3]; n];
        for (extra, want) in [
            (
                short_force,
                Error::SourceLength {
                    len: n - 1,
                    nodes: n,
                },
            ),
            (short_body, Error::SourceLength { len: 2, nodes: 6 }),
        ] {
            assert_eq!(
                solve_elastic_bonded(
                    &mesh,
                    &material,
                    &loads,
                    &extra,
                    &[],
                    &rollers(&mesh),
                    &ElasticOptions::default()
                ),
                Err(want.clone())
            );
            assert_eq!(
                reactions_with(&mesh, &material, &loads, &extra, &u),
                Err(want)
            );
        }
    }
}
