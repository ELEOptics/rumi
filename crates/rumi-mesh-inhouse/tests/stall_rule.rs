//! CR #3299 (spec E4-09, `improve`'s end tests): `improve` ends after a round that leaves more tets under
//! `IMPROVE_INSERT_BELOW` than before it and lifts the worst by less than `IMPROVE_STALL_GAIN`.
//!
//! `rumi-mesh-score`'s `tests/stall.rs` was written to prove it by running nist ftc_09 out of its CPU budget. Under the
//! thin-wall cap (CR #3414) that part no longer stalls, so this test proves the rule instead, with no clock.
//!
//! oracle: property of E4-09's four end tests. A pass ends when a round changes nothing, after `IMPROVE_PATIENCE` rounds in
//! a row with no gain, by the stall rule, or after `IMPROVE_MAX_ROUNDS`. One that ends in fewer rounds than the patience, on
//! a mesh that another pass still changes, ended by the stall rule. fixture `fixtures/step/thin/thin_plate.step`, a
//! 120 x 120 x 2 mm box (`thin_plate.geo`, Gmsh 4.15.2).

use std::path::PathBuf;

use rumi_core::tolerance::{GRADE_SLOPE, IMPORT_BOOLEAN, IMPROVE_PATIENCE, RESTORE_SPLIT_ROUNDS};
use rumi_core::units::Length;
use rumi_mesh_inhouse::{Spec, solid_surfaces};
use rumi_mesh_tet::{DEFAULT_RADIUS_EDGE, improve, recover_split, refine_frozen_graded};
use rumi_validate::BrepChecks;

const NODE_CAP: usize = 100_000;

/// Given the 2 mm plate at 90 mm, a wall under a thirtieth of the size, so the thin-wall cap leaves it alone and every
/// insertion adds bad tets; when `improve` runs on it as the in-house mesher calls it; then it ends in fewer rounds than its
/// patience, although improving the result again still inserts points.
#[test]
fn a_round_that_adds_bad_tets_and_hardly_lifts_the_worst_ends_improve() {
    let step =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/thin/thin_plate.step");
    let bytes = std::fs::read(step).expect("the fixture");
    let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("reads");
    let spec = Spec {
        max_edge: Length::new(90.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let surface = solid_surfaces(&model, &spec)
        .expect("the surface")
        .remove(0);
    let recovered = recover_split(&surface, &[], RESTORE_SPLIT_ROUNDS).expect("recovers");
    let bound = Length::new(90.0 * std::f64::consts::SQRT_2);
    let frozen = refine_frozen_graded(
        &recovered,
        DEFAULT_RADIUS_EDGE,
        bound,
        GRADE_SLOPE,
        NODE_CAP,
    )
    .expect("refines");

    let once = improve(&frozen.refined, NODE_CAP).expect("improves");
    assert!(
        once.ops.rounds < IMPROVE_PATIENCE,
        "improve ran {} rounds: the stall rule did not end it ({:?})",
        once.ops.rounds,
        once.ops
    );
    let again = improve(&once.refined, NODE_CAP).expect("improves again");
    assert!(
        again.ops.inserted > 0,
        "nothing was left to do, so the pass did not end by the stall rule: {:?}",
        again.ops
    );
    println!("first pass {:?}\nsecond pass {:?}", once.ops, again.ops);
}
