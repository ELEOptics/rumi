//! Spec E4-05 step 6, the round cap on a narrow curved face: nist stc_10 ap242-e2's fillet face 139, a strip 0.67 mm
//! wide at its narrowest between the boss cylinder and the cross hole, whose two long edges are 1 to 2 um off it. Its
//! angle-bad triangles' circumcentres land outside the strip and ask for its pieces round after round, down to 1.2 um,
//! until the round cap of 120 refuses the part (a refusal, the user's worst outcome).
//!
//! oracle: property (the part's surfaces mesh: no face asks past the round cap); fixture the fetched corpus (ADR-0034,
//! `fixtures/corpus.toml`), NIST MBE PMI test files, published for use without any restrictions; the size,
//! 8.88115988517014 mm, is the fetched tier's (0.05 times the bounding box's diagonal, `rumi-mesh-score one step ...
//! 0.05`)

use std::path::PathBuf;

use rumi_core::tolerance::IMPORT_BOOLEAN;
use rumi_core::units::Length;
use rumi_mesh_inhouse::{Spec, solid_surfaces};
use rumi_validate::BrepChecks;

/// Given nist stc_10 ap242-e2 at the fetched tier's size; when its solids' surfaces are meshed as the in-house mesher
/// does; then they mesh: no face reaches the round cap. Red on 0bc314cf (350 s in release): "face 1 still asks to split
/// a boundary piece after the round cap of 120" (the boss cylinder, which shares edge 47 with fillet 139; the two ask
/// together to the end). Green with CR #3377's input-corner rule and piece floor, in 12 s.
#[test]
#[ignore = "#3377: fetched tier, run by hand (ADR-0034): from the repo root, RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-mesh-inhouse --test round_cap -- --ignored --nocapture"]
fn stc_10_e2s_surfaces_mesh_inside_the_round_cap() {
    let dir = PathBuf::from(
        std::env::var("RUMI_CORPUS").expect("RUMI_CORPUS: the fetched nist directory"),
    );
    let bytes =
        std::fs::read(dir.join("nist_stc_10_asme1_ap242-e2.stp")).expect("the fetched stc_10");
    let step = rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("reads");
    let spec = Spec {
        max_edge: Length::new(8.88115988517014),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let surfaces = solid_surfaces(&step, &spec);
    assert!(
        surfaces.is_ok(),
        "stc_10 e2's surfaces: {}",
        surfaces.err().map(|e| e.to_string()).unwrap_or_default()
    );
}
