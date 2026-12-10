//! Mirror-substrate records from the makers' data sheets (user's follow-up of 2026-12-08). The crate
//! README says how the ranges and bounds are set, and which substrates have no record and why.

use super::{J_KGK_PER_BTU_LB_F, Material, Uncertainties, Uncertainty, ValidRange};
use rumi_core::{Conductivity, Cte, Density, Ratio, SpecificHeat, Stress, Temperature};

/// Boostec® SiC, Mersen's pressureless-sintered α-SiC, from Mersen's *Boostec® SiC Silicon Carbide
/// Material* brochure (property table p. 8) and its two curve sheets of December 2019.
///
/// The table gives E = 420 GPa and ν = 0.16 (each "−200 °C to 1 000 °C"), bulk density 3.15 ×10³ kg/m³
/// (20 °C), and at 20 °C a CTE of 2.2 ×10⁻⁶ /°C, a conductivity of 180 W/(m·K) and a specific heat of
/// 680 J/(kg·K); it also gives the CTE at −200, 500 and 1000 °C (0.08, 4.8, 6.0 ×10⁻⁶ /°C), so the CTE is
/// the instantaneous one. *Thermal expansion of Boostec® SiC* and *Thermal conductivity of Boostec® SiC*
/// (both revised December 2019) draw the CTE, specific heat and conductivity against temperature, read
/// here off the PDFs' vector paths calibrated on their grid lines: at 293.15 K they give 2.201 ×10⁻⁶ /K,
/// 677 J/(kg·K) and 180.3 W/(m·K), the table's values; at 283.15 K and 303.15 K, 2.090 and 2.328 ×10⁻⁶ /K,
/// 660 and 693 J/(kg·K), 184.7 and 176.2 W/(m·K).
///
/// Valid 283.15 K to 303.15 K (10 °C to 30 °C): the CTE changes by 0.5% per kelvin here, so a constant
/// holds only near 20 °C. Over a wider range this material wants ADR-0065's `Expansion::Curve` (the
/// instantaneous CTE against temperature, which the expansion sheet draws), and this crate's records
/// hold only constants.
///
/// Uncertainty: half the last digit of the table's value, plus, for CTE, k and cp, the curve's largest
/// departure from its 20 °C value over the range. E and ν are given as constant from −200 °C to 1000 °C.
pub(crate) const BOOSTEC_SIC: Material = Material {
    name: "Boostec SiC",
    e: Stress::new(420e9),
    nu: Ratio::new(0.16),
    rho: Density::new(3.15e3),
    alpha: Cte::new(2.2e-6),
    k: Conductivity::new(180.0),
    cp: SpecificHeat::new(680.0),
    valid: ValidRange {
        min: Temperature::new(283.15),
        max: Temperature::new(303.15),
    },
    uncertainty: Uncertainties {
        e: Uncertainty {
            rel: Ratio::new(5.0 / 420.0),
            basis: "half the last significant digit of 420 GPa (two digits); the sheet gives E as \
                constant from -200 C to 1000 C",
        },
        nu: Uncertainty {
            rel: Ratio::new(0.005 / 0.16),
            basis: "half the last digit of 0.16; constant from -200 C to 1000 C per the sheet",
        },
        rho: Uncertainty {
            rel: Ratio::new(0.005 / 3.15 + 3.0 * 2.2e-6 * 10.0),
            basis: "half the last digit of 3.15 x10^3 kg/m^3 (20 C), plus 3 alpha 10 K for the volume \
                change to either end of the range",
        },
        alpha: Uncertainty {
            rel: Ratio::new((0.05 + (2.328 - 2.201)) / 2.2),
            basis: "half the last digit of 2.2e-6 /C plus the curve's largest departure from its 20 C \
                value (2.201e-6) over 10 C to 30 C (2.328e-6 /K at 30 C), read off the December 2019 \
                expansion sheet",
        },
        k: Uncertainty {
            rel: Ratio::new((5.0 + (184.7 - 180.3)) / 180.0),
            basis: "half the last significant digit of 180 W/(m K) plus the curve's largest departure \
                from its 20 C value (180.3) over 10 C to 30 C (184.7 at 10 C), read off the December \
                2019 conductivity sheet",
        },
        cp: Uncertainty {
            rel: Ratio::new((5.0 + (676.9 - 660.3)) / 680.0),
            basis: "half the last significant digit of 680 J/(kg K) plus the curve's largest departure \
                from its 20 C value (676.9) over 10 C to 30 C (660.3 at 10 C), read off the December \
                2019 conductivity sheet",
        },
    },
    citation: "Mersen, Boostec SiC Silicon Carbide Material, p. 8, Properties Boostec silicon carbide \
        (https://de.mersen.com/sites/default/files/files_imported/gs-boostec-sic-silicon-carbide-mersen.pdf, \
        PDF dated June 2019, accessed 2026-12-08): E = 420 GPa and nu = 0.16 (-200 C to 1000 C), bulk \
        density 3.15 x10^3 kg/m^3 (20 C), at 20 C CTE = 2.2e-6 /C, thermal conductivity = 180 W/(m K), \
        specific heat = 680 J/(kg K). Mersen, Thermal expansion of Boostec SiC, revised December 2019 \
        (https://de.mersen.com/sites/default/files/files_imported/2019-12-gs-boostec-thermal-expansion-mersen.pdf, \
        accessed 2026-12-08), and Mersen, Thermal conductivity of Boostec SiC, revised December 2019 \
        (https://us.mersen.com/sites/default/files/files_imported/2019-12-gs-boostec-thermal-conductivity-mersen.pdf, \
        accessed 2026-12-08): CTE, specific heat and conductivity curves, read off the vector paths at \
        283.15, 293.15 and 303.15 K. Valid 283.15 K to 303.15 K.",
};

/// Materion I-220-H instrument-grade beryllium (hot isostatic pressed, ≥ 98% Be), from Materion's data
/// sheet DS-HPP-611 (© 4.9.2024), with Poisson's ratio from Materion's tech brief TB-HPP-319
/// (© 2.6.2024).
///
/// DS-HPP-611 gives one row of "typical physical properties" for I-70-H and I-220-H: density 1.85 g/cm³
/// (0.067 lb/in³), elastic modulus 290 GPa (42 msi), specific heat 1.95 J/g/°C (0.46 BTU/lb/°F),
/// conductivity 216 W/(m·K) (125 BTU/hr·ft·°F) at 25 °C, and expansion 11.3 ppm/°C (6.3 ppm/°F) over
/// 25 °C to 100 °C. It gives no Poisson's ratio. TB-HPP-319 says beryllium's reported values "range from
/// 0.01 to 0.085" and that "the most commonly accepted value is 0.02"; the record takes 0.02. It also
/// gives beryllium's specific heat "at room temperature" as 0.46 gm calories/°C, the same 0.46 as the
/// data sheet's US column (a calorie per gram per °C is a Btu per pound per °F), which dates the
/// sheet's cp to room temperature.
///
/// Valid 298.15 K to 373.15 K (25 °C to 100 °C), the range the expansion is the mean over.
///
/// Uncertainty: half the last digit of the SI column; for cp, the 1.2% between the sheet's SI and US
/// columns, which is larger. ρ adds 3·α·75 K for the volume change across the range (the sheet states no
/// temperature for it; 25 °C assumed). ν's bound (half its last digit, 25%) does not hold the spread of
/// the values TB-HPP-319 reports (0.01 to 0.085): that is scatter between measurements, which this
/// crate's bound leaves out, and a relative bound of 1 or more says nothing. The change of k and cp across
/// the range is not given and not in the bound.
pub(crate) const BERYLLIUM_I_220_H: Material = Material {
    name: "I-220-H",
    e: Stress::new(290e9),
    nu: Ratio::new(0.02),
    rho: Density::new(1.85e3),
    alpha: Cte::new(11.3e-6),
    k: Conductivity::new(216.0),
    cp: SpecificHeat::new(1.95e3),
    valid: ValidRange {
        min: Temperature::new(298.15),
        max: Temperature::new(373.15),
    },
    uncertainty: Uncertainties {
        e: Uncertainty {
            rel: Ratio::new(5.0 / 290.0),
            basis: "half the last significant digit of 290 GPa (two digits; 42 msi agrees); a typical \
                value, no scatter given",
        },
        nu: Uncertainty {
            rel: Ratio::new(0.005 / 0.02),
            basis: "half the last digit of 0.02 (TB-HPP-319's most commonly accepted value); NOT the \
                spread of reported values, 0.01 to 0.085, which this crate's bound leaves out",
        },
        rho: Uncertainty {
            rel: Ratio::new(0.005 / 1.85 + 3.0 * 11.3e-6 * 75.0),
            basis: "half the last digit of 1.85 g/cm^3, plus 3 alpha 75 K for the volume change from \
                25 C (assumed; the sheet states no temperature) across the range",
        },
        alpha: Uncertainty {
            rel: Ratio::new(0.05 / 11.3),
            basis: "half the last digit of 11.3 ppm/C, the mean over 25 C to 100 C, which is the \
                record's range",
        },
        k: Uncertainty {
            rel: Ratio::new(0.5 / 216.0),
            basis: "half the last digit of 216 W/(m K), at 25 C; its change up to 100 C is not given \
                and not in the bound",
        },
        cp: Uncertainty {
            rel: Ratio::new((1.95e3 - 0.46 * J_KGK_PER_BTU_LB_F) / 1.95e3),
            basis: "the sheet's own columns: 0.46 BTU/lb/F (x 4186.8 J/(kg K)) = 1926 J/(kg K) lies 1.2% \
                below 1.95 J/(g C), more than half the last digit of either; at room temperature \
                (TB-HPP-319: 0.46 cal/(g C)), and its change up to 100 C is not given and not in the \
                bound",
        },
    },
    citation: "Materion, I-70-H and I-220-H Beryllium, data sheet DS-HPP-611, (c) 4.9.2024 \
        (https://hkvxni.files.cmp.optimizely.com/download/a0b9e6e0f75f11eebf51367a729f0e29, accessed \
        2026-12-08), Typical Physical Properties: density 1.85 g/cm^3, elastic modulus 290 GPa (42 msi), \
        specific heat 1.95 J/g/C (0.46 BTU/lb/F), thermal conductivity at 25 C 216 W/(m K), thermal \
        expansion at 25-100 C 11.3 ppm/C. Poisson's ratio: Materion, Acoustic Properties of Beryllium, \
        tech brief TB-HPP-319, (c) 2.6.2024 \
        (https://hkvxni.files.cmp.optimizely.com/download/5c819640ed3111eeae6eca0979eb494a, accessed \
        2026-12-08): reported values range from 0.01 to 0.085, the most commonly accepted value is 0.02; \
        Miscellaneous, specific heat at room temperature 0.46 gm calories/C. \
        Valid 298.15 K to 373.15 K, the range of the expansion.",
};
