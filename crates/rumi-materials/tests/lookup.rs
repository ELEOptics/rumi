//! O7 (plan #186): the mount metal's thermo-mechanical properties come from one cited record, looked up
//! by name within its validity range (ADR-0020).
//!
//! oracle: url MIL-HDBK-5J, *Metallic Materials and Elements for Aerospace Vehicle Structures*
//! (31 January 2003, public domain), section 3.6.2, 6061 alloy:
//! - Table 3.6.2.0(b1), p. 3-264 (6061 sheet, T6): E = 9.9e3 ksi, μ = 0.33, ω = 0.098 lb/in³.
//!   Compared after the exact unit conversion within `CONVERSION_REL`.
//! - Figure 3.6.2.0, p. 3-273 (effect of temperature on the physical properties of 6061; the tables say
//!   "C, K, and α: see Figure 3.6.2.0"), read at 68 °F = 293.15 K off the figure's vector paths against
//!   its major grid lines: α = 12.6e-6 /°F (mean between 70 °F and the indicated temperature, so at 68 °F
//!   the value at room temperature), K (T6) = 87.5 Btu/(hr·ft²·°F/ft), C = 0.2085 Btu/(lb·°F).
//!   Compared within `READ_OFF_REL`.
//!
//! Unit conversions, exact by definition (NIST SP 811, appendix B): 1 lbf = 4.448 221 615 260 5 N,
//! 1 in = 0.0254 m, 1 lb = 0.453 592 37 kg, 1 ft = 0.3048 m, 1 Btu (IT) = 1055.055 852 62 J, 1 °F
//! interval = 1/1.8 K, 1 hr = 3600 s. The handbook does not name its Btu; the IT Btu is assumed (the
//! thermochemical one differs by 0.07%, inside `READ_OFF_REL`).

mod tolerances;

use rumi_core::Temperature;
use rumi_materials::lookup;
use tolerances::{CONVERSION_REL, READ_OFF_REL};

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

fn assert_rel(what: &str, got: f64, want: f64, rel: f64) {
    let err = ((got - want) / want).abs();
    assert!(
        err <= rel,
        "{what}: got {got}, want {want} (relative error {err:e} > {rel:e})"
    );
}

#[test]
#[ignore = "#202: lookup returns Error::NotImplemented until #201 adds the 6061-T6 record"]
fn aluminium_6061_t6_record() {
    let room = Temperature::new(293.15);
    let m = lookup("6061-T6", room).expect("6061-T6 at 293.15 K is in its record");
    println!("{m:#?}");

    assert_eq!(m.name, "6061-T6");
    // Table 3.6.2.0(b1), tabulated: exact after the conversion.
    assert_rel("E", m.e.value(), 9.9e3 * PA_PER_KSI, CONVERSION_REL);
    assert_rel("nu", m.nu.value(), 0.33, CONVERSION_REL);
    assert_rel(
        "rho",
        m.rho.value(),
        0.098 * KG_M3_PER_LB_IN3,
        CONVERSION_REL,
    );
    // Figure 3.6.2.0, read off at 68 °F.
    assert_rel("alpha", m.alpha.value(), 12.6e-6 / K_PER_F, READ_OFF_REL);
    assert_rel("k", m.k.value(), 87.5 * W_MK_PER_BTU_HR_FT_F, READ_OFF_REL);
    assert_rel(
        "cp",
        m.cp.value(),
        0.2085 * J_KGK_PER_BTU_LB_F,
        READ_OFF_REL,
    );

    // The record's range holds the temperature it was read at.
    assert!(m.valid.min <= room && room <= m.valid.max, "{:?}", m.valid);
    // One citation naming the handbook, each table or figure, and its page.
    for part in [
        "MIL-HDBK-5J",
        "Table 3.6.2.0(b1)",
        "3-264",
        "Figure 3.6.2.0",
        "3-273",
    ] {
        assert!(
            m.citation.contains(part),
            "citation lacks {part}: {}",
            m.citation
        );
    }

    // 1000 K (1340 °F) lies past Figure 3.6.2.0's 1000 °F edge, so outside any range the record can cite.
    let hot =
        lookup("6061-T6", Temperature::new(1000.0)).expect_err("1000 K is outside the record");
    println!("{hot}");
    assert!(hot.to_string().contains("6061-T6"), "{hot}");

    let unknown = lookup("6061-T7", room).expect_err("no 6061-T7 record");
    println!("{unknown}");
    let text = unknown.to_string();
    assert!(
        text.contains("6061-T7") && text.contains("6061-T6"),
        "{text}"
    );
}
