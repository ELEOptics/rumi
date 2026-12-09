//! Cited thermo-mechanical records of materials (mount metals, glasses and mirror substrates: mechanical
//! and thermal properties only), looked up by name within a validity range (ADR-0020, ADR-0069). A
//! convenience for a caller building the per-region values a solver takes; no solver API takes a material
//! name, and no name is a key shared with another repo.

use rumi_core::{Conductivity, Cte, Density, Error, Ratio, SpecificHeat, Stress, Temperature};

mod glasses;
mod low_expansion;
mod mirror_substrates;
mod mount_metals;
mod partial;
mod record;

pub use record::{CteBound, Record, RecordUncertainties, all_records, lookup_record};

/// The temperatures, inclusive, over which a record's constant values hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValidRange {
    /// Lowest temperature the record holds at.
    pub min: Temperature,
    /// Highest temperature the record holds at.
    pub max: Temperature,
}

/// How far a record's constant may lie from its source's value anywhere in the record's range: a relative
/// bound, not a standard deviation, with what it is made of. It is half the source's last digit (or one
/// division of a figure read off), plus the maker's stated accuracy, plus the spread between sources or
/// editions, plus a curve's drift over the range where the source gives the curve. Where the source gives
/// no drift, or the record only estimates it, `basis` names the drift left out or estimated. Scatter
/// between lots or products is not in it unless `basis` says the source gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uncertainty {
    /// The bound, as a fraction of the value.
    pub rel: Ratio,
    /// What the bound is made of, with the source's numbers.
    pub basis: &'static str,
}

/// The [`Uncertainty`] of each value of a [`Material`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uncertainties {
    /// Of Young's modulus.
    pub e: Uncertainty,
    /// Of Poisson's ratio.
    pub nu: Uncertainty,
    /// Of the density.
    pub rho: Uncertainty,
    /// Of the coefficient of thermal expansion.
    pub alpha: Uncertainty,
    /// Of the conductivity.
    pub k: Uncertainty,
    /// Of the specific heat capacity.
    pub cp: Uncertainty,
}

/// One material's thermo-mechanical properties, constant over `valid`, with the source of every value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// The name `lookup` matches exactly, e.g. `"6061-T6"`.
    pub name: &'static str,
    /// Young's modulus.
    pub e: Stress,
    /// Poisson's ratio.
    pub nu: Ratio,
    /// Mass density.
    pub rho: Density,
    /// Coefficient of thermal expansion.
    pub alpha: Cte,
    /// Thermal conductivity.
    pub k: Conductivity,
    /// Specific heat capacity.
    pub cp: SpecificHeat,
    /// Where the values hold.
    pub valid: ValidRange,
    /// How far each value may lie from its source's over `valid`: drift included where the source gives it,
    /// and any drift left out or only estimated named in its `basis`.
    pub uncertainty: Uncertainties,
    /// The source of every value: document, table or figure, and page.
    pub citation: &'static str,
}

// Exact unit conversions (NIST SP 811, appendix B): 1 lbf = 4.448 221 615 260 5 N, 1 in = 0.0254 m,
// 1 lb = 0.453 592 37 kg, 1 ft = 0.3048 m, 1 Btu (IT) = 1055.055 852 62 J, 1 °F interval = 1/1.8 K,
// 1 hr = 3600 s. MIL-HDBK-5J does not name its Btu; the IT Btu is assumed.

/// Pa per ksi: 1000 lbf / in².
const PA_PER_KSI: f64 = 1000.0 * 4.448_221_615_260_5 / (0.0254 * 0.0254);
/// kg/m³ per lb/in³.
const KG_M3_PER_LB_IN3: f64 = 0.453_592_37 / (0.0254 * 0.0254 * 0.0254);
/// J per Btu (IT).
const J_PER_BTU: f64 = 1_055.055_852_62;
/// K per °F interval.
const K_PER_F: f64 = 1.0 / 1.8;
/// W/(m·K) per Btu/(hr·ft·°F).
const W_MK_PER_BTU_HR_FT_F: f64 = J_PER_BTU / (3600.0 * 0.3048 * K_PER_F);
/// J/(kg·K) per Btu/(lb·°F).
const J_KGK_PER_BTU_LB_F: f64 = J_PER_BTU / (0.453_592_37 * K_PER_F);

/// Every record `lookup` knows, by name.
const RECORDS: &[Material] = &[
    ALUMINIUM_6061_T6,
    glasses::N_BK7,
    glasses::CORNING_7980,
    mirror_substrates::BOOSTEC_SIC,
    mirror_substrates::BERYLLIUM_I_220_H,
    mount_metals::TI_6AL_4V_ANNEALED,
    mount_metals::INVAR_36,
    mount_metals::STAINLESS_304,
];

/// Every record a complete [`Material`] cannot hold (ADR-0073): values its sources do not give, or an expansion
/// given as a band about zero.
const PARTIAL: &[Record] = &[
    low_expansion::ZERODUR_CLASS_2,
    low_expansion::ZERODUR_CLASS_1,
    low_expansion::ZERODUR_CLASS_0,
    low_expansion::ZERODUR_CLASS_0_SPECIAL,
    low_expansion::ZERODUR_CLASS_0_EXTREME,
    low_expansion::ULE_7972,
    partial::STAINLESS_416,
    partial::SCOTCH_WELD_2216_GRAY,
    partial::DOWSIL_93_500,
];

/// 6061-T6 aluminium, MIL-HDBK-5J (31 January 2003, public domain), section 3.6.2.
///
/// E, μ and ω are tabulated in Table 3.6.2.0(b1), p. 3-264 (sheet; E and μ are given once for all its
/// tempers, T6 among them, and ω once for the alloy). α, K and C are "See Figure 3.6.2.0" there; they
/// are read off Figure 3.6.2.0, p. 3-273, at 68 °F (293.15 K) from the figure's vector paths against
/// its major grid lines: α (mean between 70 °F and the indicated temperature) 12.6e-6 /°F, K (T6)
/// 87.5 Btu/(hr·ft²·°F/ft), C 0.2085 Btu/(lb·°F).
///
/// Valid 273.15 K to 333.15 K (32 °F to 140 °F, 0 °C to 60 °C): read off the same figure at those ends,
/// every figure value stays within 4.3% of its 68 °F value (C 0.2029 to 0.2174, K 85.7 to 90.6, α
/// 12.50e-6 to 12.82e-6 /°F); C's +4.3% at 140 °F is the largest. Beyond, the constants drift further
/// from the curves.
///
/// Uncertainty. The table gives E, μ and ω as typical values to two digits and states no scatter: the
/// bound is half a unit of the last digit, and ω's also takes 3·α·40 K for the volume change from 68 °F to the
/// range's far end, as every other record's density does (ADR-0072). For α, K and C it is one minor division of the figure's grid
/// (0.1e-6 /°F, 2 Btu/(hr·ft·°F), 0.005 Btu/(lb·°F): what two careful readings agree within) plus the
/// curve's largest departure from its 68 °F value over the range.
const ALUMINIUM_6061_T6: Material = Material {
    name: "6061-T6",
    e: Stress::new(9.9e3 * PA_PER_KSI),
    nu: Ratio::new(0.33),
    rho: Density::new(0.098 * KG_M3_PER_LB_IN3),
    alpha: Cte::new(12.6e-6 / K_PER_F),
    k: Conductivity::new(87.5 * W_MK_PER_BTU_HR_FT_F),
    cp: SpecificHeat::new(0.2085 * J_KGK_PER_BTU_LB_F),
    valid: ValidRange {
        min: Temperature::new(273.15),
        max: Temperature::new(333.15),
    },
    uncertainty: Uncertainties {
        e: Uncertainty {
            rel: Ratio::new(0.05 / 9.9),
            basis: "half the last digit of 9.9e3 ksi (Table 3.6.2.0(b1)); the handbook gives a typical \
                value and no scatter",
        },
        nu: Uncertainty {
            rel: Ratio::new(0.005 / 0.33),
            basis: "half the last digit of 0.33 (Table 3.6.2.0(b1)); the handbook gives a typical \
                value and no scatter",
        },
        rho: Uncertainty {
            rel: Ratio::new(0.0005 / 0.098 + 3.0 * (12.6e-6 / K_PER_F) * 40.0),
            basis: "half the last digit of 0.098 lb/in^3 (Table 3.6.2.0(b1)); the handbook gives a \
                typical value and no scatter; plus 3 alpha 40 K for the volume change from 68 F (20 C) to \
                the range's far end, 60 C (ADR-0072)",
        },
        alpha: Uncertainty {
            rel: Ratio::new((0.1 + (12.82 - 12.6)) / 12.6),
            basis: "one minor division of Figure 3.6.2.0 (0.1e-6 /F) plus the curve's largest \
                departure from 12.6e-6 /F between 32 F and 140 F (12.82e-6 /F at 140 F)",
        },
        k: Uncertainty {
            rel: Ratio::new((2.0 + (90.6 - 87.5)) / 87.5),
            basis: "one minor division of Figure 3.6.2.0 (2 Btu/(hr ft F)) plus the curve's largest \
                departure from 87.5 between 32 F and 140 F (90.6 at 140 F)",
        },
        cp: Uncertainty {
            rel: Ratio::new((0.005 + (0.2174 - 0.2085)) / 0.2085),
            basis: "one minor division of Figure 3.6.2.0 (0.005 Btu/(lb F)) plus the curve's largest \
                departure from 0.2085 between 32 F and 140 F (0.2174 at 140 F)",
        },
    },
    citation: "MIL-HDBK-5J (31 January 2003), section 3.6.2, 6061 alloy. \
        Table 3.6.2.0(b1), p. 3-264 (sheet, T6): E = 9.9e3 ksi (x 6.894757e6 Pa/ksi), \
        mu = 0.33, omega = 0.098 lb/in^3 (x 27679.9 kg/m^3 per lb/in^3). \
        Figure 3.6.2.0, p. 3-273, read off at 68 F: alpha = 12.6e-6 /F (x 1.8), \
        K (T6) = 87.5 Btu/(hr ft F) (x 1.730735 W/(m K)), C = 0.2085 Btu/(lb F) (x 4186.8 J/(kg K)); \
        IT Btu assumed. Valid 273.15 K to 333.15 K, where the figure stays within 4.3% of the 68 F values.",
};

/// Every record, in no particular order: each names its source (`citation`), its validity range and the
/// uncertainty of each value.
pub fn records() -> &'static [Material] {
    RECORDS
}

/// The record named `name` (exact match) if `t` lies in its validity range, inclusive.
///
/// Errors (`Error::Failed`, `material`): an unknown name, naming it and every known name; a name of a record
/// [`Material`] cannot hold (a value missing, or an expansion given as a band), naming it and [`lookup_record`];
/// `t` outside the record's range, naming the material, `t` and the range in K.
pub fn lookup(name: &str, t: Temperature) -> Result<Material, Error> {
    let Some(m) = RECORDS.iter().find(|m| m.name == name) else {
        if let Some(r) = PARTIAL.iter().find(|r| r.name == name) {
            return Err(Error::Failed {
                what: "material",
                detail: format!(
                    "{name}'s record is not a complete Material (some value is missing or its expansion is a band \
                     about zero: {}); read it with lookup_record",
                    if r.missing.is_empty() {
                        "an absolute bound on alpha"
                    } else {
                        r.missing
                    }
                ),
            });
        }
        let known: Vec<&str> = RECORDS.iter().map(|m| m.name).collect();
        return Err(Error::Failed {
            what: "material",
            detail: format!("no record named {name:?}; known: {}", known.join(", ")),
        });
    };
    in_range(m.name, m.valid, t)?;
    Ok(*m)
}

/// Whether `t` lies in `valid`, inclusive; else the error naming `name`, `t` and the range in K.
fn in_range(name: &str, valid: ValidRange, t: Temperature) -> Result<(), Error> {
    if valid.min <= t && t <= valid.max {
        return Ok(());
    }
    Err(Error::Failed {
        what: "material",
        detail: format!(
            "{name} at {} K is outside its record's range, {} K to {} K",
            t.value(),
            valid.min.value(),
            valid.max.value()
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // oracle: spec ADR-0020 (a temperature outside the record's range is an error naming the material)
    // and the 6061-T6 record's range, 273.15 K to 333.15 K.
    #[test]
    fn out_of_range_names_the_range() {
        let e =
            lookup("6061-T6", Temperature::new(400.0)).expect_err("400 K is outside the record");
        println!("{e}");
        let text = e.to_string();
        for part in ["6061-T6", "400", "273.15", "333.15"] {
            assert!(text.contains(part), "lacks {part}: {text}");
        }
    }

    // oracle: spec ADR-0020 (an unknown name is an error naming the material); the plan's O7 row
    // (the known names are listed).
    #[test]
    fn unknown_name_lists_known() {
        let e = lookup("6061-T7", Temperature::new(293.15)).expect_err("no 6061-T7 record");
        println!("{e}");
        let text = e.to_string();
        assert!(
            text.contains("6061-T7") && text.contains("6061-T6"),
            "{text}"
        );
    }

    // oracle: spec `lookup`'s rustdoc (one record per exact name, an inclusive range): a duplicate
    // name would be shadowed by the first, and a range with min > max would reject every temperature.
    #[test]
    fn records_are_well_formed() {
        let names: std::collections::BTreeSet<&str> = RECORDS.iter().map(|m| m.name).collect();
        assert_eq!(
            names.len(),
            RECORDS.len(),
            "duplicate record name: {names:?}"
        );
        for m in RECORDS {
            assert!(
                m.valid.min <= m.valid.max,
                "{}: range {} K to {} K is reversed",
                m.name,
                m.valid.min.value(),
                m.valid.max.value()
            );
        }
    }

    // oracle: spec Material's rustdoc (a cited physical value per field, and the source of every
    // value): each value lies within its physical bound and the citation is non-empty.
    #[test]
    fn records_hold_physical_values() {
        for m in RECORDS {
            // Physical bounds, not tolerances: these quantities are positive by definition, an
            // isotropic solid's Poisson's ratio lies in [0, 0.5) (0.5 is incompressible), and a CTE
            // may be negative but must be finite. A dropped sign or a 0.0 placeholder fails here.
            for (what, v) in [
                ("E", m.e.value()),
                ("rho", m.rho.value()),
                ("k", m.k.value()),
                ("cp", m.cp.value()),
            ] {
                assert!(
                    v.is_finite() && v > 0.0,
                    "{}: {what} = {v} is not > 0",
                    m.name
                );
            }
            let nu = m.nu.value();
            assert!(
                (0.0..0.5).contains(&nu),
                "{}: nu = {nu} is outside [0, 0.5)",
                m.name
            );
            let alpha = m.alpha.value();
            assert!(
                alpha.is_finite(),
                "{}: alpha = {alpha} is not finite",
                m.name
            );
            assert!(
                !m.citation.trim().is_empty(),
                "{}: citation is empty",
                m.name
            );
        }
    }
}
