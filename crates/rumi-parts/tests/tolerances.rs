//! Test tolerances for rumi-parts (`agent_docs/testing/README.md`, Tolerances in tests).
//! oracle: closed-form Gauss-Legendre error of the mass integrals (the justification on `MASS_REL` below)
#![allow(dead_code)]

/// Relative error of a generated part's volume, area or one face's area against its closed form, dimensionless:
/// `|rumi - exact| <= MASS_REL * |exact|`. `rumi_brep::mass` integrates by Gauss-Legendre over the exact
/// surfaces and pcurves (spec E3-05); on the analytic solids of `rumi-core`'s `MASS_OCCT_REL` its worst residual
/// is 1e-15 and a rule four points short is off by 2.3e-10. A part's faces are planes, cylinders and sphere
/// caps bounded by circle arcs, the same integrands, so 1e-9 sits above the rule's error and far below a wrong
/// formula: a missing cap or seat changes a volume or an area by 1e-3 or more of its value.
pub const MASS_REL: f64 = 1e-9;
