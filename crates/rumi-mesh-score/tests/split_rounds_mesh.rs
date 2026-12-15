//! Row restore-flatten (CR #3223, ADR-0078): the in-house mesher recovers each solid with `recover_split` (E4-08 step 1's
//! split rounds), so the repro triplet-2816, whose plain recovery leaves 4 interior faces not locally Delaunay, meshes
//! at its source's size and its boundary check accepts the split points.
//!
//! oracle: fixture fixtures/repro/triplet-2816.txt (sha1 in `fixtures/README.md`); `recover` alone leaves it 4 faces
//! (`crates/rumi-mesh-tet/tests/split_rounds.rs`), and the user decided it is to mesh (CR #3223, ADR-0078)

use std::path::PathBuf;

use rumi_core::Length;
use rumi_mesh_score::{Model, Options, Outcome, score_here};

/// Given triplet-2816's surface dump; when it is scored in this process at 5 mm; then it passes (meshed, every check,
/// R6's bar), not `refused:mesh-tet`.
#[test]
fn triplet_2816_meshes_with_split_rounds() {
    let dump =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/repro/triplet-2816.txt");
    let options = Options {
        size: Some(Length::new(5.0)),
        ..Options::default()
    };
    let entry = score_here(&Model::Dump(dump), &options, &PathBuf::new(), &mut |_| {});
    assert_eq!(entry.outcome, Outcome::Pass, "{}", entry.detail);
}
