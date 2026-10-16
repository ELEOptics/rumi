//! Allocation budget of evaluation (spec E1-05: O(p^2) work, "no allocation beyond small `Vec`s").
//!
//! A counting global allocator adds the bytes each allocation requests to a thread-local counter, so
//! the tests running in parallel do not see each other's. `const` init keeps the counter free of lazy
//! initialisation, which would allocate inside the allocator.

use rumi_core::units::{Length, Param, Point3};
use rumi_nurbs::{Curve3D, Surface};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static BYTES: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call forwards to `System` unchanged; the counter is a `Cell` touched only by this thread.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        BYTES.with(|b| b.set(b.get() + layout.size()));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        BYTES.with(|b| b.set(b.get() + new_size));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Bytes requested while `f` runs on this thread.
fn bytes_in<T>(f: impl FnOnce() -> T) -> usize {
    let before = BYTES.with(Cell::get);
    let out = f();
    std::hint::black_box(out);
    BYTES.with(Cell::get) - before
}

fn p(v: f64) -> Param {
    Param::new(v)
}

fn pt(x: f64, y: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(0.0),
    }
}

/// Clamped uniform knots on `[0, 1]` for `n` points of degree `degree`.
fn clamped(n: usize, degree: usize) -> Vec<Param> {
    let spans = n - degree;
    (0..n + degree + 1)
        .map(|i| p(i.saturating_sub(degree).min(spans) as f64 / spans as f64))
        .collect()
}

#[test]
fn curve_evaluation_allocates_independent_of_n() {
    // oracle: spec E1-05 budget; metamorphic: n = 8 vs 1024 points allocate the same bytes
    let bytes = |n: usize| {
        let pts = (0..n).map(|i| pt(i as f64, (i * i) as f64)).collect();
        let c = Curve3D::new(3, clamped(n, 3), pts, None).unwrap();
        bytes_in(|| c.derivatives(p(0.5), 2).unwrap())
    };
    assert_eq!(bytes(8), bytes(1024));
}

#[test]
#[ignore = "#769: surface evaluation still copies the whole net per call"]
fn surface_evaluation_allocates_independent_of_net() {
    // oracle: spec E1-05 budget; metamorphic: 8 x 8 vs 64 x 64 points allocate the same bytes
    let bytes = |n: usize| {
        let net = (0..n)
            .map(|i| (0..n).map(|j| pt(i as f64, j as f64)).collect())
            .collect();
        let s = Surface::new(3, 3, clamped(n, 3), clamped(n, 3), net, None).unwrap();
        bytes_in(|| s.partials(p(0.5), p(0.5), 2).unwrap())
    };
    assert_eq!(bytes(8), bytes(64));
}
