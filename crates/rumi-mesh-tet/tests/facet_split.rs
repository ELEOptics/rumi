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

/// E4-07 step 6.2 (5)'s subfacet split (the user's "(A) Split inside the facet", 2026-12-20): when a refused patch has
/// no encroached outline subsegment, a triangle of it whose diametral sphere holds a node is split at its circumcentre
/// in the patch, or the outline subsegment that point encroaches is (Shewchuk 1998, type 1). On NIST ctc_03 rc under
/// the thin-wall cap at k = 3, brep:138 (the plane y = 434.0098 mm, 1.2725 mm across the wall from face 16) is
/// refused: face 16's nodes lie inside its triangles' diametral spheres, under the facet, where no outline subsegment
/// is encroached.
///
/// oracle: measurement nist ctc_03 rc cut by a box to brep:138's neighborhood, its surface at 29.745 mm under the
/// thin-wall cap at k = 3, fixture fixtures/repro/ctc03-rc-cut138-29.7.txt (sha1 in `fixtures/README.md`): brep:138 is
/// brep:45 there; without the subfacet split `recover_split` refuses it, `UnrecoverableFacet { nodes: [64, 430, 945],
/// tag: "brep:45" }`, after one facet round splits its one encroached outline subsegment; with it, points inside the
/// facet recover it
#[test]
fn ctc03_rcs_thin_wall_recovers_after_its_inside_is_split() {
    let surface = surface::read_dump("ctc03-rc-cut138-29.7");
    let r = recover_split(&surface, &[], RESTORE_SPLIT_ROUNDS);
    let r = r.unwrap_or_else(|e| panic!("recover_split: {e:?}"));
    let xyz = |q: &rumi_core::Point3| [q.x.value(), q.y.value(), q.z.value()];
    let edges: Vec<[[f64; 3]; 2]> = surface.boundary["brep:45"]
        .iter()
        .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
        .map(|[a, b]| [xyz(&surface.nodes[a]), xyz(&surface.nodes[b])])
        .collect();
    // The distance from `p` to the segment `a`-`b`.
    let off = |p: [f64; 3], [a, b]: [[f64; 3]; 2]| {
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
        let s = ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2])
            / (ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2]))
            .clamp(0.0, 1.0);
        (0..3)
            .map(|k| (ap[k] - s * ab[k]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    assert!(
        r.steiner.iter().any(|s| s.tag == "brep:45"
            && edges
                .iter()
                .all(|&e| off(xyz(&s.at), e) > rumi_core::tolerance::COINCIDENT.length().value())),
        "no point inside brep:45 off its triangles' edges"
    );
}
