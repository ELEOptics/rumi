//! Test tolerances for rumi-materials (`agent_docs/testing/README.md`, Tolerances in tests).
//! Used by `tests/lookup.rs`, `tests/uncertainty.rs` (6061-T6), `tests/glasses.rs`,
//! `tests/mirror_substrates.rs`, `tests/mount_metals.rs` and `tests/record_bounds.rs` (the makers' records).
//!
//! oracle: url MIL-HDBK-5J (6061-T6's source; `READ_OFF_REL` is sized from its Figure 3.6.2.0 grid) and the
//! makers' data sheets and handbooks each other record's `citation` names
#![allow(dead_code)]

/// Relative error of a value tabulated in MIL-HDBK-5J (E, ν, ρ) after its exact unit conversion
/// (ksi to Pa, lb/in³ to kg/m³), or of a value a maker's data sheet or handbook gives (in its SI column,
/// or in US units times an exact factor), held by a record in Pa, kg/m³, J/(kg·K), 1/K, W/(m·K); and of a
/// bound a test rebuilds from the same digits. The record and the test may write the value as different
/// f64 expressions of the source's digits and an exact factor (a product of exact SI definitions, an exact
/// power of ten, or that product precomputed), so only round-off separates them: a few multiplications, a few ulps, about 1e-15. 1e-12 sits clear of that and far below the last tabulated
/// digit (9.9e3 ksi is given to 1 part in 99, 0.098 lb/in³ to 1 part in 98; a sheet gives 2 or 3
/// significant digits, 1 part in 1000 at best).
pub const CONVERSION_REL: f64 = 1e-12;

/// Relative error of a value read off MIL-HDBK-5J Figure 3.6.2.0 (6061 α, K and C against temperature,
/// p. 3-273) at 68 °F. The figure's minor grid is 20 °F across and, up the axes, 2 Btu/(hr·ft·°F) for K,
/// 0.005 Btu/(lb·°F) for C and 0.1e-6 /°F for α. Two careful readings of a curve agree within one minor
/// division; relative to the values at 68 °F (K 87.5, C 0.2085, α 12.6e-6) one division is 2.3% of K,
/// 2.4% of C and 0.8% of α. 2.5% covers the coarsest (C) and is still far below the change from a
/// wrong record (6061-T6 vs pure aluminium, K about 135 Btu/(hr·ft·°F): 54%) or a wrong unit
/// conversion (°F to K for α: 80%; IT vs thermochemical Btu: 0.07%, which it does not separate).
pub const READ_OFF_REL: f64 = 0.025;
