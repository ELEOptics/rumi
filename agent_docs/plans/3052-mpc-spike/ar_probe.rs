//! Plan #3052 probe (spike, scratch only): the elimination of `mpc.patch` on systems solved by hand.
//!
//! oracle: closed-form two springs in series, hand-solved (comments on each test); and, for the merged
//! path, `rumi_fem::solve_elastic_with` and `solve_conduction_with` (reference: with no constraint row the
//! prototype's solve is the merged one).
//!
//! A record, not a gate: each check prints its error. The assertion bound `PROBE_REL` is the probe's own
//! (relative, dimensionless): the hand solutions are rational numbers in the stiffnesses, and the
//! elimination plus a sparse Cholesky of at most 3 unknowns is exact to a few ulp, so 1e-12 leaves two
//! orders of margin and still fails on any wrong row, sign or missing term.
//!
//! Run through the scratch copy that `mpc.patch` is applied to:
//! `cargo test -p rumi-ccx --test ar_probe -- --nocapture`.

use std::collections::BTreeMap;

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_fem::{
    ElasticMaterial, Loads, MpcRow, solve_conduction_mpc, solve_conduction_with, solve_elastic_mpc,
    solve_elastic_with, solve_reduced,
};
use rumi_mesh::{Axis, VolumeMesh};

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

fn max_abs_diff(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f64::max)
}

/// With no constraint row the prototype's solves are the merged ones: the cube hanging from its z = 0 face
/// under a body force, and conducting between 300 K and 400 K.
#[test]
fn with_no_rows_the_prototype_is_the_merged_solve() {
    let mesh = cube();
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
        solve_elastic_with(&mesh, &[mat; 6], &loads, &fixed, &Default::default()).expect("merged");
    let proto = solve_elastic_mpc(&mesh, &[mat; 6], &loads, &fixed, &[], &[]).expect("mpc");
    let flat = |u: &[[Length; 3]]| u.iter().flatten().map(|l| l.m()).collect::<Vec<_>>();
    let scale = flat(&merged).iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    let err = max_abs_diff(&flat(&merged), &flat(&proto.u)) / scale;
    println!("elastic, no rows: max |u_mpc - u_merged| / max |u| = {err:.3e}");
    assert!(err < PROBE_REL);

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
    let merged_t = solve_conduction_with(&mesh, &k, &source, &fixed_t, &[]).expect("merged");
    let proto_t = solve_conduction_mpc(&mesh, &k, &source, &fixed_t, &[], &[]).expect("mpc");
    let flat_t = |t: &[Temperature]| t.iter().map(|t| t.value()).collect::<Vec<_>>();
    let err_t = max_abs_diff(
        &flat_t(&merged_t.temperature),
        &flat_t(&proto_t.temperature),
    );
    println!("conduction, no rows: max |T_mpc - T_merged| = {err_t:.3e} K");
    assert!(err_t < PROBE_REL * 400.0);
}
