//! Mirror-substrate records (user's follow-up of 2026-12-08): Boostec® sintered SiC and I-220-H beryllium
//! hold the values of their makers' data sheets and lie where light, stiff substrates lie.
//!
//! oracle: url Mersen, *Boostec® SiC Silicon Carbide Material*, p. 8 "Properties Boostec® silicon
//! carbide" (https://de.mersen.com/sites/default/files/files_imported/gs-boostec-sic-silicon-carbide-mersen.pdf):
//! E 420 GPa (−200 °C to 1000 °C), ν 0.16, bulk density 3.15 ×10³ kg/m³ (20 °C), CTE 2.2 ×10⁻⁶ /°C,
//! thermal conductivity 180 W/(m·K) and specific heat 680 J/(kg·K) (20 °C). Materion, *I-70-H and
//! I-220-H Beryllium*, DS-HPP-611, © 4.9.2024 (https://hkvxni.files.cmp.optimizely.com/download/a0b9e6e0f75f11eebf51367a729f0e29):
//! density 1.85 g/cm³, elastic modulus 290 GPa, specific heat 1.95 J/(g·°C), thermal conductivity
//! 216 W/(m·K) at 25 °C, thermal expansion 11.3 ppm/°C over 25–100 °C; and Materion, *Acoustic
//! Properties of Beryllium*, TB-HPP-319, © 2.6.2024 (https://hkvxni.files.cmp.optimizely.com/download/5c819640ed3111eeae6eca0979eb494a):
//! Poisson's ratio 0.02, "the most commonly accepted value".

mod tolerances;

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
fn boostec_sic_holds_the_mersen_sheet() {
    let m = record("Boostec SiC");
    println!("{m:#?}");
    assert_rel("E", m.e.value(), 420e9);
    assert_rel("nu", m.nu.value(), 0.16);
    assert_rel("rho", m.rho.value(), 3.15e3);
    assert_rel("alpha", m.alpha.value(), 2.2e-6);
    assert_rel("k", m.k.value(), 180.0);
    assert_rel("cp", m.cp.value(), 680.0);
    // The sheet gives CTE, k and cp at 20 °C; the record holds 10 °C to 30 °C, where the sheets' curves
    // stay within the bounds the record states.
    assert_rel("min", m.valid.min.value(), 283.15);
    assert_rel("max", m.valid.max.value(), 303.15);
    for part in [
        "Boostec",
        "Thermal expansion of Boostec",
        "Thermal conductivity of Boostec",
        "December 2019",
    ] {
        assert!(m.citation.contains(part), "citation lacks {part}");
    }
}

#[test]
fn beryllium_i_220_h_holds_the_materion_sheets() {
    let m = record("I-220-H");
    println!("{m:#?}");
    assert_rel("E", m.e.value(), 290e9);
    assert_rel("nu", m.nu.value(), 0.02);
    assert_rel("rho", m.rho.value(), 1.85e3);
    assert_rel("alpha", m.alpha.value(), 11.3e-6);
    assert_rel("k", m.k.value(), 216.0);
    assert_rel("cp", m.cp.value(), 1.95e3);
    // The range the sheet's expansion is the mean over: 25 °C to 100 °C.
    assert_rel("min", m.valid.min.value(), 298.15);
    assert_rel("max", m.valid.max.value(), 373.15);
    for part in ["DS-HPP-611", "TB-HPP-319", "0.01 to 0.085"] {
        assert!(m.citation.contains(part), "citation lacks {part}");
    }
}

/// Molar gas constant, J/(mol·K) (2019 SI, exact: N_A k_B).
const R: f64 = 8.314_462_618;

/// Every mirror-substrate record's values lie where light, stiff substrates lie. Bounds, not
/// tolerances, each with its reason.
#[test]
fn mirror_substrate_values_are_physical() {
    // Mean atomic mass, kg/mol: SiC is two atoms per formula unit (12.011 + 28.085 g/mol, IUPAC); Be is
    // 9.0122 g/mol.
    for (name, mean_atomic_mass) in [
        ("Boostec SiC", (12.011e-3 + 28.085e-3) / 2.0),
        ("I-220-H", 9.0122e-3),
    ] {
        let m = record(name);
        let (e, nu, rho) = (m.e.value(), m.nu.value(), m.rho.value());
        let (alpha, k, cp) = (m.alpha.value(), m.k.value(), m.cp.value());
        println!(
            "{name}: E {e:e} Pa, nu {nu}, rho {rho} kg/m3, alpha {alpha:e} /K, k {k} W/(m K), cp {cp} J/(kg K)"
        );
        // Chosen for stiffness: above aluminium's ~70 GPa, below diamond's ~1000 GPa and the stiffest
        // engineering ceramics (~450 GPa for dense SiC, ~400 GPa for alumina).
        assert!((100e9..=470e9).contains(&e), "{name}: E = {e:e} Pa");
        // Both are anomalously low-ν solids (SiC ~0.14 to 0.19, Be reported 0.01 to 0.085); no isotropic
        // solid here is near a metal's 0.3 or a rubber's 0.5.
        assert!((0.0..0.25).contains(&nu), "{name}: nu = {nu}");
        // Light by choice: Be is the lightest structural metal (~1.85 g/cm³), SiC's crystal density is
        // ~3.21 g/cm³; a value in lb/in³ or g/cm³ read as kg/m³ falls far outside.
        assert!((1.5e3..=3.3e3).contains(&rho), "{name}: rho = {rho} kg/m3");
        // Both expand on heating at room temperature, SiC by a few 1e-6 /K and Be below aluminium's
        // ~23e-6 /K; a value read in /°F, or ppm read as 1/K, falls outside.
        assert!(alpha > 0.0 && alpha < 20e-6, "{name}: alpha = {alpha:e} /K");
        // Both conduct like metals, far above glass (~1 W/(m·K)) and below copper (~400 W/(m·K)).
        assert!((50.0..=400.0).contains(&k), "{name}: k = {k} W/(m K)");
        // Dulong and Petit's 3R per mole of atoms is the classical high-temperature heat capacity; a
        // light, stiff solid at room temperature lies below it, and a Debye temperature up to 1500 K
        // keeps it above 0.35 of it (the Debye function at 1500 K / 293.15 K is 0.355).
        let limit = 3.0 * R / mean_atomic_mass;
        assert!(
            cp > 0.3 * limit && cp < limit,
            "{name}: cp = {cp} J/(kg K), Dulong-Petit limit {limit}"
        );
    }
}
