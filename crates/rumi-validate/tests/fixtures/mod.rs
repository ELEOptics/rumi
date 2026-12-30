//! B-rep fixtures through `rumi-brep`'s public builder (spec E1-06, Test plan). Test code: no production
//! caller needs a box.
//! oracle: spec E1-06 Test plan (the box and seamed cylinder fixtures, their counts and defects)
#![allow(dead_code)]

use std::collections::HashMap;

use rumi_brep::{Brep, BrepBuilder, BrepChecker, LoopKind, NoChecker, TrimInput, VertexId};
use rumi_core::tolerance::BREP_DEFAULT;
use rumi_core::units::{Length, Param, Point2, Point3, Ratio};
use rumi_nurbs::{Curve2D, Curve3D, Surface};

/// A deliberate defect in the unit box.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Defect {
    /// The well-formed box.
    None,
    /// The top face, its loop and its trims are left out.
    MissingFace,
    /// The pcurve of one trim ends 0.1 away from where the next trim starts.
    OpenLoop,
    /// The first trim's `reversed` is flipped, so its edge has two trims of one sense.
    FlippedTrim,
    /// The last vertex sits 10 x the edges' tolerance (`BREP_DEFAULT`) from where its edges end.
    VertexMoved,
}

const DOM: (Param, Param) = (Param::new(0.0), Param::new(1.0));

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

fn p2(x: f64, y: f64) -> Point2 {
    Point2 {
        x: Length::new(x),
        y: Length::new(y),
    }
}

fn params(k: &[f64]) -> Vec<Param> {
    k.iter().map(|&v| Param::new(v)).collect()
}

fn ratios(w: &[f64]) -> Vec<Ratio> {
    w.iter().map(|&v| Ratio::new(v)).collect()
}

/// Straight degree-1 curve over [0, 1].
fn line3(a: Point3, b: Point3) -> Curve3D {
    Curve3D::new(1, params(&[0., 0., 1., 1.]), vec![a, b], None).unwrap()
}

fn line2(a: Point2, b: Point2) -> Curve2D {
    Curve2D::new(1, params(&[0., 0., 1., 1.]), vec![a, b], None).unwrap()
}

/// Bilinear patch `o + u a + v b` over the unit square.
fn patch(o: [f64; 3], a: [f64; 3], b: [f64; 3]) -> Surface {
    let at = |s: f64, t: f64| {
        p3(
            o[0] + s * a[0] + t * b[0],
            o[1] + s * a[1] + t * b[1],
            o[2] + s * a[2] + t * b[2],
        )
    };
    let k = params(&[0., 0., 1., 1.]);
    let net = vec![vec![at(0., 0.), at(0., 1.)], vec![at(1., 0.), at(1., 1.)]];
    Surface::new(1, 1, k.clone(), k, net, None::<Vec<Vec<Ratio>>>).unwrap()
}

/// The quarter-turn rational quadratic unit circle from (1, 0), counter-clockwise, over [0, 1]:
/// knots, control points (x, y) and weights, as `rumi-nurbs`'s `cylinder_is_exact` builds it.
fn circle_data() -> (Vec<Param>, Vec<(f64, f64)>, Vec<f64>) {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    (
        params(&[0., 0., 0., 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1., 1., 1.]),
        vec![
            (1., 0.),
            (1., 1.),
            (0., 1.),
            (-1., 1.),
            (-1., 0.),
            (-1., -1.),
            (0., -1.),
            (1., -1.),
            (1., 0.),
        ],
        vec![1., s, 1., s, 1., s, 1., s, 1.],
    )
}

/// The unit box `[0, 1]^3`: 8 vertices, 12 edges, 6 faces of one outer loop each (24 trims), one shell,
/// one solid. Each face is a bilinear patch `o + u a + v b` with `a x b` outward, so no face is reversed and
/// each loop runs counter-clockwise in (u, v).
pub fn unit_box(defect: Defect) -> Brep {
    unit_box_with(defect, NoChecker)
}

/// [`unit_box`] built with `checker`, which the `Brep` keeps (ADR-0026).
pub fn unit_box_with(defect: Defect, checker: impl BrepChecker + 'static) -> Brep {
    let mut b = BrepBuilder::new(checker);
    let corner = |x: usize, y: usize, z: usize| x | (y << 1) | (z << 2);
    let verts: Vec<VertexId> = (0..8)
        .map(|i| {
            b.add_vertex(p3(
                (i & 1) as f64,
                ((i >> 1) & 1) as f64,
                ((i >> 2) & 1) as f64,
            ))
        })
        .collect();
    let pos = |i: usize| p3((i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64);
    // (origin, a, b) per face, `a x b` outward: bottom, top, front (y 0), back (y 1), left (x 0), right (x 1).
    let faces: [([usize; 3], [usize; 3], [usize; 3]); 6] = [
        ([0, 0, 0], [0, 1, 0], [1, 0, 0]),
        ([0, 0, 1], [1, 0, 0], [0, 1, 0]),
        ([0, 0, 0], [1, 0, 0], [0, 0, 1]),
        ([0, 1, 0], [0, 0, 1], [1, 0, 0]),
        ([0, 0, 0], [0, 0, 1], [0, 1, 0]),
        ([1, 0, 0], [0, 1, 0], [0, 0, 1]),
    ];
    let mut edges = HashMap::new();
    let mut face_ids = Vec::new();
    let mut open_done = false;
    let mut flip_done = false;
    for (fi, (o, a, bb)) in faces.iter().enumerate() {
        if defect == Defect::MissingFace && fi == 1 {
            continue;
        }
        let f = |v: [usize; 3]| v.map(|c| c as f64);
        let s = b.add_surface(patch(f(*o), f(*a), f(*bb)));
        let add = |u: usize, v: usize| {
            corner(
                o[0] + u * a[0] + v * bb[0],
                o[1] + u * a[1] + v * bb[1],
                o[2] + u * a[2] + v * bb[2],
            )
        };
        // The loop: (0,0) -> (1,0) -> (1,1) -> (0,1) -> (0,0) in (u, v).
        let uv = [(0, 0), (1, 0), (1, 1), (0, 1)];
        let mut trims = Vec::new();
        for k in 0..4 {
            let (u0, v0) = uv[k];
            let (u1, v1) = uv[(k + 1) % 4];
            let (i0, i1) = (add(u0, v0), add(u1, v1));
            let key = (i0.min(i1), i0.max(i1));
            let (edge, first) = *edges.entry(key).or_insert_with(|| {
                let c = b.add_curve3d(line3(pos(i0), pos(i1)));
                (b.add_edge(c, DOM, [verts[i0], verts[i1]]), i0)
            });
            let end = if defect == Defect::OpenLoop && !open_done {
                open_done = true;
                p2(u1 as f64 + 0.1, v1 as f64)
            } else {
                p2(u1 as f64, v1 as f64)
            };
            let pc = b.add_curve2d(line2(p2(u0 as f64, v0 as f64), end));
            let flip = defect == Defect::FlippedTrim && !std::mem::replace(&mut flip_done, true);
            trims.push(b.add_trim(TrimInput {
                edge: Some(edge),
                vertices: [verts[i0], verts[i1]],
                reversed: (first != i0) != flip,
                kind: None,
                curve: pc,
                domain: DOM,
            }));
        }
        let l = b.add_loop(LoopKind::Outer, trims);
        face_ids.push(b.add_face(s, false, vec![l], None));
    }
    let shell = b.add_shell(face_ids, 0);
    b.add_solid(vec![shell]);
    let mut brep = b.build().expect("the box builds");
    if defect == Defect::VertexMoved {
        // After build(), which would widen a gap made before it (E1-06, Operations that mutate).
        let v = verts[7];
        let mut p = brep.vertex(v).point;
        p.x = Length::new(p.x.value() + 10.0 * BREP_DEFAULT.length().value());
        brep.move_vertex(v, p);
    }
    brep
}

/// The seamed cylinder of radius 1 and height 1 on +Z: V 2, E 3, F 3. The side is one rational surface (u
/// around the circle over [0, 1], v along Z) with one outer loop of bottom circle, seam (u = 1), top circle
/// reversed and seam (u = 0) reversed; the caps are planar, one trim each, the bottom cap reversed.
pub fn unit_cylinder() -> Brep {
    let mut b = BrepBuilder::new(NoChecker);
    let (knots, pts, ws) = circle_data();
    let vb = b.add_vertex(p3(1., 0., 0.));
    let vt = b.add_vertex(p3(1., 0., 1.));

    let circle3 = |z: f64| {
        let net = pts.iter().map(|&(x, y)| p3(x, y, z)).collect();
        Curve3D::new(2, knots.clone(), net, Some(ratios(&ws))).unwrap()
    };
    let circle2 = |reverse: bool| {
        let mut net: Vec<Point2> = pts
            .iter()
            .map(|&(x, y)| p2(0.5 + 0.5 * x, 0.5 + 0.5 * y))
            .collect();
        if reverse {
            net.reverse();
        }
        Curve2D::new(2, knots.clone(), net, Some(ratios(&ws))).unwrap()
    };
    let c_bottom = b.add_curve3d(circle3(0.));
    let c_top = b.add_curve3d(circle3(1.));
    let c_seam = b.add_curve3d(line3(p3(1., 0., 0.), p3(1., 0., 1.)));
    let e_bottom = b.add_edge(c_bottom, DOM, [vb, vb]);
    let e_top = b.add_edge(c_top, DOM, [vt, vt]);
    let e_seam = b.add_edge(c_seam, DOM, [vb, vt]);

    let side = {
        let net = pts
            .iter()
            .map(|&(x, y)| vec![p3(x, y, 0.), p3(x, y, 1.)])
            .collect();
        let w = ws.iter().map(|&w| ratios(&[w, w])).collect();
        Surface::new(2, 1, knots.clone(), params(&[0., 0., 1., 1.]), net, Some(w)).unwrap()
    };
    let s_side = b.add_surface(side);
    // Side pcurves in (u, v): v = 0 rightwards, u = 1 up, v = 1 leftwards, u = 0 down.
    let mut side_trim = |edge, vs: [VertexId; 2], reversed, from: (f64, f64), to: (f64, f64)| {
        let pc = b.add_curve2d(line2(p2(from.0, from.1), p2(to.0, to.1)));
        b.add_trim(TrimInput {
            edge: Some(edge),
            vertices: vs,
            reversed,
            kind: None,
            curve: pc,
            domain: DOM,
        })
    };
    let trims = vec![
        side_trim(e_bottom, [vb, vb], false, (0., 0.), (1., 0.)),
        side_trim(e_seam, [vb, vt], false, (1., 0.), (1., 1.)),
        side_trim(e_top, [vt, vt], true, (1., 1.), (0., 1.)),
        side_trim(e_seam, [vt, vb], true, (0., 1.), (0., 0.)),
    ];
    let l_side = b.add_loop(LoopKind::Outer, trims);
    let f_side = b.add_face(s_side, false, vec![l_side], None);

    // Caps: the square [-1, 1]^2 at z, normal +Z. The bottom cap is reversed, so its pcurve runs clockwise.
    let cap = |b: &mut BrepBuilder, z: f64, edge, v, reversed: bool| {
        let s = b.add_surface(patch([-1., -1., z], [2., 0., 0.], [0., 2., 0.]));
        let pc = b.add_curve2d(circle2(reversed));
        let t = b.add_trim(TrimInput {
            edge: Some(edge),
            vertices: [v, v],
            reversed,
            kind: None,
            curve: pc,
            domain: DOM,
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        b.add_face(s, reversed, vec![l], None)
    };
    let f_bottom = cap(&mut b, 0., e_bottom, vb, true);
    let f_top = cap(&mut b, 1., e_top, vt, false);
    let shell = b.add_shell(vec![f_side, f_bottom, f_top], 0);
    b.add_solid(vec![shell]);
    b.build().expect("the cylinder builds")
}
