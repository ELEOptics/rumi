//! The bounds of the records from makers' data sheets and handbooks (ADR-0069; user's follow-ups of
//! 2026-12-08) come from their sources' digits, as `tests/uncertainty.rs` checks 6061-T6's against
//! MIL-HDBK-5J: half a unit of the last digit given, plus the maker's stated accuracy, plus the spread
//! between sources or editions, plus a curve's drift over the record's range where the source draws one,
//! plus 3·α·ΔT on ρ for the volume change across the range.
//!
//! oracle: url the sheets each record's `citation` names, with the digits written out below: SCHOTT
//! N-BK7 (01-Dec-2023) and TIE-31 (October 2018, sections 2 and 8, Fig. 6 read off its vector paths);
//! Corning HPFS 7980 (February 2014 and 30 September 2003); Mersen Boostec SiC (brochure p. 8, expansion
//! and conductivity sheets of December 2019, curves read off their vector paths); Materion DS-HPP-611
//! (4.9.2024) and TB-HPP-319 (2.6.2024); TIMET TMC-0150 Table 2 and ATI's Ti-6Al-4V Grade 5 sheet
//! (1/31/2012); Special Metals SMC-031, Aperam Invar (June 2012) and Ledbetter and Reed, J. Phys. Chem.
//! Ref. Data 2, 531 (1973), Fig. 8; Cleveland-Cliffs 304/304L (May 2021), Atlas Steels' handbook
//! (12/08/2021), DEW 1.4301 and the Euro Inox/SCI Design Manual, 3rd edition (2006).

mod tolerances;

use rumi_core::Temperature;
use rumi_materials::{Material, Uncertainty, lookup};
use tolerances::CONVERSION_REL;

/// J/(kg·K) per Btu/(lb·°F), exact (the International Table Btu and calorie: 1 cal/(g·°C) = 1
/// Btu/(lb·°F) = 4186.8 J/(kg·K)).
const J_KGK_PER_BTU_LB_F: f64 = 4186.8;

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

/// The record `name` at `t` kelvin has the bounds `want`, in the order of `bounds`.
fn assert_bounds(name: &str, t: f64, want: [(&str, f64); 6]) {
    let m = lookup(name, Temperature::new(t)).unwrap();
    for ((what, bound), (label, want)) in bounds(&m).into_iter().zip(want) {
        assert_eq!(what, label);
        let got = bound.rel.value();
        println!("{name} {what}: {:.3}%  ({})", 100.0 * got, bound.basis);
        assert!(
            ((got - want) / want).abs() <= CONVERSION_REL,
            "{name} {what}: {got}, want {want}"
        );
    }
}

#[test]
fn n_bk7_bounds_come_from_the_sheets() {
    // E: TIE-31's ±2% plus half the last digit of 82 ×10³ N/mm². ρ: 3α·50 K from 20 °C to either end of
    // −30 °C to +70 °C. k: TIE-31's ±5% at 90 °C, half the last digit of 1.114, and Fig. 6's N-BK7 curve
    // from 1.111 at 243.15 K to 1.173 at its end (317 K).
    assert_bounds(
        "N-BK7",
        293.15,
        [
            ("E", 0.02 + 0.5 / 82.0),
            ("nu", 0.0005 / 0.206),
            ("rho", 0.005 / 2.51 + 3.0 * 7.1e-6 * 50.0),
            ("alpha", 0.05 / 7.1),
            ("k", 0.05 + 0.0005 / 1.114 + (1.173 - 1.111) / 1.173),
            ("cp", 0.0005 / 0.858),
        ],
    );
}

#[test]
fn corning_7980_bounds_come_from_the_sheets() {
    // 2014 against 2003: E 73 against 72.7 GPa, ρ 2.20 against 2.201 g/cm³, k 1.38 against 1.30 W/(m·K);
    // ν, α and cp agree or are in one edition only. ρ: 3α·20 K from 25 °C to either end of 5–35 °C.
    assert_bounds(
        "Corning 7980",
        293.15,
        [
            ("E", (0.3 + 0.5) / 73.0),
            ("nu", 0.005 / 0.16),
            ("rho", (0.001 + 0.005) / 2.20 + 3.0 * 0.52e-6 * 20.0),
            ("alpha", 0.005 / 0.52),
            ("k", (0.08 + 0.005) / 1.38),
            ("cp", 0.0005 / 0.770),
        ],
    );
}

#[test]
fn boostec_sic_bounds_come_from_the_sheets() {
    // The 2019 curves read at 283.15 K and 303.15 K: instantaneous CTE 2.201 to 2.328 ×10⁻⁶ /K, k 184.7
    // to 180.3 W/(m·K), cp 660.3 to 676.9 J/(kg·K), each added to half the brochure's last digit.
    assert_bounds(
        "Boostec SiC",
        293.15,
        [
            ("E", 5.0 / 420.0),
            ("nu", 0.005 / 0.16),
            ("rho", 0.005 / 3.15 + 3.0 * 2.2e-6 * 10.0),
            ("alpha", (0.05 + (2.328 - 2.201)) / 2.2),
            ("k", (5.0 + (184.7 - 180.3)) / 180.0),
            ("cp", (5.0 + (676.9 - 660.3)) / 680.0),
        ],
    );
}

#[test]
fn i_220_h_bounds_come_from_the_sheets() {
    // cp: DS-HPP-611's US column, 0.46 Btu/(lb·°F) (TB-HPP-319: 0.46 cal/(g·°C) at room temperature),
    // against its SI 1.95 J/(g·°C). ρ: 3α·75 K across 25–100 °C.
    assert_bounds(
        "I-220-H",
        298.15,
        [
            ("E", 5.0 / 290.0),
            ("nu", 0.005 / 0.02),
            ("rho", 0.005 / 1.85 + 3.0 * 11.3e-6 * 75.0),
            ("alpha", 0.05 / 11.3),
            ("k", 0.5 / 216.0),
            ("cp", (1.95e3 - 0.46 * J_KGK_PER_BTU_LB_F) / 1.95e3),
        ],
    );
}

#[test]
fn ti_6al_4v_annealed_bounds_come_from_the_sheets() {
    // E: half of TIMET's 107–122 GPa plus half the last digit. ρ: ATI's 0.160 lb/in³ = 4.43 g/cm³
    // against TIMET's 4.42, and 3α·78 K from 22 °C to 100 °C. k, cp: the line from 20 °C to the sheet's
    // next point (10.6 W/(m·K) at 315 °C, 0.670 J/(g·K) at 425 °C), taken to 100 °C; cp's US column
    // 0.140 Btu/(lb·°F) against its SI 0.580 J/(g·K).
    assert_bounds(
        "Ti-6Al-4V annealed",
        293.15,
        [
            ("E", (7.5 + 0.5) / 114.5),
            ("nu", 0.005 / 0.31),
            ("rho", (4.43 - 4.42 + 0.005) / 4.42 + 3.0 * 9.0e-6 * 78.0),
            ("alpha", 0.05 / 9.0),
            ("k", (0.05 + (10.6 - 6.6) * 80.0 / 295.0) / 6.6),
            (
                "cp",
                (0.140 * J_KGK_PER_BTU_LB_F - 580.0 + (670.0 - 580.0) * 80.0 / 405.0) / 580.0,
            ),
        ],
    );
}

#[test]
fn invar_36_bounds_come_from_the_sheets() {
    // ν: Ledbetter and Reed's Fig. 8 puts annealed Fe-36Ni between 0.24 and 0.33, read to ±0.005. ρ and
    // k: NILO against Aperam (8.11 against 8.13 g/cm³, 10.0 against 10.5 W/(m·K)); ρ adds 3α·80 K.
    assert_bounds(
        "Invar 36",
        293.15,
        [
            ("E", 5.0 / 140.0),
            ("nu", (0.33 - 0.28 + 0.005) / 0.28),
            ("rho", (8.13 - 8.11 + 0.005) / 8.11 + 3.0 * 1.5e-6 * 80.0),
            ("alpha", 0.05 / 1.5),
            ("k", (10.5 - 10.0 + 0.05) / 10.0),
            ("cp", 0.005 / 0.51),
        ],
    );
}

#[test]
fn stainless_304_annealed_bounds_come_from_the_sheets() {
    // E: EN 10088-1's 200 GPa against 193. ν: SCI's 0.3 down to the lowest E/(2G) - 1 that
    // Cleveland-Cliffs' 193 and 78 GPa allow within half their last digits. ρ: 8.03 against 7.90 g/cm³,
    // plus 3α·80 K. α: 16.9 against Atlas' 17.2. k: DEW's 15 at 20 °C against 16.2 at 100 °C, and the
    // line through them taken on to 0 °C.
    assert_bounds(
        "304 annealed",
        293.15,
        [
            ("E", (200.0 - 193.0 + 0.5) / 193.0),
            ("nu", (0.3 - (192.5 / (2.0 * 78.5) - 1.0)) / 0.3),
            ("rho", (8.03 - 7.90 + 0.005) / 8.03 + 3.0 * 16.9e-6 * 80.0),
            ("alpha", (17.2 - 16.9 + 0.05) / 16.9),
            (
                "k",
                (16.2 - 15.0 + 0.05 + (16.2 - 15.0) * 20.0 / 80.0) / 16.2,
            ),
            ("cp", 0.005 / 0.50),
        ],
    );
}
