//! Glass records: mechanical and thermal properties only, from the makers' data sheets (user's
//! follow-up of 2026-12-08; ADR-0069).
//!
//! The data sheets give each value once, at one temperature or as a mean over one range; they give no
//! curve (TIE-31 draws one, for N-BK7's conductivity). A record's range is the range its CTE is the mean over, and its bound is made of the sheet's
//! last digit, the maker's stated accuracy where there is one, and the spread between two editions of
//! the same sheet where there are two. A value the sheet gives at one temperature (E, ν, k, cp) may move
//! across the range by more than its bound; where the sheet does not give that change, the bound does
//! not hold it, and the `basis` says so.

use super::{Material, Uncertainties, Uncertainty, ValidRange};
use rumi_core::{Conductivity, Cte, Density, Ratio, SpecificHeat, Stress, Temperature};

/// SCHOTT N-BK7 (glass code 517642.251), from SCHOTT's data sheet "As of 01-Dec-2023", with the
/// measurement notes of SCHOTT TIE-31 (version October 2018).
///
/// The sheet gives E = 82 ×10³ N/mm², μ = 0.206, ρ = 2.51 g/cm³, α(−30 °C; +70 °C) = 7.1 ×10⁻⁶ /K,
/// cp = 0.858 J/(g·K) and λ = 1.114 W/(m·K). TIE-31 says what each is: E and μ are guideline values
/// measured at room temperature, E to ±1% to ±2% (§2); α(−30; +70) is the mean coefficient "relevant for
/// room temperature" (§7); λ is at 90 °C, to ±5% (§8); cp is the mean over 20 °C to 100 °C (§9).
///
/// Valid 243.15 K to 343.15 K (−30 °C to +70 °C), the range α is the mean over.
///
/// Uncertainty. E: TIE-31's ±2% plus half the last digit. ν, α, cp: half the last digit (TIE-31 gives
/// no accuracy for them). ρ: half the last digit plus 3·α·50 K, the volume change from 20 °C to either
/// end of the range (TIE-31 §1: density falls as the glass expands; the sheet states no temperature for
/// ρ, so 20 °C is assumed). k: TIE-31's ±5% plus half the last digit, plus the drift TIE-31 Fig. 6 (p. 7)
/// draws: its N-BK7 curve, read off the figure's vector paths against the 200 K, 300 K and 400 K and the
/// 1.0 and 1.4 W/(m·K) grid lines, runs from 1.111 W/(m·K) at 243.15 K to 1.173 at its end, 317 K, a
/// rise of 5.3% of its end value. The curve stops at 317 K: the further change up to 343.15 K, and on to
/// the sheet's 90 °C (363.15 K), is not drawn and not in the bound. (The figure's level is not the
/// sheet's: it is 5% above 1.114 at 317 K, though k rises with temperature; only its shape is used.)
pub(crate) const N_BK7: Material = Material {
    name: "N-BK7",
    e: Stress::new(82.0e9),
    nu: Ratio::new(0.206),
    rho: Density::new(2.51e3),
    alpha: Cte::new(7.1e-6),
    k: Conductivity::new(1.114),
    cp: SpecificHeat::new(0.858e3),
    valid: ValidRange {
        min: Temperature::new(243.15),
        max: Temperature::new(343.15),
    },
    uncertainty: Uncertainties {
        e: Uncertainty {
            rel: Ratio::new(0.02 + 0.5 / 82.0),
            basis: "TIE-31 section 2: E measured to +-1% to +-2% (2% taken), plus half the last digit of \
                82 x10^3 N/mm^2",
        },
        nu: Uncertainty {
            rel: Ratio::new(0.0005 / 0.206),
            basis: "half the last digit of 0.206; SCHOTT gives a guideline value and no accuracy",
        },
        rho: Uncertainty {
            rel: Ratio::new(0.005 / 2.51 + 3.0 * 7.1e-6 * 50.0),
            basis: "half the last digit of 2.51 g/cm^3, plus 3 alpha 50 K for the volume change from \
                20 C (assumed; the sheet states no temperature) to either end of the range",
        },
        alpha: Uncertainty {
            rel: Ratio::new(0.05 / 7.1),
            basis: "half the last digit of 7.1e-6 /K, the mean over -30 C to +70 C, which is the \
                record's range",
        },
        k: Uncertainty {
            rel: Ratio::new(0.05 + 0.0005 / 1.114 + (1.173 - 1.111) / 1.173),
            basis: "TIE-31 section 8: lambda at 90 C to +-5%, plus half the last digit of 1.114, plus \
                5.3%, the rise of TIE-31 Fig. 6's N-BK7 curve (vector paths) from 1.111 W/(m K) at \
                243.15 K to 1.173 at its end, 317 K; the change from 317 K to 343.15 K and on to 90 C \
                is not drawn and not in the bound",
        },
        cp: Uncertainty {
            rel: Ratio::new(0.0005 / 0.858),
            basis: "half the last digit of 0.858 J/(g K), the mean over 20 C to 100 C (TIE-31 section \
                9); no accuracy given, and its change below 20 C is not given and not in the bound",
        },
    },
    citation: "SCHOTT, Datasheet SCHOTT N-BK7, glass code 517642.251, As of 01-Dec-2023 \
        (https://media.schott.com/api/public/content/41e799d0bf874807a0bb8e702fbb75b5, accessed \
        2026-12-08): E = 82 x10^3 N/mm^2, mu = 0.206, rho = 2.51 g/cm^3, alpha(-30/+70 C) = 7.1e-6 /K, \
        cp = 0.858 J/(g K), lambda = 1.114 W/(m K). SCHOTT, TIE-31 Mechanical and thermal properties of \
        optical glass, version October 2018 \
        (https://media.schott.com/api/public/content/9829e2cacc7b489bb82f9950f1ef4504, accessed \
        2026-12-08): E and mu at room temperature, E to +-1% to +-2% (section 2); alpha(-30; +70) the \
        mean for room temperature (section 7); lambda at 90 C to +-5% (section 8), and Fig. 6, p. 7, the \
        N-BK7 conductivity curve, 236 K to 317 K, read off its vector paths; cp the mean over \
        20 C to 100 C (section 9). Valid 243.15 K to 343.15 K, the range of alpha.",
};

/// Corning HPFS® 7980 fused silica, from Corning's product information sheet of February 2014, with the
/// sheet of 30 September 2003 as a second edition.
///
/// 2014 ("all values @ 25 °C unless otherwise stated"): E = 73 GPa, ν = 0.16, ρ = 2.20 g/cm³, mean CTE
/// 0.52 ×10⁻⁶ /K over 5 °C to 35 °C (ASTM E-228), cp = 0.770 J/(g·K), k = 1.38 W/(m·K). 2003 (all values
/// at 25 °C): E = 72.7 GPa, ν = 0.16, ρ = 2.201 g/cm³, the same CTE, k = 1.30 W/(m·K), and no specific
/// heat. The record takes the 2014 values.
///
/// Valid 278.15 K to 308.15 K (5 °C to 35 °C), the range the CTE is the mean over.
///
/// Uncertainty: the spread between the two editions plus half the last digit of the 2014 value. cp is in
/// the 2014 sheet only: half its last digit. ρ adds 3·α·20 K for the volume change from 25 °C to either
/// end of the range. The change of E, k and cp across the range is not given and not in the bound.
pub(crate) const CORNING_7980: Material = Material {
    name: "Corning 7980",
    e: Stress::new(73.0e9),
    nu: Ratio::new(0.16),
    rho: Density::new(2.20e3),
    alpha: Cte::new(0.52e-6),
    k: Conductivity::new(1.38),
    cp: SpecificHeat::new(0.770e3),
    valid: ValidRange {
        min: Temperature::new(278.15),
        max: Temperature::new(308.15),
    },
    uncertainty: Uncertainties {
        e: Uncertainty {
            rel: Ratio::new((0.3 + 0.5) / 73.0),
            basis: "spread between the 2014 (73 GPa) and 2003 (72.7 GPa) sheets plus half the last \
                digit of 73 GPa",
        },
        nu: Uncertainty {
            rel: Ratio::new(0.005 / 0.16),
            basis: "half the last digit of 0.16; both sheets give 0.16",
        },
        rho: Uncertainty {
            rel: Ratio::new((0.001 + 0.005) / 2.20 + 3.0 * 0.52e-6 * 20.0),
            basis: "spread between 2.20 (2014) and 2.201 g/cm^3 (2003) plus half the last digit of \
                2.20, plus 3 alpha 20 K for the volume change from 25 C to either end of the range",
        },
        alpha: Uncertainty {
            rel: Ratio::new(0.005 / 0.52),
            basis: "half the last digit of 0.52e-6 /K (both sheets), the mean over 5 C to 35 C, which \
                is the record's range",
        },
        k: Uncertainty {
            rel: Ratio::new((0.08 + 0.005) / 1.38),
            basis: "spread between 1.38 (2014) and 1.30 W/(m K) (2003) plus half the last digit of \
                1.38; its change across the range is not given and not in the bound",
        },
        cp: Uncertainty {
            rel: Ratio::new(0.0005 / 0.770),
            basis: "half the last digit of 0.770 J/(g K), at 25 C, in the 2014 sheet only (2003 gives \
                none); its change across the range is not given and not in the bound",
        },
    },
    citation: "Corning, Corning HPFS 7979, 7980, 8655 Fused Silica, Optical Materials Product \
        Information, Corning/Specialty Materials/Product Information Sheet 7979, 7980 and 8655, \
        February 2014, p. 3 (copy at https://www.edmundoptics.co.uk/ViewDocument/Corning%20Fused%20Silica%20Grades.pdf, \
        accessed 2026-12-08; corning.com refuses automated fetches): at 25 C, E = 73 GPa, nu = 0.16, \
        rho = 2.20 g/cm^3, mean CTE 5 C to 35 C = 0.52e-6 /K (ASTM E-228), cp = 0.770 J/(g K), \
        k = 1.38 W/(m K). Second edition: Corning, HPFS Fused Silica Standard Grade, Corning code 7980, \
        30 September 2003, p. 2 (copy at https://www.alkor.net/images/HPFS_Standard%20Grade_ProductSheet.pdf, \
        accessed 2026-12-08): at 25 C, E = 72.7 GPa, nu = 0.16, rho = 2.201 g/cm^3, the same CTE, \
        k = 1.30 W/(m K), no specific heat. Valid 278.15 K to 308.15 K, the range of the CTE.",
};
