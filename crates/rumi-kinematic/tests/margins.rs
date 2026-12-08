//! R15: the closed forms a mount's survival is judged by (roadmap row `kinematic`): a shrink fit, a
//! seat's contact stress, the preload's change with temperature, a bond's stress, and a margin.
//!
//! Every expected value is worked here, in SI where the crate works in mm, so that a mm-for-m slip
//! shows as a factor of 1e3 or 1e6.
//!
//! oracle: closed-form Lamé's shrink fit of a disc in a cooled ring (Timoshenko and Goodier, Theory of Elasticity, the thick ring under internal pressure and the solid disc under external pressure: their radial displacements at the fit differ by the interference)
//! oracle: closed-form Yoder's seat contact stress and preload change with temperature (Mounting Optics in Optical Instruments, 2nd ed., ch. 13 and ch. 14; the contact stress against Hertz's line contact p0 = sqrt(F' E* / (pi R')))
//! oracle: closed-form the definitions of average stress (force over area) and of shear strain (relative slip over thickness)

mod tolerances;

use rumi_core::{Area, Cte, Error, Force, Length, Ratio, Stress, Temperature, TemperatureChange};
use rumi_kinematic::margins::{
    BondLayer, ClampedElement, Clamping, Disc, Ring, SHARP_CORNER_RADIUS, SeatContact, SeatEdge,
    Wall, bond_stress, bond_thermal_shear, margin, preload_at, preload_rate, preload_rate_single,
    seat_contact_stress, shrink_fit,
};
use tolerances::{CLOSED_FORM_REL, HAND_SEVEN_FIGURES_REL, YODER_COEFFICIENT_REL};

// A borosilicate crown and an aluminium alloy, round figures.
const E_GLASS: f64 = 82.0e9;
const NU_GLASS: f64 = 0.206;
const ALPHA_GLASS: f64 = 7.1e-6;
const E_METAL: f64 = 68.9e9;
const NU_METAL: f64 = 0.33;
const ALPHA_METAL: f64 = 23.6e-6;

fn close(got: f64, want: f64, rel: f64) -> bool {
    (got - want).abs() <= rel * want.abs()
}

fn glass_disc() -> Disc {
    Disc {
        radius: Length::new(25.0),
        modulus: Stress::new(E_GLASS),
        poisson: Ratio::new(NU_GLASS),
        alpha: Cte::new(ALPHA_GLASS),
    }
}

fn metal_ring(clearance: f64) -> Ring {
    Ring {
        clearance: Length::new(clearance),
        outer_radius: Length::new(30.0),
        modulus: Stress::new(E_METAL),
        poisson: Ratio::new(NU_METAL),
        alpha: Cte::new(ALPHA_METAL),
    }
}

#[test]
fn a_glass_disc_in_a_cooled_aluminium_ring_is_lames_shrink_fit() {
    let fit = shrink_fit(
        glass_disc(),
        metal_ring(0.005),
        TemperatureChange::new(-60.0),
    )
    .unwrap();
    // the interference: 25 mm * (23.6e-6 - 7.1e-6) /K * 60 K - 0.005 mm = 0.01975 mm
    let delta_mm = 0.019_75;
    assert!(close(fit.interference.value(), delta_mm, CLOSED_FORM_REL));
    assert_eq!(fit.clearance.value(), 0.0);

    // Lamé, in metres: under the pressure p the ring's bore moves out by
    // u_o = (p b / E_o) ((c² + b²) / (c² - b²) + nu_o), the disc's rim moves in by
    // u_i = -(p b / E_i) (1 - nu_i), and u_o - u_i is the interference
    let p = fit.pressure.value();
    let (b, c) = (0.025, 0.030);
    let u_ring = p * b / E_METAL * ((c * c + b * b) / (c * c - b * b) + NU_METAL);
    let u_disc = -p * b / E_GLASS * (1.0 - NU_GLASS);
    assert!(
        close(u_ring - u_disc, delta_mm * 1e-3, CLOSED_FORM_REL),
        "{} m against {} m",
        u_ring - u_disc,
        delta_mm * 1e-3
    );

    // by hand: ring term (1525 / 275 + 0.33) / 68.9e9 = 8.527510e-11 /Pa, disc term
    // 0.794 / 82e9 = 9.682927e-12 /Pa, p = 0.01975 / (25 * 9.495803e-11) = 8.319465e6 Pa
    assert!(close(p, 8.319_465e6, HAND_SEVEN_FIGURES_REL), "{p} Pa");

    // the disc is in equal biaxial compression; the ring's bore is in hoop tension
    // p (c² + b²) / (c² - b²) = 8.319465e6 * 1525 / 275 = 4.613522e7 Pa
    assert_eq!(fit.disc_radial.value(), -p);
    assert_eq!(fit.disc_hoop.value(), -p);
    assert_eq!(fit.ring_radial.value(), -p);
    assert!(close(
        fit.ring_hoop.value(),
        4.613_522e7,
        HAND_SEVEN_FIGURES_REL
    ));
}

#[test]
fn a_fit_with_clearance_left_has_no_pressure() {
    // cooled by 10 K the bore closes by 25 * 16.5e-6 * 10 = 0.004125 mm of a 0.005 mm clearance
    let fit = shrink_fit(
        glass_disc(),
        metal_ring(0.005),
        TemperatureChange::new(-10.0),
    )
    .unwrap();
    assert_eq!(fit.pressure.value(), 0.0);
    assert_eq!(fit.interference.value(), 0.0);
    assert_eq!(fit.ring_hoop.value(), 0.0);
    assert!(close(fit.clearance.value(), 0.000_875, CLOSED_FORM_REL));
    // heated, the clearance grows
    let fit = shrink_fit(
        glass_disc(),
        metal_ring(0.005),
        TemperatureChange::new(20.0),
    )
    .unwrap();
    assert!(close(
        fit.clearance.value(),
        0.005 + 0.008_25,
        CLOSED_FORM_REL
    ));
    // a ring that does not reach round the disc is refused
    let thin = Ring {
        outer_radius: Length::new(25.0),
        ..metal_ring(0.005)
    };
    assert!(shrink_fit(glass_disc(), thin, TemperatureChange::new(-60.0)).is_err());
}

/// A temperature change is a `TemperatureChange` (ADR-0061): an absolute `Temperature` such as
/// `Temperature::from_celsius(-60.0)` does not compile where `shrink_fit`, `preload_at` or
/// `bond_thermal_shear` take one (the `compile_fail` example in `margins`' module documentation).
/// Given a cooling from 20 °C to -40 °C written as the difference of the two temperatures; when the fit,
/// the preload and the bond take it; then each is the value of the -60 K change worked above, and the
/// absolute temperature the mistake would have passed, 213.15 K, is a different, opposite change.
#[test]
fn a_temperature_change_is_a_difference_not_a_temperature() {
    let change = Temperature::from_celsius(-40.0) - Temperature::from_celsius(20.0);
    assert!(close(change.value(), -60.0, CLOSED_FORM_REL), "{change:?}");
    // the fit of the cooled ring above: interference 0.01975 mm, p = 8.319465e6 Pa
    let fit = shrink_fit(glass_disc(), metal_ring(0.005), change).unwrap();
    assert!(close(fit.interference.value(), 0.019_75, CLOSED_FORM_REL));
    assert!(close(
        fit.pressure.value(),
        8.319_465e6,
        HAND_SEVEN_FIGURES_REL
    ));
    // the mistake, as a change: 213.15 K of heating, which opens the fit
    let mistaken = TemperatureChange::new(Temperature::from_celsius(-60.0).value());
    assert!(close(mistaken.value(), 213.15, CLOSED_FORM_REL));
    let opened = shrink_fit(glass_disc(), metal_ring(0.005), mistaken).unwrap();
    assert_eq!(opened.pressure.value(), 0.0);
    // a preload of 500 N at -92.66571 N/K: cooled by 60 K it rises to 500 + 92.66571 * 60 = 6059.943 N
    let rate = rumi_kinematic::margins::PreloadRate {
        per_kelvin: Force::new(-92.665_71),
    };
    let state = preload_at(Force::new(500.0), rate, change).unwrap();
    assert!(close(
        state.preload.value(),
        6059.943,
        HAND_SEVEN_FIGURES_REL
    ));
    // the lost-at change is a change too: 500 / 92.66571 = 5.395739 K of heating
    let lost_at: TemperatureChange = state.lost_at.unwrap();
    assert!(close(lost_at.value(), 5.395_739, HAND_SEVEN_FIGURES_REL));
    // the bond: 0.9 GPa * (23.6e-6 - 7.1e-6) * 60 * 5 mm / 0.1 mm = 4.455e7 Pa
    let layer = BondLayer {
        shear_modulus: Stress::new(0.9e9),
        length: Length::new(10.0),
        thickness: Length::new(0.1),
    };
    let tau =
        bond_thermal_shear(layer, Cte::new(ALPHA_METAL), Cte::new(ALPHA_GLASS), change).unwrap();
    assert!(
        close(tau.value(), 4.455e7, CLOSED_FORM_REL),
        "{} Pa",
        tau.value()
    );
}

fn seat(convex: bool, edge: SeatEdge) -> SeatContact {
    SeatContact {
        preload: Force::new(100.0),
        contact_radius: Length::new(20.0),
        surface_radius: Length::new(100.0),
        convex,
        edge,
        part_modulus: Stress::new(E_GLASS),
        part_poisson: Ratio::new(NU_GLASS),
        seat_modulus: Stress::new(E_METAL),
        seat_poisson: Ratio::new(NU_METAL),
    }
}

/// Hertz's line contact in SI: a load per length `per_m` (N/m) between cylinders of relative
/// curvature `curvature` (1/m): p0 = sqrt(F' E* / (pi R')), 1 / E* the sum of (1 - nu²) / E.
fn hertz_line(per_m: f64, curvature: f64) -> f64 {
    let compliance = (1.0 - NU_GLASS * NU_GLASS) / E_GLASS + (1.0 - NU_METAL * NU_METAL) / E_METAL;
    (per_m * curvature / (std::f64::consts::PI * compliance)).sqrt()
}

/// 100 N round a seat of radius 20 mm, in N/m.
fn load_per_m() -> f64 {
    100.0 / (2.0 * std::f64::consts::PI * 0.020)
}

#[test]
fn a_sharp_corner_on_a_convex_surface_is_hertzs_line_contact() {
    let stress = seat_contact_stress(seat(true, SeatEdge::Sharp)).unwrap();
    // the surface's radius 0.1 m against the corner's 0.05 mm, both convex: 1 / R' = 1 / R1 + 1 / R2
    assert_eq!(SHARP_CORNER_RADIUS.value(), 0.05);
    let want = hertz_line(load_per_m(), 1.0 / 0.1 + 1.0 / 0.05e-3);
    let got = stress.compressive.value();
    assert!(
        close(got, want, CLOSED_FORM_REL),
        "{got} Pa, want {want} Pa"
    );
    // by hand with Yoder's printed coefficient: p_l = 100 / (2 pi 20) = 0.7957747 N/mm,
    // K1 = 200.1 / 20 = 10.005 /mm, K2 = 1.167761e-11 + 1.293324e-11 = 2.461085e-11 /Pa,
    // 0.798 sqrt(10.005 * 0.7957747e6 / 2.461085e-11) = 4.538823e8 Pa
    assert!(close(got, 4.538_823e8, YODER_COEFFICIENT_REL), "{got} Pa");
    // the tensile stress beside the contact: (1 - 2 nu) / 3 of it, (1 - 0.412) / 3 = 0.196
    let tensile = stress.tensile.value();
    assert!(close(tensile, 0.196 * got, CLOSED_FORM_REL), "{tensile} Pa");
}

#[test]
fn the_concave_tangent_and_toroid_seats_change_the_curvature_only() {
    // concave surface on a sharp corner: 1 / R' = 1 / R2 - 1 / R1
    let concave = seat_contact_stress(seat(false, SeatEdge::Sharp)).unwrap();
    let want = hertz_line(load_per_m(), 1.0 / 0.05e-3 - 1.0 / 0.1);
    assert!(close(concave.compressive.value(), want, CLOSED_FORM_REL));
    // by hand: K1 = 199.9 / 20 = 9.995 /mm: 4.536554e8 Pa with 0.798
    assert!(close(
        concave.compressive.value(),
        4.536_554e8,
        YODER_COEFFICIENT_REL
    ));

    // tangent (conical) seat on a convex surface: the seat is straight, 1 / R' = 1 / R1
    let tangent = seat_contact_stress(seat(true, SeatEdge::Tangent)).unwrap();
    let want = hertz_line(load_per_m(), 1.0 / 0.1);
    assert!(close(tangent.compressive.value(), want, CLOSED_FORM_REL));
    // by hand: K1 = 1 / 200 /mm: 1.014658e7 Pa with 0.798, a 45th of the sharp corner's
    assert!(close(
        tangent.compressive.value(),
        1.014_658e7,
        YODER_COEFFICIENT_REL
    ));

    // toroid of sectional radius 5 mm on the convex surface: 1 / R' = 1 / R1 + 1 / 0.005
    let toroid = SeatEdge::Toroid {
        radius: Length::new(5.0),
    };
    let on_convex = seat_contact_stress(seat(true, toroid)).unwrap();
    let want = hertz_line(load_per_m(), 1.0 / 0.1 + 1.0 / 0.005);
    assert!(close(on_convex.compressive.value(), want, CLOSED_FORM_REL));
    // and on the concave one, 1 / R' = 1 / 0.005 - 1 / 0.1
    let on_concave = seat_contact_stress(seat(false, toroid)).unwrap();
    let want = hertz_line(load_per_m(), 1.0 / 0.005 - 1.0 / 0.1);
    assert!(close(on_concave.compressive.value(), want, CLOSED_FORM_REL));

    // a tangent seat cannot touch a concave surface, and a toroid no rounder than the concave
    // surface it sits in has no line of contact
    assert!(seat_contact_stress(seat(false, SeatEdge::Tangent)).is_err());
    let flat_toroid = SeatEdge::Toroid {
        radius: Length::new(100.0),
    };
    assert!(seat_contact_stress(seat(false, flat_toroid)).is_err());
}

fn wall() -> Wall {
    Wall {
        alpha: Cte::new(ALPHA_METAL),
        modulus: Stress::new(E_METAL),
        area: Area::new(150.0),
    }
}

#[test]
fn a_glass_element_in_an_aluminium_wall_gains_preload_when_cooled() {
    let rate = preload_rate_single(
        Stress::new(E_GLASS),
        Area::new(300.0),
        Cte::new(ALPHA_GLASS),
        wall(),
    )
    .unwrap();
    // in SI: E_G A_G = 82e9 * 300e-6 = 2.46e7 N, E_M A_M = 68.9e9 * 150e-6 = 1.0335e7 N,
    // K3 = -2.46e7 * 1.0335e7 * 16.5e-6 / (2.46e7 + 2 * 1.0335e7) = -92.66571 N/K
    let (glass, metal) = (E_GLASS * 300.0e-6, E_METAL * 150.0e-6);
    let want = -glass * metal * (ALPHA_METAL - ALPHA_GLASS) / (glass + 2.0 * metal);
    let k3 = rate.per_kelvin.value();
    assert!(
        close(k3, want, CLOSED_FORM_REL),
        "{k3} N/K, want {want} N/K"
    );
    assert!(close(k3, -92.665_71, HAND_SEVEN_FIGURES_REL), "{k3} N/K");

    // cooled by 20 K a 500 N preload rises to 500 + 92.66571 * 20 = 2353.314 N
    let cold = preload_at(Force::new(500.0), rate, TemperatureChange::new(-20.0)).unwrap();
    assert!(cold.kept);
    assert!(close(
        cold.preload.value(),
        2353.314,
        HAND_SEVEN_FIGURES_REL
    ));
    // heated by 3 K it falls to 500 - 92.66571 * 3 = 222.0029 N and is kept
    let warm = preload_at(Force::new(500.0), rate, TemperatureChange::new(3.0)).unwrap();
    assert!(warm.kept);
    assert!(close(
        warm.preload.value(),
        222.0029,
        HAND_SEVEN_FIGURES_REL
    ));
    // it is lost at 500 / 92.66571 = 5.395739 K of heating; past that the preload reported is zero
    let hot = preload_at(Force::new(500.0), rate, TemperatureChange::new(10.0)).unwrap();
    assert!(!hot.kept);
    assert_eq!(hot.preload.value(), 0.0);
    for state in [cold, warm, hot] {
        let lost_at = state.lost_at.unwrap().value();
        assert!(
            close(lost_at, 5.395_739, HAND_SEVEN_FIGURES_REL),
            "{lost_at} K"
        );
    }
}

#[test]
fn the_general_form_with_one_element_is_the_single_element_form() {
    let single = preload_rate_single(
        Stress::new(E_GLASS),
        Area::new(300.0),
        Cte::new(ALPHA_GLASS),
        wall(),
    )
    .unwrap();
    // any axial length: it cancels between the differential growth and the compliances
    for length in [4.0, 12.5] {
        let element = ClampedElement {
            length: Length::new(length),
            alpha: Cte::new(ALPHA_GLASS),
            modulus: Stress::new(E_GLASS),
            area: Area::new(300.0),
            clamping: Clamping::Rims,
        };
        let general = preload_rate(&[element], wall()).unwrap();
        assert!(close(
            general.per_kelvin.value(),
            single.per_kelvin.value(),
            CLOSED_FORM_REL
        ));
    }
}

#[test]
fn a_spacer_in_the_stack_adds_its_growth_and_its_compliance() {
    // a glass element 8 mm long on its rims and a steel spacer 20 mm long on its faces, in SI:
    // growth short of the wall's: (23.6 - 7.1)e-6 * 0.008 + (23.6 - 11.5)e-6 * 0.020 = 3.74e-7 m/K;
    // compliances: 2 * 0.008 / 2.46e7 + 0.020 / (200e9 * 100e-6) + 0.028 / 1.0335e7 m/N
    let elements = [
        ClampedElement {
            length: Length::new(8.0),
            alpha: Cte::new(ALPHA_GLASS),
            modulus: Stress::new(E_GLASS),
            area: Area::new(300.0),
            clamping: Clamping::Rims,
        },
        ClampedElement {
            length: Length::new(20.0),
            alpha: Cte::new(11.5e-6),
            modulus: Stress::new(200.0e9),
            area: Area::new(100.0),
            clamping: Clamping::Faces,
        },
    ];
    let growth = (ALPHA_METAL - ALPHA_GLASS) * 0.008 + (ALPHA_METAL - 11.5e-6) * 0.020;
    let compliance = 2.0 * 0.008 / (E_GLASS * 300.0e-6)
        + 0.020 / (200.0e9 * 100.0e-6)
        + 0.028 / (E_METAL * 150.0e-6);
    let want = -growth / compliance;
    let got = preload_rate(&elements, wall()).unwrap().per_kelvin.value();
    assert!(
        close(got, want, CLOSED_FORM_REL),
        "{got} N/K, want {want} N/K"
    );
    // no element, or one with no area, is refused
    assert!(preload_rate(&[], wall()).is_err());
    let hollow = ClampedElement {
        area: Area::new(0.0),
        ..elements[0]
    };
    assert!(preload_rate(&[hollow], wall()).is_err());
}

#[test]
fn a_preload_that_does_not_change_is_never_lost() {
    // an element of the wall's own expansion: K3 = 0
    let rate = preload_rate_single(
        Stress::new(E_GLASS),
        Area::new(300.0),
        Cte::new(ALPHA_METAL),
        wall(),
    )
    .unwrap();
    assert_eq!(rate.per_kelvin.value(), 0.0);
    let state = preload_at(Force::new(500.0), rate, TemperatureChange::new(80.0)).unwrap();
    assert!(state.kept);
    assert_eq!(state.preload.value(), 500.0);
    assert_eq!(state.lost_at, None);
    // a preload below zero is not a preload
    assert!(preload_at(Force::new(-1.0), rate, TemperatureChange::new(0.0)).is_err());
}

#[test]
fn a_bonds_average_stress_is_force_over_area() {
    // 120 N across and 36 N along a bond of 80 mm² = 80e-6 m²: 1.5e6 Pa and 4.5e5 Pa
    let stress = bond_stress(Area::new(80.0), Force::new(120.0), Force::new(36.0)).unwrap();
    assert!(close(
        stress.normal.value(),
        120.0 / 80.0e-6,
        CLOSED_FORM_REL
    ));
    assert!(close(stress.normal.value(), 1.5e6, CLOSED_FORM_REL));
    assert!(close(stress.shear.value(), 4.5e5, CLOSED_FORM_REL));
    // pressing on the bond is a normal stress below zero
    let pressed = bond_stress(Area::new(80.0), Force::new(-120.0), Force::new(0.0)).unwrap();
    assert!(close(pressed.normal.value(), -1.5e6, CLOSED_FORM_REL));
    assert!(bond_stress(Area::new(0.0), Force::new(1.0), Force::new(1.0)).is_err());
}

#[test]
fn a_bonds_thermal_shear_between_rigid_adherends_is_slip_over_thickness() {
    // A bond 10 mm long and 0.1 mm thick, G = 0.9 GPa, between aluminium and glass cooled by 40 K.
    // At the bond's edge, 5 mm from its middle, the adherends slip by
    // (23.6e-6 - 7.1e-6) /K * 40 K * 5 mm = 0.0033 mm; over 0.1 mm that is a shear strain of 0.033,
    // and 0.9e9 Pa * 0.033 = 2.97e7 Pa.
    let layer = BondLayer {
        shear_modulus: Stress::new(0.9e9),
        length: Length::new(10.0),
        thickness: Length::new(0.1),
    };
    let slip_m = (ALPHA_METAL - ALPHA_GLASS) * 40.0 * 0.005;
    let want = 0.9e9 * slip_m / 0.1e-3;
    assert!(close(want, 2.97e7, CLOSED_FORM_REL));
    let cooled = bond_thermal_shear(
        layer,
        Cte::new(ALPHA_METAL),
        Cte::new(ALPHA_GLASS),
        TemperatureChange::new(-40.0),
    )
    .unwrap();
    assert!(
        close(cooled.value(), want, CLOSED_FORM_REL),
        "{} Pa",
        cooled.value()
    );
    // the size is the same heated, and with the adherends named the other way round
    let heated = bond_thermal_shear(
        layer,
        Cte::new(ALPHA_GLASS),
        Cte::new(ALPHA_METAL),
        TemperatureChange::new(40.0),
    )
    .unwrap();
    assert!(close(heated.value(), want, CLOSED_FORM_REL));
    let no_thickness = BondLayer {
        thickness: Length::new(0.0),
        ..layer
    };
    let refused = bond_thermal_shear(
        no_thickness,
        Cte::new(ALPHA_METAL),
        Cte::new(ALPHA_GLASS),
        TemperatureChange::new(-40.0),
    );
    assert!(refused.is_err());
}

#[test]
fn a_margin_is_the_allowable_over_the_stress_less_one() {
    // 6.9 MPa allowed against 4.6 MPa: 6.9 / 4.6 - 1 = 0.5
    let m = margin(Stress::new(6.9e6), Stress::new(4.6e6)).unwrap();
    assert!(close(m.value(), 0.5, CLOSED_FORM_REL), "{}", m.value());
    // at the allowable the margin is zero, above it negative
    assert_eq!(
        margin(Stress::new(6.9e6), Stress::new(6.9e6))
            .unwrap()
            .value(),
        0.0
    );
    let over = margin(Stress::new(6.9e6), Stress::new(13.8e6)).unwrap();
    assert!(close(over.value(), -0.5, CLOSED_FORM_REL));
    // no stress, or a compressive one, has no margin to report: an error, not infinity
    for stress in [0.0, -1.0e6, f64::NAN] {
        let refused = margin(Stress::new(6.9e6), Stress::new(stress));
        assert!(
            matches!(refused, Err(Error::Failed { what: "margin", .. })),
            "{refused:?}"
        );
    }
    assert!(margin(Stress::new(0.0), Stress::new(1.0e6)).is_err());
}
