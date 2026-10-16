//! STEP reader (spec E3-06, `agent_docs/specs/E3-06-step-reader.md`).
//!
//! [`part21`] is the one module that knows the file syntax (ADR-0028); everything above it sees
//! instances and parameters only.

pub mod geometry;
pub mod part21;
pub mod pcurve;

/// Why a file was refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Not Part 21 within the accepted subset.
    #[error("not Part 21 at byte {offset}: {detail}")]
    Parse {
        /// Byte offset into the file.
        offset: usize,
        /// What was expected or found.
        detail: String,
    },
    /// An entity outside the spec's coverage table was reached.
    #[error("unsupported entity {entity} (#{id})")]
    Unsupported {
        /// The entity name as the file spells it.
        entity: String,
        /// Its instance number.
        id: u64,
    },
    /// A reference to a missing or wrong-kind instance.
    #[error("#{id} is missing or not a {expected}")]
    Dangling {
        /// The instance number referenced.
        id: u64,
        /// The entity kind expected there.
        expected: &'static str,
    },
    /// A parameter outside its domain.
    #[error("#{id} {entity}: {detail}")]
    BadParameter {
        /// The instance number.
        id: u64,
        /// The entity name.
        entity: &'static str,
        /// What is wrong.
        detail: String,
    },
    /// A length unit outside the supported set.
    #[error("units: {detail}")]
    Units {
        /// What is wrong.
        detail: String,
    },
    /// A pcurve fit missed the edge tolerance or needed more than 64 spans (spec E3-06, "Pcurves").
    #[error("pcurve of edge #{edge} on face #{face}: gap {} mm after {spans} spans", .gap.value())]
    PcurveFit {
        /// The face's instance number.
        face: u64,
        /// The edge's instance number.
        edge: u64,
        /// The largest 3D distance between the pcurve mapped through the surface and the edge.
        gap: rumi_core::units::Length,
        /// The spans of the last fit tried.
        spans: usize,
    },
    /// A `rumi-nurbs` constructor refused.
    #[error("nurbs: {0}")]
    Nurbs(#[from] rumi_nurbs::Error),
}
