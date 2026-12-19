//! Spec E4-05 step 6, a small input angle (stc_10 e2's round cap, face 139's 14.6 degree corner): two boundary pieces
//! that meet at an angle under the sized floor bound every triangle at that corner to that angle, whatever the split.
//!
//! oracle: closed-form the corner's angle (Ruppert 1995, Shewchuk 2002: a triangle at an input angle `a` has an angle
//! of at most `a` there, so no split of the corner's pieces lifts it to a floor above `a`); property `Check::SURFACE`
//! (debug builds, inside `mesh`)

use rumi_brep::{Brep, BrepBuilder, LoopKind, SolidId, TrimInput, VertexId};
use rumi_core::tolerance::MESH_MIN_PIECE;
use rumi_core::units::{Angle, Length, Param, Point2, Point3, Vector3};
use rumi_mesh_surf::{Params, Sizing, mesh_with_report};
use rumi_nurbs::{Curve2D, Curve3D, Frame, Surface};
use rumi_validate::BrepChecks;
use std::collections::BTreeMap;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = dot(a, a).sqrt();
    [a[0] / n, a[1] / n, a[2] / n]
}

fn pt(a: [f64; 3]) -> Point3 {
    Point3 {
        x: Length::new(a[0]),
        y: Length::new(a[1]),
        z: Length::new(a[2]),
    }
}

fn vec3(a: [f64; 3]) -> Vector3 {
    Vector3 {
        x: Length::new(a[0]),
        y: Length::new(a[1]),
        z: Length::new(a[2]),
    }
}

fn knots() -> Vec<Param> {
    [0.0, 0.0, 1.0, 1.0].map(Param::new).to_vec()
}

/// A closed prism over the triangle (0, 0), (20, 0), (20 cos a, 20 sin a) from z = 0 to z = 5: its two caps each have
/// the angle `a` at the origin. Every face is a plane, every edge a line.
fn wedge(a: f64) -> (Brep, SolidId) {
    let (l, h) = (20.0, 5.0);
    let base = [[0.0, 0.0], [l, 0.0], [l * a.cos(), l * a.sin()]];
    let at = |i: usize, z: f64| [base[i][0], base[i][1], z];
    let mut b = BrepBuilder::new(BrepChecks);
    // Vertices 0..3 at z = 0, 3..6 at z = h.
    let corners: Vec<[f64; 3]> = (0..6)
        .map(|k| at(k % 3, if k < 3 { 0.0 } else { h }))
        .collect();
    let vs: Vec<VertexId> = corners.iter().map(|&c| b.add_vertex(pt(c))).collect();
    // Faces, each loop counter-clockwise seen from outside.
    let loops: [&[usize]; 5] = [
        &[3, 4, 5],
        &[0, 2, 1],
        &[0, 1, 4, 3],
        &[1, 2, 5, 4],
        &[2, 0, 3, 5],
    ];
    let mut edges: BTreeMap<(usize, usize), rumi_brep::EdgeId> = BTreeMap::new();
    let dom = (Param::new(0.0), Param::new(1.0));
    let mut faces = Vec::new();
    for ring in loops {
        let p: Vec<[f64; 3]> = ring.iter().map(|&k| corners[k]).collect();
        let x = unit(sub(p[1], p[0]));
        let n = unit(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        let y = cross(n, x);
        let uv: Vec<[f64; 2]> = p
            .iter()
            .map(|&q| [dot(sub(q, p[0]), x), dot(sub(q, p[0]), y)])
            .collect();
        let lo = |k: usize| uv.iter().map(|c| c[k]).fold(f64::INFINITY, f64::min) - 1.0;
        let hi = |k: usize| uv.iter().map(|c| c[k]).fold(f64::NEG_INFINITY, f64::max) + 1.0;
        let frame = Frame {
            origin: pt(p[0]),
            x_axis: vec3(x),
            z_axis: vec3(n),
        };
        let s = b.add_surface(
            Surface::plane(
                &frame,
                (Length::new(lo(0)), Length::new(hi(0))),
                (Length::new(lo(1)), Length::new(hi(1))),
            )
            .expect("a plane"),
        );
        let mut trims = Vec::new();
        for i in 0..ring.len() {
            let j = (i + 1) % ring.len();
            let (va, vb) = (ring[i], ring[j]);
            let key = (va.min(vb), va.max(vb));
            let e = *edges.entry(key).or_insert_with(|| {
                let c = b.add_curve3d(
                    Curve3D::new(
                        1,
                        knots(),
                        vec![pt(corners[key.0]), pt(corners[key.1])],
                        None,
                    )
                    .expect("a line"),
                );
                b.add_edge(c, dom, [vs[key.0], vs[key.1]])
            });
            let q = |k: usize| Point2 {
                x: Length::new(uv[k][0]),
                y: Length::new(uv[k][1]),
            };
            let c2 =
                b.add_curve2d(Curve2D::new(1, knots(), vec![q(i), q(j)], None).expect("a line"));
            trims.push(b.add_trim(TrimInput {
                edge: Some(e),
                vertices: [vs[va], vs[vb]],
                reversed: va != key.0,
                kind: None,
                curve: c2,
                domain: dom,
            }));
        }
        let lp = b.add_loop(LoopKind::Outer, trims);
        faces.push(b.add_face(s, false, vec![lp], None));
    }
    let sh = b.add_shell(faces, 0);
    let so = b.add_solid(vec![sh]);
    (b.build().expect("the wedge is a valid solid"), so)
}

/// Given a wedge whose caps have a 14 degree corner, under the 20 degree floor; when meshed sized at 2 mm; then no
/// boundary piece is split below 2 mm / 16: the corner's triangle keeps its 14 degrees at any size, so the floor does
/// not ask for its pieces.
#[test]
fn a_corner_under_the_floor_does_not_ask_for_its_pieces() {
    let (brep, solid) = wedge(14f64.to_radians());
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(2.0),
            min_angle: Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    let (m, report) = mesh_with_report(&brep, solid, &params).expect("the wedge meshes");
    let len = |a: usize, b: usize| {
        let (p, q) = (m.nodes[a], m.nodes[b]);
        dot(
            sub(
                [p.x.value(), p.y.value(), p.z.value()],
                [q.x.value(), q.y.value(), q.z.value()],
            ),
            sub(
                [p.x.value(), p.y.value(), p.z.value()],
                [q.x.value(), q.y.value(), q.z.value()],
            ),
        )
        .sqrt()
    };
    let shortest = report
        .pieces
        .iter()
        .flat_map(|s| [len(s.ends[0], s.node), len(s.node, s.ends[1])])
        .fold(f64::INFINITY, f64::min);
    println!(
        "rounds {}, pieces split {}, refused {}, shortest half {shortest} mm (MESH_MIN_PIECE {})",
        report.rounds,
        report.pieces.len(),
        report.refused,
        MESH_MIN_PIECE.length().value()
    );
    assert_eq!(report.refused, 0, "a piece was refused as too short");
    assert!(shortest >= 2.0 / 16.0, "a piece was split to {shortest} mm");
}
