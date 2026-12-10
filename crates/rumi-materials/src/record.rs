//! Records that the complete [`Material`] cannot hold (ADR-0073, the user's answers of 2026-12-09): a record with
//! values its sources do not give, and a record whose expansion is a band about zero rather than a fraction of a
//! value. A [`Record`] holds every value as an `Option` and each bound beside it; asking it for a value it lacks is
//! an error naming the material, the value and why it is missing. Every complete [`Material`] is also a [`Record`].

use super::{Material, Uncertainty, ValidRange};
use rumi_core::{Conductivity, Cte, Density, Error, Ratio, SpecificHeat, Stress, Temperature};

/// How far a record's expansion coefficient may lie from its source's: a fraction of it, or, where the source gives
/// it as a band about its value (a low-expansion glass ceramic's "0 ± 0.020 ×10⁻⁶ /K"), the band's half-width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CteBound {
    /// A relative bound, as every complete [`Material`]'s.
    Relative(Uncertainty),
    /// An absolute bound: the coefficient lies within `bound` of the record's value.
    Absolute {
        /// The half-width of the band.
        bound: Cte,
        /// What the bound is made of, with the source's numbers.
        basis: &'static str,
    },
}

/// The bound of each value a [`Record`] holds, `None` where it holds no value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecordUncertainties {
    /// Of Young's modulus.
    pub e: Option<Uncertainty>,
    /// Of Poisson's ratio.
    pub nu: Option<Uncertainty>,
    /// Of the density.
    pub rho: Option<Uncertainty>,
    /// Of the coefficient of thermal expansion.
    pub alpha: Option<CteBound>,
    /// Of the conductivity.
    pub k: Option<Uncertainty>,
    /// Of the specific heat capacity.
    pub cp: Option<Uncertainty>,
}

/// One material's thermo-mechanical properties, constant over `valid`, each value its source gives and none other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Record {
    /// The name [`lookup_record`] matches exactly.
    pub name: &'static str,
    /// Young's modulus.
    pub e: Option<Stress>,
    /// Poisson's ratio.
    pub nu: Option<Ratio>,
    /// Mass density.
    pub rho: Option<Density>,
    /// Coefficient of thermal expansion.
    pub alpha: Option<Cte>,
    /// Thermal conductivity.
    pub k: Option<Conductivity>,
    /// Specific heat capacity.
    pub cp: Option<SpecificHeat>,
    /// Where the values hold.
    pub valid: ValidRange,
    /// The bound of each value held.
    pub uncertainty: RecordUncertainties,
    /// Why each missing value is missing: the sources read and what they lack. Empty when none is missing.
    pub missing: &'static str,
    /// The source of every value held: document, table or figure, and page.
    pub citation: &'static str,
}

impl From<&Material> for Record {
    fn from(m: &Material) -> Record {
        let u = m.uncertainty;
        Record {
            name: m.name,
            e: Some(m.e),
            nu: Some(m.nu),
            rho: Some(m.rho),
            alpha: Some(m.alpha),
            k: Some(m.k),
            cp: Some(m.cp),
            valid: m.valid,
            uncertainty: RecordUncertainties {
                e: Some(u.e),
                nu: Some(u.nu),
                rho: Some(u.rho),
                alpha: Some(CteBound::Relative(u.alpha)),
                k: Some(u.k),
                cp: Some(u.cp),
            },
            missing: "",
            citation: m.citation,
        }
    }
}

impl Record {
    fn need<T>(&self, value: Option<T>, what: &str) -> Result<T, Error> {
        value.ok_or_else(|| Error::Failed {
            what: "material",
            detail: format!("{}'s record has no {what}: {}", self.name, self.missing),
        })
    }

    /// Young's modulus.
    ///
    /// # Errors
    /// `Error::Failed` with `what` `"material"` when the record has none, naming the material, the value and why.
    pub fn e(&self) -> Result<Stress, Error> {
        self.need(self.e, "Young's modulus")
    }

    /// Poisson's ratio.
    ///
    /// # Errors
    /// As [`Record::e`].
    pub fn nu(&self) -> Result<Ratio, Error> {
        self.need(self.nu, "Poisson's ratio")
    }

    /// The density.
    ///
    /// # Errors
    /// As [`Record::e`].
    pub fn rho(&self) -> Result<Density, Error> {
        self.need(self.rho, "density")
    }

    /// The coefficient of thermal expansion.
    ///
    /// # Errors
    /// As [`Record::e`].
    pub fn alpha(&self) -> Result<Cte, Error> {
        self.need(self.alpha, "coefficient of thermal expansion")
    }

    /// The conductivity.
    ///
    /// # Errors
    /// As [`Record::e`].
    pub fn k(&self) -> Result<Conductivity, Error> {
        self.need(self.k, "thermal conductivity")
    }

    /// The specific heat capacity.
    ///
    /// # Errors
    /// As [`Record::e`].
    pub fn cp(&self) -> Result<SpecificHeat, Error> {
        self.need(self.cp, "specific heat capacity")
    }
}

/// Every record [`lookup_record`] knows: each complete [`Material`] of [`super::records`], then the records it cannot
/// hold.
pub fn all_records() -> Vec<Record> {
    super::records()
        .iter()
        .map(Record::from)
        .chain(super::PARTIAL.iter().copied())
        .collect()
}

/// The record named `name` (exact match) if `t` lies in its validity range, inclusive: any record, complete or not.
///
/// # Errors
/// `Error::Failed` with `what` `"material"`: an unknown name, naming it and every known name; `t` outside the
/// record's range, naming the material, `t` and the range in K.
pub fn lookup_record(name: &str, t: Temperature) -> Result<Record, Error> {
    let all = all_records();
    let Some(r) = all.iter().find(|r| r.name == name) else {
        let known: Vec<&str> = all.iter().map(|r| r.name).collect();
        return Err(Error::Failed {
            what: "material",
            detail: format!("no record named {name:?}; known: {}", known.join(", ")),
        });
    };
    super::in_range(r.name, r.valid, t)?;
    Ok(*r)
}
