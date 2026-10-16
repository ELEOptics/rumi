//! O4 of plan #774: in a debug build a mutating `rumi-brep` operation runs the `rumi-validate` checks and
//! panics naming the failed check; the same operation on a valid B-rep does not (ADR-0026).
//!
//! oracle: spec CLAUDE.md Invariants (debug builds run the checkers after every mutating operation), ADR-0026

#![cfg(debug_assertions)]

mod fixtures;

use std::panic::{AssertUnwindSafe, catch_unwind};

use fixtures::{Defect, unit_box_with};
use rumi_core::tolerance::BREP_DEFAULT;
use rumi_core::units::Length;
use rumi_validate::BrepChecks;

#[test]
fn debug_build_checks_after_mutation() {
    let mut brep = unit_box_with(Defect::None, BrepChecks);
    let id = brep.edges()[0].vertices[1];
    let p = brep.vertex(id).point;

    // A move within the vertex's tolerance leaves a valid B-rep: no panic.
    let mut near = p;
    near.x = Length::new(p.x.value() + 0.1 * BREP_DEFAULT.length().value());
    brep.move_vertex(id, near);

    // A move of 10 x the tolerance opens a gap: the hook panics and names the first failed check.
    let mut far = p;
    far.x = Length::new(p.x.value() + 10.0 * BREP_DEFAULT.length().value());
    let err = catch_unwind(AssertUnwindSafe(|| brep.move_vertex(id, far)))
        .expect_err("a mutation that fails a check panics in a debug build");
    let msg = err
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    assert!(msg.contains("loop-closure"), "panic message: {msg}");
}

#[test]
fn debug_build_checks_after_build() {
    // oracle: spec E1-06 Operations that mutate (`build()` is a mutating operation).
    let err = catch_unwind(|| unit_box_with(Defect::OpenLoop, BrepChecks))
        .expect_err("a build that fails a check panics in a debug build");
    let msg = err
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    assert!(msg.contains("loop-closure"), "panic message: {msg}");
}

#[test]
fn panic_message_follows_the_spec() {
    // oracle: spec E1-06 Operations that mutate (`brep check <check> failed at <site>: <detail>`).
    let mut brep = unit_box_with(Defect::None, BrepChecks);
    let id = brep.edges()[0].vertices[1];
    let mut far = brep.vertex(id).point;
    far.x = Length::new(far.x.value() + 10.0 * BREP_DEFAULT.length().value());
    let err = catch_unwind(AssertUnwindSafe(|| brep.move_vertex(id, far)))
        .expect_err("a mutation that fails a check panics in a debug build");
    let msg = err
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    assert!(
        msg.contains("brep check loop-closure failed at "),
        "panic message: {msg}"
    );
}
