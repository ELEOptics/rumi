//! Mount-metal records from the makers' data sheets (user's follow-up of 2026-12-08). The crate README
//! says how the ranges and bounds are set, and which mount metals have no record and why.

use super::{J_KGK_PER_BTU_LB_F, Material, Uncertainties, Uncertainty, ValidRange};
use rumi_core::{Conductivity, Cte, Density, Ratio, SpecificHeat, Stress, Temperature};

/// Ti-6Al-4V, mill annealed, from TIMET's data sheet TMC-0150 (TIMETAL® 6-4, Table 2), with ATI's
/// Ti-6Al-4V Grade 5 data sheet (version 1, 1/31/2012) as a second source for the density.
///
/// TIMET's Table 2: density 4.42 g/cm³ (22 °C); thermal conductivity, mill annealed, 6.6 W/(m·K)
/// (3.8 Btu/(hr·ft·°F)) at 20 °C and 10.6 W/(m·K) at 315 °C; specific heat 0.580 J/(g·K)
/// (0.140 Btu/(lb·°F)) at 20 °C and 0.670 at 425 °C; mean CTE 9.0 ×10⁻⁶ /°C over 0–100 °C; Young's
/// modulus 107–122 GPa at 20 °C, "dependent on texture and heat treatment"; Poisson's ratio 0.31 (20 °C).
/// ATI: density 4.47 g/cm³. The record's E is the middle of TIMET's range, 114.5 GPa.
///
/// Valid 273.15 K to 373.15 K (0 °C to 100 °C), the range the CTE is the mean over.
///
/// Uncertainty. E: TIMET's half-range plus half the last digit of its ends. ν, α: half the last digit.
/// ρ: the spread to ATI's value plus half the last digit, plus 3·α·78 K for the volume change from 22 °C
/// to 100 °C. k and cp: the larger of half the last digit and the gap between the sheet's SI and US
/// columns, plus the change from 20 °C to 100 °C on the straight line between the sheet's 20 °C value and
/// its next one (315 °C for k, 425 °C for cp); the sheet gives no point in between, so the line is an
/// estimate of the curve, not a bound on it.
pub(crate) const TI_6AL_4V_ANNEALED: Material = Material {
    name: "Ti-6Al-4V annealed",
    e: Stress::new((107e9 + 122e9) / 2.0),
    nu: Ratio::new(0.31),
    rho: Density::new(4.42e3),
    alpha: Cte::new(9.0e-6),
    k: Conductivity::new(6.6),
    cp: SpecificHeat::new(0.580e3),
    valid: ValidRange {
        min: Temperature::new(273.15),
        max: Temperature::new(373.15),
    },
    uncertainty: Uncertainties {
        e: Uncertainty {
            rel: Ratio::new((7.5 + 0.5) / 114.5),
            basis: "half of TIMET's range, 107 to 122 GPa (texture and heat treatment), plus half the \
                last digit of its ends",
        },
        nu: Uncertainty {
            rel: Ratio::new(0.005 / 0.31),
            basis: "half the last digit of 0.31; a typical value, no scatter given",
        },
        rho: Uncertainty {
            rel: Ratio::new((4.47 - 4.42 + 0.005) / 4.42 + 3.0 * 9.0e-6 * 78.0),
            basis: "spread between TIMET's 4.42 g/cm^3 and ATI's 4.47, plus half the last digit, plus \
                3 alpha 78 K for the volume change from 22 C to 100 C",
        },
        alpha: Uncertainty {
            rel: Ratio::new(0.05 / 9.0),
            basis: "half the last digit of 9.0e-6 /C, the mean over 0 C to 100 C, which is the \
                record's range",
        },
        k: Uncertainty {
            rel: Ratio::new((0.05 + (10.6 - 6.6) * 80.0 / 295.0) / 6.6),
            basis: "half the last digit of 6.6 W/(m K) (the US column, 3.8 Btu/(hr ft F) = 6.58, is \
                closer), plus 1.08 W/(m K), the rise from 20 C to 100 C on the line from 6.6 at 20 C to \
                10.6 at 315 C (an estimate: the sheet gives no point between)",
        },
        cp: Uncertainty {
            rel: Ratio::new(
                (0.140 * J_KGK_PER_BTU_LB_F - 580.0 + (670.0 - 580.0) * 80.0 / 405.0) / 580.0,
            ),
            basis: "the sheet's US column, 0.140 Btu/(lb F) = 586.2 J/(kg K), 1.1% above its SI \
                0.580 J/(g K), plus 17.8 J/(kg K), the rise from 20 C to 100 C on the line from 0.580 \
                at 20 C to 0.670 at 425 C (an estimate: the sheet gives no point between)",
        },
    },
    citation: "TIMET, TIMETAL 6-4, 6-4 ELI & 6-4-.1RU data sheet, TMC-0150, (c)2000 (file modified \
        9 August 2011; https://www.timet.com/documents/datasheets/alpha-and-beta-alloys/timetal-6-4.pdf, \
        accessed 2026-12-08), Table 2 Physical Properties: density 4.42 g/cm^3 (22 C); thermal \
        conductivity, mill annealed, 6.6 W/(m K) at 20 C, 10.6 at 315 C; specific heat 0.580 J/(g K) at \
        20 C, 0.670 at 425 C; mean CTE 0-100 C 9.0e-6 /C; Young's modulus 107-122 GPa at 20 C \
        (dependent on texture and heat treatment; the record takes the middle, 114.5 GPa); Poisson's \
        ratio 0.31 at 20 C. ATI, ATI Ti-6Al-4V, Grade 5 technical data sheet, version 1 (1/31/2012) \
        (https://www.atimaterials.com/Products/Documents/datasheets/titanium/alloyed/ati_6-4_tds_en_v1.pdf, \
        accessed 2026-12-08): density 4.47 g/cm^3. Valid 273.15 K to 373.15 K, the range of the CTE.",
};
