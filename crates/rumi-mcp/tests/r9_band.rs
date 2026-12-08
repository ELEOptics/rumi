//! R17's band (roadmap R17 `metamorphic`, the user's 2026-12-08): R9's band, twice the in-house run's own change
//! under one halving of its size, floored at the Gmsh run's own change under its last halving, so a run that
//! barely changes does not get a band below the reference's own error. Shared by `r17_mirror.rs` and
//! `r17_step.rs` (each takes it as `mod r9_band;`).
//!
//! oracle: metamorphic R9's band (roadmap R9) with R17's floor (roadmap R17)
#![allow(dead_code)]

/// R9's band: the factor on the in-house run's own change under one halving.
pub const BAND_FACTOR: f64 = 2.0;

/// R17's band, in the unit of the value it bounds: `BAND_FACTOR` times the in-house run's own change under one
/// halving, and no narrower than the Gmsh run's own change under its last halving. Each change is taken by size
/// (its sign does not matter); a caller whose refinement is not a halving scales both changes to one first.
pub fn band(inhouse_change: f64, gmsh_change: f64) -> f64 {
    (BAND_FACTOR * inhouse_change.abs()).max(gmsh_change.abs())
}

/// Given an in-house change and a Gmsh change; when the band is taken; then it is twice the in-house change
/// where that is the wider, and the Gmsh change where twice the in-house change is narrower than it.
/// oracle: metamorphic R17's statement of the band (roadmap R17)
#[test]
fn the_band_is_twice_the_inhouse_change_floored_at_the_gmsh_change() {
    assert_eq!(band(3.0, 1.0), 6.0);
    assert_eq!(band(-3.0, 1.0), 6.0);
    assert_eq!(band(1.0, 5.0), 5.0);
    assert_eq!(band(1.0, -5.0), 5.0);
    assert_eq!(band(0.0, 0.0), 0.0);
}
