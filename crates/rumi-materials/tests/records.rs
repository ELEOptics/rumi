//! ADR-0073 (the user's answers of 2026-12-09): records the complete `Material` cannot hold. A `Record` holds each
//! value its source gives with a bound, none other; asking it for a missing value is an error naming the material,
//! the value and why; ZERODUR's and ULE's expansion is the makers' band about zero, an absolute bound; every complete
//! `Material` is a `Record` unchanged.
//!
//! oracle: url the makers' sheets as each record's citation names them, values copied as printed: SCHOTT ZERODUR
//! (08/2024) Table 1 class bounds 0.100, 0.050, 0.020, 0.010, 0.007 ppm/K over 0-50 C and Table 3 E 90.3 GPa, nu 0.24,
//! rho 2.53 g/cm^3, lambda 1.46 W/(m K), cp 0.80 J/(g K); Corning ULE 7972 (16 August 2006) 0 +- 30 ppb/C over 5-35 C,
//! E 67.6 GPa, nu 0.17, rho 2.21 g/cm^3, K 1.31, cp 767 J/(kg C); Ulbrich 416 (rev. 6.1.2015) 7.80 g/cm^3,
//! 200 x10^3 MPa, 24.9 W/(m K), 0.460 J/(g C), 9.90 um/(m C) over 0-100 C, and Swiss Steel 416 (2021) 7.6 g/cm^3,
//! 205,000 MPa, 25.1 W/(m C); 3M 2216 B/A Gray (August 2005) 0.228 Btu ft/(ft^2 h F) and 102 x10^-6 /C over 0-40 C;
//! Dow 93-500 (2017) specific gravity 1.03 and 300 ppm/C; and property ADR-0073 (each held value bounded, each
//! missing value named, the complete records unchanged)

mod tolerances;

use rumi_core::Temperature;
use rumi_materials::{CteBound, Record, all_records, lookup, lookup_record, records};
use tolerances::CONVERSION_REL;

fn close(what: &str, got: f64, want: f64) {
    assert!(
        (got - want).abs() <= CONVERSION_REL * want.abs(),
        "{what}: got {got}, the sheet gives {want}"
    );
}

/// W/(m K) per Btu ft/(ft^2 h F): 1055.05585262 J / (3600 s 0.3048 m (5/9) K), NIST SP 811 appendix B.
const W_MK_PER_BTU_FT_FT2_H_F: f64 = 1_055.055_852_62 / (3600.0 * 0.3048 / 1.8);

#[test]
fn every_record_bounds_each_value_it_holds_and_names_each_it_lacks() {
    let all = all_records();
    assert_eq!(
        all.len(),
        records().len() + 9,
        "the complete records and nine others"
    );
    for r in &all {
        assert!(!r.citation.trim().is_empty(), "{}: no source", r.name);
        assert!(r.valid.min <= r.valid.max, "{}: a reversed range", r.name);
        let u = r.uncertainty;
        let held = [
            ("E", r.e.is_some(), u.e),
            ("nu", r.nu.is_some(), u.nu),
            ("rho", r.rho.is_some(), u.rho),
            ("k", r.k.is_some(), u.k),
            ("cp", r.cp.is_some(), u.cp),
        ];
        for (what, has, bound) in held {
            assert_eq!(has, bound.is_some(), "{}: {what} and its bound", r.name);
            if let Some(b) = bound {
                let rel = b.rel.value();
                assert!(
                    rel.is_finite() && rel > 0.0 && rel < 1.0,
                    "{}: {what} bound {rel}",
                    r.name
                );
                assert!(
                    !b.basis.trim().is_empty(),
                    "{}: {what} bound has no basis",
                    r.name
                );
            }
        }
        assert_eq!(
            r.alpha.is_some(),
            u.alpha.is_some(),
            "{}: alpha and its bound",
            r.name
        );
        match u.alpha {
            Some(CteBound::Relative(b)) => {
                let rel = b.rel.value();
                assert!(
                    rel.is_finite() && rel > 0.0 && rel < 1.0,
                    "{}: alpha bound {rel}",
                    r.name
                );
            }
            Some(CteBound::Absolute { bound, basis }) => {
                assert!(
                    bound.value().is_finite() && bound.value() > 0.0,
                    "{}: band {bound:?}",
                    r.name
                );
                assert_eq!(
                    r.alpha.map(|a| a.value()),
                    Some(0.0),
                    "{}: a band is about zero",
                    r.name
                );
                assert!(
                    !basis.trim().is_empty(),
                    "{}: alpha band has no basis",
                    r.name
                );
            }
            None => {}
        }
        let lacks = [
            r.e.is_none(),
            r.nu.is_none(),
            r.rho.is_none(),
            r.alpha.is_none(),
            r.k.is_none(),
            r.cp.is_none(),
        ]
        .contains(&true);
        assert_eq!(
            lacks,
            !r.missing.trim().is_empty(),
            "{}: `missing` says why iff a value is missing",
            r.name
        );
    }
}

#[test]
fn every_record_has_its_own_name() {
    let all = all_records();
    let mut names: Vec<&str> = all.iter().map(|r| r.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names.len(),
        all.len(),
        "a name shared by two records: the first would hide the second"
    );
}

#[test]
fn every_complete_material_is_a_record_unchanged() {
    for m in records() {
        let r = lookup_record(m.name, m.valid.min).expect("a complete record is a record");
        assert_eq!(r, Record::from(m));
        assert_eq!(
            (
                r.e().unwrap(),
                r.nu().unwrap(),
                r.rho().unwrap(),
                r.alpha().unwrap(),
                r.k().unwrap(),
                r.cp().unwrap()
            ),
            (m.e, m.nu, m.rho, m.alpha, m.k, m.cp),
            "{}",
            m.name
        );
        assert_eq!(
            r.uncertainty.alpha,
            Some(CteBound::Relative(m.uncertainty.alpha))
        );
    }
}

#[test]
fn the_low_expansion_records_are_the_sheets_with_the_band_as_alpha_bound() {
    let at = Temperature::new(293.15);
    for (class, band) in [
        ("2", 0.100),
        ("1", 0.050),
        ("0", 0.020),
        ("0 Special", 0.010),
        ("0 Extreme", 0.007),
    ] {
        let r = lookup_record(&format!("ZERODUR class {class}"), at).unwrap();
        close("E", r.e().unwrap().value(), 90.3e9);
        close("nu", r.nu().unwrap().value(), 0.24);
        close("rho", r.rho().unwrap().value(), 2.53e3);
        close("k", r.k().unwrap().value(), 1.46);
        close("cp", r.cp().unwrap().value(), 0.80e3);
        assert_eq!(r.alpha().unwrap().value(), 0.0);
        let Some(CteBound::Absolute { bound, .. }) = r.uncertainty.alpha else {
            panic!("{}: not a band", r.name)
        };
        close("band", bound.value(), band * 1e-6);
        assert_eq!((r.valid.min.value(), r.valid.max.value()), (273.15, 323.15));
    }
    let r = lookup_record("ULE 7972", Temperature::new(298.15)).unwrap();
    close("E", r.e().unwrap().value(), 67.6e9);
    close("nu", r.nu().unwrap().value(), 0.17);
    close("rho", r.rho().unwrap().value(), 2.21e3);
    close("k", r.k().unwrap().value(), 1.31);
    close("cp", r.cp().unwrap().value(), 767.0);
    let Some(CteBound::Absolute { bound, .. }) = r.uncertainty.alpha else {
        panic!("ULE: not a band")
    };
    close("band", bound.value(), 30e-9);
    assert_eq!((r.valid.min.value(), r.valid.max.value()), (278.15, 308.15));
    lookup_record("ULE 7972", Temperature::new(273.15)).expect_err("0 C is outside 5-35 C");
}

#[test]
fn the_partial_records_hold_the_sheets_values_and_nothing_else() {
    let r = lookup_record("416", Temperature::new(293.15)).unwrap();
    close("E", r.e().unwrap().value(), 200e9);
    close("rho", r.rho().unwrap().value(), 7.80e3);
    close("alpha", r.alpha().unwrap().value(), 9.90e-6);
    close("k", r.k().unwrap().value(), 24.9);
    close("cp", r.cp().unwrap().value(), 460.0);
    assert!(r.nu.is_none());
    // The spread to Swiss Steel's 205 GPa and 7.6 g/cm^3, and 25.1 W/(m C), lies within each bound.
    assert!((205.0 - 200.0) / 200.0 <= r.uncertainty.e.unwrap().rel.value());
    assert!((7.80 - 7.6) / 7.80 <= r.uncertainty.rho.unwrap().rel.value());
    assert!((25.1 - 24.9) / 24.9 <= r.uncertainty.k.unwrap().rel.value());

    let r = lookup_record("2216 Gray", Temperature::new(293.15)).unwrap();
    close("alpha", r.alpha().unwrap().value(), 102e-6);
    close("k", r.k().unwrap().value(), 0.228 * W_MK_PER_BTU_FT_FT2_H_F);
    assert!(r.e.is_none() && r.nu.is_none() && r.rho.is_none() && r.cp.is_none());

    let r = lookup_record("93-500", Temperature::new(293.15)).unwrap();
    close("rho", r.rho().unwrap().value(), 1.03e3);
    close("alpha", r.alpha().unwrap().value(), 300e-6);
    assert!(r.e.is_none() && r.nu.is_none() && r.k.is_none() && r.cp.is_none());
}

#[test]
fn a_missing_value_is_refused_naming_the_material_the_value_and_why() {
    let r = lookup_record("416", Temperature::new(293.15)).unwrap();
    let e = r.nu().expect_err("416 has no Poisson's ratio").to_string();
    println!("{e}");
    for part in ["416", "Poisson's ratio", "Ulbrich", "Swiss Steel"] {
        assert!(e.contains(part), "lacks {part}: {e}");
    }
    let e = lookup_record("2216 Gray", Temperature::new(293.15))
        .unwrap()
        .e()
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("2216 Gray") && e.contains("Young's modulus") && e.contains("shear modulus"),
        "{e}"
    );
}

#[test]
fn lookup_points_a_record_it_cannot_return_at_lookup_record() {
    for name in ["416", "ZERODUR class 0", "ULE 7972"] {
        let e = lookup(name, Temperature::new(298.15))
            .expect_err("not a complete Material")
            .to_string();
        assert!(e.contains(name) && e.contains("lookup_record"), "{e}");
    }
    let e = lookup_record("ZERODUR class 3", Temperature::new(293.15))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("ZERODUR class 3")
            && e.contains("ZERODUR class 0 Extreme")
            && e.contains("6061-T6"),
        "{e}"
    );
}
