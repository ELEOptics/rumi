//! Plan #3052 probe (spike, scratch only): the elimination of `mpc.patch` on systems solved by hand.
//!
//! oracle: closed-form two springs in series, hand-solved (comments on each test); and, for the merged
//! path, `rumi_fem::solve_elastic_with` and `solve_conduction_with` (reference: with no constraint row the
//! prototype's solve is the merged one).
//!
//! A record, not a gate: each check prints its error. The assertion bound `PROBE_REL` is the probe's own
//! (relative, dimensionless): the hand solutions are rational numbers in the stiffnesses, and the
//! elimination plus a sparse Cholesky of at most a few tens of unknowns (3 in the spring checks, 12 on the
//! Tet4 cube, 69 on the Tet10 cube) is exact to a few ulp, so 1e-12 leaves two orders of
//! margin and still fails on any wrong row, sign or missing term.
//!
//! `tie_table` (plan #3052, O2; `run.sh tie`) is a record too: it meshes the two blocks of `blocks.py`, builds the
//! node-to-face rows, solves (a), (b), (c) with the prototype and with CalculiX (`*EQUATION` on the same rows,
//! and `*TIE`), and prints O2's table. oracle: closed-form uniform strain `u = (-nu e x, -nu e y, e z)` and linear
//! temperature `T = 300 + z`; reference CalculiX 2.23 `*EQUATION` and `*TIE`.
//!
//! `pretension_table` (plan #3052, O3; `run.sh pretension`) is a record too: it meshes the bar of one Gmsh Tet10 mesh
//! (`PRETENSION_BAR`, set by `pretension.cmd`), duplicates the nodes of the cut plane z = 50, joins the pairs by rows with
//! the gap dof `g`, solves with the prototype and with CalculiX (`*EQUATION`, `g` a reference node; and
//! `*PRE-TENSION SECTION`), and prints O3's table; then a `C3D8` row (`hex_bar_case`: a structured 2 x 2 x 20 hex bar, no Gmsh,
//! `*PRE-TENSION SECTION`, `*EL PRINT` stresses). oracle: closed-form axial stress `F/A` and `g = -F L / (E A)`;
//! reference CalculiX 2.23. It fails without `PRETENSION_BAR`, as `tie_table` does without `TIE_BLOCKS`.
//!
//! Run through the scratch copy that `mpc.patch` is applied to: `run.sh mpc` (the hand checks; it skips `tie_table`
//! and `pretension_table`, which need `TIE_BLOCKS` and `PRETENSION_BAR`) and `run.sh tie` (`tie_table`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use rumi_ccx::{dat, inp, run_deck};
use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN};
use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_fem::{
    ElasticMaterial, Loads, MpcRow, element_stress, solve_conduction_mpc, solve_conduction_with,
    solve_elastic_mpc, solve_elastic_with, solve_reduced,
};
use rumi_mesh::{Axis, VolumeMesh};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
use rumi_predicates::{Orientation, orient3d};

/// The probe's relative bound, see the file header.
const PROBE_REL: f64 = 1e-12;

/// A two-dof spring of stiffness `k` between dofs `a` and `b`, as `solve_reduced`'s element.
fn spring(a: usize, b: usize, k: f64) -> (Vec<usize>, Vec<f64>, Vec<f64>) {
    (vec![a, b], vec![k, -k, -k, k], vec![0.0, 0.0])
}

fn rel(got: f64, want: f64) -> f64 {
    (got - want).abs() / want.abs()
}

/// Spring `k1` from the wall (dof 0, held at 0) to dof 1; spring `k2` from dof 2 to dof 3; the row
/// `u2 = u1` ties them; `P` pulls dof 3. In series: `u1 = u2 = P/k1`, `u3 = P/k1 + P/k2`.
#[test]
fn two_nodes_tied_by_one_row_match_two_springs_in_series() {
    let (k1, k2, p) = (3.0, 5.0, 7.0);
    let elements = [spring(0, 1, k1), spring(2, 3, k2)];
    let mut prescribed = vec![None; 4];
    prescribed[0] = Some(0.0);
    let mut load = vec![0.0; 4];
    load[3] = p;
    let rows = [MpcRow {
        slave: 2,
        terms: vec![(1, 1.0)],
        constant: 0.0,
    }];
    let r = solve_reduced(&elements, &load, &prescribed, &rows).expect("solve");
    let want = [0.0, p / k1, p / k1, p / k1 + p / k2];
    let err = (1..4).map(|i| rel(r.u[i], want[i])).fold(0.0_f64, f64::max);
    println!(
        "tie check: u = {:?}, hand = {want:?}, max relative error {err:.3e}, residual {:.3e}",
        r.u, r.residual
    );
    assert!(err < PROBE_REL, "tie misses the hand solution by {err:e}");
}

/// Spring `k1` from the wall (dof 0, held at 0) to dof 1; spring `k2` from dof 2 to the wall (dof 3, held at
/// 0); the gap row `u2 = u1 + g` with the extra dof `g` (dof 4) carrying `F`. The energy
/// `k1 u1²/2 + k2 (u1+g)²/2 - F g` is stationary where `k1 u1 + k2 (u1+g) = 0` and `k2 (u1+g) = F`, so
/// `u1 = -F/k1`, `u2 = F/k2` and `g = F/k1 + F/k2`.
#[test]
fn two_springs_across_a_gap_row_match_the_hand_solution() {
    let (k1, k2, f) = (3.0, 5.0, 7.0);
    let elements = [spring(0, 1, k1), spring(2, 3, k2)];
    let mut prescribed = vec![None; 5];
    prescribed[0] = Some(0.0);
    prescribed[3] = Some(0.0);
    let mut load = vec![0.0; 5];
    load[4] = f;
    let rows = [MpcRow {
        slave: 2,
        terms: vec![(1, 1.0), (4, 1.0)],
        constant: 0.0,
    }];
    let r = solve_reduced(&elements, &load, &prescribed, &rows).expect("solve");
    let want = [0.0, -f / k1, f / k2, 0.0, f / k1 + f / k2];
    let err = [1, 2, 4]
        .into_iter()
        .map(|i| rel(r.u[i], want[i]))
        .fold(0.0_f64, f64::max);
    println!(
        "gap check: u = {:?}, hand = {want:?}, max relative error {err:.3e}, residual {:.3e}",
        r.u, r.residual
    );
    assert!(err < PROBE_REL, "gap misses the hand solution by {err:e}");
}

/// A row that eliminates a fixed dof, or a dof twice, is refused naming both (the patch only refuses).
#[test]
fn a_slave_that_is_fixed_or_in_two_rows_is_refused() {
    let elements = [spring(0, 1, 1.0), spring(1, 2, 1.0)];
    let mut prescribed = vec![None; 3];
    prescribed[0] = Some(0.0);
    let row = |slave, master| MpcRow {
        slave,
        terms: vec![(master, 1.0)],
        constant: 0.0,
    };
    let load = vec![0.0; 3];
    let e = solve_reduced(&elements, &load, &prescribed, &[row(0, 1)]).unwrap_err();
    println!("fixed slave: {e}");
    assert!(e.to_string().contains("row 0") && e.to_string().contains("fixed"));
    let e = solve_reduced(&elements, &load, &prescribed, &[row(2, 1), row(2, 1)]).unwrap_err();
    println!("two rows:    {e}");
    assert!(e.to_string().contains("rows 0 and 1"));
    let e = solve_reduced(&elements, &load, &prescribed, &[row(2, 1), row(1, 2)]).unwrap_err();
    println!("chain:       {e}");
    assert!(e.to_string().contains("row 0") && e.to_string().contains("row 1"));
}

/// One unit cube as 6 Kuhn tets (the merged `patch.rs` construction), positively oriented.
fn cube() -> VolumeMesh {
    let node = |i: usize, j: usize, k: usize| (k * 2 + j) * 2 + i;
    let p = |i: usize, j: usize, k: usize| Point3 {
        x: Length::new(i as f64),
        y: Length::new(j as f64),
        z: Length::new(k as f64),
    };
    let nodes: Vec<Point3> = (0..2)
        .flat_map(|k| (0..2).flat_map(move |j| (0..2).map(move |i| (i, j, k))))
        .map(|(i, j, k)| p(i, j, k))
        .collect();
    let mut tets = Vec::new();
    for perm in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut c = [0usize; 3];
        let mut tet = [node(0, 0, 0); 4];
        for (step, &a) in perm.iter().enumerate() {
            c[a] += 1;
            tet[step + 1] = node(c[0], c[1], c[2]);
        }
        // Every Kuhn tet of one cube along (0,0,0)-(1,1,1) has orientation sign of the permutation.
        let sign = perm
            .iter()
            .enumerate()
            .map(|(i, &a)| (i, a))
            .fold(1, |s, (i, a)| {
                perm.iter()
                    .skip(i + 1)
                    .fold(s, |s, &b| if a > b { -s } else { s })
            });
        if sign < 0 {
            tet.swap(2, 3);
        }
        tets.push(tet);
    }
    VolumeMesh {
        nodes,
        tets,
        ..Default::default()
    }
}

/// The Tet4 `cube()` with its mid-edge nodes appended (VTK_QUADRATIC_TETRA edge order), shared between tets.
fn cube10() -> VolumeMesh {
    let mut mesh = cube();
    let mut mids: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for tet in mesh.tets.clone() {
        let mut row = [0usize; 6];
        for (slot, (a, b)) in [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)]
            .into_iter()
            .enumerate()
        {
            let key = (tet[a].min(tet[b]), tet[a].max(tet[b]));
            row[slot] = *mids.entry(key).or_insert_with(|| {
                let (p, q) = (mesh.nodes[key.0], mesh.nodes[key.1]);
                mesh.nodes.push(Point3 {
                    x: Length::new((p.x.value() + q.x.value()) / 2.0),
                    y: Length::new((p.y.value() + q.y.value()) / 2.0),
                    z: Length::new((p.z.value() + q.z.value()) / 2.0),
                });
                mesh.nodes.len() - 1
            });
        }
        mesh.tet_mids.push(row);
    }
    mesh
}

fn max_abs_diff(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f64::max)
}

/// With no constraint row the prototype's solves are the merged ones: the cube hanging from the corners of its z = 0
/// face (on Tet10 that face's mid-edge nodes stay free) under a body force, and conducting between 300 K and 400 K;
/// on the Tet4 cube and on the Tet10 cube (the quadratic branch of the prototype's elastic solve; its conduction
/// solve is Tet4 only, `NotImplemented`).
#[test]
fn with_no_rows_the_prototype_is_the_merged_solve() {
    for (label, mesh) in [("Tet4", cube()), ("Tet10", cube10())] {
        no_rows_check(label, &mesh);
    }
}

fn no_rows_check(label: &str, mesh: &VolumeMesh) {
    let n = mesh.nodes.len();
    let mat = ElasticMaterial {
        e: Stress::new(200e9),
        nu: Ratio::new(0.3),
        alpha: Cte::new(0.0),
    };
    let body = vec![
        [
            BodyForce::new(1e6),
            BodyForce::new(0.0),
            BodyForce::new(-2e6)
        ];
        n
    ];
    let temperature = vec![Temperature::new(293.15); n];
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(293.15),
        body_force: &body,
    };
    let fixed: Vec<_> = (0..4)
        .flat_map(|node| [Axis::X, Axis::Y, Axis::Z].map(|a| (node, a, Length::new(0.0))))
        .collect();
    let merged =
        solve_elastic_with(mesh, &[mat; 6], &loads, &fixed, &Default::default()).expect("merged");
    let proto = solve_elastic_mpc(mesh, &[mat; 6], &loads, &fixed, &[], &[]).expect("mpc");
    let flat = |u: &[[Length; 3]]| u.iter().flatten().map(|l| l.m()).collect::<Vec<_>>();
    let scale = flat(&merged).iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    let err = max_abs_diff(&flat(&merged), &flat(&proto.u)) / scale;
    println!("{label} elastic, no rows: max |u_mpc - u_merged| / max |u| = {err:.3e}");
    assert!(err < PROBE_REL);

    if !mesh.tet_mids.is_empty() {
        return;
    }
    let k = vec![Conductivity::new(50.0); 6];
    let source = vec![HeatGeneration::new(0.0); n];
    // z = 0 nodes (0..4) at 300 K, two of the four z = 1 nodes (5, 6) at 400 K; nodes 4 and 7 are free.
    let fixed_t: BTreeMap<usize, Temperature> = [
        (0, 300.0),
        (1, 300.0),
        (2, 300.0),
        (3, 300.0),
        (5, 400.0),
        (6, 400.0),
    ]
    .into_iter()
    .map(|(i, t)| (i, Temperature::new(t)))
    .collect();
    let merged_t = solve_conduction_with(mesh, &k, &source, &fixed_t, &[]).expect("merged");
    let proto_t = solve_conduction_mpc(mesh, &k, &source, &fixed_t, &[], &[]).expect("mpc");
    let flat_t = |t: &[Temperature]| t.iter().map(|t| t.value()).collect::<Vec<_>>();
    let err_t = max_abs_diff(
        &flat_t(&merged_t.temperature),
        &flat_t(&proto_t.temperature),
    );
    println!("{label} conduction, no rows: max |T_mpc - T_merged| = {err_t:.3e} K");
    assert!(err_t < PROBE_REL * 400.0);
}

// ---- O2: the tied two-block bar ------------------------------------------------------------------------------

/// The interface plane, mm: block A is z 0..50 (master, coarser), block B z 50..100 (slave, finer).
const Z_TIE: f64 = 50.0;
/// The bar's length, mm.
const Z_END: f64 = 100.0;
/// Plan inputs: E 200 GPa, nu 0.3, k 50 W/(m K); strain stress-free temperature 293.15 K.
const E_PA: f64 = 200e9;
const NU: f64 = 0.3;
const K_W: f64 = 50.0;
const T_REF_K: f64 = 293.15;
/// (a) z = 100 is moved by 0.01 mm over the 100 mm bar.
const END_MOVE_MM: f64 = 0.01;
/// (c) the uniform lateral body force, N/m^3.
const BODY_X: f64 = 1e6;
/// The stop condition of the issue: a closed-form miss above this with a smaller residual.
const SWITCH_REL: f64 = 1e-9;

type Tri = ([usize; 3], Option<[usize; 3]>);

fn z_of(mesh: &VolumeMesh, n: usize) -> f64 {
    mesh.nodes[n].z.value()
}

fn at(mesh: &VolumeMesh, n: usize, z: f64) -> bool {
    (z_of(mesh, n) - z).abs() < COINCIDENT.length().value()
}

fn mesh_block(block: &str, size: f64, order: ElementOrder, root: &Path) -> VolumeMesh {
    let blocks =
        PathBuf::from(std::env::var("TIE_BLOCKS").expect("TIE_BLOCKS: run.sh tie sets it"));
    let spec = MeshSpec {
        size: Length::new(size),
        order,
        boolean_tolerance: IMPORT_BOOLEAN.length(),
    };
    let dir = root.join(format!("{block}_{size}_{order:?}"));
    mesh_step_spec(&blocks.join(format!("{block}.step")), &spec, &dir)
        .expect("mesh the block")
        .1
}

/// The boundary triangles of `mesh` lying in the plane `z`, with their mid-edge nodes for a Tet10 mesh.
fn plane_tris(mesh: &VolumeMesh, z: f64) -> Vec<Tri> {
    let mut out = Vec::new();
    for (tag, tris) in &mesh.boundary {
        // A Tet10 mesh must carry mids for every tag: fail loudly, never build linear rows silently.
        assert_eq!(
            mesh.tet_mids.is_empty(),
            mesh.boundary_mids.get(tag).is_none(),
            "face order must match mesh order for tag {tag:?}"
        );
        for (i, t) in tris.iter().enumerate() {
            if t.iter().all(|&n| at(mesh, n, z)) {
                out.push((*t, mesh.boundary_mids.get(tag).map(|m| m[i])));
            }
        }
    }
    out
}

/// Tet face numbers 1..4 as `rumi_ccx::inp` writes them (F1 = 1-2-3, F2 = 1-4-2, F3 = 2-4-3, F4 = 3-4-1).
const TET_FACES: [[usize; 3]; 4] = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]];

/// `*SURFACE` data lines (1-based element, `S<face>`) for the triangles `tris` of the tets of `mesh`
/// (cells numbered from `cell0`).
fn surface_lines(mesh: &VolumeMesh, cell0: usize, tris: &[Tri]) -> String {
    let mut faces: BTreeMap<[usize; 3], (usize, usize)> = BTreeMap::new();
    for (t, tet) in mesh.tets.iter().enumerate() {
        for (f, c) in TET_FACES.iter().enumerate() {
            let mut key = c.map(|i| tet[i]);
            key.sort_unstable();
            faces.entry(key).or_insert((t, f + 1));
        }
    }
    let mut out = String::new();
    for (tri, _) in tris {
        let mut key = *tri;
        key.sort_unstable();
        let (t, f) = faces[&key];
        writeln!(out, "{}, S{f}", cell0 + t + 1).unwrap();
    }
    out
}

fn pt(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// The exact sign of the 2D orientation of `a, b, c` in the plane `z`, through `orient3d` with an apex one
/// unit above the plane (`rumi-predicates` has no `orient2d`).
fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2], z: f64) -> Orientation {
    orient3d(
        pt(a[0], a[1], z),
        pt(b[0], b[1], z),
        pt(c[0], c[1], z),
        pt(a[0], a[1], z + 1.0),
    )
}

fn area2(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// The node-level row of the point `p` in the master triangle `tri` (shape functions of the face the solve
/// uses: Tri6 with mid-edge nodes, else Tri3), or `None` when `p` is outside it (boundary counts as inside).
fn project(mesh: &VolumeMesh, p: [f64; 2], tri: &Tri) -> Option<Vec<(usize, f64)>> {
    let xy = |n: usize| [mesh.nodes[n].x.value(), mesh.nodes[n].y.value()];
    let [a, b, c] = tri.0.map(xy);
    let whole = orient2d(a, b, c, Z_TIE);
    let ok = |o: Orientation| o == whole || o == Orientation::Zero;
    if whole == Orientation::Zero
        || !(ok(orient2d(a, b, p, Z_TIE))
            && ok(orient2d(b, c, p, Z_TIE))
            && ok(orient2d(c, a, p, Z_TIE)))
    {
        return None;
    }
    let total = area2(a, b, c);
    let l = [
        area2(p, b, c) / total,
        area2(a, p, c) / total,
        area2(a, b, p) / total,
    ];
    Some(match tri.1 {
        None => tri.0.iter().copied().zip(l).collect(),
        Some(m) => {
            let mut v: Vec<(usize, f64)> = (0..3)
                .map(|i| (tri.0[i], l[i] * (2.0 * l[i] - 1.0)))
                .collect();
            v.extend((0..3).map(|i| (m[i], 4.0 * l[i] * l[(i + 1) % 3])));
            v
        }
    })
}

/// The two blocks joined into one mesh (A's nodes first, B's after, regions `A` and `B`), the node-level
/// rows of every B node on z = 50, and the surfaces for `*TIE`.
struct Tied {
    mesh: VolumeMesh,
    /// `(slave node, [(master node, N)])`.
    node_rows: Vec<(usize, Vec<(usize, f64)>)>,
    slaves: usize,
    unprojected: Vec<usize>,
    master_surface: String,
    slave_surface: String,
}

fn tied(size: f64, order: ElementOrder, root: &Path) -> Tied {
    let a = mesh_block("block_a", size, order, root);
    let b = mesh_block("block_b", 0.6 * size, order, root);
    let n_a = a.nodes.len();
    let master = plane_tris(&a, Z_TIE);
    let slave_tris = plane_tris(&b, Z_TIE);
    let master_surface = surface_lines(&a, 0, &master);
    let slave_surface = surface_lines(&b, a.tets.len(), &slave_tris);
    let mut used: Vec<usize> = b.tets.iter().flatten().copied().collect();
    used.extend(b.tet_mids.iter().flatten());
    used.sort_unstable();
    used.dedup();
    let slave_nodes: Vec<usize> = used.into_iter().filter(|&n| at(&b, n, Z_TIE)).collect();
    let mut node_rows = Vec::new();
    let mut unprojected = Vec::new();
    for &s in &slave_nodes {
        let p = [b.nodes[s].x.value(), b.nodes[s].y.value()];
        match master.iter().find_map(|t| project(&a, p, t)) {
            Some(terms) => node_rows.push((n_a + s, terms)),
            None => unprojected.push(n_a + s),
        }
    }
    let mut mesh = a.clone();
    mesh.nodes.extend(&b.nodes);
    mesh.tets.extend(b.tets.iter().map(|t| t.map(|i| i + n_a)));
    mesh.tet_mids
        .extend(b.tet_mids.iter().map(|t| t.map(|i| i + n_a)));
    mesh.regions = [("A", a.tets.len()), ("B", b.tets.len())]
        .iter()
        .flat_map(|&(r, n)| std::iter::repeat_n(r.to_string(), n))
        .collect();
    mesh.boundary.clear();
    mesh.boundary_mids.clear();
    mesh.boundary_quads.clear();
    Tied {
        mesh,
        node_rows,
        slaves: slave_nodes.len(),
        unprojected,
        master_surface,
        slave_surface,
    }
}

impl Tied {
    /// The rows in dof numbers: three per slave node (`3 node + axis`) or one (`node`, temperature).
    fn rows(&self, per_node: usize) -> Vec<MpcRow> {
        let mut rows = Vec::new();
        for (s, terms) in &self.node_rows {
            for axis in 0..per_node {
                rows.push(MpcRow {
                    slave: per_node * s + axis,
                    terms: terms
                        .iter()
                        .map(|&(m, c)| (per_node * m + axis, c))
                        .collect(),
                    constant: 0.0,
                });
            }
        }
        rows
    }

    /// `*EQUATION` cards of `rows` (CalculiX node = rumi node + 1; `dof` is the CalculiX dof for a thermal
    /// row, else the axis 1..3), the slave first with coefficient 1 and each master with `-c`.
    fn equations(&self, rows: &[MpcRow], per_node: usize) -> String {
        let mut out = String::from("*EQUATION\n");
        for row in rows {
            let id = |d: usize| (d / per_node + 1, if per_node == 1 { 11 } else { d % 3 + 1 });
            let mut terms = vec![(row.slave, 1.0)];
            terms.extend(row.terms.iter().map(|&(m, c)| (m, -c)));
            writeln!(out, "{}", terms.len()).unwrap();
            for line in terms.chunks(4) {
                let cells: Vec<String> = line
                    .iter()
                    .map(|&(d, c)| {
                        let (n, k) = id(d);
                        format!("{n}, {k}, {}", num(c))
                    })
                    .collect();
                writeln!(out, "{}", cells.join(", ")).unwrap();
            }
        }
        out
    }

    fn tie_cards(&self) -> String {
        format!(
            "*SURFACE, NAME=SSLAVE, TYPE=ELEMENT\n{}*SURFACE, NAME=SMASTER, TYPE=ELEMENT\n{}*TIE, NAME=TIE1\nSSLAVE, SMASTER\n",
            self.slave_surface, self.master_surface
        )
    }

    fn nodes_at(&self, z: f64) -> Vec<usize> {
        (0..self.mesh.nodes.len())
            .filter(|&n| at(&self.mesh, n, z))
            .collect()
    }

    fn node_near(&self, x: f64, y: f64, z: f64) -> usize {
        (0..self.mesh.nodes.len())
            .find(|&n| {
                let p = self.mesh.nodes[n];
                at(&self.mesh, n, z)
                    && (p.x.value() - x).abs() < COINCIDENT.length().value()
                    && (p.y.value() - y).abs() < COINCIDENT.length().value()
            })
            .expect("a corner node")
    }
}

/// A float in CalculiX's 20-character data field (the shortest `e` form that fits, as `rumi_ccx::inp` does).
fn num(x: f64) -> String {
    (0..17)
        .rev()
        .map(|p| format!("{x:.p$e}"))
        .find(|s| s.len() <= 20)
        .expect("a short form fits")
}

fn rel_l2(a: &[[f64; 3]], b: &[[f64; 3]]) -> f64 {
    let (mut d, mut n) = (0.0, 0.0);
    for (a, b) in a.iter().zip(b) {
        for i in 0..3 {
            d += (a[i] - b[i]).powi(2);
            n += b[i].powi(2);
        }
    }
    (d / n).sqrt()
}

fn rel_l2_t(a: &[f64], b: &[f64]) -> f64 {
    let d: f64 = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum();
    let n: f64 = b.iter().map(|b| b.powi(2)).sum();
    (d / n).sqrt()
}

fn max_dt(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

fn mm(u: &[[Length; 3]]) -> Vec<[f64; 3]> {
    u.iter().map(|u| u.map(Length::value)).collect()
}

fn steel() -> ElasticMaterial {
    ElasticMaterial {
        e: Stress::new(E_PA),
        nu: Ratio::new(NU),
        alpha: Cte::new(0.0),
    }
}

/// The three structural loads: (a) uniform strain, (c) bending; both on the Tet10 `Tied`.
#[derive(Clone, Copy, PartialEq)]
enum Load {
    Strain,
    Bending,
}

fn structural_bcs(t: &Tied, load: Load) -> Vec<(usize, Axis, Length)> {
    let zero = Length::new(0.0);
    let mut fixed = Vec::new();
    match load {
        Load::Strain => {
            for n in t.nodes_at(0.0) {
                fixed.push((n, Axis::Z, zero));
            }
            for n in t.nodes_at(Z_END) {
                fixed.push((n, Axis::Z, Length::new(END_MOVE_MM)));
            }
            let p1 = t.node_near(0.0, 0.0, 0.0);
            let p2 = t.node_near(10.0, 0.0, 0.0);
            fixed.extend([
                (p1, Axis::X, zero),
                (p1, Axis::Y, zero),
                (p2, Axis::Y, zero),
            ]);
        }
        Load::Bending => {
            for n in t.nodes_at(0.0) {
                fixed.extend([Axis::X, Axis::Y, Axis::Z].map(|a| (n, a, zero)));
            }
        }
    }
    fixed
}

struct Structural {
    proto: Vec<[f64; 3]>,
    residual: f64,
    eq: Vec<[f64; 3]>,
    tie: Vec<[f64; 3]>,
}

fn solve_structural(t: &Tied, load: Load, root: &Path) -> Structural {
    let mesh = &t.mesh;
    let n = mesh.nodes.len();
    let fixed = structural_bcs(t, load);
    let body = match load {
        Load::Strain => [0.0; 3],
        Load::Bending => [BODY_X, 0.0, 0.0],
    };
    let body_nodes = vec![body.map(BodyForce::new); n];
    let temperature = vec![Temperature::new(T_REF_K); n];
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(T_REF_K),
        body_force: &body_nodes,
    };
    let rows = t.rows(3);
    let proto = solve_elastic_mpc(
        mesh,
        &vec![steel(); mesh.tets.len()],
        &loads,
        &fixed,
        &rows,
        &[],
    )
    .expect("prototype elastic solve");
    let model = inp::Model {
        t_ref: Temperature::new(T_REF_K),
        materials: BTreeMap::from([("A".to_string(), steel()), ("B".to_string(), steel())]),
        constraints: fixed,
        ..Default::default()
    };
    let step = inp::Step::Static {
        body_force: body.map(BodyForce::new),
        temperature: &temperature,
    };
    let run = |cards: &str, name: &str| {
        let (_, text) = run_deck(mesh, &model, &step, cards, "", &root.join(name)).expect("ccx");
        mm(&dat::read(&text, n).expect("job.dat").u.expect("U block"))
    };
    Structural {
        proto: mm(&proto.u),
        residual: proto.residual,
        eq: run(&t.equations(&rows, 3), "eq"),
        tie: run(&t.tie_cards(), "tie"),
    }
}

struct Thermal {
    proto: Vec<f64>,
    residual: f64,
    eq: Vec<f64>,
    tie: Vec<f64>,
}

fn solve_thermal(t: &Tied, root: &Path) -> Thermal {
    let mesh = &t.mesh;
    let n = mesh.nodes.len();
    let mut fixed: BTreeMap<usize, Temperature> = BTreeMap::new();
    for node in t.nodes_at(0.0) {
        fixed.insert(node, Temperature::new(300.0));
    }
    for node in t.nodes_at(Z_END) {
        fixed.insert(node, Temperature::new(400.0));
    }
    let rows = t.rows(1);
    let proto = solve_conduction_mpc(
        mesh,
        &vec![Conductivity::new(K_W); mesh.tets.len()],
        &vec![HeatGeneration::new(0.0); n],
        &fixed,
        &rows,
        &[],
    )
    .expect("prototype conduction solve");
    let model = inp::Model {
        t_ref: Temperature::new(300.0),
        k: BTreeMap::from([
            ("A".to_string(), Conductivity::new(K_W)),
            ("B".to_string(), Conductivity::new(K_W)),
        ]),
        fixed,
        ..Default::default()
    };
    let step = inp::Step::Thermal { convection: &[] };
    let run = |cards: &str, name: &str| {
        let (_, text) = run_deck(mesh, &model, &step, cards, "", &root.join(name)).expect("ccx");
        dat::read(&text, n)
            .expect("job.dat")
            .temperature
            .expect("NT block")
            .iter()
            .map(|t| t.value())
            .collect::<Vec<_>>()
    };
    Thermal {
        proto: proto.temperature.iter().map(|t| t.value()).collect(),
        residual: proto.residual,
        eq: run(&t.equations(&rows, 1), "eq"),
        tie: run(&t.tie_cards(), "tie"),
    }
}

/// The mean `u_x` (mm) over the nodes of the free end face z = 100.
fn end_mean(t: &Tied, u: &[[f64; 3]]) -> f64 {
    let nodes = t.nodes_at(Z_END);
    nodes.iter().map(|&n| u[n][0]).sum::<f64>() / nodes.len() as f64
}

fn switch(name: &str, miss: f64, residual: f64) {
    let flag = miss > SWITCH_REL && residual < miss;
    println!(
        "    {name}: closed-form miss {miss:.3e} beside residual {residual:.3e}{}",
        if flag { "   <-- SWITCH SIGNAL" } else { "" }
    );
}

#[test]
fn tie_table() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tie_table");
    let _ = std::fs::remove_dir_all(&root);
    println!("O2: tied two-block bar, prototype vs CalculiX *EQUATION (same rows) vs *TIE");
    println!(
        "slave = block B (0.6 s), master = block A (s); rows u_s = sum N_i u_i on the master face's shape functions\n"
    );
    let eps = END_MOVE_MM / Z_END;
    let mut means: Vec<(f64, f64, f64, f64)> = Vec::new();
    for size in [5.0, 2.5] {
        println!("s = {size} mm (block A), {} mm (block B)", 0.6 * size);
        let dir = root.join(format!("s{size}"));

        let t10 = tied(size, ElementOrder::Quadratic, &dir.join("tet10"));
        println!(
            "  Tet10: {} nodes, {} tets, {} slave nodes on z = 50, {} unprojected {:?}",
            t10.mesh.nodes.len(),
            t10.mesh.tets.len(),
            t10.slaves,
            t10.unprojected.len(),
            t10.unprojected
        );
        let a = solve_structural(&t10, Load::Strain, &dir.join("a"));
        let exact: Vec<[f64; 3]> = t10
            .mesh
            .nodes
            .iter()
            .map(|p| {
                [
                    -NU * eps * p.x.value(),
                    -NU * eps * p.y.value(),
                    eps * p.z.value(),
                ]
            })
            .collect();
        println!(
            "  (a) uniform strain, relative L2 u: proto vs EQUATION {:.3e}, proto vs TIE {:.3e}",
            rel_l2(&a.proto, &a.eq),
            rel_l2(&a.proto, &a.tie)
        );
        switch("(a) prototype", rel_l2(&a.proto, &exact), a.residual);
        println!(
            "    (a) CalculiX vs closed form: EQUATION {:.3e}, TIE {:.3e}",
            rel_l2(&a.eq, &exact),
            rel_l2(&a.tie, &exact)
        );

        let c = solve_structural(&t10, Load::Bending, &dir.join("c"));
        println!(
            "  (c) bending, relative L2 u: proto vs EQUATION {:.3e}, proto vs TIE {:.3e}; residual {:.3e}",
            rel_l2(&c.proto, &c.eq),
            rel_l2(&c.proto, &c.tie),
            c.residual
        );
        let m = (
            end_mean(&t10, &c.proto),
            end_mean(&t10, &c.eq),
            end_mean(&t10, &c.tie),
        );
        println!(
            "    (c) end-face mean u_x, mm: proto {:.9e}, EQUATION {:.9e}, TIE {:.9e}",
            m.0, m.1, m.2
        );
        means.push((size, m.0, m.1, m.2));

        let t4 = tied(size, ElementOrder::Linear, &dir.join("tet4"));
        println!(
            "  Tet4: {} nodes, {} tets, {} slave nodes on z = 50, {} unprojected {:?}",
            t4.mesh.nodes.len(),
            t4.mesh.tets.len(),
            t4.slaves,
            t4.unprojected.len(),
            t4.unprojected
        );
        let b = solve_thermal(&t4, &dir.join("b"));
        let exact_t: Vec<f64> = t4.mesh.nodes.iter().map(|p| 300.0 + p.z.value()).collect();
        println!(
            "  (b) linear temperature, max |dT| K: proto vs EQUATION {:.3e}, proto vs TIE {:.3e}",
            max_dt(&b.proto, &b.eq),
            max_dt(&b.proto, &b.tie)
        );
        switch("(b) prototype", rel_l2_t(&b.proto, &exact_t), b.residual);
        println!(
            "    (b) max |dT| K vs closed form: proto {:.3e}, EQUATION {:.3e}, TIE {:.3e}",
            max_dt(&b.proto, &exact_t),
            max_dt(&b.eq, &exact_t),
            max_dt(&b.tie, &exact_t)
        );
        println!(
            "    (b) CalculiX vs closed form (relative L2 T): EQUATION {:.3e}, TIE {:.3e}",
            rel_l2_t(&b.eq, &exact_t),
            rel_l2_t(&b.tie, &exact_t)
        );
        println!();
    }
    println!(
        "(c) change of the end-face mean u_x under the halving 5 -> 2.5 mm (relative to the 2.5 mm value)"
    );
    let (first, last) = (means[0], means[1]);
    let change = |a: f64, b: f64| (b - a).abs() / b.abs();
    println!(
        "    proto {:.3e}, EQUATION {:.3e}, TIE {:.3e}",
        change(first.1, last.1),
        change(first.2, last.2),
        change(first.3, last.3)
    );
}

// ---- O3: the pretensioned bar --------------------------------------------------------------------------------

/// The pretension, N.
const PRETENSION_N: f64 = 1000.0;
/// The bar's cross-section, m^2 (10 mm x 10 mm), and length, m.
const BAR_AREA_M2: f64 = 1e-4;
const BAR_LEN_M: f64 = 0.1;

/// The bar cut at z = 50: the mesh with the cut plane's nodes duplicated (copies appended, the upper elements
/// renumbered onto them), the `(lower, upper)` node pairs, and the undivided mesh for `*PRE-TENSION SECTION`.
struct Cut {
    whole: VolumeMesh,
    split: VolumeMesh,
    pairs: Vec<(usize, usize)>,
}

fn upper(mesh: &VolumeMesh, tet: &[usize; 4]) -> bool {
    tet.iter().map(|&n| z_of(mesh, n)).sum::<f64>() / 4.0 > Z_TIE
}

fn cut_bar(size: f64, order: ElementOrder, root: &Path) -> Cut {
    let dir = PathBuf::from(std::env::var("PRETENSION_BAR").expect("PRETENSION_BAR"));
    let spec = MeshSpec {
        size: Length::new(size),
        order,
        boolean_tolerance: IMPORT_BOOLEAN.length(),
    };
    let (_, mut whole) = mesh_step_spec(&dir.join("bar.step"), &spec, root).expect("mesh the bar");
    whole.regions = vec!["A".to_string(); whole.tets.len()];
    whole.boundary.clear();
    whole.boundary_mids.clear();
    whole.boundary_quads.clear();
    let n0 = whole.nodes.len();
    let mut plane: Vec<usize> = Vec::new();
    for (t, tet) in whole.tets.iter().enumerate() {
        if upper(&whole, tet) {
            plane.extend(tet.iter().copied());
            plane.extend(whole.tet_mids.get(t).into_iter().flatten().copied());
        }
    }
    plane.sort_unstable();
    plane.dedup();
    plane.retain(|&n| at(&whole, n, Z_TIE));
    let copy: BTreeMap<usize, usize> = plane
        .iter()
        .enumerate()
        .map(|(k, &n)| (n, n0 + k))
        .collect();
    let mut split = whole.clone();
    split.nodes.extend(plane.iter().map(|&n| whole.nodes[n]));
    for t in 0..split.tets.len() {
        if upper(&whole, &whole.tets[t]) {
            let remap = |n: usize| copy.get(&n).copied().unwrap_or(n);
            split.tets[t] = whole.tets[t].map(remap);
            if let Some(mids) = whole.tet_mids.get(t) {
                split.tet_mids[t] = mids.map(remap);
            }
        }
    }
    Cut {
        whole,
        split,
        pairs: plane.iter().map(|&n| (n, copy[&n])).collect(),
    }
}

impl Cut {
    /// `u_s = u_m + g n` per pair and axis, `n = +z`; `g` is the dof past the nodes.
    fn rows(&self) -> Vec<MpcRow> {
        let g = 3 * self.split.nodes.len();
        let mut rows = Vec::new();
        for &(m, s) in &self.pairs {
            for axis in 0..3 {
                let mut terms = vec![(3 * m + axis, 1.0)];
                if axis == 2 {
                    terms.push((g, 1.0));
                }
                rows.push(MpcRow {
                    slave: 3 * s + axis,
                    terms,
                    constant: 0.0,
                });
            }
        }
        rows
    }

    /// `*EQUATION` cards of [`Cut::rows`]: `u_s - u_m - g = 0`, `g` the z dof of the reference node.
    fn equations(&self, reference: usize) -> String {
        let mut out = String::from("*EQUATION\n");
        for &(m, s) in &self.pairs {
            for axis in 0..3 {
                let mut terms = vec![(s + 1, axis + 1, 1.0), (m + 1, axis + 1, -1.0)];
                if axis == 2 {
                    terms.push((reference, 3, -1.0));
                }
                writeln!(out, "{}", terms.len()).unwrap();
                let cells: Vec<String> = terms
                    .iter()
                    .map(|&(n, d, c)| format!("{n}, {d}, {}", num(c)))
                    .collect();
                writeln!(out, "{}", cells.join(", ")).unwrap();
            }
        }
        out
    }

    /// `*SURFACE` lines: the faces on the cut plane of the lower elements (as `surface_lines` numbers them).
    fn section_surface(&self) -> String {
        let mesh = &self.whole;
        let mut out = String::new();
        for (t, tet) in mesh.tets.iter().enumerate() {
            if upper(mesh, tet) {
                continue;
            }
            for (f, c) in TET_FACES.iter().enumerate() {
                if c.iter().all(|&i| at(mesh, tet[i], Z_TIE)) {
                    writeln!(out, "{}, S{}", t + 1, f + 1).unwrap();
                }
            }
        }
        out
    }
}

/// The axial holds of the pretension case on `mesh`: z = 0 and z = 100 held axially, 3-2-1 lateral points.
fn bar_bcs(mesh: &VolumeMesh) -> Vec<(usize, Axis, Length)> {
    let zero = Length::new(0.0);
    let corner = |x: f64| {
        (0..mesh.nodes.len())
            .find(|&n| {
                at(mesh, n, 0.0)
                    && (mesh.nodes[n].x.value() - x).abs() < COINCIDENT.length().value()
                    && mesh.nodes[n].y.value().abs() < COINCIDENT.length().value()
            })
            .expect("a corner node")
    };
    let mut fixed = Vec::new();
    for n in 0..mesh.nodes.len() {
        if at(mesh, n, 0.0) || at(mesh, n, Z_END) {
            fixed.push((n, Axis::Z, zero));
        }
    }
    let (p1, p2) = (corner(0.0), corner(10.0));
    fixed.extend([
        (p1, Axis::X, zero),
        (p1, Axis::Y, zero),
        (p2, Axis::Y, zero),
    ]);
    fixed
}

fn tet_volume_mm3(mesh: &VolumeMesh, tet: &[usize; 4]) -> f64 {
    let p = |i: usize| {
        let n = mesh.nodes[tet[i]];
        [n.x.value(), n.y.value(), n.z.value()]
    };
    let (a, b, c, d) = (p(0), p(1), p(2), p(3));
    let v = |q: [f64; 3]| [q[0] - a[0], q[1] - a[1], q[2] - a[2]];
    let (u, v2, w) = (v(b), v(c), v(d));
    ((u[0] * (v2[1] * w[2] - v2[2] * w[1]) - u[1] * (v2[0] * w[2] - v2[2] * w[0])
        + u[2] * (v2[0] * w[1] - v2[1] * w[0]))
        / 6.0)
        .abs()
}

fn stop_flag(name: &str, got: f64, want: f64, residual: f64) {
    let miss = rel(got, want);
    println!(
        "    {name}: {got:.9e} vs closed form {want:.9e}: miss {miss:.3e} beside residual {residual:.3e}{}",
        if miss > SWITCH_REL {
            "   <-- STOP (> 1e-9)"
        } else {
            ""
        }
    );
}

#[test]
fn pretension_table() {
    std::env::var("PRETENSION_BAR").expect("PRETENSION_BAR: run.sh pretension sets it");
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("pretension_table");
    let _ = std::fs::remove_dir_all(&root);
    println!(
        "O3: pretensioned bar 10 x 10 x 100 mm, one Gmsh mesh at 5 mm, cut at z = 50, F = {PRETENSION_N} N\n"
    );
    println!("== Tet10 (judged) ==");
    pretension_case(ElementOrder::Quadratic, &root.join("tet10"));
    println!("\n== Tet4 (beside: does *PRE-TENSION SECTION handle mid-edge nodes?) ==");
    pretension_case(ElementOrder::Linear, &root.join("tet4"));
    println!(
        "\n== C3D8 structured bar (beside: the card on a section with no edge- or vertex-touching cells) =="
    );
    hex_bar_case(&root.join("hex"));
}

/// The bar as a structured `C3D8` grid of 5 mm cells (2 x 2 x 20), nodes on z = 50, no Gmsh.
fn hex_bar(size: f64) -> VolumeMesh {
    let (nx, nz) = (
        (10.0 / size).round() as usize,
        (100.0 / size).round() as usize,
    );
    let node = |i: usize, j: usize, k: usize| (k * (nx + 1) + j) * (nx + 1) + i;
    let mut mesh = VolumeMesh::default();
    for k in 0..=nz {
        for j in 0..=nx {
            for i in 0..=nx {
                mesh.nodes
                    .push(pt(i as f64 * size, j as f64 * size, k as f64 * size));
            }
        }
    }
    for k in 0..nz {
        for j in 0..nx {
            for i in 0..nx {
                mesh.hexes.push([
                    node(i, j, k),
                    node(i + 1, j, k),
                    node(i + 1, j + 1, k),
                    node(i, j + 1, k),
                    node(i, j, k + 1),
                    node(i + 1, j, k + 1),
                    node(i + 1, j + 1, k + 1),
                    node(i, j + 1, k + 1),
                ]);
            }
        }
    }
    mesh.regions = vec!["A".to_string(); mesh.hexes.len()];
    mesh
}

/// The `S` rows of an `*EL PRINT` block of `job.dat`: `(element, integration point, [sxx, syy, szz, sxy, sxz, syz])`, Pa.
fn el_stresses(text: &str) -> Vec<(usize, usize, [f64; 6])> {
    let mut out = Vec::new();
    let mut in_block = false;
    for line in text.lines() {
        if line.contains("stresses (elem") {
            in_block = true;
            continue;
        }
        let cells: Vec<&str> = line.split_whitespace().collect();
        if in_block && cells.len() == 8 {
            let v: Vec<f64> = cells
                .iter()
                .map(|c| c.parse().expect("stress cell"))
                .collect();
            out.push((
                v[0] as usize,
                v[1] as usize,
                [v[2], v[3], v[4], v[5], v[6], v[7]],
            ));
        } else if in_block && !cells.is_empty() {
            in_block = false;
        }
    }
    out
}

/// `*PRE-TENSION SECTION` on a structured hex bar cut at z = 50: the same holds, F, reference node and closed forms as
/// [`pretension_case`], no prototype (no tets). Mean axial stress over the integration points (equal cells, equal weights).
fn hex_bar_case(root: &Path) {
    let mesh = hex_bar(5.0);
    let n0 = mesh.nodes.len();
    // The section's cells: those whose top face (the max node z, grid values exact in binary) lies on z = Z_TIE.
    let top = |h: &[usize; 8]| {
        h.iter()
            .map(|&n| mesh.nodes[n].z.value())
            .fold(f64::MIN, f64::max)
    };
    let cells: Vec<usize> = (0..mesh.hexes.len())
        .filter(|&c| top(&mesh.hexes[c]) == Z_TIE)
        .collect();
    assert!(
        !cells.is_empty(),
        "no C3D8 cell has its top face on z = {Z_TIE}"
    );
    println!(
        "  {n0} nodes, {} C3D8, section = the top faces (S2) of the {} cells whose top z is {Z_TIE}",
        mesh.hexes.len(),
        cells.len()
    );
    let surface: String = cells.iter().map(|c| format!("{}, S2\n", c + 1)).collect();
    let reference = n0 + 1;
    let model = inp::Model {
        t_ref: Temperature::new(T_REF_K),
        materials: BTreeMap::from([("A".to_string(), steel())]),
        constraints: bar_bcs(&mesh),
        ..Default::default()
    };
    let temperature = vec![Temperature::new(T_REF_K); n0];
    let step = inp::Step::Static {
        body_force: [BodyForce::new(0.0); 3],
        temperature: &temperature,
    };
    let cards = format!(
        "*NODE, NSET=NALL\n{reference}, 0e0, 0e0, 0e0\n*SURFACE, NAME=SP, TYPE=ELEMENT\n{surface}*PRE-TENSION SECTION, SURFACE=SP, NODE={reference}\n0., 0., 1.\n"
    );
    let (_, text) = run_deck(
        &mesh,
        &model,
        &step,
        &cards,
        &format!(
            "*CLOAD\n{reference}, 1, {}\n*EL PRINT, ELSET=REGION1\nS\n",
            num(PRETENSION_N)
        ),
        &root.join("section"),
    )
    .expect("ccx *PRE-TENSION SECTION on C3D8");
    let u = mm(&dat::read(&text, n0 + 1)
        .expect("job.dat")
        .u
        .expect("U block"));
    let s = el_stresses(&text);
    assert_eq!(
        s.len(),
        8 * mesh.hexes.len(),
        "8 integration points per C3D8"
    );
    let want_s = PRETENSION_N / BAR_AREA_M2;
    let mean = s.iter().map(|r| r.2[2]).sum::<f64>() / s.len() as f64;
    let worst = s
        .iter()
        .map(|r| (r.2[2] - want_s).abs() / want_s)
        .fold(0.0_f64, f64::max);
    let open = u[n0][0] * 1e-3;
    let want_g = -PRETENSION_N * BAR_LEN_M / (E_PA * BAR_AREA_M2);
    println!(
        "CalculiX *PRE-TENSION SECTION (C3D8, undivided, normal +z, CLOAD +F on dof 1 of node {reference})"
    );
    println!(
        "    mean axial stress, Pa: {mean:.9e} vs closed form {want_s:.9e}: miss {:.3e}; worst integration point {worst:.3e} (relative)",
        rel(mean, want_s)
    );
    println!(
        "    section opening (reference node dof 1), m: {open:.9e} vs closed form {want_g:.9e}: miss {:.3e}; magnitude miss {:.3e} (the card's opening is positive for tension)",
        rel(open, want_g),
        rel(open.abs(), want_g.abs())
    );
}

fn pretension_case(order: ElementOrder, root: &Path) {
    let cut = cut_bar(5.0, order, &root.join("mesh"));
    let (n0, n) = (cut.whole.nodes.len(), cut.split.nodes.len());
    println!(
        "  {n0} nodes, {} tets, {} node pairs on the cut ({n} nodes after duplicating); g = dof {}",
        cut.split.tets.len(),
        cut.pairs.len(),
        3 * n
    );
    let temperature = vec![Temperature::new(T_REF_K); n];
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(T_REF_K),
        body_force: &vec![[BodyForce::new(0.0); 3]; n],
    };
    let fixed = bar_bcs(&cut.split);
    let materials = vec![steel(); cut.split.tets.len()];
    // The energy is U - Fg g, so the stationary stress is -Fg/A: the tension F/A needs Fg = -F (the gap g closes).
    let proto = solve_elastic_mpc(
        &cut.split,
        &materials,
        &loads,
        &fixed,
        &cut.rows(),
        &[-PRETENSION_N],
    )
    .expect("prototype pretension solve");
    let g = proto.g[0];
    let stress = element_stress(&cut.split, &materials, &loads, &proto.u).expect("stress");
    let (mut sum, mut vol, mut worst) = (0.0, 0.0, 0.0_f64);
    let want_s = PRETENSION_N / BAR_AREA_M2;
    for (t, s) in stress.iter().enumerate() {
        let v = tet_volume_mm3(&cut.split, &cut.split.tets[t]);
        sum += s[2].value() * v;
        vol += v;
        worst = worst.max((s[2].value() - want_s).abs() / want_s);
    }
    println!(
        "prototype (generalized load on g = -F: the energy is U - Fg g, stationary at stress -Fg/A, so tension F/A needs Fg = -F and g closes, g < 0)"
    );
    stop_flag("mean axial stress, Pa", sum / vol, want_s, proto.residual);
    println!("    worst element axial stress deviation from F/A: {worst:.3e} (relative)");
    stop_flag(
        "g, m",
        g,
        -PRETENSION_N * BAR_LEN_M / (E_PA * BAR_AREA_M2),
        proto.residual,
    );

    // CalculiX *EQUATION: the same rows, g the z dof of a reference node (CalculiX id n + 1), job.dat read with n + 1.
    let reference = n + 1;
    let model = inp::Model {
        t_ref: Temperature::new(T_REF_K),
        materials: BTreeMap::from([("A".to_string(), steel())]),
        constraints: fixed.clone(),
        ..Default::default()
    };
    let step = inp::Step::Static {
        body_force: [BodyForce::new(0.0); 3],
        temperature: &temperature,
    };
    let node_card = |id: usize| format!("*NODE, NSET=NALL\n{id}, 0e0, 0e0, 0e0\n");
    let eq_cards = format!(
        "{}*BOUNDARY\n{reference}, 1, 2\n{}",
        node_card(reference),
        cut.equations(reference)
    );
    let (_, text) = run_deck(
        &cut.split,
        &model,
        &step,
        &eq_cards,
        &format!("*CLOAD\n{reference}, 3, {}\n", num(-PRETENSION_N)),
        &root.join("eq"),
    )
    .expect("ccx *EQUATION");
    let eq = mm(&dat::read(&text, n + 1)
        .expect("job.dat")
        .u
        .expect("U block"));
    println!("CalculiX *EQUATION (same rows, g = z dof of node {reference}, CLOAD -F)");
    let mine = mm(&proto.u);
    println!(
        "    relative L2 u, prototype vs EQUATION: {:.3e}; g: {:.9e} m vs prototype {:.9e} m",
        rel_l2(&mine, &eq[..n]),
        eq[n][2] * 1e-3,
        g
    );

    // CalculiX *PRE-TENSION SECTION on the undivided mesh: the reference node's dof 1 carries F.
    let reference = n0 + 1;
    let model = inp::Model {
        constraints: bar_bcs(&cut.whole),
        ..model
    };
    let temperature = vec![Temperature::new(T_REF_K); n0];
    let step = inp::Step::Static {
        body_force: [BodyForce::new(0.0); 3],
        temperature: &temperature,
    };
    let section_cards = format!(
        "{}*SURFACE, NAME=SP, TYPE=ELEMENT\n{}*PRE-TENSION SECTION, SURFACE=SP, NODE={reference}\n0., 0., 1.\n",
        node_card(reference),
        cut.section_surface()
    );
    let (_, text) = run_deck(
        &cut.whole,
        &model,
        &step,
        &section_cards,
        &format!("*CLOAD\n{reference}, 1, {}\n", num(PRETENSION_N)),
        &root.join("section"),
    )
    .expect("ccx *PRE-TENSION SECTION");
    let sec = mm(&dat::read(&text, n0 + 1)
        .expect("job.dat")
        .u
        .expect("U block"));
    println!(
        "CalculiX *PRE-TENSION SECTION (undivided mesh, the lower elements' faces, normal +z away from them given, CLOAD +F on dof 1 of node {reference})"
    );
    // A section node prints once, so the prototype's lower and upper copies are each compared.
    let side = |pick_upper: bool| -> Vec<[f64; 3]> {
        let mut v = mine[..n0].to_vec();
        if pick_upper {
            for &(m, s) in &cut.pairs {
                v[m] = mine[s];
            }
        }
        v
    };
    println!(
        "    relative L2 u over the {n0} mesh nodes: prototype lower copy {:.3e}, upper copy {:.3e}",
        rel_l2(&side(false), &sec[..n0]),
        rel_l2(&side(true), &sec[..n0])
    );
    println!(
        "    reference node u (mm): {:.9e}, {:.9e}, {:.9e}; prototype g {:.9e} mm",
        sec[n0][0],
        sec[n0][1],
        sec[n0][2],
        g * 1e3
    );
}
