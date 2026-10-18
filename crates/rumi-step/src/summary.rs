//! Summary and the oracle comparison (spec E3-06, "Summary and the oracle comparison").

use std::collections::HashSet;

use rumi_brep::EdgeId;
use rumi_brep::{Brep, Face};
use rumi_core::units::{Length, Param, Point3};
use rumi_predicates::{Orientation, orient3d};

use crate::Error;
use crate::part21::File;
use crate::topology::StepModel;

/// One solid's comparison data.
#[derive(Debug, Clone, PartialEq)]
pub struct SolidSummary {
    /// Distinct faces.
    pub faces: usize,
    /// Distinct edges referenced by non-singular trims.
    pub edges: usize,
    /// Axis-aligned box: (min, max) corners.
    pub bbox: (Point3, Point3),
}

/// The comparison data of a model.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    /// Per solid, in the model's order.
    pub solids: Vec<SolidSummary>,
    /// Free-curve sets.
    pub free_curves: usize,
}

/// Samples per edge for the box (spec E3-06, "Bounding box": 16 per span; a planar edge is one span).
const EDGE_SAMPLES: usize = 16;

/// Surface samples per direction for the box's step (b): 16 per span, over the whole domain. The analytic
/// patches have 1 to 4 equal spans, and 192 = 16 * 12 divides evenly for each, so every knot is a sample.
const SURFACE_DIVISIONS: usize = 192;

/// Samples per trim for the inside test's polylines (spec E3-06: 16 per span; a pcurve here is one span).
const PCURVE_SAMPLES: usize = 16;

/// Summarise a model; `free_curves` is [`free_curve_sets`] of its file.
///
/// The box is the box of two point sets (spec E3-06, "Bounding box"): (a) each edge curve sampled across its
/// domain, and (b) each non-planar face's surface (anything but a non-rational degree-(1,1) patch) on a
/// grid of 192 divisions per direction, a sample kept only when its `(u, v)` lies inside the face's
/// loops: a non-zero winding number over the loops' pcurve polylines, each orientation an exact `orient3d`
/// of lifted points (there is no `orient2d`), a point on a boundary counting inside. A whole sphere's box
/// therefore reaches its equator, which no edge does.
pub fn summarize(model: &StepModel, free_curves: usize) -> Result<Summary, Error> {
    let solids = model
        .solids
        .iter()
        .map(|s| {
            let b = &s.brep;
            let edges: HashSet<EdgeId> = b.trims().iter().filter_map(|t| t.edge).collect();
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for id in &edges {
                let e = b.edge(*id);
                let (a, z) = (e.domain.0.value(), e.domain.1.value());
                for k in 0..=EDGE_SAMPLES {
                    let u = a + (z - a) * k as f64 / EDGE_SAMPLES as f64;
                    let p = b.curve3d(e.curve).evaluate(Param::new(u)).map_err(|err| {
                        Error::BadParameter {
                            id: s.instance,
                            entity: "MANIFOLD_SOLID_BREP",
                            detail: format!("edge curve: {err}"),
                        }
                    })?;
                    let p = [p.x.value(), p.y.value(), p.z.value()];
                    for c in 0..3 {
                        lo[c] = lo[c].min(p[c]);
                        hi[c] = hi[c].max(p[c]);
                    }
                }
            }
            for f in b.faces() {
                surface_samples(b, f, &mut lo, &mut hi).map_err(|detail| Error::BadParameter {
                    id: s.instance,
                    entity: "MANIFOLD_SOLID_BREP",
                    detail,
                })?;
            }
            let pt = |a: [f64; 3]| Point3 {
                x: Length::new(a[0]),
                y: Length::new(a[1]),
                z: Length::new(a[2]),
            };
            Ok(SolidSummary {
                faces: b.faces().len(),
                edges: edges.len(),
                bbox: (pt(lo), pt(hi)),
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok(Summary {
        solids,
        free_curves,
    })
}

/// Grow `lo` and `hi` by the samples of a non-planar face's surface that lie inside its loops (step (b)).
fn surface_samples(b: &Brep, f: &Face, lo: &mut [f64; 3], hi: &mut [f64; 3]) -> Result<(), String> {
    let surface = b.surface(f.surface);
    if surface.degrees() == (1, 1) && !surface.is_rational() {
        return Ok(());
    }
    let mut polygons: Vec<Vec<[f64; 2]>> = Vec::new();
    for l in &f.loops {
        let mut poly = Vec::new();
        for t in &b.loop_(*l).trims {
            let t = b.trim(*t);
            let (a, z) = (t.domain.0.value(), t.domain.1.value());
            let c = b.curve2d(t.curve);
            for k in 0..=PCURVE_SAMPLES {
                let u = a + (z - a) * k as f64 / PCURVE_SAMPLES as f64;
                let q = c
                    .evaluate(Param::new(u))
                    .map_err(|e| format!("pcurve: {e}"))?;
                poly.push([q.x.value(), q.y.value()]);
            }
        }
        polygons.push(poly);
    }
    let ((u0, u1), (v0, v1)) = surface.domains();
    let at = |a: Param, z: Param, i: usize| {
        Param::new(a.value() + (z.value() - a.value()) * i as f64 / SURFACE_DIVISIONS as f64)
    };
    for i in 0..=SURFACE_DIVISIONS {
        for j in 0..=SURFACE_DIVISIONS {
            let (u, v) = (at(u0, u1, i), at(v0, v1, j));
            if winding(&polygons, [u.value(), v.value()]) == 0 {
                continue;
            }
            let p = surface
                .evaluate(u, v)
                .map_err(|e| format!("surface: {e}"))?;
            let p = [p.x.value(), p.y.value(), p.z.value()];
            for c in 0..3 {
                lo[c] = lo[c].min(p[c]);
                hi[c] = hi[c].max(p[c]);
            }
        }
    }
    Ok(())
}

/// The winding number of the closed polygons about `p`; a point on a segment counts as inside (1).
fn winding(polygons: &[Vec<[f64; 2]>], p: [f64; 2]) -> i32 {
    let lift = |q: [f64; 2], z: f64| Point3 {
        x: Length::new(q[0]),
        y: Length::new(q[1]),
        z: Length::new(z),
    };
    // Counter-clockwise a, b, p is positive: p above the plane of a, b, p lifted.
    let side =
        |a: [f64; 2], b: [f64; 2]| orient3d(lift(a, 0.0), lift(b, 0.0), lift(p, 0.0), lift(p, 1.0));
    let mut w = 0;
    for poly in polygons {
        for s in poly.windows(2) {
            let (a, b) = (s[0], s[1]);
            let o = side(a, b);
            if o == Orientation::Zero
                && p[0] >= a[0].min(b[0])
                && p[0] <= a[0].max(b[0])
                && p[1] >= a[1].min(b[1])
                && p[1] <= a[1].max(b[1])
            {
                return 1;
            }
            if a[1] <= p[1] {
                if b[1] > p[1] && o == Orientation::Positive {
                    w += 1;
                }
            } else if b[1] <= p[1] && o == Orientation::Negative {
                w -= 1;
            }
        }
    }
    w
}

/// `GEOMETRIC_CURVE_SET` instances in the file (spec E3-06, "Free curves"): not in any solid.
pub fn free_curve_sets(file: &File) -> usize {
    file.instances
        .iter()
        .filter(|i| i.parts.iter().any(|p| p.name == "GEOMETRIC_CURVE_SET"))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput, TrimKind};
    use rumi_core::tolerance::ORACLE_BBOX;
    use rumi_core::units::{Point2, Vector3};
    use rumi_nurbs::{Curve2D, Frame, circle_arc_3d, sphere_patch};
    use std::f64::consts::{FRAC_PI_2, PI, TAU};

    fn pt3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A one-face whole sphere: seam meridian at +X, two pole `Singular` trims, pcurves exact segments.
    fn whole_sphere(radius: f64) -> StepModel {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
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
        let surf = b.add_surface(
            sphere_patch(
                &frame,
                Length::new(radius),
                (p(0.), p(TAU)),
                (p(-FRAC_PI_2), p(FRAC_PI_2)),
            )
            .unwrap(),
        );
        // The meridian in the xz plane from the north pole through +X to the south pole.
        let meridian = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: Vector3 {
                x: Length::new(0.),
                y: Length::new(0.),
                z: Length::new(1.),
            },
            z_axis: Vector3 {
                x: Length::new(0.),
                y: Length::new(1.),
                z: Length::new(0.),
            },
        };
        let c3 =
            b.add_curve3d(circle_arc_3d(&meridian, Length::new(radius), p(0.), p(PI)).unwrap());
        let north = b.add_vertex(pt3(0., 0., radius));
        let south = b.add_vertex(pt3(0., 0., -radius));
        let seam = b.add_edge(c3, (p(0.), p(PI)), [north, south]);
        let seg = |b: &mut BrepBuilder, a: [f64; 2], z: [f64; 2]| {
            let q = |v: [f64; 2]| Point2 {
                x: Length::new(v[0]),
                y: Length::new(v[1]),
            };
            b.add_curve2d(
                Curve2D::new(1, [0., 0., 1., 1.].map(p).to_vec(), vec![q(a), q(z)], None).unwrap(),
            )
        };
        let trim = |edge, vertices, reversed, kind, curve| TrimInput {
            edge,
            vertices,
            reversed,
            kind,
            curve,
            domain: (p(0.), p(1.)),
        };
        let (h, t) = (FRAC_PI_2, TAU);
        let bottom = seg(&mut b, [0., -h], [t, -h]);
        let right = seg(&mut b, [t, -h], [t, h]);
        let top = seg(&mut b, [t, h], [0., h]);
        let left = seg(&mut b, [0., h], [0., -h]);
        let trims = vec![
            b.add_trim(trim(
                None,
                [south, south],
                false,
                Some(TrimKind::Singular),
                bottom,
            )),
            b.add_trim(trim(Some(seam), [south, north], true, None, right)),
            b.add_trim(trim(
                None,
                [north, north],
                false,
                Some(TrimKind::Singular),
                top,
            )),
            b.add_trim(trim(Some(seam), [north, south], false, None, left)),
        ];
        let l = b.add_loop(LoopKind::Outer, trims);
        let f = b.add_face(surf, false, vec![l], None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        StepModel {
            solids: vec![crate::topology::StepSolid {
                brep: b.build().unwrap(),
                product: "sphere".into(),
                instance: 1,
                occurrence: None,
            }],
        }
    }

    #[test]
    fn whole_sphere_box_reaches_the_equator() {
        // oracle: closed-form a sphere of radius 10 about the origin spans [-10, 10] on every axis
        let s = summarize(&whole_sphere(10.0), 0).unwrap();
        let (lo, hi) = s.solids[0].bbox;
        let tol = ORACLE_BBOX.length().value();
        for (got, want) in [
            (lo.x, -10.),
            (lo.y, -10.),
            (lo.z, -10.),
            (hi.x, 10.),
            (hi.y, 10.),
            (hi.z, 10.),
        ] {
            assert!((got.value() - want).abs() <= tol, "box {:?} {:?}", lo, hi);
        }
    }
}
