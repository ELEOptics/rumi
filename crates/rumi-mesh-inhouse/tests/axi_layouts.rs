//! Spec E4-13 (row AW): `mesh_capped_disc` on the seat layouts and frames the triplet lenses do not reach: a back
//! seat smaller than the front one, a back seat only, both seats equal, a front cap to the rim with a back seat, a
//! given sector count, and a tilted, offset frame.
//!
//! oracle: property every mesh passes `validate_cells`, carries exactly the part's tags, and has every seat node on
//! its plane and every rim node on its cylinder (in the part's own frame); metamorphic the same disc in a tilted,
//! offset frame encloses the same volume to round-off.

mod tolerances;

use std::collections::BTreeSet;

use rumi_core::units::{Length, Point3, Vector3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::axi::{Sizes, mesh_capped_disc};
use rumi_parts::{CapFace, CappedDisc, Frame, Profile, axis_frame};
use rumi_validate::validate_cells;
use tolerances::axi::{ON_SURFACE_MM, VOLUME_SUM_REL};

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn sphere(r: f64, cap: Option<f64>) -> CapFace {
    CapFace {
        profile: Profile::Sphere { radius: mm(r) },
        cap_radius: cap.map(mm),
    }
}

fn flat() -> CapFace {
    CapFace {
        profile: Profile::Flat,
        cap_radius: None,
    }
}

fn disc(name: &str, front: CapFace, back: CapFace, frame: Frame) -> CappedDisc {
    CappedDisc {
        name: name.into(),
        frame,
        radius: mm(10.0),
        thickness: mm(4.0),
        front,
        back,
        front_tag: None,
        back_tag: None,
    }
}

fn tags(mesh: &VolumeMesh) -> BTreeSet<String> {
    mesh.boundary
        .keys()
        .chain(mesh.boundary_quads.keys())
        .cloned()
        .collect()
}

fn nodes_of(mesh: &VolumeMesh, tag: &str) -> BTreeSet<usize> {
    let t = mesh
        .boundary
        .get(tag)
        .into_iter()
        .flatten()
        .flat_map(|f| f.to_vec());
    let q = mesh
        .boundary_quads
        .get(tag)
        .into_iter()
        .flatten()
        .flat_map(|f| f.to_vec());
    t.chain(q).collect()
}

/// `p` in the frame's own `(r, z)`.
fn local(frame: &Frame, p: Point3) -> (f64, f64) {
    let v = |w: Vector3| [w.x.value(), w.y.value(), w.z.value()];
    let (x, z) = (v(frame.x_axis), v(frame.z_axis));
    let d = [
        p.x.value() - frame.origin.x.value(),
        p.y.value() - frame.origin.y.value(),
        p.z.value() - frame.origin.z.value(),
    ];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (along, across_x) = (dot(d, z), dot(d, x));
    let y = [
        z[1] * x[2] - z[2] * x[1],
        z[2] * x[0] - z[0] * x[2],
        z[0] * x[1] - z[1] * x[0],
    ];
    (across_x.hypot(dot(d, y)), along)
}

/// The volume the outward skin encloses (divergence theorem; a quad on its 0-2 diagonal).
fn enclosed(mesh: &VolumeMesh) -> f64 {
    let at = |i: usize| {
        [
            mesh.nodes[i].x.value(),
            mesh.nodes[i].y.value(),
            mesh.nodes[i].z.value(),
        ]
    };
    let tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
        (a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.0
    };
    let t: f64 = mesh
        .boundary
        .values()
        .flatten()
        .map(|f| tri(at(f[0]), at(f[1]), at(f[2])))
        .sum();
    let q: f64 = mesh
        .boundary_quads
        .values()
        .flatten()
        .map(|f| tri(at(f[0]), at(f[1]), at(f[2])) + tri(at(f[0]), at(f[2]), at(f[3])))
        .sum();
    t + q
}

/// A frame turned off the axes and moved off the origin: orthonormal by construction.
fn tilted() -> Frame {
    let (a, b) = (0.4_f64, 1.1_f64);
    let z = [a.sin() * b.cos(), a.sin() * b.sin(), a.cos()];
    let x = [a.cos() * b.cos(), a.cos() * b.sin(), -a.sin()];
    let v = |w: [f64; 3]| Vector3 {
        x: mm(w[0]),
        y: mm(w[1]),
        z: mm(w[2]),
    };
    Frame {
        origin: Point3 {
            x: mm(3.0),
            y: mm(-2.0),
            z: mm(7.5),
        },
        x_axis: v(x),
        z_axis: v(z),
    }
}

/// Given each layout at 1 mm; when meshed; then the cells pass, the tags are the part's (seat tags only where a seat
/// is), every seat node is on its plane and every rim node on the cylinder, in the part's frame.
#[test]
fn every_seat_layout_meshes_on_its_tags() {
    let layouts = [
        (
            "backsmall",
            sphere(60.0, Some(8.0)),
            sphere(-40.0, Some(6.0)),
            &["seat0", "seat1"][..],
        ),
        (
            "bothequal",
            sphere(60.0, Some(7.0)),
            sphere(-40.0, Some(7.0)),
            &["seat0", "seat1"][..],
        ),
        ("backonly", flat(), sphere(-40.0, Some(6.0)), &["seat1"][..]),
        (
            "frontrim",
            sphere(60.0, None),
            sphere(-40.0, Some(6.0)),
            &["seat1"][..],
        ),
        (
            "meniscus",
            sphere(30.0, Some(8.0)),
            sphere(25.0, None),
            &["seat0"][..],
        ),
    ];
    for (name, front, back, seats) in layouts {
        for frame in [axis_frame(), tilted()] {
            let d = disc(name, front, back, frame);
            let mesh = mesh_capped_disc(
                &d,
                &Sizes {
                    max_edge: mm(1.0),
                    sectors: None,
                },
            )
            .unwrap_or_else(|e| panic!("{name}: {e}"));
            let report = validate_cells(&mesh);
            assert!(report.is_pass(), "{name}: {report}");
            let mut want: BTreeSet<String> = ["front", "back", "rim"]
                .iter()
                .map(|t| format!("{name}:{t}"))
                .collect();
            want.extend(seats.iter().map(|t| format!("{name}:{t}")));
            assert_eq!(tags(&mesh), want, "{name}");
            for n in nodes_of(&mesh, &format!("{name}:rim")) {
                let (r, _) = local(&d.frame, mesh.nodes[n]);
                assert!(
                    (r - 10.0).abs() <= ON_SURFACE_MM,
                    "{name}: rim node {n} at r {r}"
                );
            }
            for seat in seats {
                let zs: Vec<f64> = nodes_of(&mesh, &format!("{name}:{seat}"))
                    .iter()
                    .map(|&n| local(&d.frame, mesh.nodes[n]).1)
                    .collect();
                let spread = zs.iter().cloned().fold(f64::MIN, f64::max)
                    - zs.iter().cloned().fold(f64::MAX, f64::min);
                assert!(
                    spread <= ON_SURFACE_MM,
                    "{name}: {seat} spans {spread} mm in z"
                );
            }
        }
    }
}

/// Given a disc in the axis frame and in a tilted, offset one; when each is meshed; then both enclose the same
/// volume to round-off.
#[test]
fn a_tilted_frame_encloses_the_same_volume() {
    let (front, back) = (sphere(60.0, Some(8.0)), sphere(-40.0, Some(6.0)));
    let size = Sizes {
        max_edge: mm(1.0),
        sectors: None,
    };
    let straight =
        enclosed(&mesh_capped_disc(&disc("d", front, back, axis_frame()), &size).expect("axis"));
    let turned =
        enclosed(&mesh_capped_disc(&disc("d", front, back, tilted()), &size).expect("tilted"));
    assert!(
        (straight - turned).abs() <= VOLUME_SUM_REL * straight,
        "{straight} against {turned}"
    );
}

/// Given a sector count of 12; when a disc is meshed; then each ring has 12 cells: 12 wedges on the axis.
#[test]
fn a_given_sector_count_is_kept() {
    let d = disc("s", flat(), flat(), axis_frame());
    let mesh = mesh_capped_disc(
        &d,
        &Sizes {
            max_edge: mm(4.0),
            sectors: Some(12),
        },
    )
    .expect("sectors");
    assert_eq!(mesh.wedges.len() % 12, 0);
    assert_eq!(mesh.hexes.len() % 12, 0);
    assert_eq!(
        mesh.wedges.len(),
        12,
        "one axial layer of wedges at h = 4 mm on a 4 mm disc"
    );
}
