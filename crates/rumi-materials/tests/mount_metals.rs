//! Mount-metal records (user's follow-up of 2026-12-08): annealed Ti-6Al-4V holds the values of TIMET's
//! data sheet and every mount-metal record lies where structural alloys lie.
//!
//! oracle: url TIMET, *TIMETAL® 6-4, 6-4 ELI & 6-4-.1RU*, TMC-0150 (©2000, file of 9 August 2011;
//! https://www.timet.com/documents/datasheets/alpha-and-beta-alloys/timetal-6-4.pdf), Table 2: density
//! 4.42 g/cm³ (22 °C), thermal conductivity 6.6 W/(m·K) (20 °C, mill annealed), specific heat
//! 0.580 J/(g·K) (20 °C), mean CTE 9.0 ×10⁻⁶ /°C over 0–100 °C, Young's modulus 107–122 GPa (20 °C,
//! "dependent on texture and heat treatment"), Poisson's ratio 0.31 (20 °C). The record's E is the middle
//! of that range, 114.5 GPa, with the half-range as its bound. And ATI, *ATI Ti-6Al-4V, Grade 5*
//! technical data sheet, version 1 (1/31/2012), density 0.160 lb/in³ (= 4.43 g/cm³; it prints 4.47 g/cm³
//! beside it), for the density's spread.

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
fn ti_6al_4v_holds_the_timet_sheet() {
    let m = record("Ti-6Al-4V annealed");
    println!("{m:#?}");
    // The middle of the sheet's 107 to 122 GPa, and its half-width as the bound.
    assert_rel("E", m.e.value(), (107e9 + 122e9) / 2.0);
    assert!(m.uncertainty.e.rel.value() * m.e.value() >= (122e9 - 107e9) / 2.0);
    assert_rel("nu", m.nu.value(), 0.31);
    assert_rel("rho", m.rho.value(), 4.42e3);
    assert_rel("alpha", m.alpha.value(), 9.0e-6);
    assert_rel("k", m.k.value(), 6.6);
    assert_rel("cp", m.cp.value(), 0.580e3);
    // The range the sheet's mean CTE is over: 0 °C to 100 °C.
    assert_rel("min", m.valid.min.value(), 273.15);
    assert_rel("max", m.valid.max.value(), 373.15);
    for part in ["TIMETAL", "TMC-0150", "ATI Ti-6Al-4V"] {
        assert!(m.citation.contains(part), "citation lacks {part}");
    }
}

/// Molar gas constant, J/(mol·K) (2019 SI, exact: N_A k_B).
const R: f64 = 8.314_462_618;

/// Every mount-metal record from a data sheet or handbook lies where structural alloys lie. Bounds, not
/// tolerances, each with its reason.
#[test]
fn mount_metal_values_are_physical() {
    // Mean atomic mass from the nominal composition by mass the name gives (IUPAC atomic masses: Ti
    // 47.867, Al 26.982, V 50.942, Fe 55.845, Ni 58.693, Cr 51.996 g/mol): Ti-6Al-4V is 6% Al, 4% V, the
    // rest Ti; Invar 36 is Fe-36Ni; 304 is Fe-18Cr-8Ni.
    let ti64 = 1.0 / (0.90 / 47.867e-3 + 0.06 / 26.982e-3 + 0.04 / 50.942e-3);
    let invar = 1.0 / (0.64 / 55.845e-3 + 0.36 / 58.693e-3);
    let s304 = 1.0 / (0.74 / 55.845e-3 + 0.18 / 51.996e-3 + 0.08 / 58.693e-3);
    for (name, mean_atomic_mass) in [
        ("Ti-6Al-4V annealed", ti64),
        ("Invar 36", invar),
        ("304 annealed", s304),
    ] {
        let m = record(name);
        let (e, nu, rho) = (m.e.value(), m.nu.value(), m.rho.value());
        let (alpha, k, cp) = (m.alpha.value(), m.k.value(), m.cp.value());
        println!(
            "{name}: E {e:e} Pa, nu {nu}, rho {rho} kg/m3, alpha {alpha:e} /K, k {k} W/(m K), cp {cp} J/(kg K)"
        );
        // Mount alloys: titanium alloys ~110 GPa up to steels and nickel alloys ~200 to 215 GPa.
        assert!((90e9..=230e9).contains(&e), "{name}: E = {e:e} Pa");
        // Polycrystalline structural metals lie near 0.3 (0.26 to 0.34).
        assert!((0.25..=0.35).contains(&nu), "{name}: nu = {nu}");
        // From titanium (~4.4 g/cm³) to iron-nickel alloys (~8.1 g/cm³).
        assert!((4.0e3..=8.3e3).contains(&rho), "{name}: rho = {rho} kg/m3");
        // From Invar (~1e-6 /K) to austenitic steel (~17e-6 /K); a value in /°F is 1.8 times smaller.
        assert!(
            alpha > 0.0 && alpha <= 20e-6,
            "{name}: alpha = {alpha:e} /K"
        );
        // Alloys, not pure metals: titanium alloys ~7, stainless steels ~15 to 25 W/(m·K); aluminium
        // alloys (~170) are not in this family.
        assert!((4.0..=35.0).contains(&k), "{name}: k = {k} W/(m K)");
        // A metal whose Debye temperature is below ~450 K is within ~10% of Dulong and Petit's 3R per
        // mole of atoms at room temperature; cp - cv and the conduction electrons add a few per cent, and
        // Invar's magnetic heat capacity and an austenitic steel's electrons a little more, which 1.2
        // times the limit still holds.
        let limit = 3.0 * R / mean_atomic_mass;
        assert!(
            cp > 0.85 * limit && cp < 1.2 * limit,
            "{name}: cp = {cp} J/(kg K), Dulong-Petit {limit}"
        );
    }
}

// oracle: url Special Metals, NILO® alloys, SMC-031 (Sept 2004), Tables 2, 4, 7, 16
// (https://www.specialmetals.com/documents/technical-bulletins/nilo-alloys.pdf): NILO alloy 36 density
// 8.11 g/cm³, thermal conductivity 10.0 W/(m·°C) at 20 °C, mean CTE 1.5 ×10⁻⁶ /°C over 20–100 °C, elastic
// modulus 140 GPa. Aperam Alloys Imphy, Invar® cold rolled strip (© June 2012;
// https://www.aperam.com/sites/default/files/documents/INVAR.pdf): specific heat 0.51 J/(g·°C).
// Ledbetter and Reed, Elastic Properties of Metals and Alloys, I. Iron, Nickel, and Iron-Nickel Alloys,
// J. Phys. Chem. Ref. Data 2, 531 (1973), Table 19, p. 583 (https://srd.nist.gov/jpcrdreprint/1.3253127.pdf):
// Fe-36Ni annealed 1073 K, Poisson ratio 0.28 (Chevenard and Crussard, 1942).
#[test]
fn invar_36_holds_the_nilo_aperam_and_nbs_values() {
    let m = record("Invar 36");
    println!("{m:#?}");
    assert_rel("E", m.e.value(), 140e9);
    assert_rel("nu", m.nu.value(), 0.28);
    assert_rel("rho", m.rho.value(), 8.11e3);
    assert_rel("alpha", m.alpha.value(), 1.5e-6);
    assert_rel("k", m.k.value(), 10.0);
    assert_rel("cp", m.cp.value(), 0.51e3);
    // The range NILO's mean CTE is over: 20 °C to 100 °C.
    assert_rel("min", m.valid.min.value(), 293.15);
    assert_rel("max", m.valid.max.value(), 373.15);
    for part in ["SMC-031", "Aperam", "J. Phys. Chem. Ref. Data 2, 531"] {
        assert!(m.citation.contains(part), "citation lacks {part}");
    }
}

// oracle: url Cleveland-Cliffs, 304/304L Stainless Steel product data (May 2021;
// https://d1io3yog0oux5.cloudfront.net/_7ce3a04c09e74bf31ff5f89fc888db25/clevelandcliffs/db/1190/10510/file/CLF_ProductData_304-304LSS_052021.pdf):
// density 8.03 g/cm³, thermal conductivity 16.2 W/(m·K) at 100 °C, CTE 16.9 µm/m/K over 0–100 °C,
// modulus of elasticity 193 ×10³ MPa in tension and 78 ×10³ MPa in torsion (28.0 and 11.2 ×10³ ksi),
// specific heat 0.50 kJ/(kg·K) over 0–100 °C. Euro Inox and
// SCI, Design Manual for Structural Stainless Steel, 3rd edition (2006), ISBN 2-87997-204-3, section 3.2.4
// (https://www.cedinox.es/export/sites/cedinox/.galleries/publicaciones-tecnicas/Design-Manual-for-Structural-3ed_EN.pdf):
// Poisson's ratio 0,3 for the standard austenitic grades.
#[test]
fn stainless_304_holds_the_cleveland_cliffs_sheet_and_the_sci_manual() {
    let m = record("304 annealed");
    println!("{m:#?}");
    assert_rel("E", m.e.value(), 193e9);
    assert_rel("nu", m.nu.value(), 0.3);
    // The ν bound holds what the sheet's own E and G imply, E/(2G) - 1, in both its columns.
    for implied in [193.0 / (2.0 * 78.0) - 1.0, 28.0 / (2.0 * 11.2) - 1.0] {
        let reach = m.uncertainty.nu.rel.value() * m.nu.value();
        assert!(
            (m.nu.value() - implied).abs() <= reach,
            "nu bound {reach} misses the sheet's implied {implied}"
        );
    }
    assert_rel("rho", m.rho.value(), 8.03e3);
    assert_rel("alpha", m.alpha.value(), 16.9e-6);
    assert_rel("k", m.k.value(), 16.2);
    assert_rel("cp", m.cp.value(), 0.50e3);
    // The range of the sheet's CTE and cp: 0 °C to 100 °C.
    assert_rel("min", m.valid.min.value(), 273.15);
    assert_rel("max", m.valid.max.value(), 373.15);
    for part in [
        "Cleveland-Cliffs",
        "Design Manual for Structural Stainless Steel",
        "Atlas",
    ] {
        assert!(m.citation.contains(part), "citation lacks {part}");
    }
}
