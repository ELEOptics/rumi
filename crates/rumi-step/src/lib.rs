//! STEP reader (spec E3-06, `agent_docs/specs/E3-06-step-reader.md`).
//!
//! [`part21`] is the one module that knows the file syntax (ADR-0028); everything above it sees
//! instances and parameters only.

pub mod part21;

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
}
