//! Partial records (ADR-0073, the user's "Partial records" of 2026-12-09): each value a maker's sheet gives, with the
//! bound a complete record would give it, and no other. A value no sheet read gives is `None`, and `missing` says
//! which sheets were read and what they lack.
//!
//! Momentive RTV566 has no record: its sheet (HCD-10320, rev. 11/5/2015) gives the specific gravity of each part
//! uncured (A 1.49, B 1.15), the mix ratio, hardness, tensile strength, elongation and service range, and no property
//! of the cured rubber a record holds.

use super::{Uncertainty, ValidRange, W_MK_PER_BTU_HR_FT_F};
use crate::record::{CteBound, Record, RecordUncertainties};
use rumi_core::{Conductivity, Cte, Density, SpecificHeat, Stress, Temperature};

/// Stainless steel 416 (UNS S41600, martensitic), from Ulbrich's sheet, with Swiss Steel's beside it.
///
/// Ulbrich, "416 Stainless, UNS S41600" (wire; Revision 6.1.2015), p. 2, Physical Properties: density 7.80 g/cm³;
/// modulus of elasticity in tension 200 ×10³ MPa; thermal conductivity 24.9 W/(m·K) at 94 °C; specific heat
/// 0.460 J/(g·°C), 0–100 °C; mean CTE 9.90 µm/(m·°C), 0–100 °C. Swiss Steel International / Ugitech, "416 Technical
/// Datasheet" (undated; file "4-21", modified 2021-05-11), p. 2, Physical Properties (Typical): density 7.6 g/cm³;
/// modulus in tension 205,000 MPa (printed "29.7 x 10⁻⁶ psi", meaning ×10⁶); conductivity 25.1 W/(m·°C) at 20 °C;
/// mean CTE 10.8 ×10⁻⁶ /°C over 20–200 °C (another range, not used). Neither gives Poisson's ratio or names the
/// condition of its physical properties.
///
/// Valid 273.15 K to 373.15 K (0 °C to 100 °C), the range Ulbrich's CTE and specific heat are the means over.
///
/// Uncertainty. E: the spread to Swiss Steel's 205 GPa plus half Ulbrich's last digit (0.5 ×10³ MPa). ρ: the spread
/// to Swiss Steel's 7.6 plus half the last digit, plus 3·α·80 K for the volume change from 20 °C (assumed; neither
/// sheet states a temperature) to 100 °C. k: the spread between 24.9 at 94 °C and 25.1 at 20 °C plus half the last
/// digit; the two points span most of the range, and no curve between them is given. α, cp: half the last digit.
pub(crate) const STAINLESS_416: Record = Record {
    name: "416",
    e: Some(Stress::new(200.0e9)),
    nu: None,
    rho: Some(Density::new(7.80e3)),
    alpha: Some(Cte::new(9.90e-6)),
    k: Some(Conductivity::new(24.9)),
    cp: Some(SpecificHeat::new(0.460e3)),
    valid: ValidRange {
        min: Temperature::new(273.15),
        max: Temperature::new(373.15),
    },
    uncertainty: RecordUncertainties {
        e: Some(Uncertainty {
            rel: rumi_core::Ratio::new((205.0 - 200.0 + 0.5) / 200.0),
            basis: "spread between Ulbrich's 200 x10^3 MPa and Swiss Steel's 205,000 MPa, plus half Ulbrich's last \
                digit",
        }),
        nu: None,
        rho: Some(Uncertainty {
            rel: rumi_core::Ratio::new((7.80 - 7.6 + 0.005) / 7.80 + 3.0 * 9.90e-6 * 80.0),
            basis: "spread between Ulbrich's 7.80 and Swiss Steel's 7.6 g/cm^3 plus half the last digit, plus 3 alpha \
                80 K for the volume change from 20 C (assumed; no sheet states it) to 100 C",
        }),
        alpha: Some(CteBound::Relative(Uncertainty {
            rel: rumi_core::Ratio::new(0.005 / 9.90),
            basis: "half the last digit of 9.90 um/(m C), Ulbrich's mean over 0-100 C",
        })),
        k: Some(Uncertainty {
            rel: rumi_core::Ratio::new((25.1 - 24.9 + 0.05) / 24.9),
            basis: "spread between Ulbrich's 24.9 W/(m K) at 94 C and Swiss Steel's 25.1 at 20 C, plus half the last \
                digit; the drift between the two points is not given",
        }),
        cp: Some(Uncertainty {
            rel: rumi_core::Ratio::new(0.0005 / 0.460),
            basis: "half the last digit of 0.460 J/(g C), Ulbrich's mean over 0-100 C",
        }),
    },
    missing: "Poisson's ratio: neither Ulbrich's (rev. 6.1.2015) nor Swiss Steel's (2021) 416 sheet gives one, and the \
        handbooks read give it for annealed austenitic and duplex grades only (Euro Inox / SCI design manual) or not at \
        all (Atlas Steels' handbook)",
    citation: "Ulbrich, 416 Stainless, UNS S41600 (Revision 6.1.2015), p. 2, Physical Properties: 7.80 g/cm^3, \
        200 x10^3 MPa, 24.9 W/(m K) at 94 C, 0.460 J/(g C) and 9.90 um/(m C) over 0-100 C; \
        https://www.ulbrich.com/uploads/data-sheets/416-Stainless-Wire-UNS-S41600.pdf. Swiss Steel International, \
        416 Technical Datasheet (file 4-21), p. 2: 7.6 g/cm^3, 205,000 MPa, 25.1 W/(m C) at 20 C.",
};

/// 3M Scotch-Weld Epoxy Adhesive 2216 B/A, Gray, cured: its expansion and conductivity.
///
/// 3M, "Scotch-Weld Epoxy Adhesive 2216 B/A, Technical Data", August 2005 (78-6900-9583-7), p. 2, Typical Cured
/// Thermal Properties, Gray: thermal conductivity 0.228 Btu·ft/(ft²·h·°F) (no temperature stated); CTE 102 ×10⁻⁶ /°C
/// between 0 and 40 °C (134 ×10⁻⁶ between 40 and 80 °C, another range). Full cure: 7 days at 24 °C, 2 h at 66 °C or
/// 30 min at 93 °C (p. 3).
///
/// Valid 273.15 K to 313.15 K (0 °C to 40 °C), the range the CTE is given over.
///
/// Uncertainty: half the last digit of each. The conductivity's temperature is not stated, so its drift over the
/// range is not in the bound.
pub(crate) const SCOTCH_WELD_2216_GRAY: Record = Record {
    name: "2216 Gray",
    e: None,
    nu: None,
    rho: None,
    alpha: Some(Cte::new(102.0e-6)),
    k: Some(Conductivity::new(0.228 * W_MK_PER_BTU_HR_FT_F)),
    cp: None,
    valid: ValidRange {
        min: Temperature::new(273.15),
        max: Temperature::new(313.15),
    },
    uncertainty: RecordUncertainties {
        e: None,
        nu: None,
        rho: None,
        alpha: Some(CteBound::Relative(Uncertainty {
            rel: rumi_core::Ratio::new(0.5 / 102.0),
            basis: "half the last digit of 102 x10^-6 /C, the sheet's value over 0-40 C",
        })),
        k: Some(Uncertainty {
            rel: rumi_core::Ratio::new(0.0005 / 0.228),
            basis: "half the last digit of 0.228 Btu ft/(ft^2 h F) (x 1.730735 W/(m K)); the sheet states no \
                temperature, so the drift over the range is not in the bound",
        }),
        cp: None,
    },
    missing: "Young's modulus, Poisson's ratio, density and specific heat: 3M's sheet (August 2005) gives a shear \
        modulus by torsion pendulum (342 MPa at 24 C, p. 5), which alone gives neither E nor nu; the weights per \
        gallon of base and accelerator, uncured, not the cured density; and no specific heat",
    citation: "3M, Scotch-Weld Epoxy Adhesive 2216 B/A, Technical Data, August 2005 (78-6900-9583-7), p. 2, Typical \
        Cured Thermal Properties, Gray: 0.228 Btu ft/(ft^2 h F), 102 x10^-6 /C between 0 and 40 C; copy at \
        https://www.aircraftspruce.ca/catalog/pdf/02-00045tds.pdf",
};

/// Dow DOWSIL 93-500 Space Grade Encapsulant, cured: its density and expansion.
///
/// Dow, "DOWSIL 93-500 Space Grade Encapsulant", Form No. 11-1811-01 A (2017): specific gravity, cured, 1.03 (p. 1);
/// linear CTE by TMA 300 ppm/°C, no temperature range given (p. 2); silicone elastomers "-45 to 200°C (-49 to 392°F)
/// for long periods" (p. 3, a general statement).
///
/// Valid 228.15 K to 473.15 K (−45 °C to 200 °C), the sheet's long-term service range: it gives the CTE for no range,
/// so the record takes the range the sheet says the material is used over, and the CTE's drift across it is not in
/// the bound.
///
/// Uncertainty. ρ: half the last digit of 1.03, plus 0.3% for the water the specific gravity is relative to (no
/// temperature is named: water is 0.99997 g/cm³ at 4 °C and 0.99705 at 25 °C), plus 3·α·175 K for the volume change
/// from 25 °C (assumed) to 200 °C. α: half the last digit of 300.
pub(crate) const DOWSIL_93_500: Record = Record {
    name: "93-500",
    e: None,
    nu: None,
    rho: Some(Density::new(1.03e3)),
    alpha: Some(Cte::new(300.0e-6)),
    k: None,
    cp: None,
    valid: ValidRange {
        min: Temperature::new(228.15),
        max: Temperature::new(473.15),
    },
    uncertainty: RecordUncertainties {
        e: None,
        nu: None,
        rho: Some(Uncertainty {
            rel: rumi_core::Ratio::new(0.005 / 1.03 + 0.003 + 3.0 * 300.0e-6 * 175.0),
            basis: "half the last digit of the cured specific gravity 1.03, plus 0.3% for the unnamed water \
                temperature, plus 3 alpha 175 K for the volume change from 25 C (assumed) to 200 C",
        }),
        alpha: Some(CteBound::Relative(Uncertainty {
            rel: rumi_core::Ratio::new(0.5 / 300.0),
            basis: "half the last digit of 300 ppm/C (TMA); the sheet gives no range, so the drift over the \
                service range is not in the bound",
        })),
        k: None,
        cp: None,
    },
    missing: "Young's modulus, Poisson's ratio, conductivity and specific heat: Dow's sheet (Form 11-1811-01 A, \
        2017) gives none of them (hardness, elongation, tensile strength, a DSC hardening transition at -120 C)",
    citation: "Dow, DOWSIL 93-500 Space Grade Encapsulant, Form No. 11-1811-01 A (2017): specific gravity, cured, \
        1.03 (p. 1); linear CTE by TMA 300 ppm/C (p. 2); service -45 to 200 C (p. 3); copy at \
        https://www.polymer-g.com/wp-content/uploads/93-500.pdf",
};
