//! Glass records (user's follow-up of 2026-12-08): N-BK7 and Corning 7980 fused silica hold the values of
//! their makers' data sheets, mechanical and thermal only, and lie in the ranges every oxide glass does.
//!
//! oracle: url SCHOTT, *Datasheet SCHOTT N-BK7®* 517642.251, "As of 01-Dec-2023"
//! (https://media.schott.com/api/public/content/41e799d0bf874807a0bb8e702fbb75b5): E = 82 ×10³ N/mm²,
//! μ = 0.206, ρ = 2.51 g/cm³, α(−30/+70 °C) = 7.1 ×10⁻⁶ /K, cp = 0.858 J/(g·K), λ = 1.114 W/(m·K); and
//! SCHOTT, *TIE-31 Mechanical and thermal properties of optical glass*, version October 2018
//! (https://media.schott.com/api/public/content/9829e2cacc7b489bb82f9950f1ef4504) for the ranges.
//! Corning, *Corning HPFS® 7979, 7980, 8655 Fused Silica, Optical Materials Product Information*,
//! February 2014 (copy at https://www.edmundoptics.co.uk/ViewDocument/Corning%20Fused%20Silica%20Grades.pdf):
//! E = 73 GPa, ν = 0.16, ρ = 2.20 g/cm³, α(5–35 °C) = 0.52 ×10⁻⁶ /K, cp = 0.770 J/(g·K),
//! k = 1.38 W/(m·K), all at 25 °C unless stated.

mod tolerances;

use rumi_core::Temperature;
use rumi_materials::{Material, lookup};
use tolerances::CONVERSION_REL;

fn assert_rel(what: &str, got: f64, want: f64) {
    let err = ((got - want) / want).abs();
    assert!(
        err <= CONVERSION_REL,
        "{what}: got {got}, want {want} (relative error {err:e})"
    );
}

/// The record named `name`, looked up at the low end of its own range.
fn record(name: &str) -> Material {
    let m = rumi_materials::records()
        .iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("no record named {name}"));
    lookup(name, m.valid.min).expect("a record holds at its own range's end")
}

#[test]
fn n_bk7_holds_the_schott_datasheet() {
    let m = record("N-BK7");
    println!("{m:#?}");
    // Data sheet units to SI, exact: 10³ N/mm² = 1e9 Pa, g/cm³ = 1e3 kg/m³, J/(g·K) = 1e3 J/(kg·K).
    assert_rel("E", m.e.value(), 82.0e9);
    assert_rel("nu", m.nu.value(), 0.206);
    assert_rel("rho", m.rho.value(), 2.51e3);
    assert_rel("alpha", m.alpha.value(), 7.1e-6);
    assert_rel("k", m.k.value(), 1.114);
    assert_rel("cp", m.cp.value(), 0.858e3);
    // The range is the one the sheet's α is the mean over: −30 °C to +70 °C.
    assert_rel("min", m.valid.min.value(), 243.15);
    assert_rel("max", m.valid.max.value(), 343.15);
    for part in ["N-BK7", "517642.251", "01-Dec-2023", "TIE-31"] {
        assert!(m.citation.contains(part), "citation lacks {part}");
    }
}

#[test]
fn corning_7980_holds_the_2014_product_information() {
    let m = record("Corning 7980");
    println!("{m:#?}");
    assert_rel("E", m.e.value(), 73.0e9);
    assert_rel("nu", m.nu.value(), 0.16);
    assert_rel("rho", m.rho.value(), 2.20e3);
    assert_rel("alpha", m.alpha.value(), 0.52e-6);
    assert_rel("k", m.k.value(), 1.38);
    assert_rel("cp", m.cp.value(), 0.770e3);
    // The range of the sheet's mean CTE: 5 °C to 35 °C.
    assert_rel("min", m.valid.min.value(), 278.15);
    assert_rel("max", m.valid.max.value(), 308.15);
    for part in ["7980", "February 2014", "2003"] {
        assert!(m.citation.contains(part), "citation lacks {part}");
    }
    // 20 °C lies in the range; 0 °C does not.
    assert!(lookup("Corning 7980", Temperature::new(293.15)).is_ok());
    assert!(lookup("Corning 7980", Temperature::new(273.15)).is_err());
}

/// Every glass record's values lie where oxide glasses lie. Bounds, not tolerances: each is a range the
/// cited sources state for the whole class, widened where a cited sheet lies outside it.
#[test]
fn glass_values_are_physical() {
    for name in ["N-BK7", "Corning 7980"] {
        let m = record(name);
        let (e, nu, rho) = (m.e.value(), m.nu.value(), m.rho.value());
        let (alpha, k, cp) = (m.alpha.value(), m.k.value(), m.cp.value());
        println!(
            "{name}: E {e:e} Pa, nu {nu}, rho {rho} kg/m3, alpha {alpha:e} /K, k {k} W/(m K), cp {cp} J/(kg K)"
        );
        // TIE-31 §2: optical glasses span 54 GPa (SF57) to 132 GPa (LASF35); silica glass is inside.
        assert!((50e9..=135e9).contains(&e), "{name}: E = {e:e} Pa");
        // An oxide glass is a stiff network, not a rubber or a metal: silica ~0.16, borosilicate ~0.2,
        // dense flints ~0.25 to 0.3.
        assert!((0.1..=0.35).contains(&nu), "{name}: nu = {nu}");
        // TIE-31 §1: 2.39 g/cm³ (N-BK10) to 6.19 g/cm³ (P-SF68); silica glass is about 2.2.
        assert!((2.1e3..=6.5e3).contains(&rho), "{name}: rho = {rho} kg/m3");
        // TIE-31 §7: α(20/300) spans 4 to 16 ×10⁻⁶ /K; silica glass is about 0.5 ×10⁻⁶ /K, and no glass
        // here contracts on heating.
        assert!(
            alpha > 0.0 && alpha <= 16e-6,
            "{name}: alpha = {alpha:e} /K"
        );
        // TIE-31 §8: 0.5 W/(m·K) (high-lead glasses) to 1.38 W/(m·K) (pure quartz glass).
        assert!((0.5..=1.4).contains(&k), "{name}: k = {k} W/(m K)");
        // TIE-31 §9 gives 0.42 to 0.84 J/(g·K) for silicate glasses, but its own N-BK7 sheet says 0.858:
        // 0.4 to 0.9 J/(g·K) keeps both and still fails a value given in J/(kg·K) read as J/(g·K) (x1000).
        assert!((0.4e3..=0.9e3).contains(&cp), "{name}: cp = {cp} J/(kg K)");
    }
}
