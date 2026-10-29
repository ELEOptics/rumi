//! Throughput and the Gmsh comparison input (plan #1220 O3).
//!
//! `cargo run --release -p rumi-mesh-tet --example random_points -- <n> <seed> <out-dir>` meshes `n`
//! uniform random points in a 50 mm cube, writes `points.txt` (one `x y z` per line) and `tets.txt`
//! (four 0-based point indices per line), and prints `points <n> tets <m> seconds <s> tets/min <r>`.
//! The seconds cover `tetrahedralize` only. The Gmsh comparison is in the crate README.

use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use proptest::prelude::RngExt;
use proptest::test_runner::{RngAlgorithm, TestRng};
use rumi_core::{Length, Point3};
use rumi_mesh_tet::tetrahedralize;

/// The cube the points fill, in mm, per axis (as `tests/acceptance.rs`).
const EXTENT: f64 = 50.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [n, seed, out] = args.as_slice() else {
        eprintln!("usage: random_points <n> <seed> <out-dir>");
        std::process::exit(2);
    };
    let n: usize = n.parse().expect("<n> is a count");
    let seed: u64 = seed.parse().expect("<seed> is an integer");
    let mut key = [0u8; 32];
    for (i, b) in key.iter_mut().enumerate() {
        *b = seed.to_le_bytes()[i % 8];
    }
    let mut rng = TestRng::from_seed(RngAlgorithm::ChaCha, &key);
    let mut coord = || Length::new(rng.random_range(0.0..EXTENT));
    let points: Vec<Point3> = (0..n)
        .map(|_| Point3 {
            x: coord(),
            y: coord(),
            z: coord(),
        })
        .collect();

    let start = Instant::now();
    let mesh = tetrahedralize(&points).expect("uniform random points mesh");
    let seconds = start.elapsed().as_secs_f64();

    let mut pts = String::new();
    for p in &points {
        // `{:?}` prints the shortest string that parses back to the same f64.
        writeln!(pts, "{:?} {:?} {:?}", p.x.value(), p.y.value(), p.z.value()).unwrap();
    }
    let mut tets = String::new();
    for t in &mesh.tets {
        writeln!(tets, "{} {} {} {}", t[0], t[1], t[2], t[3]).unwrap();
    }
    let out = Path::new(out);
    std::fs::create_dir_all(out).expect("create out-dir");
    std::fs::write(out.join("points.txt"), pts).expect("write points.txt");
    std::fs::write(out.join("tets.txt"), tets).expect("write tets.txt");

    let m = mesh.tets.len();
    println!(
        "points {n} tets {m} seconds {seconds:.3} tets/min {:.0}",
        m as f64 / seconds * 60.0
    );
}
