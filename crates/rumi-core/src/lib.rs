//! Units, tolerances and the error type shared by every rumi crate (ADR-0009, `CONVENTIONS.md`).

pub mod tolerance;

/// The error every rumi crate's own error converts into (`CONVENTIONS.md`, Errors).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A path that exists in the API but has no implementation yet. Never a fake result.
    NotImplemented {
        /// What is missing, e.g. `"rumi_thermal::run_steady_from_step"`.
        what: &'static str,
    },
    /// An operation that ran and failed: io, a subprocess, a solve.
    Failed {
        /// What failed, e.g. `"io"`, `"gmsh"`, `"cholesky"`.
        what: &'static str,
        /// The underlying cause, as text.
        detail: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotImplemented { what } => write!(f, "not implemented: {what}"),
            Error::Failed { what, detail } => write!(f, "{what}: {detail}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Failed {
            what: "io",
            detail: e.to_string(),
        }
    }
}

/// Quantities in rumi's internal units (`CONVENTIONS.md`, Units). Convert only at I/O.
pub mod units {
    macro_rules! quantity {
        ($(#[$doc:meta])* $name:ident, $unit:literal) => {
            $(#[$doc])*
            #[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
            pub struct $name(f64);

            impl $name {
                #[doc = concat!("From a value in ", $unit, ".")]
                pub const fn new(value: f64) -> Self {
                    Self(value)
                }
                #[doc = concat!("The value in ", $unit, ".")]
                pub const fn value(self) -> f64 {
                    self.0
                }
            }
        };
    }

    quantity!(
        /// Length, stored in mm.
        Length,
        "mm"
    );
    quantity!(
        /// Absolute temperature, stored in K.
        Temperature,
        "K"
    );
    quantity!(
        /// A temperature difference (a change, or one temperature less another), stored in K: not an
        /// absolute temperature, so 0 is no change and `from_celsius` has no counterpart. A
        /// `Temperature` less a `Temperature` is one.
        TemperatureChange,
        "K"
    );
    quantity!(
        /// Time, stored in s.
        Time,
        "s"
    );
    quantity!(
        /// Thermal conductivity, stored in W/(m·K).
        Conductivity,
        "W/(m·K)"
    );
    quantity!(
        /// Heat flow (power), stored in W.
        HeatFlow,
        "W"
    );
    quantity!(
        /// Convective heat transfer coefficient, stored in W/(m²·K).
        HeatTransferCoeff,
        "W/(m²·K)"
    );
    quantity!(
        /// Volumetric heat generation, stored in W/m³.
        HeatGeneration,
        "W/m³"
    );
    quantity!(
        /// Heat flux through a surface (power per unit area), stored in W/m². A `HeatFlux` times an
        /// area in m² is a `HeatFlow` in W with no factor.
        HeatFlux,
        "W/m²"
    );
    quantity!(
        /// Body force per unit volume (one component), stored in N/m³.
        BodyForce,
        "N/m³"
    );
    quantity!(
        /// Stress, modulus or pressure, stored in Pa.
        Stress,
        "Pa"
    );
    quantity!(
        /// Force, stored in N.
        Force,
        "N"
    );
    quantity!(
        /// Mass, stored in kg.
        Mass,
        "kg"
    );
    quantity!(
        /// Acceleration (one component), stored in m/s². A `Mass` times an `Acceleration` is a
        /// `Force` in N with no factor.
        Acceleration,
        "m/s²"
    );
    quantity!(
        /// Coefficient of thermal expansion, stored in 1/K.
        Cte,
        "1/K"
    );
    quantity!(
        /// Frequency in cycles per second, stored in Hz (not rad/s).
        Frequency,
        "Hz"
    );
    quantity!(
        /// Power spectral density of an acceleration (one-sided, per Hz of frequency), stored in
        /// (m/s²)²/Hz: its integral over a band of `Frequency` is the mean square of an `Acceleration`
        /// with no factor.
        AccelerationPsd,
        "(m/s²)²/Hz"
    );
    quantity!(
        /// Mass density, stored in kg/m³.
        Density,
        "kg/m³"
    );
    quantity!(
        /// Specific heat capacity, stored in J/(kg·K).
        SpecificHeat,
        "J/(kg·K)"
    );
    quantity!(
        /// Plane angle, stored in rad.
        Angle,
        "rad"
    );
    quantity!(
        /// Surface area, stored in mm².
        Area,
        "mm²"
    );
    quantity!(
        /// Volume, stored in mm³.
        Volume,
        "mm³"
    );
    quantity!(
        /// Dimensionless ratio, e.g. Poisson's ratio.
        Ratio,
        "1 (dimensionless)"
    );

    quantity!(
        /// Curve or surface parameter, in the knot range (not normalised).
        Param,
        "1 (dimensionless)"
    );

    quantity!(
        /// Stiffness per unit area of an interface layer (a bond's normal or shear stiffness: the traction
        /// in Pa per metre of opening or sliding), stored in Pa/m (ADR-0067). A `StiffnessPerArea` times an
        /// area in m² is a stiffness in N/m with no factor.
        StiffnessPerArea,
        "Pa/m"
    );

    /// mm per m.
    const MM_PER_M: f64 = 1000.0;
    /// 0 °C in K.
    const ZERO_CELSIUS_K: f64 = 273.15;

    impl Length {
        /// From a value in m.
        pub fn from_m(m: f64) -> Self {
            Self(m * MM_PER_M)
        }
        /// The value in m.
        pub fn m(self) -> f64 {
            self.0 / MM_PER_M
        }
    }

    impl Temperature {
        /// From a value in °C.
        pub fn from_celsius(c: f64) -> Self {
            Self(c + ZERO_CELSIUS_K)
        }
        /// The value in °C.
        pub fn celsius(self) -> f64 {
            self.0 - ZERO_CELSIUS_K
        }
    }

    /// `a - b` is how far `a` is above `b`, a [`TemperatureChange`] in K (below zero when `a` is colder).
    impl std::ops::Sub for Temperature {
        type Output = TemperatureChange;
        fn sub(self, other: Temperature) -> TemperatureChange {
            TemperatureChange(self.0 - other.0)
        }
    }

    /// A point in a right-handed frame, coordinates in mm.
    #[derive(Debug, Clone, Copy, PartialEq, Default)]
    pub struct Point3 {
        pub x: Length,
        pub y: Length,
        pub z: Length,
    }

    /// A point in a 2D frame (a pcurve point), coordinates in mm.
    #[derive(Debug, Clone, Copy, PartialEq, Default)]
    pub struct Point2 {
        pub x: Length,
        pub y: Length,
    }

    /// A 2D vector: a position vector, or a derivative whose components are mm per
    /// `Param^k` for the order `k` the call fixed (a unit by contract, not by type).
    #[derive(Debug, Clone, Copy, PartialEq, Default)]
    pub struct Vector2 {
        pub x: Length,
        pub y: Length,
    }

    /// A 3D vector: a position vector, or a derivative whose components are mm per
    /// `Param^k` for the order `k` the call fixed (a unit by contract, not by type).
    #[derive(Debug, Clone, Copy, PartialEq, Default)]
    pub struct Vector3 {
        pub x: Length,
        pub y: Length,
        pub z: Length,
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn length_round_trips_through_m() {
            let l = Length::new(250.0);
            assert_eq!(l.m(), 0.25);
            assert_eq!(Length::from_m(l.m()), l);
        }

        #[test]
        fn area_and_volume_store_mm_squared_and_cubed() {
            assert_eq!(Area::new(4200.0).value(), 4200.0);
            assert_eq!(Volume::new(1e4).value(), 1e4);
        }

        #[test]
        fn angle_is_stored_in_rad() {
            assert_eq!(Angle::new(0.5).value(), 0.5);
        }

        #[test]
        fn heat_flow_stores_watts() {
            assert_eq!(HeatFlow::new(2.5).value(), 2.5);
        }

        #[test]
        fn heat_generation_stores_watts_per_cubic_metre() {
            assert_eq!(HeatGeneration::new(3.5e4).value(), 3.5e4);
        }

        #[test]
        fn heat_flux_stores_watts_per_square_metre() {
            // Roadmap row `loads-by-face`: a flux on a face, W/m², stored as given.
            let q = HeatFlux::new(1.5e3);
            assert_eq!(q.value(), 1.5e3);
            assert_eq!(HeatFlux::new(q.value()), q);
            assert_eq!(HeatFlux::default().value(), 0.0);
        }

        #[test]
        fn heat_transfer_coeff_stores_watts_per_square_metre_kelvin() {
            assert_eq!(HeatTransferCoeff::new(100.0).value(), 100.0);
        }

        #[test]
        fn body_force_stores_newtons_per_cubic_metre() {
            assert_eq!(BodyForce::new(-9.81e3).value(), -9.81e3);
        }

        #[test]
        fn force_mass_and_acceleration_round_trip() {
            // CONVENTIONS.md, Units: force in N; mass in kg and acceleration in m/s², so that their
            // product is a force in N with no factor.
            let f = Force::new(-125.5);
            assert_eq!(f.value(), -125.5);
            assert_eq!(Force::new(f.value()), f);
            let m = Mass::new(0.75);
            assert_eq!(m.value(), 0.75);
            assert_eq!(Mass::new(m.value()), m);
            let g = Acceleration::new(9.806_65);
            assert_eq!(g.value(), 9.806_65);
            assert_eq!(Acceleration::new(g.value()), g);
            assert_eq!(Force::default().value(), 0.0);
        }

        #[test]
        fn frequency_and_acceleration_psd_round_trip() {
            // ADR-0066: a frequency in Hz and a one-sided acceleration PSD in (m/s²)²/Hz, so that a
            // flat PSD times a band in Hz is a mean-square acceleration in (m/s²)² with no factor.
            let f = Frequency::new(120.0);
            assert_eq!(f.value(), 120.0);
            assert_eq!(Frequency::new(f.value()), f);
            let w = AccelerationPsd::new(0.04);
            assert_eq!(w.value(), 0.04);
            assert_eq!(AccelerationPsd::new(w.value()), w);
            assert_eq!(Frequency::default().value(), 0.0);
        }

        #[test]
        fn parameter_round_trips() {
            assert_eq!(Param::new(0.75).value(), 0.75);
            assert_eq!(Param::default().value(), 0.0);
        }

        #[test]
        fn point2_holds_mm() {
            let p = Point2 {
                x: Length::new(1.5),
                y: Length::from_m(0.002),
            };
            assert_eq!(p.x.value(), 1.5);
            assert_eq!(p.y.value(), 2.0);
            let v = Vector3 {
                x: Length::new(1.0),
                y: Length::new(2.0),
                z: Length::new(3.0),
            };
            assert_eq!(v.z.value(), 3.0);
            let w = Vector2 {
                x: Length::new(4.0),
                y: Length::new(5.0),
            };
            assert_eq!(w.y.value(), 5.0);
        }

        #[test]
        fn time_is_stored_in_seconds() {
            // oracle: spec E5-06 item 4 (Time, stored in s)
            assert_eq!(Time::new(2.5).value(), 2.5);
        }

        #[test]
        fn temperature_change_is_a_difference_in_kelvin() {
            // CONVENTIONS.md, Units: a temperature difference in K. 20 °C to -40 °C is a fall of 60 K
            // whatever the zero of the scale; 0 K of change is no change.
            let fall = Temperature::from_celsius(-40.0) - Temperature::from_celsius(20.0);
            assert_eq!(fall.value(), -60.0);
            assert_eq!(fall, TemperatureChange::new(-60.0));
            assert_eq!(
                Temperature::new(300.0) - Temperature::new(250.0),
                TemperatureChange::new(50.0)
            );
            assert_eq!(TemperatureChange::new(fall.value()), fall);
            assert_eq!(TemperatureChange::default().value(), 0.0);
        }

        #[test]
        fn temperature_round_trips_through_celsius() {
            assert_eq!(Temperature::from_celsius(0.0).value(), 273.15);
            let t = Temperature::new(1000.0);
            assert_eq!(Temperature::from_celsius(t.celsius()), t);
        }
    }
}

pub use units::{
    Acceleration, AccelerationPsd, Area, BodyForce, Conductivity, Cte, Density, Force, Frequency,
    HeatFlow, HeatFlux, HeatGeneration, HeatTransferCoeff, Length, Mass, Param, Point2, Point3,
    Ratio, SpecificHeat, Stress, Temperature, Time, Vector2, Vector3, Volume,
};
// Roadmap row `kinematic`'s follow-up (ADR-0061): a temperature change, not an absolute temperature.
pub use units::TemperatureChange;
// Row `interface-layers` (ADR-0067).
pub use units::StiffnessPerArea;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_and_specific_heat_round_trip() {
        // CONVENTIONS.md, Units: density in kg/m³, specific heat in J/(kg·K), stored as given.
        let rho = Density::new(2330.0);
        assert_eq!(rho.value(), 2330.0);
        assert_eq!(Density::new(rho.value()), rho);
        let cp = SpecificHeat::new(712.0);
        assert_eq!(cp.value(), 712.0);
        assert_eq!(SpecificHeat::new(cp.value()), cp);
    }

    #[test]
    fn not_implemented_converts_into_error() {
        fn stub() -> Result<(), Box<dyn std::error::Error>> {
            Err(Error::NotImplemented { what: "stub" })?
        }
        let e = stub().unwrap_err();
        assert_eq!(
            e.downcast_ref::<Error>(),
            Some(&Error::NotImplemented { what: "stub" })
        );
        assert_eq!(e.to_string(), "not implemented: stub");
    }

    #[test]
    fn io_error_converts_into_failed() {
        fn open() -> Result<(), Error> {
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no mesh.msh",
            ))?
        }
        let e = open().unwrap_err();
        assert!(matches!(e, Error::Failed { what: "io", .. }), "{e:?}");
        assert!(e.to_string().contains("no mesh.msh"), "{e}");
    }
}
