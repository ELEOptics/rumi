//! B1 (#3325, the user's "Both: B1 default, B2 override" and "k = 0.001", 2026-12-16): a sized mesh's chord is
//! max(`MESH_CHORD`, `MESH_CHORD_PER_SIZE` x size), so above 10 mm the surface's sag grows with the size, and below it
//! nothing moves.
//!
//! oracle: closed-form the sag of a chord of a circle of radius R is R - |midpoint|, and B1's chord at a size is
//! max(0.01, 0.001 x size) mm

use rumi_core::tolerance::{COINCIDENT, MESH_CHORD, MESH_CHORD_PER_SIZE, MID_NODE_SAG};
use rumi_core::units::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{Order, mesh_parts, mesh_parts_run};
use rumi_parts::{Disc, Frame, PartSpec, Profile, axis_frame};
use rumi_validate::BrepChecks;

const RADIUS: f64 = 30.0;

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn disc(name: &str, z: f64) -> PartSpec {
    PartSpec::Disc(Disc {
        name: name.into(),
        frame: Frame {
            origin: Point3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(z),
            },
            ..axis_frame()
        },
        radius: mm(RADIUS),
        thickness: mm(10.0),
        front: Profile::Flat,
        front_tag: None,
        pads: Vec::new(),
    })
}

/// The largest sag of an edge of the rim faces of the part `name` (tags `<name>:rim<k>`): the cylinder's radius less
/// the distance of the edge's midpoint from the axis.
fn rim_sag(m: &VolumeMesh, name: &str) -> f64 {
    let prefix = format!("{name}:rim");
    let mut worst: f64 = 0.0;
    for (tag, tris) in &m.boundary {
        if !tag.starts_with(&prefix) {
            continue;
        }
        for t in tris {
            for k in 0..3 {
                let (p, q) = (m.nodes[t[k]], m.nodes[t[(k + 1) % 3]]);
                let (x, y) = (
                    (p.x.value() + q.x.value()) / 2.0,
                    (p.y.value() + q.y.value()) / 2.0,
                );
                worst = worst.max(RADIUS - x.hypot(y));
            }
        }
    }
    worst
}

fn meshed(parts: &[PartSpec], size: f64) -> VolumeMesh {
    let built: Vec<_> = parts
        .iter()
        .map(|s| s.build(BrepChecks).expect("the disc builds"))
        .collect();
    mesh_parts(&built, mm(size)).expect("the discs mesh")
}

/// Given a disc of radius 30 mm meshed at a size of 40 mm; then its rim's chords sag more than `MID_NODE_SAG`, twice
/// `MESH_CHORD`, which the default chord never reaches (the surface mesher measures a piece's sag at its own
/// parameters, so a midpoint may be a little over the chord, within ADR-0070's factor 2: 0.0148 mm on this rim at the
/// default chord), and within that factor of B1's chord there, 0.04 mm.
#[test]
fn a_disc_at_40_mm_takes_the_chord_of_its_size() {
    let chord = MESH_CHORD_PER_SIZE.value() * 40.0;
    let factor = MID_NODE_SAG.length().value() / MESH_CHORD.length().value();
    let sag = rim_sag(&meshed(&[disc("d", 0.0)], 40.0), "d");
    assert!(
        sag > MID_NODE_SAG.length().value(),
        "rim sag {sag} mm: still meshed at MESH_CHORD"
    );
    assert!(
        sag <= factor * chord,
        "rim sag {sag} mm over {factor} x the chord {chord} mm"
    );
}

/// Given the same disc at 10 mm, where B1's chord is `MESH_CHORD` exactly; then its rim's chords sag within twice
/// `MESH_CHORD` (`MID_NODE_SAG`), as before B1.
#[test]
fn a_disc_at_10_mm_keeps_the_default_chord() {
    let sag = rim_sag(&meshed(&[disc("d", 0.0)], 10.0), "d");
    assert!(
        sag <= MID_NODE_SAG.length().value(),
        "rim sag {sag} mm over MID_NODE_SAG"
    );
}

/// Given two discs of radius 30 mm bonded face to face (the back of one on the front of the other) at 40 mm; then they
/// mesh as one bonded mesh, each rim at B1's chord (its sag past `MID_NODE_SAG`): the overlay matches two samplings of
/// the shared circle within the chord they were meshed at, not `MESH_CHORD`.
#[test]
fn two_bonded_discs_at_40_mm_mesh_at_the_chord_of_their_size() {
    let m = meshed(&[disc("a", 0.0), disc("b", 10.0)], 40.0);
    for part in ["a", "b"] {
        let sag = rim_sag(&m, part);
        assert!(
            sag > MID_NODE_SAG.length().value(),
            "{part}: rim sag {sag} mm, still meshed at MESH_CHORD"
        );
    }
}

/// Given a disc of radius 20 mm bonded on a disc of radius 30 mm (its rim circle at z = 10 mm on the larger disc's
/// back) in Tet10 at 80 mm, where B1's chord is 0.08 mm; then every mid node of an edge between two nodes on that
/// circle is on the circle (within `COINCIDENT`): the mid-node rule across parts accepts the sag of the chord the
/// surface was meshed at, as ADR-0070's `MID_NODE_SAG` (twice `MESH_CHORD`) does at the default chord.
#[test]
fn a_bonded_circle_keeps_its_tet10_mid_nodes_at_the_chord_of_its_size() {
    let small = match disc("b", 10.0) {
        PartSpec::Disc(d) => PartSpec::Disc(Disc {
            radius: mm(20.0),
            ..d
        }),
        _ => unreachable!("disc gives a disc"),
    };
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("a_bonded_circle_keeps_its_tet10_mid_nodes_at_the_chord_of_its_size");
    let _ = std::fs::remove_dir_all(&root);
    let (_, m) = mesh_parts_run(&[disc("a", 0.0), small], mm(80.0), Order::Quadratic, &root)
        .expect("Tet10 of two bonded discs");
    let on = COINCIDENT.length().value();
    let off = |v: usize| {
        let p = m.nodes[v];
        ((p.x.value().hypot(p.y.value()) - 20.0).abs()).max((p.z.value() - 10.0).abs())
    };
    const EDGES: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];
    let mut edges = 0;
    for (t, mids) in m.tets.iter().zip(&m.tet_mids) {
        for (k, &(i, j)) in EDGES.iter().enumerate() {
            if off(t[i]) <= on && off(t[j]) <= on {
                edges += 1;
                assert!(
                    off(mids[k]) <= on,
                    "the mid node of ({}, {}) is {} mm off the circle",
                    t[i],
                    t[j],
                    off(mids[k])
                );
            }
        }
    }
    assert!(edges > 0, "no edge on the bonded circle");
}
