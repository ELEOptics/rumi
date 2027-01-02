//! B2 of #3325 (the user's "Both: B1 default, B2 override", 2026-12-16): the surface mesher takes a chord per face
//! beside the default, a curve between two faces is sampled at the finer of their chords, and a face not touching the
//! tightened one is meshed as it was.
//!
//! oracle: closed-form cylinder: a triangle of the face of radius R lies within its chord of the surface at its
//! centroid when R minus the centroid's distance from the axis is at most the chord (spec E4-05's chord test)

use std::collections::{BTreeMap, BTreeSet};

use rumi_brep::{Brep, FaceId, SolidId};
use rumi_core::tolerance::{DistTol, MESH_CHORD};
use rumi_core::units::{Angle, Length};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_surf::{Params, Sizing, mesh_with_chords};

const INNER: f64 = 15.0;
const OUTER: f64 = 40.0;

/// A ring 15 x 40 x 100 mm along z (tags `ring:inner`, `ring:outer`, `ring:end0`, `ring:end1`).
fn ring() -> (Brep, SolidId) {
    let part = rumi_parts::PartSpec::Spacer(rumi_parts::Ring {
        name: "ring".into(),
        frame: rumi_parts::axis_frame(),
        inner_radius: Length::new(INNER),
        outer_radius: Length::new(OUTER),
        length: Length::new(100.0),
    })
    .build(rumi_brep::NoChecker)
    .expect("the ring builds");
    let solid = part.solid();
    (part.brep, solid)
}

/// The sized params `mesh_parts` uses, at 20 mm.
fn params() -> Params {
    Params {
        sizing: Some(Sizing {
            max_edge: Length::new(20.0),
            min_angle: Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    }
}

fn face(brep: &Brep, solid: SolidId, tag: &str) -> FaceId {
    brep.solid(solid)
        .shells
        .iter()
        .flat_map(|&s| brep.shell(s).faces.iter().copied())
        .find(|&f| brep.face(f).tag.as_deref() == Some(tag))
        .expect("the face")
}

/// The triangles of `tag` as their corners' coordinate bits, as a set: comparable across two meshes whose node ids
/// differ.
fn by_coordinates(m: &SurfaceMesh, tag: &str) -> BTreeSet<[[u64; 3]; 3]> {
    m.boundary[tag]
        .iter()
        .map(|t| {
            let mut c = t.map(|i| {
                let p = m.nodes[i];
                [p.x.value(), p.y.value(), p.z.value()].map(f64::to_bits)
            });
            c.sort_unstable();
            c
        })
        .collect()
}

/// The largest of R minus the distance of a triangle's centroid from the z axis, over `tag`'s triangles.
fn worst_sag(m: &SurfaceMesh, tag: &str, radius: f64) -> f64 {
    m.boundary[tag]
        .iter()
        .map(|t| {
            let c = [0, 1].map(|k| {
                t.iter()
                    .map(|&i| {
                        let p = m.nodes[i];
                        [p.x.value(), p.y.value()][k]
                    })
                    .sum::<f64>()
                    / 3.0
            });
            radius - c[0].hypot(c[1])
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Given the ring at 20 mm; when its outer cylinder alone is given a quarter of `MESH_CHORD`; then that face has more
/// triangles, each within the quarter chord of the cylinder at its centroid; the bore, which shares no curve with it, is
/// meshed triangle for triangle as at the default; and with no chord given the mesh is the default's.
#[test]
fn a_face_given_a_finer_chord_is_denser_and_a_face_apart_from_it_does_not_move() {
    let (brep, solid) = ring();
    let outer = face(&brep, solid, "ring:outer");
    let fine = MESH_CHORD.length().value() / 4.0;
    let (base, _) = mesh_with_chords(&brep, solid, &params(), &BTreeMap::new()).expect("meshes");
    let plain = rumi_mesh_surf::mesh(&brep, solid, &params()).expect("meshes");
    assert_eq!(base, plain, "no chord given is the default mesh");
    let chords = BTreeMap::from([(outer, DistTol::new(Length::new(fine)))]);
    let (tight, _) = mesh_with_chords(&brep, solid, &params(), &chords).expect("meshes");

    let (n0, n1) = (
        base.boundary["ring:outer"].len(),
        tight.boundary["ring:outer"].len(),
    );
    assert!(
        n1 > n0,
        "the outer face: {n1} triangles at the fine chord, {n0} at the default"
    );
    let sag = worst_sag(&tight, "ring:outer", OUTER);
    assert!(
        sag <= fine,
        "the outer face's worst sag {sag:e} mm, over its chord {fine:e} mm"
    );
    assert!(
        worst_sag(&base, "ring:outer", OUTER) > fine,
        "the default mesh already met the fine chord, so the test shows nothing"
    );
    assert_eq!(
        by_coordinates(&tight, "ring:inner"),
        by_coordinates(&base, "ring:inner"),
        "the bore moved"
    );
}

/// Given the ring; when the chord of a face is not finite or not above zero; then the mesher fails with `mesh-surf
/// params`, naming the face, before meshing anything.
#[test]
fn a_face_chord_that_is_not_finite_and_above_zero_is_failed() {
    let (brep, solid) = ring();
    let outer = face(&brep, solid, "ring:outer");
    for bad in [0.0, -0.01, f64::NAN, f64::INFINITY] {
        let chords = BTreeMap::from([(outer, DistTol::new(Length::new(bad)))]);
        let err = mesh_with_chords(&brep, solid, &params(), &chords).expect_err("refused");
        let rumi_core::Error::Failed { what, detail } = &err else {
            panic!("{err:?}");
        };
        assert_eq!(*what, "mesh-surf params", "{detail}");
        assert!(
            detail.contains(&format!("face {}", outer.index())),
            "{detail}"
        );
    }
}

/// Given the ring and a face id past the ring's own (a barrel of three bore steps has more faces); when a chord is
/// given for it; then the mesher fails with `mesh-surf params` rather than ignoring it.
#[test]
fn a_chord_for_a_face_outside_the_solid_is_failed() {
    let (brep, solid) = ring();
    let ring_faces = brep
        .solid(solid)
        .shells
        .iter()
        .map(|&s| brep.shell(s).faces.len())
        .sum::<usize>();
    let step = |r: f64| rumi_parts::BoreStep {
        radius: Length::new(r),
        length: Length::new(10.0),
    };
    let barrel = rumi_parts::PartSpec::Barrel(rumi_parts::Barrel {
        name: "barrel".into(),
        frame: rumi_parts::axis_frame(),
        outer_radius: Length::new(40.0),
        bore: vec![step(15.0), step(20.0), step(25.0)],
    })
    .build(rumi_brep::NoChecker)
    .expect("the barrel builds");
    let outside = barrel
        .brep
        .solid(barrel.solid())
        .shells
        .iter()
        .flat_map(|&s| barrel.brep.shell(s).faces.iter().copied())
        .find(|f| f.index() >= ring_faces)
        .expect("a face id past the ring's");
    let chords = BTreeMap::from([(outside, DistTol::new(Length::new(0.005)))]);
    let err = mesh_with_chords(&brep, solid, &params(), &chords).expect_err("refused");
    assert!(
        matches!(&err, rumi_core::Error::Failed { what: "mesh-surf params", detail } if detail.contains("not the solid's")),
        "{err:?}"
    );
}
