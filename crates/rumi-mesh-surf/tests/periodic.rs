//! Plan #1077 M3: a loop that crosses a periodic surface's domain end meshes (spec E4-05 step 3, Closed
//! surfaces). The solid is M1's O1 pie-slice prism (r 5 mm, h 10 mm, 1 rad), its cylindrical face the `[0, 2 pi]`
//! patch with pcurves at u in `[-u0, u0]` and no seam; `prism()` is copied from
//! `crates/rumi-validate/tests/mass_periodic.rs`.
//!
//! oracle: closed-form volume = r^2 theta h / 2 = 125 mm^3 and area = r theta h + 2 r h + r^2 theta = 175 mm^2
//! for r = 5, theta = 1, h = 10; the mesh is inscribed, so it is within `MESH_OCCT_REL` of them

use rumi_brep::{Brep, BrepBuilder, EdgeId, LoopKind, SolidId, TrimInput, VertexId};
use rumi_core::tolerance::MESH_OCCT_REL;
use rumi_core::units::{Length, Param, Point2, Point3, Ratio, Vector3};
use rumi_mesh_surf::{Params, mesh};
use rumi_nurbs::{Curve2D, Curve3D, Frame, Surface, cylinder_patch};
use rumi_validate::{Check, Validate};
use std::f64::consts::FRAC_PI_2;

const R: f64 = 5.0;
const H: f64 = 10.0;
/// The half-angle of the slice, radians.
const HALF: f64 = 0.5;
/// The caps' planar patch spans `[-CAP, CAP]` in x and y.
const CAP: f64 = 6.0;

fn pt3(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}
fn pt2(x: f64, y: f64) -> Point2 {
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
const DOM: (Param, Param) = (Param::new(0.0), Param::new(1.0));

/// The cylinder patch's parameter `u0` (on its first quarter arc, whose parameter runs over `[0, pi/2]`
/// and is not proportional to the angle) at which the surface point has the angle `HALF`, and the
/// homogeneous control points `(x w, y w, w)` of the unit arc's piece over `[0, u0]`.
fn first_piece() -> (f64, [[f64; 3]; 3]) {
    // The quarter arc's control points (1, 0), (1, 1) with weight w, (0, 1): X(s) and Y(s) are its
    // homogeneous numerators; tan(HALF) = Y/X is a quadratic in s.
    let w = std::f64::consts::FRAC_1_SQRT_2;
    let (a, t) = (2.0 * w, HALF.tan());
    let (c2, c1, c0) = ((1.0 - t) * (1.0 - a), a * (1.0 - t) + 2.0 * t, -t);
    let s0 = (-c1 + (c1 * c1 - 4.0 * c2 * c0).sqrt()) / (2.0 * c2);
    assert!((0.0..1.0).contains(&s0));
    let h = [[1.0, 0.0, 1.0], [w, w, w], [0.0, 1.0, 1.0]];
    // De Casteljau: the piece of the Bezier over [0, s0].
    let mix = |p: [f64; 3], q: [f64; 3], s: f64| [0, 1, 2].map(|k| (1.0 - s) * p[k] + s * q[k]);
    let (b0, b1) = (mix(h[0], h[1], s0), mix(h[1], h[2], s0));
    (s0 * FRAC_PI_2, [h[0], b0, mix(b0, b1, s0)])
}

/// The 2D shape of the arc edge: the iso-curve of the cylinder patch at v = 0 over `[-u0, u0]` through the
/// domain end, as two Bezier pieces (the patch's last and first quarter arcs), parameter-exact. Returns the
/// knots and the homogeneous points `(x w, y w, w)` of the unit circle.
fn arc_data(u0: f64, q: [[f64; 3]; 3]) -> (Vec<f64>, Vec<[f64; 3]>) {
    let mirror = |p: [f64; 3]| [p[0], -p[1], p[2]];
    let h = vec![mirror(q[2]), mirror(q[1]), q[0], q[1], q[2]];
    (vec![-u0, -u0, -u0, 0.0, 0.0, u0, u0, u0], h)
}

struct Prism {
    brep: Brep,
    solid: SolidId,
}

/// The slice built through `b`'s checker: vertices at O, A (angle -HALF) and B (+HALF) at z 0 and `H`.
fn prism(b: BrepBuilder) -> Result<Prism, rumi_brep::BrepError> {
    let mut b = b;
    let (u0, q) = first_piece();
    let (knots, hom) = arc_data(u0, q);
    let w: Vec<f64> = hom.iter().map(|p| p[2]).collect();
    let xy = |p: &[f64; 3]| (p[0] / p[2], p[1] / p[2]);

    let at = |angle: f64, z: f64| pt3(R * angle.cos(), R * angle.sin(), z);
    let o = [pt3(0., 0., 0.), pt3(0., 0., H)];
    let va = [at(-HALF, 0.), at(-HALF, H)];
    let vb = [at(HALF, 0.), at(HALF, H)];
    let vo: Vec<VertexId> = o.iter().map(|&p| b.add_vertex(p)).collect();
    let vva: Vec<VertexId> = va.iter().map(|&p| b.add_vertex(p)).collect();
    let vvb: Vec<VertexId> = vb.iter().map(|&p| b.add_vertex(p)).collect();

    let line3 = |b: &mut BrepBuilder, p: Point3, q: Point3| {
        b.add_curve3d(Curve3D::new(1, params(&[0., 0., 1., 1.]), vec![p, q], None).unwrap())
    };
    // Edges: arcs A -> B, radials O -> A and O -> B, verticals bottom -> top; index 0 bottom, 1 top.
    let mut arc = Vec::new();
    for (i, z) in [0.0, H].into_iter().enumerate() {
        let net = hom
            .iter()
            .map(|p| pt3(R * xy(p).0, R * xy(p).1, z))
            .collect();
        let c = b.add_curve3d(Curve3D::new(2, params(&knots), net, Some(ratios(&w))).unwrap());
        arc.push(b.add_edge(c, (Param::new(-u0), Param::new(u0)), [vva[i], vvb[i]]));
    }
    let mut rad_a = Vec::new();
    let mut rad_b = Vec::new();
    for i in 0..2 {
        let c = line3(&mut b, o[i], va[i]);
        rad_a.push(b.add_edge(c, DOM, [vo[i], vva[i]]));
        let c = line3(&mut b, o[i], vb[i]);
        rad_b.push(b.add_edge(c, DOM, [vo[i], vvb[i]]));
    }
    let vert = |b: &mut BrepBuilder, p: [Point3; 2], v: [VertexId; 2]| -> EdgeId {
        let c = line3(b, p[0], p[1]);
        b.add_edge(c, DOM, v)
    };
    let ver_o = vert(&mut b, o, [vo[0], vo[1]]);
    let ver_a = vert(&mut b, va, [vva[0], vva[1]]);
    let ver_b = vert(&mut b, vb, [vvb[0], vvb[1]]);

    let trim = |b: &mut BrepBuilder, edge: EdgeId, v: [VertexId; 2], reversed: bool, c| {
        let curve = b.add_curve2d(c);
        b.add_trim(TrimInput {
            edge: Some(edge),
            vertices: v,
            reversed,
            kind: None,
            curve,
            domain: DOM,
        })
    };
    let line2 = |p: (f64, f64), q: (f64, f64)| {
        Curve2D::new(
            1,
            params(&[0., 0., 1., 1.]),
            vec![pt2(p.0, p.1), pt2(q.0, q.1)],
            None,
        )
        .unwrap()
    };

    // The cylinder: u around the axis over [0, 2 pi], v = z, outward normal, no seam.
    let frame = Frame {
        origin: pt3(0., 0., 0.),
        x_axis: Vector3 {
            x: Length::new(1.),
            y: Length::new(0.),
            z: Length::new(0.),
        },
        z_axis: Vector3 {
            x: Length::new(0.),
            y: Length::new(0.),
            z: Length::new(1.),
        },
    };
    let side = cylinder_patch(
        &frame,
        Length::new(R),
        (Param::new(0.0), Param::new(std::f64::consts::TAU)),
        (Length::new(0.0), Length::new(H)),
    )
    .unwrap();
    let s = b.add_surface(side);
    let t = vec![
        trim(
            &mut b,
            arc[0],
            [vva[0], vvb[0]],
            false,
            line2((-u0, 0.), (u0, 0.)),
        ),
        trim(
            &mut b,
            ver_b,
            [vvb[0], vvb[1]],
            false,
            line2((u0, 0.), (u0, H)),
        ),
        trim(
            &mut b,
            arc[1],
            [vvb[1], vva[1]],
            true,
            line2((u0, H), (-u0, H)),
        ),
        trim(
            &mut b,
            ver_a,
            [vva[1], vva[0]],
            true,
            line2((-u0, H), (-u0, 0.)),
        ),
    ];
    let l = b.add_loop(LoopKind::Outer, t);
    let f_side = b.add_face(s, false, vec![l], None);

    // A wall: the bilinear patch o + u a + v b over the unit square.
    let wall = |b: &mut BrepBuilder, a: [f64; 3], bb: [f64; 3]| {
        let c = |s: f64, t: f64| {
            pt3(
                s * a[0] + t * bb[0],
                s * a[1] + t * bb[1],
                s * a[2] + t * bb[2],
            )
        };
        let net = vec![vec![c(0., 0.), c(0., 1.)], vec![c(1., 0.), c(1., 1.)]];
        let k = params(&[0., 0., 1., 1.]);
        b.add_surface(Surface::new(1, 1, k.clone(), k, net, None::<Vec<Vec<Ratio>>>).unwrap())
    };
    // Wall A (u radial towards A, v = z), outward normal -e_theta; loop O -> A -> A' -> O' -> O.
    let da = [R * HALF.cos(), -R * HALF.sin(), 0.];
    let s = wall(&mut b, da, [0., 0., H]);
    let t = vec![
        trim(
            &mut b,
            rad_a[0],
            [vo[0], vva[0]],
            false,
            line2((0., 0.), (1., 0.)),
        ),
        trim(
            &mut b,
            ver_a,
            [vva[0], vva[1]],
            false,
            line2((1., 0.), (1., 1.)),
        ),
        trim(
            &mut b,
            rad_a[1],
            [vva[1], vo[1]],
            true,
            line2((1., 1.), (0., 1.)),
        ),
        trim(
            &mut b,
            ver_o,
            [vo[1], vo[0]],
            true,
            line2((0., 1.), (0., 0.)),
        ),
    ];
    let l = b.add_loop(LoopKind::Outer, t);
    let f_a = b.add_face(s, false, vec![l], None);
    // Wall B (u = z, v radial towards B), outward normal +e_theta; loop O -> O' -> B' -> B -> O.
    let db = [R * HALF.cos(), R * HALF.sin(), 0.];
    let s = wall(&mut b, [0., 0., H], db);
    let t = vec![
        trim(
            &mut b,
            ver_o,
            [vo[0], vo[1]],
            false,
            line2((0., 0.), (1., 0.)),
        ),
        trim(
            &mut b,
            rad_b[1],
            [vo[1], vvb[1]],
            false,
            line2((1., 0.), (1., 1.)),
        ),
        trim(
            &mut b,
            ver_b,
            [vvb[1], vvb[0]],
            true,
            line2((1., 1.), (0., 1.)),
        ),
        trim(
            &mut b,
            rad_b[0],
            [vvb[0], vo[0]],
            true,
            line2((0., 1.), (0., 0.)),
        ),
    ];
    let l = b.add_loop(LoopKind::Outer, t);
    let f_b = b.add_face(s, false, vec![l], None);

    // Caps: the patch (x, y) = (-CAP + 2 CAP u, -CAP + 2 CAP v) at z, normal +z. The pcurves are the
    // unit-square images of the 3D edges' (x, y), the arc with the edge's own parameter.
    let to_uv = |p: (f64, f64)| ((p.0 + CAP) / (2. * CAP), (p.1 + CAP) / (2. * CAP));
    let arc2 = |reverse: bool| {
        let mut net: Vec<Point2> = hom
            .iter()
            .map(|p| {
                let (u, v) = to_uv((R * xy(p).0, R * xy(p).1));
                pt2(u, v)
            })
            .collect();
        let mut wt = w.clone();
        // The knots rescaled to [0, 1], the trim's domain; the same fractions of the edge's parameter.
        let mut kn: Vec<f64> = knots.iter().map(|k| (k + u0) / (2. * u0)).collect();
        if reverse {
            net.reverse();
            wt.reverse();
            kn = kn.iter().rev().map(|k| 1. - k).collect();
        }
        Curve2D::new(2, params(&kn), net, Some(ratios(&wt))).unwrap()
    };
    let cap_line = |p: Point3, q: Point3| {
        line2(
            to_uv((p.x.value(), p.y.value())),
            to_uv((q.x.value(), q.y.value())),
        )
    };
    let cap = |b: &mut BrepBuilder, i: usize, z: f64, reversed: bool| {
        let s = {
            let k = params(&[0., 0., 1., 1.]);
            let c = |s: f64, t: f64| pt3(-CAP + 2. * CAP * s, -CAP + 2. * CAP * t, z);
            let net = vec![vec![c(0., 0.), c(0., 1.)], vec![c(1., 0.), c(1., 1.)]];
            b.add_surface(Surface::new(1, 1, k.clone(), k, net, None::<Vec<Vec<Ratio>>>).unwrap())
        };
        let t = if !reversed {
            // Counter-clockwise from +z: O -> A, the arc A -> B, B -> O.
            vec![
                trim(b, rad_a[i], [vo[i], vva[i]], false, cap_line(o[i], va[i])),
                trim(b, arc[i], [vva[i], vvb[i]], false, arc2(false)),
                trim(b, rad_b[i], [vvb[i], vo[i]], true, cap_line(vb[i], o[i])),
            ]
        } else {
            // Clockwise from +z (the face is reversed): O -> B, the arc B -> A, A -> O.
            vec![
                trim(b, rad_b[i], [vo[i], vvb[i]], false, cap_line(o[i], vb[i])),
                trim(b, arc[i], [vvb[i], vva[i]], true, arc2(true)),
                trim(b, rad_a[i], [vva[i], vo[i]], true, cap_line(va[i], o[i])),
            ]
        };
        let l = b.add_loop(LoopKind::Outer, t);
        b.add_face(s, reversed, vec![l], None)
    };
    let f_bottom = cap(&mut b, 0, 0., true);
    let f_top = cap(&mut b, 1, H, false);

    let shell = b.add_shell(vec![f_side, f_a, f_b, f_bottom, f_top], 0);
    let solid = b.add_solid(vec![shell]);
    Ok(Prism {
        brep: b.build()?,
        solid,
    })
}

#[test]
fn sector_across_the_domain_end_meshes() {
    let p = prism(BrepBuilder::new(rumi_validate::BrepChecks)).expect("the checked build passes");
    let m = mesh(&p.brep, p.solid, &Params::default()).expect("the sector meshes");
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    assert_eq!(report.ran(), Check::SURFACE);
    let (mut area, mut volume) = (0.0, 0.0);
    for tri in m.boundary.values().flatten() {
        let [a, b, c] = tri.map(|i| {
            let p = m.nodes[i];
            [p.x.value(), p.y.value(), p.z.value()]
        });
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        area += 0.5 * n.iter().map(|x| x * x).sum::<f64>().sqrt();
        volume += (a[0] * n[0] + a[1] * n[1] + a[2] * n[2]) / 6.0;
    }
    let rel = MESH_OCCT_REL.ratio().value();
    assert!((area - 175.0).abs() <= rel * 175.0, "area {area}");
    assert!((volume - 125.0).abs() <= rel * 125.0, "volume {volume}");
}

/// A rational quadratic arc of the cylinder `R` at height `z` over the angles `[-a, a]`, a < pi/2.
fn arc_at(a: f64, z: f64) -> Curve3D {
    let (c, s) = (a.cos(), a.sin());
    Curve3D::new(
        2,
        params(&[0., 0., 0., 1., 1., 1.]),
        vec![
            pt3(R * c, -R * s, z),
            pt3(R / c, 0., z),
            pt3(R * c, R * s, z),
        ],
        Some(ratios(&[1., c, 1.])),
    )
    .unwrap()
}

/// The cylinder face of `prism()` alone (no solid, so no checker), its outer loop the rectangle of angles
/// `[-0.5, 0.5]` by heights `[0, H]` with pcurves at u in `[-0.5, 0.5]` across the domain end, and one hole
/// loop of angles `[-0.1, 0.1]` by heights `[3, 7]` whose pcurves sit at u near 2 pi, one period away.
/// Returns the mesh nodes and the face's triangles.
fn holed_side() -> (Vec<Point3>, Vec<[usize; 3]>) {
    let mut b = BrepBuilder::new(rumi_brep::NoChecker);
    let line3 = |b: &mut BrepBuilder, p: Point3, q: Point3| {
        b.add_curve3d(Curve3D::new(1, params(&[0., 0., 1., 1.]), vec![p, q], None).unwrap())
    };
    let line2 = |p: (f64, f64), q: (f64, f64)| {
        Curve2D::new(
            1,
            params(&[0., 0., 1., 1.]),
            vec![pt2(p.0, p.1), pt2(q.0, q.1)],
            None,
        )
        .unwrap()
    };
    let frame = Frame {
        origin: pt3(0., 0., 0.),
        x_axis: Vector3 {
            x: Length::new(1.),
            y: Length::new(0.),
            z: Length::new(0.),
        },
        z_axis: Vector3 {
            x: Length::new(0.),
            y: Length::new(0.),
            z: Length::new(1.),
        },
    };
    let side = cylinder_patch(
        &frame,
        Length::new(R),
        (Param::new(0.0), Param::new(std::f64::consts::TAU)),
        (Length::new(0.0), Length::new(H)),
    )
    .unwrap();
    let s = b.add_surface(side);
    let mut loops = Vec::new();
    let mut vertices = Vec::new();
    // (half angle, bottom z, top z, u offset, kind): the outer ring counter-clockwise in uv, the hole clockwise.
    for (a, z0, z1, off, kind) in [
        (HALF, 0., H, 0., LoopKind::Outer),
        (0.1, 3., 7., std::f64::consts::TAU, LoopKind::Inner),
    ] {
        let at = |angle: f64, z: f64| pt3(R * angle.cos(), R * angle.sin(), z);
        let v: Vec<VertexId> = [(-a, z0), (a, z0), (a, z1), (-a, z1)]
            .iter()
            .map(|&(t, z)| b.add_vertex(at(t, z)))
            .collect();
        vertices.extend(v.iter().copied());
        let (c0, c1) = (b.add_curve3d(arc_at(a, z0)), b.add_curve3d(arc_at(a, z1)));
        let bot = b.add_edge(c0, (Param::new(0.), Param::new(1.)), [v[0], v[1]]);
        let top = b.add_edge(c1, (Param::new(0.), Param::new(1.)), [v[3], v[2]]);
        let (cl, cr) = (
            line3(&mut b, at(-a, z0), at(-a, z1)),
            line3(&mut b, at(a, z0), at(a, z1)),
        );
        let left = b.add_edge(cl, DOM, [v[0], v[3]]);
        let right = b.add_edge(cr, DOM, [v[1], v[2]]);
        let mut trim = |edge: EdgeId, vs: [VertexId; 2], reversed: bool, c: Curve2D| {
            let curve = b.add_curve2d(c);
            b.add_trim(TrimInput {
                edge: Some(edge),
                vertices: vs,
                reversed,
                kind: None,
                curve,
                domain: DOM,
            })
        };
        let (l, r) = (off - a, off + a);
        let t = if kind == LoopKind::Outer {
            vec![
                trim(bot, [v[0], v[1]], false, line2((l, z0), (r, z0))),
                trim(right, [v[1], v[2]], false, line2((r, z0), (r, z1))),
                trim(top, [v[2], v[3]], true, line2((r, z1), (l, z1))),
                trim(left, [v[3], v[0]], true, line2((l, z1), (l, z0))),
            ]
        } else {
            vec![
                trim(left, [v[0], v[3]], false, line2((l, z0), (l, z1))),
                trim(top, [v[3], v[2]], false, line2((l, z1), (r, z1))),
                trim(right, [v[2], v[1]], true, line2((r, z1), (r, z0))),
                trim(bot, [v[1], v[0]], true, line2((r, z0), (l, z0))),
            ]
        };
        loops.push(b.add_loop(kind, t));
    }
    let f = b.add_face(s, false, loops, None);
    let brep = b.build().expect("an unchecked build");
    let mut cache = rumi_mesh_surf::edges::EdgeCache::new(&brep, vertices, &Params::default());
    let tris = rumi_mesh_surf::face::triangulate(&brep, f, &mut cache, &Params::default())
        .expect("the face meshes");
    (cache.positions().to_vec(), tris)
}

#[test]
fn a_hole_one_period_away_from_the_outer_loop_is_cut_out() {
    // oracle: closed form, the face is r * 1 rad * h = 50 mm^2 and the hole r * 0.2 rad * 4 mm = 4 mm^2, so 46 mm^2
    let (nodes, tris) = holed_side();
    let mut area = 0.0;
    for tri in &tris {
        let [a, b, c] = tri.map(|i| {
            let p = nodes[i];
            [p.x.value(), p.y.value(), p.z.value()]
        });
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        area += 0.5 * n.iter().map(|x| x * x).sum::<f64>().sqrt();
        // No triangle centre lies in the hole.
        let m = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
        let inside = m[1].atan2(m[0]).abs() < 0.09 && (3.1..6.9).contains(&m[2]);
        assert!(!inside, "a triangle centre {m:?} lies in the hole");
    }
    let rel = MESH_OCCT_REL.ratio().value();
    assert!((area - 46.0).abs() <= rel * 46.0, "area {area}");
}
