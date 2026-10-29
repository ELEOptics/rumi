//! Plan #1220 O2: `tetrahedralize` returns a mesh that passes `rumi-validate` and is the Delaunay
//! tetrahedralization of its input. The M2 walking-skeleton case: uniform random points.
//!
//! oracle: property the Delaunay lemma (Cheng, Dey and Shewchuk 2012, ch. 4) with `rumi-validate`'s
//! checkers; the check is `common::check_delaunay`, itself tested against closed-form sets.

mod common;

use proptest::prelude::*;
use proptest::test_runner::{RngAlgorithm, TestRng};
use rumi_core::{Length, Point3};
use rumi_mesh_tet::tetrahedralize;
use rumi_validate::Validate;

/// The seeds of the uniform random sets.
const SEEDS: [u8; 3] = [1, 2, 3];
/// Points per set.
const COUNT: usize = 1000;
/// The cube the points fill, in mm, per axis.
const EXTENT: f64 = 50.0;

fn uniform(seed: u8, count: usize) -> Vec<Point3> {
    let mut rng = TestRng::from_seed(RngAlgorithm::ChaCha, &[seed; 32]);
    let mut coord = || Length::new(rng.random_range(0.0..EXTENT));
    (0..count)
        .map(|_| Point3 {
            x: coord(),
            y: coord(),
            z: coord(),
        })
        .collect()
}

#[test]
#[ignore = "#1232: tetrahedralize is not implemented until M2's last item"]
fn uniform_random_is_delaunay() {
    for seed in SEEDS {
        let points = uniform(seed, COUNT);
        let mesh = tetrahedralize(&points).expect("1000 uniform random points mesh");
        let report = mesh.validate();
        assert!(report.is_pass(), "seed {seed}: {:?}", report.violations());
        common::check_delaunay(&points, &mesh).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    }
}
