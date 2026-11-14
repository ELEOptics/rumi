//! STEP reader (spec E3-06, `agent_docs/specs/E3-06-step-reader.md`).
//!
//! [`part21`] is the one module that knows the file syntax (ADR-0028); everything above it sees
//! instances and parameters only.

pub mod geometry;
pub mod part21;
pub mod pcurve;
pub mod summary;
pub mod topology;

pub use topology::{FreeCurveSet, HealedModel, StepModel, StepSolid, read, read_healed};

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
    /// An entity `read` cannot represent: one outside the spec's coverage table that `read`
    /// reaches; a solid no product reaches (`MANIFOLD_SOLID_BREP`, `BREP_WITH_VOIDS`,
    /// `FACETED_BREP`); an ABSR `MAPPED_ITEM`; or a nested `NEXT_ASSEMBLY_USAGE_OCCURRENCE`.
    #[error("unsupported entity {entity} (#{id})")]
    Unsupported {
        /// The entity name as the file spells it.
        entity: String,
        /// Its instance number.
        id: u64,
    },
    /// A reference to a missing instance. A reference to an instance of the wrong kind is
    /// [`Error::Unsupported`], naming that instance.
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
    /// A pcurve fit needed more than 64 spans (spec E3-06, "Pcurves"). An edge off its surface is not this: `read` widens it (ADR-0045).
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
    /// A periodic face's loop does not close after unwrapping: `read` returns it when a circle of a
    /// cylinder or sphere loop does not start at the seam its seams give, or when a fitted loop's last
    /// pcurve does not end where its first starts (spec E3-06, "Topology").
    #[error("face #{face}: loop not closed, gap {} mm", .gap.value())]
    LoopNotClosed {
        /// The `ADVANCED_FACE` instance number.
        face: u64,
        /// On the circle-cursor paths, the full turn at the surface's radius, `r * (hi - lo)` over the
        /// surface's `u` range: the cursor `u` only ever holds an end of that range, so this is not a measured
        /// distance. Both ends are the same 3D point; the fault is the circle's direction. On the fitted
        /// (`Run::Other`) path of `periodic_trims`, the measured gap in mm from the last pcurve's end to the
        /// first one's start, with `u` scaled by the radius at the start (for a sphere, by the sphere's
        /// radius) and `v` by `v_scale`.
        gap: rumi_core::units::Length,
    },
    /// Zero or several candidate outer loops on a face (spec E3-06, "Topology").
    #[error("face #{face}: no single outer loop")]
    OuterBound {
        /// The face's instance number.
        face: u64,
    },
    /// `V - E + F - R` of a shell is odd or above 2.
    #[error("shell #{shell}: V {v} - E {e} + F {f} - R {r} gives no genus")]
    Genus {
        /// The shell's instance number.
        shell: u64,
        /// Distinct vertices.
        v: usize,
        /// Distinct edges.
        e: usize,
        /// Faces.
        f: usize,
        /// Inner loops.
        r: usize,
    },
    /// `build()` refused (`read` sets no edge ceiling, so a gap size is never the reason, ADR-0045).
    #[error("brep: {0}")]
    Brep(#[from] rumi_brep::BrepError),
    /// A `rumi-nurbs` constructor refused.
    #[error("nurbs: {0}")]
    Nurbs(#[from] rumi_nurbs::Error),
}
