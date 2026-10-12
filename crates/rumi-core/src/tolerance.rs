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

/// A hand-entered probe point, e.g. a face-map point typed from a CAD readout, is on its face when
/// within this distance of it. 1e-3 mm. Typed decimals are good to about 1e-4 mm (the fourth place),
/// and 1e-3 mm is below half the 0.0022 mm gap between Lens 3 and its barrel on the Onshape STEP, so the
/// radius cannot reach two faces at once. `COINCIDENT` is too tight for a typed point.
pub const PROBE: DistTol = DistTol(Length::new(1e-3));

/// A meshed curved face may sit this far inside its true surface: the sag of a flat facet of edge L on a
/// sphere of radius R is L^2/(8R). 0.04 mm. The triplet's smallest optical radius is 25 mm; Gmsh at a
/// 1 mm size target meshes edges up to about 1.6 mm (it overshoots the target; `11-quirks.md`), so
/// with h = 1 mm, (2h)^2/(8 * 25 mm) = 0.02 mm, and 2x headroom for that overshoot gives 0.04 mm. It is
/// above `PROBE` (1e-3 mm: facets are far coarser than a typed point) and below the triplet's smallest
/// optical sag (0.6 mm, so a mesh missing the face fails).
pub const FACET_SAG: DistTol = DistTol(Length::new(0.04));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_under_half_the_lens_barrel_gap() {
        let gap_mm = 0.0022;
        assert!(PROBE.length().value() < gap_mm / 2.0);
        assert!(PROBE.length().value() > COINCIDENT.length().value());
    }

    #[test]
    fn facet_sag_is_between_probe_and_a_millimetre() {
        assert!(PROBE < FACET_SAG);
        assert!(FACET_SAG.length().value() < 1.0);
    }
}
