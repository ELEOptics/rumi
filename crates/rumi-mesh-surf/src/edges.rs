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

/// The chords of the fixed polyline a sized edge's arc length and cut points are read off (spec E4-05, step 2).
const POLYLINE_CHORDS: usize = 4000;

/// A sized edge's search for the piece count stops at this many times `ceil(L / h)` (spec E4-05, step 2).
const SEARCH_FACTOR: usize = 64;

/// The sample lists of a B-rep's edges and the nodes they stand for. Node ids are allocated here: one per
/// vertex (in vertex-index order, shared by every edge that ends there), then a fresh one per interior
/// sample in the order the edges are first sampled, then one per point a face inserts ([`Self::add_node`]).
#[derive(Debug)]
pub struct EdgeCache<'a> {
    brep: &'a Brep,
    chord: f64,
    angle: f64,
    /// `h` of `Params::sizing`: no piece's chord is longer, and every edge is cut into equal pieces.
    max_edge: Option<f64>,
    vertex_nodes: BTreeMap<VertexId, usize>,
    positions: Vec<Point3>,
    samples: BTreeMap<EdgeId, EdgeSamples>,
    /// The boundary pieces (end nodes, smaller first) a face's step 6 asked to have split and nobody has split yet.
    asks: BTreeSet<[usize; 2]>,
    /// The boundary pieces too short to split (`MESH_MIN_PIECE`): never asked for again.
    refused: BTreeSet<[usize; 2]>,
}

/// The chords of the polyline a piece's arc-length midpoint is read off (spec E4-05, step 6, "Boundary-piece split").
const SPLIT_CHORDS: usize = 200;

/// The key of the boundary piece between nodes `a` and `b`: its end nodes, the smaller first.
pub(crate) fn piece_key(a: usize, b: usize) -> [usize; 2] {
    [a.min(b), a.max(b)]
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
            max_edge: params.sizing.map(|s| s.max_edge.value()),
            vertex_nodes,
            positions,
            samples: BTreeMap::new(),
            asks: BTreeSet::new(),
            refused: BTreeSet::new(),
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

    /// Records that a face's step 6 asks to have the boundary piece `piece` (end nodes, see [`piece_key`]) split.
    pub(crate) fn ask(&mut self, piece: [usize; 2]) {
        self.asks.insert(piece);
    }

    /// True when a piece has been asked for and not yet taken by [`Self::take_asks`].
    pub(crate) fn has_asks(&self) -> bool {
        !self.asks.is_empty()
    }

    /// The pieces asked for since the last call, each once however often it was asked.
    pub(crate) fn take_asks(&mut self) -> BTreeSet<[usize; 2]> {
        std::mem::take(&mut self.asks)
    }

    /// Records that the piece `piece` is too short to split: it is never asked for again.
    pub(crate) fn refuse(&mut self, piece: [usize; 2]) {
        self.refused.insert(piece);
    }

    /// True when `piece` was refused as too short.
    pub(crate) fn is_refused(&self, piece: [usize; 2]) -> bool {
        self.refused.contains(&piece)
    }

    /// The number of distinct pieces refused as too short so far (not an error: spec E4-05, step 6).
    pub fn refused(&self) -> usize {
        self.refused.len()
    }

    /// Splits the boundary piece whose end nodes are `piece` at its arc-length midpoint on the edge's curve (read off a
    /// polyline of 200 chords between its two parameters): the new parameter, point and node join the edge's samples,
    /// so every face of the edge sees them. Pieces of other edges (or of one closed edge) with the same two end nodes
    /// are split too, each at its own midpoint; the pair does not say which was meant. Returns each split edge and its
    /// new node.
    ///
    /// # Errors
    /// `Error::Failed` when no piece joins the two nodes or a curve cannot be evaluated.
    pub(crate) fn split_piece(&mut self, piece: [usize; 2]) -> Result<Vec<(EdgeId, usize)>, Error> {
        let mut found: Vec<(EdgeId, usize)> = Vec::new();
        for (&e, s) in &self.samples {
            for (i, w) in s.nodes.windows(2).enumerate() {
                if piece_key(w[0], w[1]) == piece {
                    found.push((e, i));
                }
            }
        }
        if found.is_empty() {
            return Err(Error::Failed {
                what: "mesh-surf edge",
                detail: format!(
                    "no boundary piece joins nodes {} and {}",
                    piece[0], piece[1]
                ),
            });
        }
        // The later piece of one edge first, so an insertion does not move the index of the next.
        let mut out = Vec::with_capacity(found.len());
        for &(e, i) in found.iter().rev() {
            out.push((e, self.split_at(e, i)?));
        }
        Ok(out)
    }

    /// Splits piece `i` of `edge` (between samples `i` and `i + 1`) at its arc-length midpoint; returns the new node.
    fn split_at(&mut self, edge: EdgeId, i: usize) -> Result<usize, Error> {
        let brep = self.brep;
        let curve = brep.curve3d(brep.edge(edge).curve);
        let fail = |detail: String| Error::Failed {
            what: "mesh-surf edge",
            detail: format!("edge {}: {detail}", edge.index()),
        };
        let eval = |t: f64| {
            curve
                .evaluate(Param::new(t))
                .map(|p| [p.x.value(), p.y.value(), p.z.value()])
                .map_err(|err| fail(format!("curve: {err}")))
        };
        let (ta, tb) = {
            let s = &self.samples[&edge];
            (s.params[i].value(), s.params[i + 1].value())
        };
        let at = |k: usize| ta + (tb - ta) * k as f64 / SPLIT_CHORDS as f64;
        let mut cum = Vec::with_capacity(SPLIT_CHORDS + 1);
        cum.push(0.0_f64);
        let mut prev = eval(at(0))?;
        for k in 1..=SPLIT_CHORDS {
            let q = eval(at(k))?;
            let d: f64 = (0..3).map(|c| (q[c] - prev[c]).powi(2)).sum::<f64>().sqrt();
            cum.push(cum[k - 1] + d);
            prev = q;
        }
        let want = cum[SPLIT_CHORDS] / 2.0;
        let j = cum.partition_point(|&c| c < want).clamp(1, SPLIT_CHORDS);
        let span = cum[j] - cum[j - 1];
        let f = if span > 0.0 {
            (want - cum[j - 1]) / span
        } else {
            0.5
        };
        let t = ta + (tb - ta) * ((j - 1) as f64 + f) / SPLIT_CHORDS as f64;
        if !(t.is_finite() && t > ta.min(tb) && t < ta.max(tb)) {
            return Err(fail(format!(
                "the midpoint parameter {t} of [{ta}, {tb}] is not inside it"
            )));
        }
        let [x, y, z] = eval(t)?;
        let p = Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        self.positions.push(p);
        let node = self.positions.len() - 1;
        let s = self.samples.get_mut(&edge).expect("the edge was sampled");
        s.params.insert(i + 1, Param::new(t));
        s.points.insert(i + 1, p);
        s.nodes.insert(i + 1, node);
        Ok(node)
    }

    /// The samples of `edge`, made on first use and cached.
    ///
    /// # Errors
    /// `Error::Failed` when the edge's vertex has no node, the curve cannot be evaluated, or a piece needs
    /// more than 24 bisections (the bisection of a piece a sized edge's equal cut still refuses included).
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
        let mut params = vec![e.domain.0];
        if let Some(h) = self.max_edge {
            params = self.equal_pieces(edge, h, &eval)?;
        } else {
            // Cut the domain at the curve's knots inside it.
            let mut cuts = vec![e.domain.0];
            cuts.extend(
                curve
                    .spans()
                    .into_iter()
                    .filter(|k| *k > e.domain.0 && *k < e.domain.1),
            );
            cuts.push(e.domain.1);
            for w in cuts.windows(2) {
                self.bisect(edge, w[0], w[1], 0, &mut params, &eval)?;
            }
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

    /// The parameters of a sized edge's pieces (spec E4-05, step 2, sized): the least `n >= ceil(L / h)` for
    /// which `n` pieces of equal arc length are all accepted (chord, angle, `h`), `L` read off a fixed polyline.
    /// The search stops at `64 ceil(L / h)`; a piece still refused there (a tangent break inside it) is bisected.
    fn equal_pieces(
        &self,
        edge: EdgeId,
        h: f64,
        eval: &dyn Fn(Param) -> Result<[f64; 3], Error>,
    ) -> Result<Vec<Param>, Error> {
        let (t0, t1) = {
            let d = self.brep.edge(edge).domain;
            (d.0.value(), d.1.value())
        };
        let at = |i: usize| Param::new(t0 + (t1 - t0) * i as f64 / POLYLINE_CHORDS as f64);
        let mut cum = Vec::with_capacity(POLYLINE_CHORDS + 1);
        cum.push(0.0_f64);
        let mut prev = eval(at(0))?;
        for i in 1..=POLYLINE_CHORDS {
            let p = eval(at(i))?;
            let d: f64 = (0..3).map(|k| (p[k] - prev[k]).powi(2)).sum::<f64>().sqrt();
            cum.push(cum[i - 1] + d);
            prev = p;
        }
        let len = cum[POLYLINE_CHORDS];
        if !(len.is_finite() && len > 0.0) {
            return Err(Error::Failed {
                what: "mesh-surf edge",
                detail: format!("edge {}: arc length {len} mm", edge.index()),
            });
        }
        // The `n + 1` cut parameters: the arc length `k L / n` located on the polyline.
        let cut = |n: usize| -> Vec<Param> {
            let mut out = vec![Param::new(t0)];
            for k in 1..n {
                let target = len * k as f64 / n as f64;
                let i = cum
                    .partition_point(|&c| c < target)
                    .clamp(1, POLYLINE_CHORDS);
                let span = cum[i] - cum[i - 1];
                let f = if span > 0.0 {
                    (target - cum[i - 1]) / span
                } else {
                    0.0
                };
                out.push(Param::new(
                    t0 + (t1 - t0) * ((i - 1) as f64 + f) / POLYLINE_CHORDS as f64,
                ));
            }
            out.push(Param::new(t1));
            out
        };
        let least = ((len / h).ceil() as usize).max(1);
        let cap = least.saturating_mul(SEARCH_FACTOR);
        for n in least..=cap {
            let ps = cut(n);
            let mut all = true;
            for w in ps.windows(2) {
                if !self.accepts(edge, w[0], w[1], eval)? {
                    all = false;
                    break;
                }
            }
            if all {
                return Ok(ps);
            }
        }
        // A piece is refused at every count: bisect the refused pieces of the last cut.
        let ps = cut(cap);
        let mut out = vec![Param::new(t0)];
        for w in ps.windows(2) {
            self.bisect(edge, w[0], w[1], 0, &mut out, eval)?;
        }
        Ok(out)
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
        if len2 == 0.0 || self.max_edge.is_some_and(|h| len2 > h * h) {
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

    fn sized(h: f64) -> Params {
        Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(h),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        }
    }

    fn dist(a: &Point3, b: &Point3) -> f64 {
        ((a.x.value() - b.x.value()).powi(2)
            + (a.y.value() - b.y.value()).powi(2)
            + (a.z.value() - b.z.value()).powi(2))
        .sqrt()
    }

    fn circle(r: f64) -> (Brep, EdgeId, [VertexId; 2]) {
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
        one_edge(arc, p3(r, 0., 0.), p3(r, 0., 0.))
    }

    #[test]
    fn every_piece_is_at_most_h() {
        // oracle: closed form. A straight edge of length L has ceil(L / h) equal pieces.
        for (h, pieces) in [(2.0, 3), (1.7, 3), (1.0, 5), (7.0, 1)] {
            let line =
                Curve3D::new(1, line_knots(), vec![p3(0., 0., 0.), p3(5., 0., 0.)], None).unwrap();
            let (brep, e, vs) = one_edge(line, p3(0., 0., 0.), p3(5., 0., 0.));
            let mut cache = EdgeCache::new(&brep, vs, &sized(h));
            let s = cache.samples(e).unwrap().clone();
            assert_eq!(s.points.len(), pieces + 1, "h {h}");
            for w in s.points.windows(2) {
                let d = dist(&w[0], &w[1]);
                assert!(d <= h, "h {h}: piece {d}");
                assert!(
                    (d - 5.0 / pieces as f64).abs()
                        < rumi_core::tolerance::COINCIDENT.length().value(),
                    "h {h}: piece {d}"
                );
            }
        }
        // oracle: closed form. A circle of r 10 at the default chord (0.01 mm) and angle (0.3 rad): the least
        // equal-arc count with r (1 - cos(pi / n)) <= chord is 71 (2 pi / 0.0894), above the 21 the angle
        // needs and the 7 that h = 10 needs (ceil(62.83 / 10) = 7, so the cap 64 * 7 clears it); at h = 0.5 the length needs ceil(62.83 / 0.5) = 126.
        for (h, pieces) in [(10.0, 71), (0.5, 126)] {
            let (brep, e, vs) = circle(10.0);
            let mut cache = EdgeCache::new(&brep, vs, &sized(h));
            let s = cache.samples(e).unwrap().clone();
            assert_eq!(s.points.len(), pieces + 1, "h {h}");
            let arc = std::f64::consts::TAU * 10.0 / pieces as f64;
            for w in s.points.windows(2) {
                let d = dist(&w[0], &w[1]);
                assert!(d <= h, "h {h}: piece {d}");
                // Equal arcs: each chord is 2 r sin(pi / n), to the polyline's accuracy.
                let chord = 20.0 * (std::f64::consts::PI / pieces as f64).sin();
                assert!(
                    (d - chord).abs() < rumi_core::tolerance::ROUNDED_3DP.ratio().value() * arc,
                    "h {h}: piece {d} vs {chord}"
                );
            }
            assert_eq!(s.nodes.first(), s.nodes.last());
        }
    }

    #[test]
    fn a_count_past_the_search_cap_is_bisected() {
        // oracle: closed form. A circle of r 10 at h = 100 has ceil(L / h) = 1, so the search stops at 64
        // pieces, under the 71 the chord needs; the cap's pieces are then bisected once each: 128.
        let (brep, e, vs) = circle(10.0);
        let mut cache = EdgeCache::new(&brep, vs, &sized(100.0));
        let s = cache.samples(e).unwrap().clone();
        assert_eq!(s.points.len(), 129);
        assert!(s.points.windows(2).all(|w| dist(&w[0], &w[1]) <= 100.0));
    }

    #[test]
    fn a_sized_edge_with_a_tangent_break_is_failed_naming_the_edge() {
        // A polyline with a 90 degree corner at a knot: no equal-piece count meets the angle (the piece with
        // the corner always holds two tangents 90 degrees apart), so the cut falls back to bisection, which
        // reaches its depth limit.
        let knots = [0.0, 0.0, 0.3, 1.0, 1.0].map(Param::new).to_vec();
        let corner = Curve3D::new(
            1,
            knots,
            vec![p3(0., 0., 0.), p3(3., 0., 0.), p3(3., 7., 0.)],
            None,
        )
        .unwrap();
        let (brep, e, vs) = one_edge(corner, p3(0., 0., 0.), p3(3., 7., 0.));
        let mut cache = EdgeCache::new(&brep, vs, &sized(5.0));
        match cache.samples(e) {
            Err(Error::Failed { what, detail }) => {
                assert_eq!(what, "mesh-surf edge");
                assert!(
                    detail.starts_with(&format!("edge {}:", e.index())),
                    "{detail}"
                );
            }
            other => panic!("{other:?}"),
        }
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
