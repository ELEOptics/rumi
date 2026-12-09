//! R14 (roadmap row `materials-2`): every `rumi-materials` record names its source, its validity range and
//! an uncertainty for each value.
//!
//! oracle: property every record names its source, validity range and uncertainty (R14); and url
//! MIL-HDBK-5J (31 January 2003, public domain), section 3.6.2, for the 6061-T6 record's bounds: the last
//! digit of each value of Table 3.6.2.0(b1), p. 3-264 (E = 9.9e3 ksi, μ = 0.33, ω = 0.098 lb/in³), and
//! Figure 3.6.2.0, p. 3-273, whose minor grid is 0.1e-6 /°F for α, 2 Btu/(hr·ft·°F) for K and
//! 0.005 Btu/(lb·°F) for C, and whose curves over the record's range (32 °F to 140 °F) run from 12.50e-6 to
//! 12.82e-6 /°F (α), 85.7 to 90.6 (K) and 0.2029 to 0.2174 (C) about the values at 68 °F (12.6e-6, 87.5,
//! 0.2085), as the record's rustdoc and `tests/tolerances.rs` state them.

mod tolerances;

use rumi_core::Temperature;
use rumi_materials::{Material, Uncertainty, lookup, records};
use tolerances::CONVERSION_REL;

fn bounds(m: &Material) -> [(&'static str, Uncertainty); 6] {
    let u = m.uncertainty;
    [
        ("E", u.e),
        ("nu", u.nu),
        ("rho", u.rho),
        ("alpha", u.alpha),
        ("k", u.k),
        ("cp", u.cp),
    ]
}

#[test]
fn every_record_names_its_source_range_and_uncertainty() {
    assert!(!records().is_empty());
    for m in records() {
        assert!(!m.citation.trim().is_empty(), "{}: no source", m.name);
        assert!(
            m.valid.min <= m.valid.max,
            "{}: range {} K to {} K is reversed",
            m.name,
            m.valid.min.value(),
            m.valid.max.value()
        );
        for (what, bound) in bounds(m) {
            let rel = bound.rel.value();
            // A relative bound is a size: above zero (no value is known exactly) and below one (a
            // bound of 100% says nothing).
            assert!(
                rel.is_finite() && rel > 0.0 && rel < 1.0,
                "{}: the uncertainty of {what} is {rel}",
                m.name
            );
            assert!(
                !bound.basis.trim().is_empty(),
                "{}: the uncertainty of {what} does not say what it is made of",
                m.name
            );
        }
        // The record `lookup` returns is the one listed.
        assert_eq!(lookup(m.name, m.valid.min).as_ref(), Ok(m));
    }
}

#[test]
fn aluminium_6061_t6_bounds_come_from_the_handbook() {
    let m = lookup("6061-T6", Temperature::new(293.15)).unwrap();
    // Tabulated values: half a unit of the last digit given.
    // Figure values: one minor division of the grid (two careful readings agree within it) plus the
    // curve's largest departure from the 68 °F value over the record's range.
    // Density also drifts with temperature by 3 alpha dT (ADR-0072): alpha 12.6e-6 /F is 12.6e-6 x 1.8 /K,
    // and the range 0 C to 60 C lies at most 40 K from the 20 C (68 F) of the tabulated value.
    let want = [
        ("E", 0.05 / 9.9),
        ("nu", 0.005 / 0.33),
        ("rho", 0.0005 / 0.098 + 3.0 * (12.6e-6 * 1.8) * 40.0),
        ("alpha", (0.1 + (12.82 - 12.6)) / 12.6),
        ("k", (2.0 + (90.6 - 87.5)) / 87.5),
        ("cp", (0.005 + (0.2174 - 0.2085)) / 0.2085),
    ];
    for ((what, bound), (name, want)) in bounds(&m).into_iter().zip(want) {
        assert_eq!(what, name);
        let got = bound.rel.value();
        println!("{what}: {:.3}%  ({})", 100.0 * got, bound.basis);
        assert!(
            ((got - want) / want).abs() <= CONVERSION_REL,
            "{what}: {got}, want {want}"
        );
    }
}
