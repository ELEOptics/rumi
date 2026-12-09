//! Low-expansion glass and glass-ceramic records (ADR-0073, the user's "Absolute bound on α" of 2026-12-09): their
//! makers give the mean CTE as 0 ± a band, so each record's `alpha` is the band's centre, zero, with an
//! [`CteBound::Absolute`] bound of its half-width. Every other value is the sheet's, bounded by half its last digit:
//! neither sheet states an accuracy for them, or their change across the range, so that drift is not in the bounds.

use super::{Uncertainty, ValidRange};
use crate::record::{CteBound, Record, RecordUncertainties};
use rumi_core::{Conductivity, Cte, Density, Ratio, SpecificHeat, Stress, Temperature};

const ZERODUR_CITATION: &str = "SCHOTT, ZERODUR Glass-ceramic with near-zero thermal expansion (ENGLISH 08/2024), \
    p. 1, Table 1, CTE (0 C; 50 C) specification tolerances: Class 2 0 +- 0.100, Class 1 0 +- 0.050, Class 0 0 +- \
    0.020, Class 0 Special 0 +- 0.010, Class 0 Extreme 0 +- 0.007 ppm/K; p. 4, Table 3: E at 20 C 90.3 GPa (mean \
    value), Poisson's ratio 0.24, density 2.53 g/cm^3, lambda at 20 C 1.46 W/(m K), cp at 20 C 0.80 J/(g K); \
    https://media.schott.com/api/public/content/3395a24104204531be2839378a783e3d";

/// A ZERODUR record of the expansion class whose band is `band_ppm` ppm/K. SCHOTT's sheet (08/2024) gives the class
/// bounds for the mean CTE over 0 °C to 50 °C (Table 1) and one set of other values for every class (Table 3).
///
/// Valid 273.15 K to 323.15 K (0 °C to 50 °C), the range the class bounds hold over.
///
/// Uncertainty: half the last digit of each value of Table 3; ρ also takes 3·α·30 K at the class's largest |α|, for
/// the volume change from 20 °C (assumed; the table names no temperature for ρ) to 50 °C.
const fn zerodur(name: &'static str, band_ppm: f64, alpha_basis: &'static str) -> Record {
    Record {
        name,
        e: Some(Stress::new(90.3e9)),
        nu: Some(Ratio::new(0.24)),
        rho: Some(Density::new(2.53e3)),
        alpha: Some(Cte::new(0.0)),
        k: Some(Conductivity::new(1.46)),
        cp: Some(SpecificHeat::new(0.80e3)),
        valid: ValidRange {
            min: Temperature::new(273.15),
            max: Temperature::new(323.15),
        },
        uncertainty: RecordUncertainties {
            e: Some(Uncertainty {
                rel: Ratio::new(0.05 / 90.3),
                basis: "half the last digit of 90.3 GPa (mean value at 20 C); the sheet states no accuracy",
            }),
            nu: Some(Uncertainty {
                rel: Ratio::new(0.005 / 0.24),
                basis: "half the last digit of 0.24",
            }),
            rho: Some(Uncertainty {
                rel: Ratio::new(0.005 / 2.53 + 3.0 * band_ppm * 1e-6 * 30.0),
                basis: "half the last digit of 2.53 g/cm^3, plus 3 alpha 30 K at the class's largest |alpha| for the \
                    volume change from 20 C (assumed) to 50 C",
            }),
            alpha: Some(CteBound::Absolute {
                bound: Cte::new(band_ppm * 1e-6),
                basis: alpha_basis,
            }),
            k: Some(Uncertainty {
                rel: Ratio::new(0.005 / 1.46),
                basis: "half the last digit of 1.46 W/(m K) at 20 C; its drift over the range is not given",
            }),
            cp: Some(Uncertainty {
                rel: Ratio::new(0.005 / 0.80),
                basis: "half the last digit of 0.80 J/(g K) at 20 C; its drift over the range is not given",
            }),
        },
        missing: "",
        citation: ZERODUR_CITATION,
    }
}

pub(crate) const ZERODUR_CLASS_2: Record = zerodur(
    "ZERODUR class 2",
    0.100,
    "the class's band, 0 +- 0.100 ppm/K for the mean CTE over 0-50 C (Table 1)",
);
pub(crate) const ZERODUR_CLASS_1: Record = zerodur(
    "ZERODUR class 1",
    0.050,
    "the class's band, 0 +- 0.050 ppm/K for the mean CTE over 0-50 C (Table 1)",
);
pub(crate) const ZERODUR_CLASS_0: Record = zerodur(
    "ZERODUR class 0",
    0.020,
    "the class's band, 0 +- 0.020 ppm/K for the mean CTE over 0-50 C (Table 1)",
);
pub(crate) const ZERODUR_CLASS_0_SPECIAL: Record = zerodur(
    "ZERODUR class 0 Special",
    0.010,
    "the class's band, 0 +- 0.010 ppm/K for the mean CTE over 0-50 C (Table 1)",
);
pub(crate) const ZERODUR_CLASS_0_EXTREME: Record = zerodur(
    "ZERODUR class 0 Extreme",
    0.007,
    "the class's band, 0 +- 0.007 ppm/K for the mean CTE over 0-50 C (Table 1)",
);

/// Corning ULE 7972, from Corning's product information sheet of 16 August 2006: "The mean CTE shall be 0 ± 30 ppb/°C
/// from 5°C to 35°C with a 95% confidence level" (p. 1); p. 3, Properties, "all values @ 25 ºC": E 67.6 GPa,
/// ν 0.17, ρ 2.21 g/cm³, K 1.31 W/(m·°C), mean cp 767 J/(kg·°C).
///
/// Valid 278.15 K to 308.15 K (5 °C to 35 °C), the range the CTE band holds over.
///
/// Uncertainty: half the last digit of each; ρ also takes 3·30 ppb/K·20 K, the volume change from 25 °C to the
/// range's far end, 5 °C. The CTE band is at 95% confidence, so it is not a hard bound: the `basis` says so.
pub(crate) const ULE_7972: Record = Record {
    name: "ULE 7972",
    e: Some(Stress::new(67.6e9)),
    nu: Some(Ratio::new(0.17)),
    rho: Some(Density::new(2.21e3)),
    alpha: Some(Cte::new(0.0)),
    k: Some(Conductivity::new(1.31)),
    cp: Some(SpecificHeat::new(767.0)),
    valid: ValidRange {
        min: Temperature::new(278.15),
        max: Temperature::new(308.15),
    },
    uncertainty: RecordUncertainties {
        e: Some(Uncertainty {
            rel: Ratio::new(0.05 / 67.6),
            basis: "half the last digit of 67.6 GPa at 25 C; the sheet states no accuracy",
        }),
        nu: Some(Uncertainty {
            rel: Ratio::new(0.005 / 0.17),
            basis: "half the last digit of 0.17",
        }),
        rho: Some(Uncertainty {
            rel: Ratio::new(0.005 / 2.21 + 3.0 * 30.0e-9 * 20.0),
            basis: "half the last digit of 2.21 g/cm^3 at 25 C, plus 3 alpha 20 K at 30 ppb/K for the volume change \
                from 25 C to the range's far end, 5 C",
        }),
        alpha: Some(CteBound::Absolute {
            bound: Cte::new(30.0e-9),
            basis: "the sheet's band, 0 +- 30 ppb/C for the mean CTE from 5 C to 35 C, at a 95% confidence level \
                (p. 1): a confidence bound, not a hard limit",
        }),
        k: Some(Uncertainty {
            rel: Ratio::new(0.005 / 1.31),
            basis: "half the last digit of 1.31 W/(m C) at 25 C; its drift over the range is not given",
        }),
        cp: Some(Uncertainty {
            rel: Ratio::new(0.5 / 767.0),
            basis: "half the last digit of 767 J/(kg C), the sheet's mean specific heat",
        }),
    },
    missing: "",
    citation: "Corning, ULE Corning Code 7972 Ultra Low Expansion Glass (August 16, 2006), p. 1: mean CTE 0 +- 30 \
        ppb/C from 5 C to 35 C, 95% confidence; p. 3, Properties at 25 C: E 67.6 GPa, nu 0.17, rho 2.21 g/cm^3, \
        K 1.31 W/(m C), cp 767 J/(kg C); copy at https://lightmachinery.com/media/1556/ule-2006.pdf",
};
