//! Summary and the oracle comparison (spec E3-06, "Summary and the oracle comparison").

use std::collections::HashSet;

use rumi_brep::EdgeId;
use rumi_core::units::Point3;

use crate::Error;
use crate::topology::StepModel;

/// One solid's comparison data.
#[derive(Debug, Clone, PartialEq)]
pub struct SolidSummary {
    /// Distinct faces.
    pub faces: usize,
    /// Distinct edges referenced by non-singular trims.
    pub edges: usize,
    /// Seam pieces of the full-turn faces that read with no seam edge: one per closed direction a face's
    /// loops turn in, or the seam edges the file gave there when more (plan #2664); `edges + turns` is what the oracle counts less its degenerate edges.
    pub turns: usize,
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

impl StepModel {
    /// The comparison data of this model (spec E3-06, "Summary and the oracle comparison");
    /// `free_curves` counts [`StepModel::free_curves`].
    ///
    /// The box is `rumi_brep::query::bbox` ("Bounding box"): a whole sphere's box reaches its
    /// equator, which no edge does, and a frame rotated about its axis changes nothing.
    pub fn summary(&self) -> Result<Summary, Error> {
        let solids = self
            .solids
            .iter()
            .map(|s| {
                let b = &s.brep;
                let edges: HashSet<EdgeId> = b.trims().iter().filter_map(|t| t.edge).collect();
                let solid = b.solid_ids().next().ok_or_else(|| Error::BadParameter {
                    id: s.instance,
                    entity: "MANIFOLD_SOLID_BREP",
                    detail: "no solid".into(),
                })?;
                let bbox = rumi_brep::query::bbox(b, solid).map_err(|err| Error::BadParameter {
                    id: s.instance,
                    entity: "MANIFOLD_SOLID_BREP",
                    detail: err.to_string(),
                })?;
                let mut turns = 0;
                for (i, f) in b.faces().iter().enumerate() {
                    let mut dir = [false; 2];
                    for &l in &f.loops {
                        let t =
                            rumi_brep::query::turns(b, l).map_err(|err| Error::BadParameter {
                                id: s.instance,
                                entity: "MANIFOLD_SOLID_BREP",
                                detail: err.to_string(),
                            })?;
                        dir[0] |= t[0] != 0;
                        dir[1] |= t[1] != 0;
                    }
                    let given = s
                        .seam_pieces
                        .iter()
                        .find(|(g, _)| g.index() == i)
                        .map_or([0; 2], |p| p.1);
                    for k in 0..2 {
                        if dir[k] {
                            turns += given[k].max(1);
                        }
                    }
                }
                Ok(SolidSummary {
                    faces: b.faces().len(),
                    edges: edges.len(),
                    turns,
                    bbox,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Summary {
            solids,
            free_curves: self.free_curves.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput, TrimKind};
    use rumi_core::tolerance::ORACLE_BBOX;
    use rumi_core::units::{Length, Param, Point2, Vector3};
    use rumi_nurbs::{Curve2D, Frame, circle_arc_3d, cylinder_patch, sphere_patch};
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
                reversed_loops: Vec::new(),
                declared: None,
                widened: Vec::new(),
                seam_pieces: Vec::new(),
            }],
            free_curves: Vec::new(),
        }
    }

    #[test]
    fn whole_sphere_box_reaches_the_equator() {
        // oracle: closed-form a sphere of radius 10 about the origin spans [-10, 10] on every axis
        let s = whole_sphere(10.0).summary().unwrap();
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

    /// A cylinder face of radius 10 and height 12 with no seam edge: a rim at each end, one turning +1 and
    /// the other -1.
    fn seam_free_cylinder() -> StepModel {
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
            cylinder_patch(
                &frame,
                Length::new(10.),
                (p(0.), p(TAU)),
                (Length::new(0.), Length::new(12.)),
            )
            .unwrap(),
        );
        let mut loops = Vec::new();
        for (z, kind) in [(0., LoopKind::Outer), (12., LoopKind::Inner)] {
            let down = z > 0.;
            let ring = Frame {
                origin: pt3(0., 0., z),
                ..frame
            };
            let c3 = b.add_curve3d(circle_arc_3d(&ring, Length::new(10.), p(0.), p(TAU)).unwrap());
            let v = b.add_vertex(pt3(10., 0., z));
            let e = b.add_edge(c3, (p(0.), p(TAU)), [v, v]);
            let q = |x: f64| Point2 {
                x: Length::new(x),
                y: Length::new(z),
            };
            let (a, c) = if down { (TAU, 0.) } else { (0., TAU) };
            let c2 = b.add_curve2d(
                Curve2D::new(1, [0., 0., 1., 1.].map(p).to_vec(), vec![q(a), q(c)], None).unwrap(),
            );
            let t = b.add_trim(TrimInput {
                edge: Some(e),
                vertices: [v, v],
                reversed: down,
                kind: None,
                curve: c2,
                domain: (p(0.), p(1.)),
            });
            loops.push(b.add_loop(kind, vec![t]));
        }
        let f = b.add_face(surf, false, loops, None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        StepModel {
            solids: vec![crate::topology::StepSolid {
                brep: b.build().unwrap(),
                product: "cylinder".into(),
                instance: 1,
                occurrence: None,
                reversed_loops: Vec::new(),
                declared: None,
                widened: Vec::new(),
                seam_pieces: Vec::new(),
            }],
            free_curves: Vec::new(),
        }
    }

    #[test]
    fn turns_counts_a_seam_free_face() {
        // oracle: closed-form a cylinder with no seam edge has two rim edges and one seam piece where OCCT
        // has three edges; the sphere, whose loops do not turn, has none
        let s = &seam_free_cylinder().summary().unwrap().solids[0];
        assert_eq!((s.faces, s.edges, s.turns), (1, 2, 1));
        assert_eq!(whole_sphere(10.0).summary().unwrap().solids[0].turns, 0);
    }

    #[test]
    fn turns_counts_each_seam_piece() {
        // oracle: spec E3-06 "turns": a face whose file seam came in two pieces (cut_hole.step) counts both
        let mut m = seam_free_cylinder();
        let b = &m.solids[0].brep;
        let sh = b.solid(b.solid_ids().next().unwrap()).shells[0];
        let face = b.shell(sh).faces[0];
        m.solids[0].seam_pieces = vec![(face, [2, 0])];
        assert_eq!(m.summary().unwrap().solids[0].turns, 2);
    }
}
