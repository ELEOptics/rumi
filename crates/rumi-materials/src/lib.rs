//! Cited thermo-mechanical records of non-optical materials (mount metals), looked up by name within a
//! validity range (ADR-0020). A convenience for a caller building the per-region values a solver takes;
//! no solver API takes a material name, and no name is a key shared with another repo.

use rumi_core::{Conductivity, Cte, Density, Error, Ratio, SpecificHeat, Stress, Temperature};

/// The temperatures, inclusive, over which a record's constant values hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValidRange {
    /// Lowest temperature the record holds at.
    pub min: Temperature,
    /// Highest temperature the record holds at.
    pub max: Temperature,
}

/// One material's thermo-mechanical properties, constant over `valid`, with the source of every value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// The name `lookup` matches exactly, e.g. `"6061-T6"`.
    pub name: &'static str,
    /// Young's modulus.
    pub e: Stress,
    /// Poisson's ratio.
    pub nu: Ratio,
    /// Mass density.
    pub rho: Density,
    /// Coefficient of thermal expansion.
    pub alpha: Cte,
    /// Thermal conductivity.
    pub k: Conductivity,
    /// Specific heat capacity.
    pub cp: SpecificHeat,
    /// Where the values hold.
    pub valid: ValidRange,
    /// The source of every value: document, table or figure, and page.
    pub citation: &'static str,
}

/// The record named `name` (exact match) if `t` lies in its validity range.
///
/// Not implemented yet: always `Error::NotImplemented` (plan #186, #201 adds the records).
pub fn lookup(name: &str, t: Temperature) -> Result<Material, Error> {
    let _ = (name, t);
    Err(Error::NotImplemented {
        what: "rumi_materials::lookup",
    })
}
