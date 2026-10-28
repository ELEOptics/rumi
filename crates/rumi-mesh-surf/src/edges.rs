//! Edge sampling, once per B-rep edge (spec E4-05, algorithm step 2), and the node ids of the samples.

use crate::Params;
use rumi_brep::query::edge_tangent;
use rumi_brep::{Brep, EdgeId, VertexId};
use rumi_core::Error;
use rumi_core::units::{Length, Param, Point3};
use std::collections::{BTreeMap, BTreeSet};

/// The samples of one edge, in the edge's own direction (parameter increasing).
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeSamples {
    /// Curve parameters, first the edge's domain start, last its end.
    pub params: Vec<Param>,
    /// The curve point at each parameter, in mm.
    pub points: Vec<Point3>,
    /// The mesh node id of each sample: the vertex nodes at the two ends.
    pub nodes: Vec<usize>,
}

/// The deepest bisection of one piece of an edge; past it the edge is `Failed` (spec E4-05, step 2).
const MAX_DEPTH: u32 = 24;

/// The sample lists of a B-rep's edges and the nodes they stand for. Node ids are allocated here: one per
/// vertex (in vertex-index order, shared by every edge that ends there), then a fresh one per interior
/// sample in the order the edges are first sampled, then one per point a face inserts ([`Self::add_node`]).
#[derive(Debug)]
pub struct EdgeCache<'a> {
    brep: &'a Brep,
    chord: f64,
    angle: f64,
    vertex_nodes: BTreeMap<VertexId, usize>,
    positions: Vec<Point3>,
    samples: BTreeMap<EdgeId, EdgeSamples>,
}

impl<'a> EdgeCache<'a> {
    /// A cache with one node per vertex of `vertices` (duplicates ignored), at `Vertex::point`, numbered in
    /// vertex-index order from 0.
    pub fn new(
        brep: &'a Brep,
        vertices: impl IntoIterator<Item = VertexId>,
        params: &Params,
    ) -> Self {
        let ids: BTreeSet<VertexId> = vertices.into_iter().collect();
        let mut vertex_nodes = BTreeMap::new();
        let mut positions = Vec::new();
        for v in ids {
            vertex_nodes.insert(v, positions.len());
            positions.push(brep.vertex(v).point);
        }
        Self {
            brep,
            chord: params.chord.length().value(),
            angle: params.angle.radians(),
            vertex_nodes,
            positions,
            samples: BTreeMap::new(),
        }
    }

    /// The node of `vertex`, if the cache was given it.
    pub fn vertex_node(&self, vertex: VertexId) -> Option<usize> {
        self.vertex_nodes.get(&vertex).copied()
    }

    /// The position of every node allocated so far, indexed by node id.
    pub fn positions(&self) -> &[Point3] {
        &self.positions
    }

    /// A new node at `p`, numbered after every node so far: the id equals the previous `positions().len()`.
    /// Face interiors add nodes (spec E4-05, step 6), so the node count is not fixed by the vertices and
    /// edge samples.
    pub fn add_node(&mut self, p: Point3) -> usize {
        self.positions.push(p);
        self.positions.len() - 1
    }

    /// The samples of `edge`, made on first use and cached.
    ///
    /// # Errors
    /// `Error::Failed` when the edge's vertex has no node, the curve cannot be evaluated, or a piece needs
    /// more than 24 bisections.
    pub fn samples(&mut self, edge: EdgeId) -> Result<&EdgeSamples, Error> {
        if !self.samples.contains_key(&edge) {
            let made = self.sample(edge)?;
            self.samples.insert(edge, made);
        }
        Ok(&self.samples[&edge])
    }

    fn sample(&mut self, edge: EdgeId) -> Result<EdgeSamples, Error> {
        let brep = self.brep;
        let e = brep.edge(edge);
        let fail = |detail: String| Error::Failed {
            what: "mesh-surf edge",
            detail: format!("edge {}: {detail}", edge.index()),
        };
        let [v0, v1] = e.vertices;
        let (Some(n0), Some(n1)) = (self.vertex_node(v0), self.vertex_node(v1)) else {
            return Err(fail("an end vertex has no node".to_string()));
        };
        let curve = brep.curve3d(e.curve);
        let eval = |t: Param| {
            curve
                .evaluate(t)
                .map(|p| [p.x.value(), p.y.value(), p.z.value()])
                .map_err(|err| fail(format!("curve: {err}")))
        };
        // Cut the domain at the curve's knots inside it.
        let mut cuts = vec![e.domain.0];
        cuts.extend(
            curve
                .spans()
                .into_iter()
                .filter(|k| *k > e.domain.0 && *k < e.domain.1),
        );
        cuts.push(e.domain.1);
        let mut params = vec![e.domain.0];
        for w in cuts.windows(2) {
            self.bisect(edge, w[0], w[1], 0, &mut params, &eval)?;
        }
        let mut points = Vec::with_capacity(params.len());
        for &t in &params {
            let [x, y, z] = eval(t)?;
            points.push(Point3 {
                x: Length::new(x),
                y: Length::new(y),
                z: Length::new(z),
            });
        }
        let last = params.len() - 1;
        let mut nodes = Vec::with_capacity(params.len());
        for (i, p) in points.iter().enumerate() {
            nodes.push(if i == 0 {
                n0
            } else if i == last {
                n1
            } else {
                self.positions.push(*p);
                self.positions.len() - 1
            });
        }
        Ok(EdgeSamples {
            params,
            points,
            nodes,
        })
    }

    /// Appends the end parameter of each accepted piece of `[a, b]`, bisecting until the piece meets the
    /// chord and angle (spec E4-05, step 2).
    fn bisect(
        &self,
        edge: EdgeId,
        a: Param,
        b: Param,
        depth: u32,
        out: &mut Vec<Param>,
        eval: &dyn Fn(Param) -> Result<[f64; 3], Error>,
    ) -> Result<(), Error> {
        if self.accepts(edge, a, b, eval)? {
            out.push(b);
            return Ok(());
        }
        if depth >= MAX_DEPTH {
            return Err(Error::Failed {
                what: "mesh-surf edge",
                detail: format!(
                    "edge {}: a piece still misses the chord after {MAX_DEPTH} bisections",
                    edge.index()
                ),
            });
        }
        let m = Param::new(0.5 * (a.value() + b.value()));
        self.bisect(edge, a, m, depth + 1, out, eval)?;
        self.bisect(edge, m, b, depth + 1, out, eval)
    }

    fn accepts(
        &self,
        edge: EdgeId,
        a: Param,
        b: Param,
        eval: &dyn Fn(Param) -> Result<[f64; 3], Error>,
    ) -> Result<bool, Error> {
        let (pa, pb) = (eval(a)?, eval(b)?);
        let d = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let len2 = d.iter().map(|x| x * x).sum::<f64>();
        if len2 == 0.0 {
            return Ok(false);
        }
        let ts: Vec<Param> = (0..=4)
            .map(|k| Param::new(a.value() + f64::from(k) * (b.value() - a.value()) / 4.0))
            .collect();
        for &t in &ts[1..4] {
            let p = eval(t)?;
            let w = [p[0] - pa[0], p[1] - pa[1], p[2] - pa[2]];
            let s = ((w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / len2).clamp(0.0, 1.0);
            let r: f64 = (0..3).map(|i| (w[i] - s * d[i]).powi(2)).sum();
            if r.sqrt() > self.chord {
                return Ok(false);
            }
        }
        let mut tangents = Vec::with_capacity(5);
        for &t in &ts {
            let v = edge_tangent(self.brep, edge, t)?;
            tangents.push([v.x.value(), v.y.value(), v.z.value()]);
        }
        for (i, u) in tangents.iter().enumerate() {
            for w in &tangents[i + 1..] {
                let dot = u[0] * w[0] + u[1] * w[1] + u[2] * w[2];
                if dot.clamp(-1.0, 1.0).acos() > self.angle {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput};
    use rumi_core::tolerance::MESH_CHORD;
    use rumi_core::units::{Length, Ratio};
    use rumi_nurbs::{Curve2D, Curve3D, Surface};
    use rumi_nurbs::{Frame, circle_arc_3d};

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    fn line_knots() -> Vec<Param> {
        vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ]
    }

    /// A one-face brep (a dummy plane, a dummy pcurve) whose single edge runs on `curve` over its whole
    /// domain between `a` and `b`; returns the brep and the edge.
    fn one_edge(curve: Curve3D, a: Point3, b: Point3) -> (Brep, EdgeId, [VertexId; 2]) {
        let dom = curve.domain();
        let mut bld = BrepBuilder::new(NoChecker);
        let c3 = bld.add_curve3d(curve);
        let c2 = bld.add_curve2d(
            Curve2D::new(
                1,
                line_knots(),
                vec![
                    rumi_core::units::Point2 {
                        x: Length::new(0.0),
                        y: Length::new(0.0),
                    },
                    rumi_core::units::Point2 {
                        x: Length::new(1.0),
                        y: Length::new(0.0),
                    },
                ],
                None,
            )
            .unwrap(),
        );
        let net = vec![
            vec![p3(-10., -10., 0.), p3(-10., 10., 0.)],
            vec![p3(10., -10., 0.), p3(10., 10., 0.)],
        ];
        let s = bld.add_surface(
            Surface::new(
                1,
                1,
                line_knots(),
                line_knots(),
                net,
                None::<Vec<Vec<Ratio>>>,
            )
            .unwrap(),
        );
        let v0 = bld.add_vertex(a);
        let v1 = if a == b { v0 } else { bld.add_vertex(b) };
        let e = bld.add_edge(c3, dom, [v0, v1]);
        let t = bld.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: (Param::new(0.0), Param::new(1.0)),
        });
        let l = bld.add_loop(LoopKind::Outer, vec![t]);
        bld.add_face(s, false, vec![l], None);
        (bld.build().unwrap(), e, [v0, v1])
    }

    #[test]
    fn an_added_node_is_numbered_after_the_existing_ones_and_keeps_its_position() {
        let line =
            Curve3D::new(1, line_knots(), vec![p3(0., 0., 0.), p3(5., 0., 0.)], None).unwrap();
        let (brep, _, vs) = one_edge(line, p3(0., 0., 0.), p3(5., 0., 0.));
        let mut cache = EdgeCache::new(&brep, vs, &Params::default());
        let before = cache.positions().len();
        let p = p3(1., 2., 3.);
        assert_eq!(cache.add_node(p), before);
        assert_eq!(cache.positions().len(), before + 1);
        assert_eq!(cache.positions()[before], p);
    }

    #[test]
    fn a_straight_edge_is_two_nodes() {
        let line =
            Curve3D::new(1, line_knots(), vec![p3(0., 0., 0.), p3(5., 0., 0.)], None).unwrap();
        let (brep, e, vs) = one_edge(line, p3(0., 0., 0.), p3(5., 0., 0.));
        let mut cache = EdgeCache::new(&brep, vs, &Params::default());
        let s = cache.samples(e).unwrap();
        assert_eq!(s.nodes.len(), 2);
        assert_eq!(s.params.len(), 2);
        assert_ne!(s.nodes[0], s.nodes[1]);
    }

    #[test]
    fn a_circle_of_r10_has_every_chord_within_the_sag() {
        let r = 10.0_f64;
        let frame = Frame {
            origin: p3(0., 0., 0.),
            x_axis: rumi_core::units::Vector3 {
                x: Length::new(1.0),
                y: Length::new(0.0),
                z: Length::new(0.0),
            },
            z_axis: rumi_core::units::Vector3 {
                x: Length::new(0.0),
                y: Length::new(0.0),
                z: Length::new(1.0),
            },
        };
        let arc = circle_arc_3d(
            &frame,
            Length::new(r),
            Param::new(0.0),
            Param::new(std::f64::consts::TAU),
        )
        .unwrap();
        let (brep, e, vs) = one_edge(arc, p3(r, 0., 0.), p3(r, 0., 0.));
        let params = Params::default();
        assert_eq!(params.chord, MESH_CHORD);
        let mut cache = EdgeCache::new(&brep, vs, &params);
        let s = cache.samples(e).unwrap().clone();
        let chord = params.chord.length().value();
        let xy = |p: &Point3| [p.x.value(), p.y.value()];
        for w in s.points.windows(2) {
            let (a, b) = (xy(&w[0]), xy(&w[1]));
            // The angle at the centre of this chord, and the closed-form sag r (1 - cos(theta / 2)).
            let cos = (a[0] * b[0] + a[1] * b[1]) / (r * r);
            let theta = cos.clamp(-1.0, 1.0).acos();
            assert!(r * (1.0 - (theta / 2.0).cos()) <= chord, "theta {theta}");
        }
        // The loop is closed on its vertex node, and every other node is fresh.
        assert_eq!(s.nodes.first(), s.nodes.last());
        let mut inner = s.nodes[1..s.nodes.len() - 1].to_vec();
        inner.sort_unstable();
        inner.dedup();
        assert_eq!(inner.len(), s.nodes.len() - 2);
        assert!(!inner.contains(&s.nodes[0]));
        // Not oversampled: the fewest equal arcs is 2 pi / 0.0894 = 71; bisecting each quarter arc gives 128.
        assert!(s.nodes.len() <= 2 * 71 + 1, "{} nodes", s.nodes.len());
    }
}
