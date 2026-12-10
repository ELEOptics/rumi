//! Test helper of roadmap row `materials-2`: a box of Kuhn tetrahedra with its six faces tagged, its
//! Tet10 promotion, and the small matrix algebra the material tests state their closed forms with.
//! Each test target uses a subset.
//!
//! oracle: closed-form Kuhn's subdivision of a cube into six tetrahedra along one diagonal (each made
//! positive and checked with `orient3d` as it is built) and Rodrigues' rotation formula; the helper
//! asserts nothing else, the tests that use it carry their own oracles.
#![allow(dead_code)]

use std::collections::BTreeMap;

use rumi_core::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

/// A 3 × 3 matrix, row-major.
pub type M3 = [[f64; 3]; 3];

/// `cells[0] × cells[1] × cells[2]` cells of side `h` mm from the origin, each split into the six Kuhn
/// tets along its (0,0,0)-(1,1,1) diagonal (conforming), positively oriented. Node `(i, j, k)` is
/// `(k (cells[1] + 1) + j) (cells[0] + 1) + i`. The boundary triangles are tagged `x0`, `x1`, `y0`, `y1`,
/// `z0`, `z1` by the box face they lie in; one region, `block`.
pub fn kuhn_box(cells: [usize; 3], h: f64) -> VolumeMesh {
    let [nx, ny, nz] = cells;
    let node = |i: usize, j: usize, k: usize| (k * (ny + 1) + j) * (nx + 1) + i;
    let mut nodes = Vec::new();
    let mut ijk = Vec::new();
    for k in 0..=nz {
        for j in 0..=ny {
            for i in 0..=nx {
                nodes.push(Point3 {
                    x: Length::new(i as f64 * h),
                    y: Length::new(j as f64 * h),
                    z: Length::new(k as f64 * h),
                });
                ijk.push([i, j, k]);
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
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                for perm in perms {
                    let mut c = [i, j, k];
                    let mut tet = [node(i, j, k); 4];
                    for (step, &a) in perm.iter().enumerate() {
                        c[a] += 1;
                        tet[step + 1] = node(c[0], c[1], c[2]);
                    }
                    let o = |t: [usize; 4]| {
                        orient3d(nodes[t[0]], nodes[t[1]], nodes[t[2]], nodes[t[3]])
                    };
                    if o(tet) == Orientation::Negative {
                        tet.swap(2, 3);
                    }
                    assert_eq!(o(tet), Orientation::Positive);
                    tets.push(tet);
                }
            }
        }
    }
    // A tet face is on the boundary when its three nodes share a grid index at an end of the box.
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for t in &tets {
        for f in [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]] {
            let tri = f.map(|a| t[a]);
            for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
                for (end, at) in [(0, 0), (1, cells[axis])] {
                    if tri.iter().all(|&n| ijk[n][axis] == at) {
                        boundary
                            .entry(format!("{name}{end}"))
                            .or_default()
                            .push(tri);
                    }
                }
            }
        }
    }
    let regions = vec!["block".to_string(); tets.len()];
    VolumeMesh {
        nodes,
        tets,
        regions,
        boundary,
        ..Default::default()
    }
}

/// `mesh` as Tet10: each tet's six mid-edge nodes at the chord midpoints, shared between tets, in VTK
/// edge order (0-1, 1-2, 2-0, 0-3, 1-3, 2-3), appended after the corners; the boundary triangles get
/// their mid-edge nodes too (`boundary_mids`, edges 0-1, 1-2, 2-0).
pub fn promote_tet10(mut mesh: VolumeMesh) -> VolumeMesh {
    let mut mids: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut mid = |nodes: &mut Vec<Point3>, a: usize, b: usize| {
        let key = (a.min(b), a.max(b));
        *mids.entry(key).or_insert_with(|| {
            let (p, q) = (nodes[key.0], nodes[key.1]);
            let half = |u: Length, v: Length| Length::new(0.5 * (u.value() + v.value()));
            nodes.push(Point3 {
                x: half(p.x, q.x),
                y: half(p.y, q.y),
                z: half(p.z, q.z),
            });
            nodes.len() - 1
        })
    };
    let mut tet_mids = Vec::new();
    for t in &mesh.tets {
        tet_mids.push(
            [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]]
                .map(|[a, b]| mid(&mut mesh.nodes, t[a], t[b])),
        );
    }
    let mut boundary_mids = BTreeMap::new();
    for (tag, tris) in &mesh.boundary {
        let list: Vec<[usize; 3]> = tris
            .iter()
            .map(|t| [[0, 1], [1, 2], [2, 0]].map(|[a, b]| mid(&mut mesh.nodes, t[a], t[b])))
            .collect();
        boundary_mids.insert(tag.clone(), list);
    }
    mesh.tet_mids = tet_mids;
    mesh.boundary_mids = boundary_mids;
    mesh
}

/// A node's coordinates in mm.
pub fn mm(p: &Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

/// `mesh` with every node turned by `q` about the origin.
pub fn turned(mesh: &VolumeMesh, q: &M3) -> VolumeMesh {
    let mut out = mesh.clone();
    for p in &mut out.nodes {
        let [x, y, z] = apply(q, mm(p));
        *p = Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
    }
    out
}

/// The rotation by `angle` rad about the unit vector along `axis` (Rodrigues' formula:
/// `R = cos θ I + sin θ [n]× + (1 − cos θ) n nᵀ`).
pub fn rotation(axis: [f64; 3], angle: f64) -> M3 {
    let norm = axis.iter().map(|c| c * c).sum::<f64>().sqrt();
    let n = axis.map(|c| c / norm);
    let (s, c) = angle.sin_cos();
    let cross = [[0.0, -n[2], n[1]], [n[2], 0.0, -n[0]], [-n[1], n[0], 0.0]];
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let id = if i == j { 1.0 } else { 0.0 };
            c * id + s * cross[i][j] + (1.0 - c) * n[i] * n[j]
        })
    })
}

/// `a b`.
pub fn mul(a: &M3, b: &M3) -> M3 {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

/// `aᵀ`.
pub fn transpose(a: &M3) -> M3 {
    std::array::from_fn(|i| std::array::from_fn(|j| a[j][i]))
}

/// `a v`.
pub fn apply(a: &M3, v: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| (0..3).map(|k| a[i][k] * v[k]).sum())
}

/// The symmetric tensor of a Voigt vector `[xx, yy, zz, xy, yz, zx]` whose shear entries are tensor
/// components (a stress; a strain's engineering shears halved first).
pub fn tensor(v: [f64; 6]) -> M3 {
    [[v[0], v[3], v[5]], [v[3], v[1], v[4]], [v[5], v[4], v[2]]]
}

/// The Voigt vector `[xx, yy, zz, xy, yz, zx]` of a symmetric tensor, shear entries as tensor components.
pub fn voigt(t: &M3) -> [f64; 6] {
    [t[0][0], t[1][1], t[2][2], t[0][1], t[1][2], t[2][0]]
}

/// The index pair of each Voigt entry.
pub const PAIRS: [[usize; 2]; 6] = [[0, 0], [1, 1], [2, 2], [0, 1], [1, 2], [2, 0]];
