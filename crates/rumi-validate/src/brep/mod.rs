//! The `Brep` checks (spec E1-06, Checkers). `Check::BREP` lists them in order; this item runs `Referential`
//! and `EulerPoincare` (`topology`), the rest are declared for later items.

mod topology;

use rumi_brep::Brep;

use crate::{Check, Report};

/// The checks of [`Validate for Brep`](crate::Validate): referential first, then Euler–Poincaré if it passed
/// (Euler follows ids, which a failed referential check may have left dangling).
pub(crate) fn validate(brep: &Brep) -> Report {
    let mut report = Report::default();
    if topology::referential(brep, &mut report) {
        topology::euler_poincare(brep, &mut report);
    }
    debug_assert!(report.ran.iter().all(|c| Check::BREP.contains(c)));
    report
}
