//! Every tolerance rumi uses, typed by kind, each with a unit and a justification (`CONVENTIONS.md`).

use crate::units::Length;

/// A distance tolerance, in mm.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct DistTol(Length);

impl DistTol {
    /// The tolerance as a length.
    pub const fn length(self) -> Length {
        self.0
    }
}

/// Two points closer than this are the same point, e.g. a mesh node lying on a face plane.
/// 1e-6 mm. Gmsh writes node coordinates with 16 significant digits, so a coordinate on a
/// part of 1 m or less is off by at most about 1e-12 mm; element sizes are 0.1 mm or more.
/// 1e-6 mm sits six decades clear of both.
pub const COINCIDENT: DistTol = DistTol(Length::new(1e-6));
