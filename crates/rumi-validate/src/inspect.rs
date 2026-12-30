//! Mesh inspection: per-tet dihedral range and aspect ratio, the worst tets, the dihedral histogram and the
//! validate [`Report`]. The `Report` stays a check list (ADR-0021); the per-tet values live here.

use std::fmt;

use rumi_mesh::VolumeMesh;

use crate::quality::{V3, cross, dot, sub, tet_dihedrals};
use crate::{Check, Dihedral, Report, Validate};

/// How many tets [`Inspection::worst`] returns at most.
pub const WORST: usize = 10;

/// The normalised radius ratio 3·r_in/R_circ of a tet (Shewchuk 2002, "What is a good linear finite
/// element?"): 1 for a regular tet, towards 0 for a sliver. Dimensionless.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct AspectRatio(f64);

impl AspectRatio {
    /// The ratio: at most 1 (the regular tet), up to round-off, and at least 0.
    pub fn value(self) -> f64 {
        self.0
    }
}

/// The quality of one tet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TetQuality {
    /// The tet's index in `tets`.
    pub tet: usize,
    /// Its smallest dihedral angle.
    pub min_dihedral: Dihedral,
    /// Its largest dihedral angle.
    pub max_dihedral: Dihedral,
    /// Its aspect ratio.
    pub aspect_ratio: AspectRatio,
}

/// The result of [`inspect`].
#[derive(Debug, Clone, PartialEq)]
pub struct Inspection {
    tets: Vec<TetQuality>,
    worst: Vec<TetQuality>,
    report: Report,
}

impl Inspection {
    /// Every tet with area on all four faces, in tet order. Empty when the index check failed.
    pub fn tets(&self) -> &[TetQuality] {
        &self.tets
    }

    /// Up to [`WORST`] tets, lowest aspect ratio first, ties by tet index.
    pub fn worst(&self) -> &[TetQuality] {
        &self.worst
    }

    /// The dihedral histogram of the report: [`crate::DIHEDRAL_BINS`] counts of 10° each; empty when none.
    pub fn histogram(&self) -> &[usize] {
        self.report.dihedral_histogram()
    }

    /// The validate report, unchanged.
    pub fn report(&self) -> &Report {
        &self.report
    }
}

impl fmt::Display for Inspection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.report)?;
        writeln!(
            f,
            "worst {} of {} tets (aspect ratio, dihedral range in degrees):",
            self.worst.len(),
            self.tets.len()
        )?;
        for q in &self.worst {
            writeln!(
                f,
                "tet {}: aspect {:.4}, dihedral {:.2} to {:.2}",
                q.tet,
                q.aspect_ratio.0,
                q.min_dihedral.radians().to_degrees(),
                q.max_dihedral.radians().to_degrees()
            )?;
        }
        writeln!(f, "dihedral histogram (10 degree bins from 0):")?;
        for (k, n) in self.histogram().iter().enumerate() {
            writeln!(f, "{:3}-{:3}: {n}", k * 10, (k + 1) * 10)?;
        }
        Ok(())
    }
}

/// 3·r_in/R_circ from the corner coordinates: r_in = 3V/A, R from the circumcentre offset formula. A tet of
/// zero volume has aspect 0. A quality measure from `f64`, not a topological decision (ADR-0007).
fn aspect_ratio(p: &[V3; 4]) -> f64 {
    let (a, b, c) = (sub(p[1], p[0]), sub(p[2], p[0]), sub(p[3], p[0]));
    let det = dot(a, cross(b, c));
    if det == 0.0 || !det.is_finite() {
        return 0.0;
    }
    let vol = det.abs() / 6.0;
    let area = |u: V3, v: V3| {
        let n = cross(u, v);
        dot(n, n).sqrt() / 2.0
    };
    let total = area(a, b) + area(b, c) + area(c, a) + area(sub(b, a), sub(c, a));
    let r_in = 3.0 * vol / total;
    let (la, lb, lc) = (dot(a, a), dot(b, b), dot(c, c));
    let (bc, ca, ab) = (cross(b, c), cross(c, a), cross(a, b));
    let center = [
        (la * bc[0] + lb * ca[0] + lc * ab[0]) / (2.0 * det),
        (la * bc[1] + lb * ca[1] + lc * ab[1]) / (2.0 * det),
        (la * bc[2] + lb * ca[2] + lc * ab[2]) / (2.0 * det),
    ];
    let r_circ = dot(center, center).sqrt();
    3.0 * r_in / r_circ
}

/// Inspects `mesh`: runs [`Validate::validate`] for the report, and, when the index check passed, computes
/// each tet's dihedral range and aspect ratio. A tet with a zero-area face is left out, as in the histogram.
pub fn inspect(mesh: &VolumeMesh) -> Inspection {
    let report = mesh.validate();
    // Index is the first check and a failure stops the rest, so Orientation ran only if Index passed.
    let indexed = report.ran().contains(&Check::Orientation);
    let mut tets = Vec::new();
    if indexed {
        let at = |i: usize| {
            let p = mesh.nodes[i];
            [p.x.value(), p.y.value(), p.z.value()]
        };
        for (tet, &[a, b, c, d]) in mesh.tets.iter().enumerate() {
            let p = [at(a), at(b), at(c), at(d)];
            let Some(angles) = tet_dihedrals(&p) else {
                continue;
            };
            let lo = angles.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = angles.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            tets.push(TetQuality {
                tet,
                min_dihedral: Dihedral::new(lo),
                max_dihedral: Dihedral::new(hi),
                aspect_ratio: AspectRatio(aspect_ratio(&p)),
            });
        }
    }
    let mut worst = tets.clone();
    worst.sort_by(|x, y| {
        x.aspect_ratio
            .0
            .total_cmp(&y.aspect_ratio.0)
            .then(x.tet.cmp(&y.tet))
    });
    worst.truncate(WORST);
    Inspection {
        tets,
        worst,
        report,
    }
}
