//! Folded Tet10 elements (ADR-0099): a mid-edge node on a curved boundary can lie so far off its edge's midpoint that
//! the element turns partly inside out. Its corners are still wound right, so `Check::Orientation` passes; its
//! Jacobian determinant is not positive somewhere, and a solver that reads it there refuses the mesh.
//!
//! Not a [`crate::Check`]: whether a fold matters depends on what the mesh is solved for ([`SolveFor`]).

use std::fmt;

use rumi_core::Point3;
use rumi_mesh::VolumeMesh;

use crate::quality::{V3, dot};

/// The corner pair of each mid-edge node, in VTK_QUADRATIC_TETRA order (`CONVENTIONS.md`, Meshes).
const EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];

/// What a Tet10 mesh is solved for. A solver refuses an element whose Jacobian determinant is not positive at a point
/// it reads, and each solve reads its own points (`rumi-fem`'s `tet10` rules; `the_fold_check_reads_every_point_a_solve_reads`
/// there holds the two together).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SolveFor {
    /// A displacement, and the stress at each element's centroid: the points of the stiffness and of the loads.
    Displacement,
    /// Natural frequencies: a displacement's points and the mass matrix's.
    Frequency,
    /// The stress at the nodes: a displacement's points and the element's ten nodes.
    NodalStress,
}

/// The barycentric points of the stiffness (Keast 1986, rule 2, degree 2) and of the loads (rule 3, degree 3, whose
/// first point is the centroid).
const DISPLACEMENT: [[f64; 4]; 9] = [
    [A2, A2, A2, B2],
    [A2, A2, B2, A2],
    [A2, B2, A2, A2],
    [B2, A2, A2, A2],
    [0.25, 0.25, 0.25, 0.25],
    [1.0 / 6.0, 1.0 / 6.0, 1.0 / 6.0, 0.5],
    [1.0 / 6.0, 1.0 / 6.0, 0.5, 1.0 / 6.0],
    [1.0 / 6.0, 0.5, 1.0 / 6.0, 1.0 / 6.0],
    [0.5, 1.0 / 6.0, 1.0 / 6.0, 1.0 / 6.0],
];
const A2: f64 = 0.138_196_601_125_010_5;
const B2: f64 = 0.585_410_196_624_968_5;

/// The mass matrix's 14 points, of degree 5 (Walkington, "Quadrature on simplices of arbitrary dimension", 2000).
const MASS: [[f64; 4]; 14] = [
    [A5, A5, A5, C5],
    [A5, A5, C5, A5],
    [A5, C5, A5, A5],
    [C5, A5, A5, A5],
    [D5, D5, D5, E5],
    [D5, D5, E5, D5],
    [D5, E5, D5, D5],
    [E5, D5, D5, D5],
    [B5, B5, F5, F5],
    [B5, F5, B5, F5],
    [B5, F5, F5, B5],
    [F5, B5, B5, F5],
    [F5, B5, F5, B5],
    [F5, F5, B5, B5],
];
const A5: f64 = 0.310_885_919_263_300_6;
const C5: f64 = 1.0 - 3.0 * A5;
const D5: f64 = 0.092_735_250_310_891_23;
const E5: f64 = 1.0 - 3.0 * D5;
const B5: f64 = 0.045_503_704_125_649_65;
const F5: f64 = 0.5 - B5;

/// The ten nodes, in node order.
const NODES: [[f64; 4]; 10] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
    [0.5, 0.5, 0.0, 0.0],
    [0.0, 0.5, 0.5, 0.0],
    [0.5, 0.0, 0.5, 0.0],
    [0.5, 0.0, 0.0, 0.5],
    [0.0, 0.5, 0.0, 0.5],
    [0.0, 0.0, 0.5, 0.5],
];

/// The folded elements of a mesh, from [`folded`]: at least one. Displays how many there are and where the first is.
#[derive(Debug, Clone, PartialEq)]
pub struct Folded {
    tets: Vec<usize>,
    of: usize,
    at: Point3,
    faces: Vec<String>,
}

impl Folded {
    /// The folded tets, by index in `tets`, ascending.
    pub fn tets(&self) -> &[usize] {
        &self.tets
    }

    /// The node of the first folded tet's most curved edge: the mid-edge node farthest from its edge's midpoint.
    pub fn at(&self) -> Point3 {
        self.at
    }

    /// The boundary faces that node is on, by tag. Empty at a curved interface between two regions, which has no tag.
    pub fn faces(&self) -> &[String] {
        &self.faces
    }

    /// These folded elements and `other`'s, found on the same mesh for another solve, each once.
    pub fn union(self, other: Folded) -> Folded {
        let (mut first, second) = if self.tets[0] <= other.tets[0] {
            (self, other)
        } else {
            (other, self)
        };
        first.tets.extend(second.tets);
        first.tets.sort_unstable();
        first.tets.dedup();
        first
    }
}

impl fmt::Display for Folded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (n, first) = (self.tets.len(), self.tets[0]);
        write!(
            f,
            "{n} of {} quadratic tets {} folded (a curved edge turns part of the element inside out)",
            self.of,
            if n == 1 { "is" } else { "are" }
        )?;
        f.write_str(if n == 1 { ": " } else { "; the first is " })?;
        let (x, y, z) = (self.at.x.value(), self.at.y.value(), self.at.z.value());
        write!(f, "tet {first}, at ({x:.3}, {y:.3}, {z:.3}) mm")?;
        let names: Vec<String> = self.faces.iter().map(|t| format!("{t:?}")).collect();
        match names.len() {
            0 => Ok(()),
            1 => write!(f, " on face {}", names[0]),
            _ => write!(f, " on faces {}", names.join(" and ")),
        }
    }
}

/// The Tet10 elements of `mesh` whose Jacobian determinant is not positive at a point `solve_for` reads; `None` when
/// there is none, and on a Tet4 mesh. A tet with a node index out of range, or with no row in `tet_mids`, is left to
/// the index check.
///
/// The determinant is evaluated in `f64`, step for step as the solver evaluates it: the question is what the solver
/// will refuse, not which side of a plane a point is on (ADR-0007). So the two agree also where only rounding gives it
/// a sign, as in a thin tet on a hole's wall whose two opposite edges have their middle at one point.
pub fn folded(mesh: &VolumeMesh, solve_for: SolveFor) -> Option<Folded> {
    let more: &[[f64; 4]] = match solve_for {
        SolveFor::Displacement => &[],
        SolveFor::Frequency => &MASS,
        SolveFor::NodalStress => &NODES,
    };
    let is_folded = |e: usize| {
        element(mesh, e).is_some_and(|x| {
            DISPLACEMENT.iter().chain(more).any(|&l| {
                let det = det_jacobian(&x, l);
                det.is_nan() || det <= 0.0
            })
        })
    };
    let tets: Vec<usize> = (0..mesh.tet_mids.len().min(mesh.tets.len()))
        .filter(|&e| is_folded(e))
        .collect();
    let &first = tets.first()?;
    let node = mesh.tet_mids[first][most_curved(&element(mesh, first)?)];
    let faces = mesh
        .boundary_mids
        .iter()
        .filter(|(_, rows)| rows.iter().flatten().any(|&m| m == node))
        .map(|(tag, _)| tag.clone())
        .collect();
    Some(Folded {
        tets,
        of: mesh.tets.len(),
        at: mesh.nodes[node],
        faces,
    })
}

/// The ten nodes of tet `e` in node order, in m; `None` when one is out of range.
fn element(mesh: &VolumeMesh, e: usize) -> Option<[V3; 10]> {
    let mut x = [[0.0; 3]; 10];
    for (xi, &n) in x
        .iter_mut()
        .zip(mesh.tets[e].iter().chain(&mesh.tet_mids[e]))
    {
        let p = mesh.nodes.get(n)?;
        *xi = [p.x.m(), p.y.m(), p.z.m()];
    }
    Some(x)
}

/// Which of the six mid-edge nodes lies farthest from its edge's midpoint.
fn most_curved(x: &[V3; 10]) -> usize {
    let off = |k: usize| {
        let [a, b] = EDGES[k];
        let d = [0, 1, 2].map(|c| x[4 + k][c] - (x[a][c] + x[b][c]) / 2.0);
        dot(d, d)
    };
    (0..6).fold(0, |best, k| if off(k) > off(best) { k } else { best })
}

/// `det J`, in m³, of the Tet10 with nodes `x` at the barycentric point `l`: `J = Σ x_i ⊗ ∂N_i/∂(L1, L2, L3)` with
/// `N_i = L_i (2 L_i − 1)` at a corner and `4 L_a L_b` at a mid-edge node (Zienkiewicz, Taylor and Zhu, *The Finite
/// Element Method: Its Basis and Fundamentals*, 7th ed., ch. 6).
///
/// The same operations in the same order as `rumi-fem`'s `tet10::jacobian_gradients`, so that both round alike. A test
/// there, `the_fold_check_and_a_solve_agree_where_det_j_is_zero_but_for_rounding`, fails when one of them changes.
fn det_jacobian(x: &[V3; 10], l: [f64; 4]) -> f64 {
    let mut j = [[0.0; 3]; 3];
    for (i, xi) in x.iter().enumerate() {
        // ∂N_i/∂L_k for the four barycentric coordinates, then the chain rule with L0 = 1 − L1 − L2 − L3.
        let mut d = [0.0; 4];
        if i < 4 {
            d[i] = 4.0 * l[i] - 1.0;
        } else {
            let [a, b] = EDGES[i - 4];
            d[a] = 4.0 * l[b];
            d[b] = 4.0 * l[a];
        }
        let d = [d[1] - d[0], d[2] - d[0], d[3] - d[0]];
        for (row, xc) in j.iter_mut().zip(xi) {
            for (jce, de) in row.iter_mut().zip(d) {
                *jce += xc * de;
            }
        }
    }
    let minor = |a: usize, b: usize| j[1][a] * j[2][b] - j[1][b] * j[2][a];
    j[0][0] * minor(1, 2) + j[0][1] * minor(2, 0) + j[0][2] * minor(0, 1)
}
