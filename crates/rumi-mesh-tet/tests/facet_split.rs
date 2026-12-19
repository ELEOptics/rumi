//! CR #3294 (E4-07 step 6.2 (5), the user's "Approve, cap 8"): when recovery refuses a patch, `recover_split` splits
//! the patch's outline subsegments that a surface node strictly encroaches and recovers again. On NIST stc_08
//! ap242-e3 under #3294's direction F, patch brep:264 (a flat strip at z = 40.4 on a 2.54 mm rib) has outline
//! subsegments encroached by surface nodes, so it has no recovery as one facet with no point.
//!
//! oracle: measurement nist stc_08 ap242-e3 cut by a box to brep:264's neighborhood, its surface at 19.301101028289303
//! mm under #3294's directions F and A-circ, fixture fixtures/repro/stc08-e3-cut264-19.3.txt (sha1 in
//! `fixtures/README.md`): the strip is brep:28 there; without the facet rounds (e0811e51) `recover_split` refuses it,
//! `UnrecoverableFacet { nodes: [31, 327, 429], tag: "brep:28" }`; with them five points split its outline and it
//! recovers

mod surface;

use rumi_core::tolerance::RESTORE_SPLIT_ROUNDS;
use rumi_mesh_tet::recover_split;

#[test]
fn stc08_e3_brep264s_strip_recovers_after_its_encroached_outline_is_split() {
    let surface = surface::read_dump("stc08-e3-cut264-19.3");
    let r = recover_split(&surface, &[], RESTORE_SPLIT_ROUNDS);
    let r = r.unwrap_or_else(|e| panic!("recover_split: {e:?}"));
    assert!(
        r.steiner.iter().any(|s| s.tag == "brep:28"),
        "no point on the strip's outline"
    );
}
