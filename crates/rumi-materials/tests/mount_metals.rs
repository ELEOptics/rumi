//! Mount-metal records (user's follow-up of 2026-12-08): annealed Ti-6Al-4V holds the values of TIMET's
//! data sheet and every mount-metal record lies where structural alloys lie.
//!
//! oracle: url TIMET, *TIMETAL® 6-4, 6-4 ELI & 6-4-.1RU*, TMC-0150 (©2000, file of 9 August 2011;
//! https://www.timet.com/documents/datasheets/alpha-and-beta-alloys/timetal-6-4.pdf), Table 2: density
//! 4.42 g/cm³ (22 °C), thermal conductivity 6.6 W/(m·K) (20 °C, mill annealed), specific heat
//! 0.580 J/(g·K) (20 °C), mean CTE 9.0 ×10⁻⁶ /°C over 0–100 °C, Young's modulus 107–122 GPa (20 °C,
//! "dependent on texture and heat treatment"), Poisson's ratio 0.31 (20 °C). The record's E is the middle
//! of that range, 114.5 GPa, with the half-range as its bound. And ATI, *ATI Ti-6Al-4V, Grade 5*
//! technical data sheet, version 1 (1/31/2012), density 4.47 g/cm³, for the density's spread.

mod tolerances;

use rumi_materials::{Material, lookup};
use tolerances::DATASHEET_REL;

fn assert_rel(what: &str, got: f64, want: f64) {
    let err = ((got - want) / want).abs();
    assert!(
        err <= DATASHEET_REL,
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

/// Every mount-metal record from a data sheet lies where structural alloys lie. Bounds, not tolerances,
/// each with its reason.
#[test]
fn mount_metal_values_are_physical() {
    // Mean atomic mass from the nominal composition by mass the name gives (6% Al, 4% V, the rest Ti;
    // IUPAC atomic masses 47.867, 26.982, 50.942 g/mol).
    let ti64 = 1.0 / (0.90 / 47.867e-3 + 0.06 / 26.982e-3 + 0.04 / 50.942e-3);
    assert_mount_metal("Ti-6Al-4V annealed", ti64);
}

/// The bounds of `mount_metal_values_are_physical` for one record; `mean_atomic_mass` in kg/mol.
fn assert_mount_metal(name: &str, mean_atomic_mass: f64) {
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
    // A metal whose Debye temperature is below ~450 K is within ~10% of Dulong and Petit's 3R per mole
    // of atoms at room temperature; cp - cv and the conduction electrons add a few per cent.
    let limit = 3.0 * R / mean_atomic_mass;
    assert!(
        cp > 0.85 * limit && cp < 1.2 * limit,
        "{name}: cp = {cp} J/(kg K), Dulong-Petit {limit}"
    );
}
