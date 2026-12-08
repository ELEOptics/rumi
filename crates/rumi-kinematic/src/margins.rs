//! The closed forms a mount's survival is judged by, as pure functions (ADR-0061; roadmap R15): a
//! shrink fit's pressure and stress, a seat's contact stress, the preload's change with temperature, a
//! bond's stress, and the margin of a stress against an allowable.
//!
//! Every function takes its values by value in `rumi-core` units (lengths in mm, areas in mm²,
//! moduli and stresses in Pa, forces in N, temperature changes in K) and works in SI inside; the one
//! unit factor used is `rumi-core`'s own mm-to-m conversion.
//!
//! A temperature change is a [`TemperatureChange`], never an absolute `Temperature`, so an absolute
//! temperature cannot be passed where a change is meant: `Temperature::from_celsius(-60.0)` is
//! 213.15 K, which as a change would be a rise of 213 K, and it does not compile here.
//!
//! ```compile_fail
//! use rumi_core::{Cte, Length, Ratio, Stress, Temperature};
//! use rumi_kinematic::margins::{Disc, Ring, shrink_fit};
//! let disc = Disc { radius: Length::new(25.0), modulus: Stress::new(82e9), poisson: Ratio::new(0.2), alpha: Cte::new(7e-6) };
//! let ring = Ring { clearance: Length::new(0.0), outer_radius: Length::new(30.0), modulus: Stress::new(69e9), poisson: Ratio::new(0.33), alpha: Cte::new(23e-6) };
//! // a temperature where a change is meant: refused by the type
//! let _ = shrink_fit(disc, ring, Temperature::from_celsius(-60.0));
//! ```
//!
//! A cooling from 20 °C to -40 °C is either the change itself or the difference of the two:
//!
//! ```
//! use rumi_core::{Cte, Length, Ratio, Stress, Temperature, TemperatureChange};
//! use rumi_kinematic::margins::{Disc, Ring, shrink_fit};
//! let disc = Disc { radius: Length::new(25.0), modulus: Stress::new(82e9), poisson: Ratio::new(0.2), alpha: Cte::new(7e-6) };
//! let ring = Ring { clearance: Length::new(0.0), outer_radius: Length::new(30.0), modulus: Stress::new(69e9), poisson: Ratio::new(0.33), alpha: Cte::new(23e-6) };
//! let change = Temperature::from_celsius(-40.0) - Temperature::from_celsius(20.0);
//! assert_eq!(change, TemperatureChange::new(-60.0));
//! assert_eq!(shrink_fit(disc, ring, change), shrink_fit(disc, ring, TemperatureChange::new(-60.0)));
//! ```
//!
//! Sources. The shrink fit is Lamé's solution as in Timoshenko and Goodier, *Theory of Elasticity*
//! (the thick ring under internal pressure, the solid disc under external pressure), also tabulated in
//! Roark's *Formulas for Stress and Strain* (thick-walled cylinders) and Shigley's press and shrink fits.
//! The seat contact stress and the preload's change with temperature are Yoder's, *Mounting Optics in
//! Optical Instruments*, 2nd ed. (SPIE Press), chapter 13, "Estimation of mounting stresses", and chapter
//! 14, "Effects of temperature changes"; the same forms are in Yoder and Vukobratovich, *Opto-Mechanical
//! Systems Design*. Yoder's books were not read: each function cites the secondary sources that were
//! read, each quoting the originals (a synopsis, a dissertation, lecture slides, a textbook), with the
//! equation as they print it, and lists the equation for the user's check against the book. The bond's
//! thermal shear is a limit derived here and checked against no source.

use rumi_core::{Area, Cte, Error, Force, Length, Ratio, Stress, TemperatureChange};

/// The radius of a "sharp" seat corner: 0.05 mm, so that Yoder's `D2`, twice it, is 0.1 mm. A corner
/// cut sharp by good shop practice is not a knife edge; Yoder takes its radius as about 0.002 in
/// (*Mounting Optics in Optical Instruments*, 2nd ed., the sharp-corner interface). Source read: J. Burge,
/// "Mounting of lenses", lecture slides, University of Arizona (2011), slides 7, 8 and 10, which give
/// R ≈ 0.002 in = 50 µm citing that book's figures 3.26 to 3.28: a secondary source quoting the original.
pub const SHARP_CORNER_RADIUS: Length = Length::new(0.05);

fn failed(what: &'static str, detail: String) -> Error {
    Error::Failed { what, detail }
}

/// `value` when it is finite and above zero.
fn above_zero(what: &'static str, name: &str, value: f64, unit: &str) -> Result<f64, Error> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(failed(
            what,
            format!("{name} must be finite and above zero, got {value} {unit}"),
        ))
    }
}

/// `value` when it is finite.
fn finite(what: &'static str, name: &str, value: f64, unit: &str) -> Result<f64, Error> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(failed(
            what,
            format!("{name} must be finite, got {value} {unit}"),
        ))
    }
}

/// A Poisson's ratio an isotropic solid can have: above -1 and at most 0.5.
fn poisson(what: &'static str, name: &str, ratio: Ratio) -> Result<f64, Error> {
    let nu = ratio.value();
    if nu > -1.0 && nu <= 0.5 {
        Ok(nu)
    } else {
        Err(failed(
            what,
            format!("{name} must be above -1 and at most 0.5, got {nu}"),
        ))
    }
}

/// An area in m², through `rumi-core`'s mm-to-m conversion.
fn square_metres(area: Area) -> f64 {
    let metres_per_mm = Length::new(1.0).m();
    area.value() * metres_per_mm * metres_per_mm
}

/// A solid disc held in a ring ([`shrink_fit`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Disc {
    /// The disc's radius, `b`.
    pub radius: Length,
    /// Young's modulus, `E_i`.
    pub modulus: Stress,
    /// Poisson's ratio, `nu_i`.
    pub poisson: Ratio,
    /// The coefficient of thermal expansion, `alpha_i`.
    pub alpha: Cte,
}

/// The ring round a [`Disc`] ([`shrink_fit`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    /// The radial clearance between the bore and the disc before the temperature changes; the bore's
    /// radius is the disc's plus this. Zero for a line fit.
    pub clearance: Length,
    /// The ring's outer radius, `c`.
    pub outer_radius: Length,
    /// Young's modulus, `E_o`.
    pub modulus: Stress,
    /// Poisson's ratio, `nu_o`.
    pub poisson: Ratio,
    /// The coefficient of thermal expansion, `alpha_o`.
    pub alpha: Cte,
}

/// The state of a disc in a ring after a temperature change ([`shrink_fit`]). Stresses are positive in
/// tension.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShrinkFit {
    /// The radial interference `delta` the two would have as rigid bodies; zero when clearance is left.
    pub interference: Length,
    /// The radial clearance left; zero when the two interfere.
    pub clearance: Length,
    /// The contact pressure `p` at the fit; zero when clearance is left.
    pub pressure: Stress,
    /// The disc's radial stress, `-p` throughout.
    pub disc_radial: Stress,
    /// The disc's hoop stress, `-p` throughout.
    pub disc_hoop: Stress,
    /// The ring's radial stress at its bore, `-p`.
    pub ring_radial: Stress,
    /// The ring's hoop stress at its bore, its largest: `p (c² + b²) / (c² - b²)`.
    pub ring_hoop: Stress,
}

/// Lamé's shrink fit of a solid disc in a ring whose temperature, with the disc's, changes by
/// `change` (in K, below zero when cooled).
///
/// The bore closes on the disc by `b (alpha_o - alpha_i) (-dT)`, so the radial interference is
///
/// ```text
/// delta = b (alpha_o - alpha_i) (-dT) - clearance
/// ```
///
/// With `delta <= 0` nothing touches: the pressure is zero and the clearance left is `-delta`.
/// Otherwise the contact pressure is the one that makes the ring's bore and the disc's rim differ in
/// radial displacement by `delta` (plane stress):
///
/// ```text
/// u_o =  (p b / E_o) ((c² + b²) / (c² - b²) + nu_o)      the ring's bore, outward
/// u_i = -(p b / E_i) (1 - nu_i)                           the disc's rim, inward
/// p   = delta / ( b [ ((c² + b²) / (c² - b²) + nu_o) / E_o + (1 - nu_i) / E_i ] )
/// ```
///
/// The disc is in equal biaxial compression `-p`; the ring's bore carries the radial stress `-p` and
/// the hoop stress `p (c² + b²) / (c² - b²)`. Source: Timoshenko and Goodier, *Theory of Elasticity*,
/// the shrink fit of a solid shaft in a ring; Roark, thick-walled cylinders; Budynas and Nisbett, *Shigley's
/// Mechanical Engineering Design*, 8th ed., press and shrink fits (plane stress, the solid inner member's
/// `1 - nu_i`; read through search excerpts and the algebra, the page not opened). The bore's radius is
/// taken as `b` in the pressure (the clearance is small beside it), the parts are isotropic and
/// elastic, and the two are at one temperature.
///
/// # Errors
/// `Error::Failed` (`what: "shrink fit"`) when a radius, a modulus or the temperature change is not
/// finite and (for radii and moduli) above zero, the clearance is below zero, a Poisson's ratio is
/// outside (-1, 0.5], or the ring's outer radius is not beyond its bore.
pub fn shrink_fit(disc: Disc, ring: Ring, change: TemperatureChange) -> Result<ShrinkFit, Error> {
    const WHAT: &str = "shrink fit";
    let b = above_zero(WHAT, "the disc's radius", disc.radius.value(), "mm")?;
    let c = above_zero(
        WHAT,
        "the ring's outer radius",
        ring.outer_radius.value(),
        "mm",
    )?;
    let e_i = above_zero(WHAT, "the disc's modulus", disc.modulus.value(), "Pa")?;
    let e_o = above_zero(WHAT, "the ring's modulus", ring.modulus.value(), "Pa")?;
    let nu_i = poisson(WHAT, "the disc's Poisson's ratio", disc.poisson)?;
    let nu_o = poisson(WHAT, "the ring's Poisson's ratio", ring.poisson)?;
    let clearance = finite(WHAT, "the clearance", ring.clearance.value(), "mm")?;
    let alpha_i = finite(WHAT, "the disc's expansion", disc.alpha.value(), "1/K")?;
    let alpha_o = finite(WHAT, "the ring's expansion", ring.alpha.value(), "1/K")?;
    let change = finite(WHAT, "the temperature change", change.value(), "K")?;
    if clearance < 0.0 {
        return Err(failed(
            WHAT,
            format!("the clearance must not be below zero, got {clearance} mm"),
        ));
    }
    if c <= b + clearance {
        return Err(failed(
            WHAT,
            format!(
                "the ring's outer radius, {c} mm, must be beyond its bore, {} mm",
                b + clearance
            ),
        ));
    }
    let delta = b * (alpha_o - alpha_i) * -change - clearance;
    if delta <= 0.0 {
        let none = Stress::new(0.0);
        return Ok(ShrinkFit {
            interference: Length::new(0.0),
            clearance: Length::new(-delta),
            pressure: none,
            disc_radial: none,
            disc_hoop: none,
            ring_radial: none,
            ring_hoop: none,
        });
    }
    let shape = (c * c + b * b) / (c * c - b * b);
    let pressure = delta / (b * ((shape + nu_o) / e_o + (1.0 - nu_i) / e_i));
    Ok(ShrinkFit {
        interference: Length::new(delta),
        clearance: Length::new(0.0),
        pressure: Stress::new(pressure),
        disc_radial: Stress::new(-pressure),
        disc_hoop: Stress::new(-pressure),
        ring_radial: Stress::new(-pressure),
        ring_hoop: Stress::new(pressure * shape),
    })
}

/// The shape of the seat's edge where it meets the part's surface ([`seat_contact_stress`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SeatEdge {
    /// A sharp corner: a radius of [`SHARP_CORNER_RADIUS`].
    Sharp,
    /// A toroidal (rounded) edge.
    Toroid {
        /// The toroid's sectional radius.
        radius: Length,
    },
    /// A tangential (conical) seat: straight in section, tangent to a convex surface.
    Tangent,
}

/// A part's spherical surface held on a ring seat by an axial preload ([`seat_contact_stress`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeatContact {
    /// The total axial preload, `P`.
    pub preload: Force,
    /// The radius of the circle of contact, `y_c`.
    pub contact_radius: Length,
    /// The radius of curvature of the part's surface (`D1` is twice it).
    pub surface_radius: Length,
    /// Whether the part's surface is convex toward the seat.
    pub convex: bool,
    /// The seat's edge (`D2` is twice its radius).
    pub edge: SeatEdge,
    /// Young's modulus of the part (Yoder's `E_G`).
    pub part_modulus: Stress,
    /// Poisson's ratio of the part (`nu_G`).
    pub part_poisson: Ratio,
    /// Young's modulus of the seat (`E_M`).
    pub seat_modulus: Stress,
    /// Poisson's ratio of the seat (`nu_M`).
    pub seat_poisson: Ratio,
}

/// The stress at a ring seat ([`seat_contact_stress`]), both as sizes above zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeatStress {
    /// The peak compressive contact stress, `sigma_c`.
    pub compressive: Stress,
    /// The tensile stress that accompanies it in the part beside the contact, `sigma_t`.
    pub tensile: Stress,
}

/// The contact stress where a ring seat holds a part's spherical surface under an axial preload
/// (Yoder, *Mounting Optics in Optical Instruments*, 2nd ed., chapter 13).
///
/// ```text
/// p_l     = P / (2 pi y_c)                              the preload per length of the contact circle
/// K1      = (D1 + D2) / (D1 D2)                          convex surface (D1 = 2 R, D2 = 2 r_edge)
///         = (D1 - D2) / (D1 D2)                          concave surface
///         = 1 / D1                                       tangential seat on a convex surface
/// K2      = (1 - nu_G²) / E_G + (1 - nu_M²) / E_M
/// sigma_c = sqrt(2 / pi) sqrt(K1 p_l / K2)               Yoder prints the coefficient as 0.798
/// sigma_t = (1 - 2 nu_G) sigma_c / 3
/// ```
///
/// This is Hertz's contact of two parallel cylinders, `p0 = sqrt(F' E* / (pi R'))` with
/// `1 / E* = K2` and `1 / R' = 2 K1` (Budynas and Nisbett, *Shigley's Mechanical Engineering Design*,
/// 8th ed., Eqs. 3-73 and 3-74); the coefficient used is Hertz's `sqrt(2 / pi) = 0.797885`,
/// which Yoder rounds to 0.798 (0.015% higher). The 0.798 form,
/// `S_A = 0.798 sqrt(p (D1 + D2) / (D1 D2) / ((1 - nu_G²) / E_G + (1 - nu_M²) / E_M))`, is Delgado and
/// Hallinan's (Opt. Eng. 14, S-11 (1975)) as E. Milby's synopsis of Yoder, "Lens mounting techniques",
/// Proc. SPIE 389 (1983), prints it (eq. (2), p. 3). The tensile stress uses the coefficient
/// `(1 - 2 nu) / 3` of Hertz's circular (point) contact, where a ring of tension surrounds the contact
/// (J. Burge, "Mounting of lenses", lecture slides, University of Arizona (2011), slide 9);
/// Yoder pairs it with the line contact's `sigma_c` and so does this function (frictionless line
/// contact itself has no surface tension). Burge's own finite-element model of a line load gives a
/// tension of 0.092 of the compression against this coefficient's ~0.19 at nu ≈ 0.2: the tensile value
/// is about twice conservative for a line contact. A sharp corner has `D2 = 0.1 mm`
/// ([`SHARP_CORNER_RADIUS`]). The sources read are secondary ones quoting the originals; the equations
/// are written from their published form with no copy of the book held: check them against it before
/// relying on a margin.
///
/// # Errors
/// `Error::Failed` (`what: "seat contact"`) when a value is not finite and above zero, a Poisson's
/// ratio is outside (-1, 0.5], a tangential seat is asked for on a concave surface (it cannot touch
/// one), or a toroid on a concave surface is no rounder than the surface (no line of contact).
pub fn seat_contact_stress(contact: SeatContact) -> Result<SeatStress, Error> {
    const WHAT: &str = "seat contact";
    let preload = above_zero(WHAT, "the preload", contact.preload.value(), "N")?;
    let circle = above_zero(WHAT, "the contact radius", contact.contact_radius.m(), "m")?;
    let d1 = 2.0
        * above_zero(
            WHAT,
            "the surface's radius",
            contact.surface_radius.m(),
            "m",
        )?;
    let e_g = above_zero(
        WHAT,
        "the part's modulus",
        contact.part_modulus.value(),
        "Pa",
    )?;
    let e_m = above_zero(
        WHAT,
        "the seat's modulus",
        contact.seat_modulus.value(),
        "Pa",
    )?;
    let nu_g = poisson(WHAT, "the part's Poisson's ratio", contact.part_poisson)?;
    let nu_m = poisson(WHAT, "the seat's Poisson's ratio", contact.seat_poisson)?;
    // K1 in 1/m
    let k1 = match contact.edge {
        SeatEdge::Tangent if contact.convex => 1.0 / d1,
        SeatEdge::Tangent => {
            return Err(failed(
                WHAT,
                "a tangential seat cannot touch a concave surface".to_string(),
            ));
        }
        SeatEdge::Sharp | SeatEdge::Toroid { .. } => {
            let edge = match contact.edge {
                SeatEdge::Toroid { radius } => radius,
                _ => SHARP_CORNER_RADIUS,
            };
            let d2 = 2.0 * above_zero(WHAT, "the edge's radius", edge.m(), "m")?;
            if contact.convex {
                (d1 + d2) / (d1 * d2)
            } else if d2 < d1 {
                (d1 - d2) / (d1 * d2)
            } else {
                return Err(failed(
                    WHAT,
                    format!(
                        "an edge of radius {} mm is no rounder than the concave surface of radius {} mm it sits in",
                        edge.value(),
                        contact.surface_radius.value()
                    ),
                ));
            }
        }
    };
    let k2 = (1.0 - nu_g * nu_g) / e_g + (1.0 - nu_m * nu_m) / e_m;
    // N/m
    let line = preload / (std::f64::consts::TAU * circle);
    let compressive = (std::f64::consts::FRAC_2_PI * k1 * line / k2).sqrt();
    let tensile = (1.0 - 2.0 * nu_g) * compressive / 3.0;
    Ok(SeatStress {
        compressive: Stress::new(compressive),
        tensile: Stress::new(tensile),
    })
}

/// How an element of a clamped stack takes the preload, which sets its axial compliance
/// ([`preload_rate`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clamping {
    /// Across its full faces, as a spacer: `C = t / (E A)`.
    Faces,
    /// Between two ring seats near its rim, as a glass element in a cell: Yoder's `C = 2 t / (E A)`.
    Rims,
}

/// One element of the stack a retainer clamps against a shoulder ([`preload_rate`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampedElement {
    /// The element's axial length along the clamped path, `t_i` (for an element on its rims, its edge
    /// thickness between the two contact circles).
    pub length: Length,
    /// The coefficient of thermal expansion, `alpha_i`.
    pub alpha: Cte,
    /// Young's modulus, `E_i`.
    pub modulus: Stress,
    /// The cross-section that carries the preload, `A_i` (the caller's). For an element on its rims
    /// (`Clamping::Rims`) Yoder's stressed annulus is, with `y_C` the contact circle's radius, `t_E` the
    /// edge thickness and `D_G` the element's diameter: `A_G = 2 pi y_C t_E` when `2 y_C + t_E <= D_G`,
    /// else `A_G = (pi / 4) (D_G - 2 y_C + t_E) (D_G + 2 y_C - t_E)`; and a wall of thickness `t_C` and
    /// inner diameter `D_M` has `A_M = pi t_C (D_M + t_C)` (N. Wallace, "Methods for thermally balanced
    /// mounting of refractive optical elements", PhD dissertation, University of Arizona (2021),
    /// pp. 13–14, Eqs. 8b–8d, citing Yoder and Vukobratovich, *Opto-Mechanical Systems Design*, 4th ed.,
    /// vol. 1 (CRC, 2015): a secondary source quoting the original).
    pub area: Area,
    /// How the element takes the preload.
    pub clamping: Clamping,
}

/// The wall (cell or barrel) that spans the clamped stack ([`preload_rate`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wall {
    /// The coefficient of thermal expansion, `alpha_M`.
    pub alpha: Cte,
    /// Young's modulus, `E_M`.
    pub modulus: Stress,
    /// The wall's cross-section, `A_M`.
    pub area: Area,
}

/// Yoder's `K3`: the change of an axial preload per kelvin of temperature rise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreloadRate {
    /// The preload gained for each kelvin the temperature rises (below zero when a rise loosens the
    /// clamp, as for glass in a metal of higher expansion).
    pub per_kelvin: Force,
}

fn element_stiffness(what: &'static str, modulus: Stress, area: Area) -> Result<f64, Error> {
    let modulus = above_zero(what, "an element's modulus", modulus.value(), "Pa")?;
    let area = above_zero(what, "an element's area", square_metres(area), "m²")?;
    Ok(modulus * area)
}

/// The rate at which the preload on a clamped stack changes with temperature, `dP = K3 dT`, by
/// compliances (Yoder, *Mounting Optics in Optical Instruments*, 2nd ed., chapter 14):
///
/// ```text
/// K3 = - sum_i (alpha_M - alpha_i) t_i / ( sum_i C_i + C_M )
/// C_i = t_i / (E_i A_i)        an element held across its faces (a spacer)
///     = 2 t_i / (E_i A_i)      an element held between ring seats near its rim
/// C_M = t / (E_M A_M)          the wall, over the stack's length t = sum_i t_i
/// ```
///
/// The numerator is how far the wall outgrows the stack per kelvin; the denominator is the axial
/// compliance that turns that length into force. Source read: J. Champagne, OPTI 521 synopsis of
/// Yoder's chapter 14, University of Arizona (2010), p. 3 (`K3 = -sum (alpha_M - alpha_i) t_i / sum C_i`,
/// `dP = K3 dT`), a secondary source quoting the original. The equation is written from its published
/// form with no copy of the book held: check it against the book before relying on a margin. It leaves
/// out what Yoder's fuller treatment adds (the retainer's and shoulder's bending, radial effects).
///
/// # Errors
/// `Error::Failed` (`what: "preload"`) when the stack is empty or a length, modulus or area is not
/// finite and above zero, or an expansion is not finite.
pub fn preload_rate(elements: &[ClampedElement], wall: Wall) -> Result<PreloadRate, Error> {
    const WHAT: &str = "preload";
    if elements.is_empty() {
        return Err(failed(WHAT, "the clamped stack has no element".to_string()));
    }
    let wall_alpha = finite(WHAT, "the wall's expansion", wall.alpha.value(), "1/K")?;
    let wall_stiffness = element_stiffness(WHAT, wall.modulus, wall.area)?;
    let mut outgrown = 0.0;
    let mut compliance = 0.0;
    let mut stack = 0.0;
    for element in elements {
        let length = above_zero(WHAT, "an element's length", element.length.m(), "m")?;
        let alpha = finite(WHAT, "an element's expansion", element.alpha.value(), "1/K")?;
        let stiffness = element_stiffness(WHAT, element.modulus, element.area)?;
        outgrown += (wall_alpha - alpha) * length;
        compliance += match element.clamping {
            Clamping::Faces => length / stiffness,
            Clamping::Rims => 2.0 * length / stiffness,
        };
        stack += length;
    }
    compliance += stack / wall_stiffness;
    Ok(PreloadRate {
        per_kelvin: Force::new(-outgrown / compliance),
    })
}

/// [`preload_rate`] for one element held between ring seats in a wall, in Yoder's single-element
/// form (*Mounting Optics in Optical Instruments*, 2nd ed., chapter 14):
///
/// ```text
/// K3 = - E_G A_G E_M A_M (alpha_M - alpha_G) / (E_G A_G + 2 E_M A_M)
/// ```
///
/// The element's length cancels: this is
/// `K3 = -(alpha_M - alpha_G) t_E / (2 t_E / (E_G A_G) + t_E / (E_M A_M))`, the factor 2 on the element's
/// compliance as for [`Clamping::Rims`], as N. Wallace, "Methods for thermally balanced mounting of
/// refractive optical elements", PhD dissertation, University of Arizona (2021), pp. 13–14, Eqs. 8–8d,
/// prints it, citing Yoder and Vukobratovich, *Opto-Mechanical Systems Design*, 4th ed., vol. 1 (CRC,
/// 2015): a secondary source quoting the original (the areas are in [`ClampedElement::area`]'s doc).
/// Written from the published form with no copy of the book held: check it against the book before
/// relying on a margin.
///
/// # Errors
/// `Error::Failed` (`what: "preload"`) when a modulus or area is not finite and above zero, or an
/// expansion is not finite.
pub fn preload_rate_single(
    modulus: Stress,
    area: Area,
    alpha: Cte,
    wall: Wall,
) -> Result<PreloadRate, Error> {
    const WHAT: &str = "preload";
    let element = element_stiffness(WHAT, modulus, area)?;
    let around = element_stiffness(WHAT, wall.modulus, wall.area)?;
    let alpha = finite(WHAT, "the element's expansion", alpha.value(), "1/K")?;
    let wall_alpha = finite(WHAT, "the wall's expansion", wall.alpha.value(), "1/K")?;
    Ok(PreloadRate {
        per_kelvin: Force::new(-element * around * (wall_alpha - alpha) / (element + 2.0 * around)),
    })
}

/// A preload after a temperature change ([`preload_at`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreloadState {
    /// The preload at the new temperature; zero when it is lost (a clamp does not pull).
    pub preload: Force,
    /// Whether any preload is left (the preload is above zero).
    pub kept: bool,
    /// The temperature change at which the preload reaches zero, `-P0 / K3`; `None` when the preload
    /// does not change with temperature.
    pub lost_at: Option<TemperatureChange>,
}

/// The preload `P0 + K3 dT` after the temperature changes by `change` (in K), whether it is kept,
/// and the change at which it is lost.
///
/// # Errors
/// `Error::Failed` (`what: "preload"`) when the initial preload is below zero or a value is not
/// finite.
pub fn preload_at(
    initial: Force,
    rate: PreloadRate,
    change: TemperatureChange,
) -> Result<PreloadState, Error> {
    const WHAT: &str = "preload";
    let initial = finite(WHAT, "the initial preload", initial.value(), "N")?;
    let rate = finite(WHAT, "the preload's rate", rate.per_kelvin.value(), "N/K")?;
    let change = finite(WHAT, "the temperature change", change.value(), "K")?;
    if initial < 0.0 {
        return Err(failed(
            WHAT,
            format!("the initial preload must not be below zero, got {initial} N"),
        ));
    }
    let preload = initial + rate * change;
    let kept = preload > 0.0;
    Ok(PreloadState {
        preload: Force::new(if kept { preload } else { 0.0 }),
        kept,
        lost_at: (rate != 0.0).then(|| TemperatureChange::new(-initial / rate)),
    })
}

/// A bond's average stress ([`bond_stress`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BondStress {
    /// The average normal stress, above zero when the force pulls the bond apart.
    pub normal: Stress,
    /// The average shear stress.
    pub shear: Stress,
}

/// The average stress of a bond of area `area` carrying the force `normal` across it (above zero when
/// it pulls the bond apart) and `shear` along it: each force over the area, by definition. It is an
/// average: the peak at a bond's edge is higher.
///
/// # Errors
/// `Error::Failed` (`what: "bond"`) when the area is not finite and above zero or a force is not
/// finite.
pub fn bond_stress(area: Area, normal: Force, shear: Force) -> Result<BondStress, Error> {
    const WHAT: &str = "bond";
    let area = above_zero(WHAT, "the bond's area", square_metres(area), "m²")?;
    let normal = finite(WHAT, "the normal force", normal.value(), "N")?;
    let shear = finite(WHAT, "the shear force", shear.value(), "N")?;
    Ok(BondStress {
        normal: Stress::new(normal / area),
        shear: Stress::new(shear / area),
    })
}

/// A bond layer between two adherends ([`bond_thermal_shear`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BondLayer {
    /// The adhesive's shear modulus, `G`.
    pub shear_modulus: Stress,
    /// The bond's length along the direction of slip, `L` (a diameter for a round pad).
    pub length: Length,
    /// The bond's thickness, `t`.
    pub thickness: Length,
}

/// The thermal shear stress at the edge of a bond between two rigid adherends whose temperature
/// changes by `change` (in K), as a size:
///
/// ```text
/// tau = G |alpha_a - alpha_b| |dT| (L / 2) / t
/// ```
///
/// The adherends slip against each other by `(alpha_a - alpha_b) dT` times the distance from the
/// bond's middle; at the edge, `L / 2` away, that slip over the thickness is the shear strain (its
/// definition), and `G` times it the stress. This is the rigid-adherend limit, the upper bound:
/// adherends that stretch and an adhesive that yields both lower it. It is derived here from the two
/// definitions and has not been checked against a published source. A shear-lag reduction is not
/// implemented and not offered here.
///
/// # Errors
/// `Error::Failed` (`what: "bond"`) when the modulus, length or thickness is not finite and above
/// zero, or an expansion or the temperature change is not finite.
pub fn bond_thermal_shear(
    layer: BondLayer,
    alpha_a: Cte,
    alpha_b: Cte,
    change: TemperatureChange,
) -> Result<Stress, Error> {
    const WHAT: &str = "bond";
    let modulus = above_zero(WHAT, "the shear modulus", layer.shear_modulus.value(), "Pa")?;
    let length = above_zero(WHAT, "the bond's length", layer.length.value(), "mm")?;
    let thickness = above_zero(WHAT, "the bond's thickness", layer.thickness.value(), "mm")?;
    let alpha_a = finite(WHAT, "an adherend's expansion", alpha_a.value(), "1/K")?;
    let alpha_b = finite(WHAT, "an adherend's expansion", alpha_b.value(), "1/K")?;
    let change = finite(WHAT, "the temperature change", change.value(), "K")?;
    let strain = ((alpha_a - alpha_b) * change).abs() * (length / 2.0) / thickness;
    Ok(Stress::new(modulus * strain))
}

/// The margin of a stress against an allowable: `allowable / stress - 1`, above zero when the stress
/// is below the allowable.
///
/// # Errors
/// `Error::Failed` (`what: "margin"`) when the stress or the allowable is not finite and above zero:
/// no stress, or a compressive one given as below zero, has no margin to report, and the answer is
/// not infinity.
pub fn margin(allowable: Stress, stress: Stress) -> Result<Ratio, Error> {
    const WHAT: &str = "margin";
    let allowable = above_zero(WHAT, "the allowable", allowable.value(), "Pa")?;
    let stress = above_zero(WHAT, "the stress", stress.value(), "Pa")?;
    Ok(Ratio::new(allowable / stress - 1.0))
}
