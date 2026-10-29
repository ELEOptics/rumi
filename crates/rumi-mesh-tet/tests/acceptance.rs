//! Plan #1220 O2: `tetrahedralize` returns a mesh that passes `rumi-validate` and is the Delaunay
//! tetrahedralization of its input. The M2 walking-skeleton case: uniform random points.
//!
//! oracle: property the Delaunay lemma (Cheng, Dey and Shewchuk 2012, ch. 4) with `rumi-validate`'s
//! checkers; the check is `common::check_delaunay`, itself tested against closed-form sets.

mod common;

use proptest::prelude::*;
use proptest::test_runner::{RngAlgorithm, TestRng};
use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Length, Point3};
use rumi_mesh_tet::{TetError, tetrahedralize};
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
fn uniform_random_is_delaunay() {
    for seed in SEEDS {
        let points = uniform(seed, COUNT);
        let mesh = tetrahedralize(&points).expect("1000 uniform random points mesh");
        let report = mesh.validate();
        assert!(report.is_pass(), "seed {seed}: {:?}", report.violations());
        common::check_delaunay(&points, &mesh).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    }
}

fn pt(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// Meshes `points` and asserts the mesh passes `rumi-validate` and the Delaunay check.
fn assert_delaunay(name: &str, points: &[Point3]) {
    let mesh = tetrahedralize(points).unwrap_or_else(|e| panic!("{name}: {e}"));
    let report = mesh.validate();
    assert!(report.is_pass(), "{name}: {:?}", report.violations());
    common::check_delaunay(points, &mesh).unwrap_or_else(|e| panic!("{name}: {e}"));
}

/// A 6 x 6 x 6 lattice at 2 mm: thousands of cospherical and coplanar quadruples.
#[test]
#[ignore = "#1235: the cavity test needs insphere_sos for cospherical sets (grid)"]
fn grid_is_delaunay() {
    let mut points = Vec::new();
    for i in 0..6 {
        for j in 0..6 {
            for k in 0..6 {
                points.push(pt(2.0 * i as f64, 2.0 * j as f64, 2.0 * k as f64));
            }
        }
    }
    assert_delaunay("grid", &points);
}

/// Every integer point on the sphere x^2 + y^2 + z^2 = 25 (mm): exactly cospherical, so every quadruple
/// is `Zero` for `insphere`.
#[test]
#[ignore = "#1235: the cavity test needs insphere_sos for cospherical sets (sphere)"]
fn sphere_is_delaunay() {
    let mut points = Vec::new();
    for x in -5i32..=5 {
        for y in -5i32..=5 {
            for z in -5i32..=5 {
                if x * x + y * y + z * z == 25 {
                    points.push(pt(f64::from(x), f64::from(y), f64::from(z)));
                }
            }
        }
    }
    assert_delaunay("sphere", &points);
}

/// The eight corners of a cube and its centre: the corners are all cospherical and many are coplanar.
#[test]
#[ignore = "#1235: the cavity test needs insphere_sos for cospherical sets (cube with centre)"]
fn cube_with_centre_is_delaunay() {
    let mut points = Vec::new();
    for x in [0.0, 10.0] {
        for y in [0.0, 10.0] {
            for z in [0.0, 10.0] {
                points.push(pt(x, y, z));
            }
        }
    }
    points.push(pt(5.0, 5.0, 5.0));
    assert_delaunay("cube with centre", &points);
}

#[test]
#[ignore = "#1234: the typed refusals are not written yet"]
fn refusals_are_typed() {
    // Two points within COINCIDENT: indices 1 and 3.
    let near = COINCIDENT.length().value() * 0.5;
    let coincident = [
        pt(0.0, 0.0, 0.0),
        pt(1.0, 0.0, 0.0),
        pt(0.0, 1.0, 0.0),
        pt(1.0 + near, 0.0, 0.0),
        pt(0.0, 0.0, 1.0),
    ];
    assert_eq!(
        tetrahedralize(&coincident).unwrap_err(),
        TetError::Coincident { a: 1, b: 3 }
    );
    // Fewer than four points.
    let three = [pt(0.0, 0.0, 0.0), pt(1.0, 0.0, 0.0), pt(0.0, 1.0, 0.0)];
    assert_eq!(tetrahedralize(&three).unwrap_err(), TetError::TooFewPoints);
    // A coplanar set (z = 0), more than four points.
    let flat = [
        pt(0.0, 0.0, 0.0),
        pt(1.0, 0.0, 0.0),
        pt(0.0, 1.0, 0.0),
        pt(1.0, 1.0, 0.0),
        pt(0.5, 0.25, 0.0),
    ];
    assert_eq!(tetrahedralize(&flat).unwrap_err(), TetError::Coplanar);
}
