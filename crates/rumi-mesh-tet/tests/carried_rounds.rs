//! #3294 (ADR-0056 across E4-08 step 1's split rounds): `recover_split` recovers again after each split round, and
//! that recovery carries step 6.0's patches from the round before rather than computing them anew. Recomputed, the two
//! halves of a curved face's triangle that a rounded Steiner point split are no longer exactly coplanar, so each is a
//! patch, the edge between them a segment, and those segments fan from one vertex at angles near zero until step 6.1
//! makes no progress.
//!
//! oracle: measurement nist ftc_09 ap242-e1's surface at 0.05 x its diagonal (16.9088614691218 mm) under #3294's
//! A-circ (scratch/r3294-FA.patch), fixture fixtures/repro/ftc09-e1-acirc-16.9.txt (sha1 in `fixtures/README.md`): with
//! patches recomputed per round, round 4's recovery ends in `NoProgress` on edge (12970, 12997) of brep:19, the
//! subsegment 1.2e-6 mm long and 0.8 um from the segment 12893-12926 they both run to; carried, it recovers

mod surface;

use rumi_core::tolerance::RESTORE_SPLIT_ROUNDS;
use rumi_mesh_tet::recover_split;

#[test]
fn ftc09_e1_recovers_through_its_split_rounds_with_its_patches_carried() {
    let surface = surface::read_dump("ftc09-e1-acirc-16.9");
    let r = recover_split(&surface, &[], RESTORE_SPLIT_ROUNDS);
    assert!(r.is_ok(), "recover_split: {:?}", r.err());
}
