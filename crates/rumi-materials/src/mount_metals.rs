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
/// ATI: density "0.160 lbs/cu. in.; 4.47 gm/cc". The two columns disagree: 0.160 lb/in³ is 4.43 g/cm³
/// (4.47 would be 0.1615 lb/in³), so the record takes ATI's US column, 4.43, as its second source. The
/// record's E is the middle of TIMET's range, 114.5 GPa.
///
/// Valid 273.15 K to 373.15 K (0 °C to 100 °C), the range the CTE is the mean over.
///
/// Uncertainty. E: TIMET's half-range plus half the last digit of its ends. ν, α: half the last digit.
/// ρ: the spread to ATI's 4.43 plus half the last digit, plus 3·α·78 K for the volume change from 22 °C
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
            rel: Ratio::new((4.43 - 4.42 + 0.005) / 4.42 + 3.0 * 9.0e-6 * 78.0),
            basis: "spread between TIMET's 4.42 g/cm^3 and ATI's 0.160 lb/in^3 = 4.43 g/cm^3 (ATI prints \
                4.47 beside it, which is 0.1615 lb/in^3: its two columns disagree, and the record takes \
                the US one), plus half the last digit, plus 3 alpha 78 K for the volume change from 22 C \
                to 100 C",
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
        accessed 2026-12-08): density 0.160 lbs/cu. in. (= 4.43 g/cm^3); 4.47 gm/cc printed beside it. Valid 273.15 K to 373.15 K, the range of the CTE.",
};

/// Invar 36 (Fe-36Ni), from Special Metals' NILO® alloy 36 bulletin (SMC-031, Sept 2004) and Aperam's
/// Invar® strip sheet (June 2012), with Poisson's ratio from Ledbetter and Reed's compilation of the
/// elastic properties of iron-nickel alloys (National Bureau of Standards, J. Phys. Chem. Ref. Data 2,
/// 531, 1973).
///
/// NILO alloy 36: density 8.11 g/cm³ (Table 2), thermal conductivity 10.0 W/(m·°C) at 20 °C (Table 4),
/// typical mean CTE 1.5 ×10⁻⁶ /°C over 20–100 °C (Table 7; 1.3 over −100–20 °C, 2.0 over 20–150 °C),
/// elastic modulus 140 GPa (Table 16). Aperam: density 8.13 g/cm³, specific heat 0.51 J/(g·°C),
/// conductivity 10.5 W/(m·°C), Young's modulus 140 kN/mm² annealed, CTE ≤ 1.5 ×10⁻⁶ /°C over 20–100 °C
/// guaranteed. Ledbetter and Reed, Table 19 (p. 583): Fe-36Ni annealed at 1073 K, Poisson ratio 0.28
/// (Chevenard and Crussard, 1942, torsion-flexure); their Figure 8 (p. 593), the composition dependence,
/// puts the annealed fcc measurements at 36 wt% Ni between 0.24 (Honda and Tanaka, 1926) and 0.33
/// (computed from single-crystal stiffnesses), read off the scanned figure to ±0.005. The compilation
/// recommends no value for the alloys.
///
/// Valid 293.15 K to 373.15 K (20 °C to 100 °C), the range of NILO's mean CTE. Invar's mean CTE changes
/// with the range it is taken over (1.3 below 20 °C, 2.0 up to 150 °C, rising through its Curie point
/// near 220 °C): beyond this range it wants ADR-0065's `Expansion::Curve`, which a record cannot hold.
///
/// Uncertainty. E: half its last significant digit (both makers say 140 GPa). ν: the largest departure of
/// Figure 8's annealed measurements at 36 wt% Ni from 0.28 (0.05, to 0.33) plus the reading. ρ, k: the
/// spread between the two makers plus half the last digit; ρ adds 3·α·80 K. α, cp: half the last digit
/// (cp in Aperam's sheet only, at no stated temperature; its change across the range is not in the bound).
pub(crate) const INVAR_36: Material = Material {
    name: "Invar 36",
    e: Stress::new(140e9),
    nu: Ratio::new(0.28),
    rho: Density::new(8.11e3),
    alpha: Cte::new(1.5e-6),
    k: Conductivity::new(10.0),
    cp: SpecificHeat::new(0.51e3),
    valid: ValidRange {
        min: Temperature::new(293.15),
        max: Temperature::new(373.15),
    },
    uncertainty: Uncertainties {
        e: Uncertainty {
            rel: Ratio::new(5.0 / 140.0),
            basis: "half the last significant digit of 140 GPa (NILO alloy 36 and Aperam agree)",
        },
        nu: Uncertainty {
            rel: Ratio::new((0.33 - 0.28 + 0.005) / 0.28),
            basis: "largest departure from 0.28 of the annealed fcc measurements at 36 wt% Ni in \
                Ledbetter and Reed's Figure 8 (0.24 to 0.33), plus 0.005 for reading the scanned figure",
        },
        rho: Uncertainty {
            rel: Ratio::new((8.13 - 8.11 + 0.005) / 8.11 + 3.0 * 1.5e-6 * 80.0),
            basis: "spread between NILO's 8.11 and Aperam's 8.13 g/cm^3 plus half the last digit, plus \
                3 alpha 80 K for the volume change from 20 C (assumed; neither states a temperature) to \
                100 C",
        },
        alpha: Uncertainty {
            rel: Ratio::new(0.05 / 1.5),
            basis: "half the last digit of 1.5e-6 /C, NILO's typical mean over 20 C to 100 C, which is the \
                record's range (Aperam guarantees <= 1.5e-6 over the same range)",
        },
        k: Uncertainty {
            rel: Ratio::new((10.5 - 10.0 + 0.05) / 10.0),
            basis: "spread between NILO's 10.0 (at 20 C) and Aperam's 10.5 W/(m C) plus half the last \
                digit; its change up to 100 C is not given and not in the bound",
        },
        cp: Uncertainty {
            rel: Ratio::new(0.005 / 0.51),
            basis: "half the last digit of 0.51 J/(g C), Aperam's sheet only, at no stated temperature; \
                its change across the range is not given and not in the bound",
        },
    },
    citation: "Special Metals, NILO alloys, Publication Number SMC-031, (c) 2004 (Sept 04) \
        (https://www.specialmetals.com/documents/technical-bulletins/nilo-alloys.pdf, accessed \
        2026-12-08), NILO alloy 36: Table 2 density 8.11 g/cm^3; Table 4 thermal conductivity at 20 C \
        10.0 W/(m C); Table 7 typical mean CTE 20-100 C 1.5e-6 /C; Table 16 elastic modulus 140 GPa. \
        Aperam Alloys Imphy, Cold Rolled Strip INVAR, (c) June 2012 \
        (https://www.aperam.com/sites/default/files/documents/INVAR.pdf, accessed 2026-12-08): density \
        8.13 g/cm^3, specific heat 0.51 J/(g C), thermal conductivity 10.5 W/(m C), Young modulus 140 \
        kN/mm^2 annealed, guaranteed CTE 20-100 C <= 1.5e-6 /C. Poisson's ratio: H. M. Ledbetter and \
        R. P. Reed, Elastic Properties of Metals and Alloys, I. Iron, Nickel, and Iron-Nickel Alloys, \
        J. Phys. Chem. Ref. Data 2, 531 (1973), National Bureau of Standards \
        (https://srd.nist.gov/jpcrdreprint/1.3253127.pdf, accessed 2026-12-08): Table 19, p. 583, \
        Fe-36Ni annealed 1073 K, 0.28 (Chevenard and Crussard 1942); Figure 8, p. 593, annealed fcc \
        values at 36 wt% Ni 0.24 to 0.33. Valid 293.15 K to 373.15 K, the range of the CTE.",
};

/// Type 304 stainless steel, annealed, from Cleveland-Cliffs' 304/304L product data (May 2021), with
/// Atlas Steels' *Technical Handbook of Stainless Steels* (revised 12/08/2021) and Deutsche Edelstahlwerke's
/// 1.4301 sheet as second sources, and Poisson's ratio from Euro Inox and SCI's *Design Manual for
/// Structural Stainless Steel* (3rd edition, 2006).
///
/// Cleveland-Cliffs: density 8.03 g/cm³; thermal conductivity 16.2 W/(m·K) at 100 °C (21.4 at 500 °C);
/// CTE 16.9 µm/m/K over 0–100 °C; modulus of elasticity 193 ×10³ MPa in tension (78 ×10³ in torsion);
/// specific heat 0.50 kJ/(kg·K) over 0–100 °C. Atlas, Appendix 3 (typical, annealed; p. 53): 7900 kg/m³,
/// 193 GPa, 17.2 µm/m/°C over 0–100 °C, 16.3 W/(m·K) at 100 °C, 500 J/(kg·K) over 0–100 °C. DEW 1.4301
/// (revision 4301-1): 7.90 kg/dm³, 15 W/(m·K) and 500 J/(kg·K) at 20 °C, 16.0 ×10⁻⁶ /K over 20–100 °C.
/// SCI manual, section 3.2.4: EN 10088-1 gives 200 000 N/mm² for the standard austenitic grades, and "a
/// value of 0,3 can be taken for Poisson's ratio" for them; 1.4301 is 304 (section 3.1).
///
/// Valid 273.15 K to 373.15 K (0 °C to 100 °C), the range of the CTE and cp the record takes.
///
/// Cleveland-Cliffs' own moduli imply a lower ν than the SCI manual's: E/(2G) − 1 is 193/156 − 1 = 0.237
/// in its SI column and 28.0/22.4 − 1 = 0.250 in its US column (28.0 and 11.2 ×10³ ksi).
///
/// Uncertainty: the spread between the sources plus half the last digit. ν: the spread from 0.3 down to
/// the lowest ν Cleveland-Cliffs' E and G allow within half their last digits, 192.5/157 − 1 = 0.226
/// (25%); it holds both implied values, 0.237 and 0.250. ρ adds 3·α·80 K. k is given at 100 °C; its fall to 0 °C is taken
/// on the line through DEW's 15 W/(m·K) at 20 °C (an estimate: no source gives a point below 20 °C).
pub(crate) const STAINLESS_304: Material = Material {
    name: "304 annealed",
    e: Stress::new(193e9),
    nu: Ratio::new(0.3),
    rho: Density::new(8.03e3),
    alpha: Cte::new(16.9e-6),
    k: Conductivity::new(16.2),
    cp: SpecificHeat::new(0.50e3),
    valid: ValidRange {
        min: Temperature::new(273.15),
        max: Temperature::new(373.15),
    },
    uncertainty: Uncertainties {
        e: Uncertainty {
            rel: Ratio::new((200.0 - 193.0 + 0.5) / 193.0),
            basis: "spread between 193 GPa (Cleveland-Cliffs, Atlas) and EN 10088-1's 200 GPa (SCI \
                manual 3.2.4) plus half the last digit",
        },
        nu: Uncertainty {
            rel: Ratio::new((0.3 - (192.5 / (2.0 * 78.5) - 1.0)) / 0.3),
            basis: "0.3 is the SCI manual's design value for the standard austenitic grades; \
                Cleveland-Cliffs' E and G imply E/(2G) - 1 = 0.237 (193 and 78 GPa) to 0.250 (28.0 and \
                11.2 x10^3 ksi); the bound reaches 0.226, the lowest those moduli allow within half their \
                last digits (192.5/(2 x 78.5) - 1), so it holds both",
        },
        rho: Uncertainty {
            rel: Ratio::new((8.03 - 7.90 + 0.005) / 8.03 + 3.0 * 16.9e-6 * 80.0),
            basis: "spread between Cleveland-Cliffs' 8.03 and Atlas' and DEW's 7.90 g/cm^3 plus half the \
                last digit, plus 3 alpha 80 K for the volume change from 20 C (assumed) to 100 C",
        },
        alpha: Uncertainty {
            rel: Ratio::new((17.2 - 16.9 + 0.05) / 16.9),
            basis: "spread between Cleveland-Cliffs' 16.9 and Atlas' 17.2 um/m/C (both the mean over \
                0 C to 100 C, the record's range) plus half the last digit; DEW's 16.0 is over 20 C to \
                100 C",
        },
        k: Uncertainty {
            rel: Ratio::new((16.2 - 15.0 + 0.05 + (16.2 - 15.0) * 20.0 / 80.0) / 16.2),
            basis: "16.2 W/(m K) is at 100 C (Atlas 16.3); DEW's 15 at 20 C is 1.2 lower, and the line \
                through both is 0.3 lower again at 0 C (an estimate), plus half the last digit",
        },
        cp: Uncertainty {
            rel: Ratio::new(0.005 / 0.50),
            basis: "half the last digit of 0.50 kJ/(kg K), the mean over 0 C to 100 C; Atlas (0-100 C) \
                and DEW (20 C) both say 500 J/(kg K)",
        },
    },
    citation: "Cleveland-Cliffs, 304/304L Stainless Steel product data, May 2021, p. 4 \
        (https://d1io3yog0oux5.cloudfront.net/_7ce3a04c09e74bf31ff5f89fc888db25/clevelandcliffs/db/1190/10510/file/CLF_ProductData_304-304LSS_052021.pdf, \
        accessed 2026-12-08): density 8.03 g/cm^3; thermal conductivity 16.2 W/(m K) at 100 C; CTE \
        0-100 C 16.9 um/m/K; modulus of elasticity 28.0 x10^3 ksi (193 x10^3 MPa) in tension, 11.2 \
        x10^3 ksi (78 x10^3 MPa) in torsion; specific heat 0-100 C \
        0.50 kJ/(kg K). Atlas Steels, Technical Handbook of Stainless Steels, revised 12/08/2021, \
        Appendix 3 Typical Physical Properties - Annealed Condition, p. 53 \
        (https://atlassteels.com.au/wp-content/uploads/2021/08/Atlas-Steels-Technical-Handbook-of-Stainless-Steels-12-08-21.pdf, \
        accessed 2026-12-08), 304: 7900 kg/m^3, 193 GPa, 17.2 um/m/C (0-100 C), 16.3 W/(m K) at \
        100 C, 500 J/(kg K). Deutsche Edelstahlwerke, 1.4301 data sheet, Revision-No. 4301-1 \
        (https://www.swisssteel-group.com/content-media/documents/Data-Sheets/Stainless-Steel/Datenblatt_4301_UK.pdf, \
        accessed 2026-12-08): 7.90 kg/dm^3, 15 W/(m K) and 500 J/(kg K) at 20 C. Poisson's ratio: Euro \
        Inox and The Steel Construction Institute, Design Manual for Structural Stainless Steel, 3rd \
        edition, 2006, ISBN 2-87997-204-3, section 3.2.4, p. 20 \
        (https://www.cedinox.es/export/sites/cedinox/.galleries/publicaciones-tecnicas/Design-Manual-for-Structural-3ed_EN.pdf, \
        accessed 2026-12-08): 0,3 for the standard austenitic grades, E = 200 000 N/mm^2 (EN 10088-1). \
        Valid 273.15 K to 373.15 K, the range of the CTE and cp.",
};
