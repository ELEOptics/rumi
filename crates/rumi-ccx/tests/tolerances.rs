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

/// Relative difference of a natural frequency between rumi's modal run (the exact consistent mass) and
/// CalculiX on the same Tet10 mesh (`tests/modal.rs`, review of row `modal`), where the two differ only by
/// the mass rule (CalculiX integrates `ρ N_a N_b` with the stiffness's four-point degree-2 rule). By the
/// Rayleigh quotient a frequency moves by half the relative change of `φᵀ M φ`. The rigid translation
/// held at the base, `r_f`, is the roughest field a low mode of the held column resembles (it drops from
/// 1 to 0 across one element at the base, where the degree-2 rule's error on `ρ N_a N_b` lives), and its
/// `r_fᵀ M_ff r_f` differs between the rules by 9.1e-4 (CalculiX 0.01293240 kg, rumi exact 0.01294416 kg
/// on the column at 5 mm), so a frequency moves by at most about half that, 4.5e-4; 5e-4 rounds it up.
/// The test also checks that half the measured mass difference is under this. Set from the masses before
/// the frequencies were compared against it (they differ by 6.1e-5). Tet4 has no such bound: its one-point
/// mass moves a torsion mode by 5.5e-2 against a translation's 3.3e-3 (`11-quirks.md`).
pub const MODAL_EXACT_MASS_TET10_REL: f64 = 5e-4;
