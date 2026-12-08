//! Test tolerances for rumi-ccx's own targets (`agent_docs/testing/README.md`, Tolerances in tests); the
//! cross-checks of the static and thermal fields use `rumi_core::tolerance::XCHECK_T` and `XCHECK_U_REL`.
//! oracle: reference the `.dat` print precision of the pinned CalculiX (`agent_docs/oracles/calculix.md`)
#![allow(dead_code)]

/// Relative difference of a natural frequency between rumi and CalculiX `*FREQUENCY` on the same mesh
/// with the same mass rule (`tests/modal.rs`, roadmap row `modal`: rumi's `MassQuadrature::StiffnessRule`,
/// which is how CalculiX integrates `∫ ρ N_a N_b dV`). Both then assemble the same mass and stiffness
/// on the same straight-sided elements, so what separates them is the `.dat` print, seven
/// significant digits (a relative 5e-7 in the frequency, `agent_docs/oracles/calculix.md`), rumi's
/// eigenvalue convergence (`rumi_core::tolerance::MODAL_EIGENVALUE`, 5e-10 in the frequency) and
/// CalculiX's (its own, not documented to better than the print). 1e-5 is twenty times the print and
/// the same as `XCHECK_U_REL` for the static field; a lumped or under-integrated mass on either side, a
/// density in the wrong region, or a mm/m slip moves a frequency by 1e-3 or more. Set before the first
/// run, which compared rumi's exact mass with CalculiX's and missed by 6.1e-5 (Tet10) and 5.5e-2 (Tet4):
/// that miss is the mass rule (the test's module comment), not this tolerance.
pub const MODAL_XCHECK_REL: f64 = 1e-5;
