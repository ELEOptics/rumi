//! The `Brep` checks (spec E1-06, Checkers). `Check::BREP` lists them in order: `Referential` and
//! `EulerPoincare` (`topology`), `LoopClosure` and `TrimSense` (`trims`), `VertexOnEdge` and `PcurveOnEdge` (`tolerance`).

mod tolerance;
mod topology;
mod trims;

use rumi_brep::{Brep, BrepChecker, CheckFailure};

use crate::{Check, Report};

/// The checks of [`Validate for Brep`](crate::Validate): referential first, then Euler–Poincaré, loop closure, trim sense, vertex-on-edge and pcurve-on-edge if it passed
/// (all follow ids, which a failed referential check may have left dangling).
pub(crate) fn validate(brep: &Brep) -> Report {
    let mut report = Report::default();
    if topology::referential(brep, &mut report) {
        topology::euler_poincare(brep, &mut report);
        trims::loop_closure(brep, &mut report);
        trims::trim_sense(brep, &mut report);
        tolerance::vertex_on_edge(brep, &mut report);
        tolerance::pcurve_on_edge(brep, &mut report);
    }
    debug_assert!(report.ran.iter().all(|c| Check::BREP.contains(c)));
    report
}

/// The [`BrepChecker`] of `rumi-validate` (ADR-0026): runs `Check::BREP` and fails with the first violation,
/// naming its check, site and reason. Pass it to `BrepBuilder::new`; in debug builds `build()` and every mutating
/// `rumi-brep` operation then run it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BrepChecks;

impl BrepChecker for BrepChecks {
    fn check(&self, brep: &Brep) -> Result<(), CheckFailure> {
        match validate(brep).violations().first() {
            None => Ok(()),
            Some(v) => Err(CheckFailure {
                check: v.check.to_string(),
                site: v.site.to_string(),
                detail: v.why.clone(),
            }),
        }
    }
}
