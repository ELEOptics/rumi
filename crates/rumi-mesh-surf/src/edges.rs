//! Edge sampling, once per B-rep edge (spec E4-05, algorithm step 2), and the node ids of the samples.

use crate::Params;
use crate::size_field::SizeField;
use rumi_brep::query::{edge_tangent, surface_periods, wrap_period};
use rumi_brep::{Brep, EdgeId, FaceId, VertexId};
use rumi_core::Error;
use rumi_core::tolerance::MESH_ANGLE;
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

/// One end of a face's cut: a mesh node and where it lies in the face's `(u, v)`, unwrapped as the face's ring has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CutEnd {
    pub node: usize,
    pub uv: [f64; 2],
}

/// A face's cut (a line in `(u, v)` between two rim points) and its samples.
#[derive(Debug)]
struct Cut {
    ends: [CutEnd; 2],
    /// Parameter `t` of the line `ends[0].uv + t (ends[1].uv - ends[0].uv)`, `0` to `1`.
    samples: EdgeSamples,
}

/// What [`EdgeCache::split_piece`] split: an edge's piece, or a face's cut's. Ordered edges first, each kind by id, as
/// `split_piece` visits them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Split {
    Edge(EdgeId),
    Cut(FaceId),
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
    pub(crate) brep: &'a Brep,
    /// The chord of an edge or cut not in the maps below: `Params::chord`.
    chord: f64,
    /// The chord of each face given its own (B2 of #3325): its cut's, and its interior's through the face's `Params`.
    face_chords: BTreeMap<FaceId, f64>,
    /// The chord of each edge of such a face: the smallest of its faces' chords, so one sampling serves both sides.
    edge_chords: BTreeMap<EdgeId, f64>,
    angle: f64,
    /// `h` of `Params::sizing`: no piece's chord is longer, and every edge is cut into equal pieces.
    max_edge: Option<f64>,
    /// The most pieces of one edge or cut, and points on one face's boundary: `Params::max_points_per_face`, or
    /// [`crate::DEFAULT_FACE_BUDGET`] where that is larger, since a small number is meant for a face's inside.
    pub(crate) most_pieces: usize,
    vertex_nodes: BTreeMap<VertexId, usize>,
    positions: Vec<Point3>,
    samples: BTreeMap<EdgeId, EdgeSamples>,
    /// The cut of each face that has one, fixed on first use.
    cuts: BTreeMap<FaceId, Cut>,
    /// The boundary pieces (end nodes, smaller first) a face's step 6 asked to have split and nobody has split yet.
    asks: BTreeSet<[usize; 2]>,
    /// The boundary pieces too short to split (`MESH_MIN_PIECE`): never asked for again.
    refused: BTreeSet<[usize; 2]>,
    /// Each piece of every sample list (edges' and cuts'), by key: the lists that hold it and how many times, kept by
    /// the sampling and the splits, so [`Self::split_piece`] reads a piece's lists without scanning all of them (row
    /// uv-step6-speed).
    holders: BTreeMap<[usize; 2], BTreeMap<Split, usize>>,
    /// The surface size field of the thin-wall cap (spec E4-05, row graded-surface), when the surface is meshed under
    /// one: step 2 halves each piece over the field at its midpoint, and step 5's too-big pass reads it.
    pub(crate) field: Option<SizeField>,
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
            face_chords: BTreeMap::new(),
            edge_chords: BTreeMap::new(),
            angle: params.angle.radians(),
            max_edge: params.sizing.map(|s| s.max_edge.value()),
            most_pieces: params.max_points_per_face.max(crate::DEFAULT_FACE_BUDGET),
            vertex_nodes,
            positions,
            samples: BTreeMap::new(),
            cuts: BTreeMap::new(),
            asks: BTreeSet::new(),
            refused: BTreeSet::new(),
            holders: BTreeMap::new(),
            field: None,
        }
    }

    /// Refuses a path cut at `cuts` when it has more than [`Self::most_pieces`]: a tiny angle, chord or size would otherwise fill the
    /// memory before any face is meshed.
    fn within_budget(&self, path: &Path, cuts: &[Param]) -> Result<(), Error> {
        if cuts.len() - 1 > self.most_pieces {
            return Err(Error::Failed {
                what: "mesh-surf edge",
                detail: format!("{}: over {} pieces", path.label, self.most_pieces),
            });
        }
        Ok(())
    }

    /// Appends the ends of `[a, b]`'s pieces, halved until each is at most the field at its midpoint (spec E4-05 step 2
    /// under the thin-wall cap) or under `floor` mm, the smallest piece step 6 splits on this edge
    /// ([`crate::refine::piece_floor`], CR #3377). An error after `MESH_GRADE_HALVINGS` halvings.
    fn graded(
        &self,
        path: &Path,
        a: Param,
        b: Param,
        floor: f64,
        depth: u32,
        out: &mut Vec<Param>,
    ) -> Result<(), Error> {
        let field = self.field.as_ref().expect("a field");
        let (pa, pb) = ((path.eval)(a)?, (path.eval)(b)?);
        let m = Param::new(0.5 * (a.value() + b.value()));
        let pm = (path.eval)(m)?;
        let len =
            ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2) + (pb[2] - pa[2]).powi(2)).sqrt();
        if len <= field.at(pm) || len < floor {
            out.push(b);
            return self.within_budget(path, out);
        }
        if depth >= rumi_core::tolerance::MESH_GRADE_HALVINGS {
            return Err(Error::Failed {
                what: "mesh-surf edge",
                detail: format!(
                    "{}: a piece of {len:.1e} mm is still over the surface size field after {depth} halvings",
                    path.label
                ),
            });
        }
        self.graded(path, a, m, floor, depth + 1, out)?;
        self.graded(path, m, b, floor, depth + 1, out)
    }

    /// Sets the chord of each face in `faces` and of each edge in `edges` (B2 of #3325), before anything is sampled.
    pub(crate) fn set_chords(
        &mut self,
        faces: BTreeMap<FaceId, f64>,
        edges: BTreeMap<EdgeId, f64>,
    ) {
        self.face_chords = faces;
        self.edge_chords = edges;
    }

    /// The chord `edge` is sampled at.
    fn edge_chord(&self, edge: EdgeId) -> f64 {
        self.edge_chords.get(&edge).copied().unwrap_or(self.chord)
    }

    /// The chord `face`'s cut is sampled at.
    fn face_chord(&self, face: FaceId) -> f64 {
        self.face_chords.get(&face).copied().unwrap_or(self.chord)
    }

    /// Counts the pieces of `nodes` as held by `what`.
    fn hold(&mut self, what: Split, nodes: &[usize]) {
        for w in nodes.windows(2) {
            *self
                .holders
                .entry(piece_key(w[0], w[1]))
                .or_default()
                .entry(what)
                .or_default() += 1;
        }
    }

    /// Takes one count of piece `key` off `what`.
    fn release(&mut self, what: Split, key: [usize; 2]) {
        let by = self.holders.get_mut(&key).expect("a held piece");
        let n = by.get_mut(&what).expect("held by this list");
        *n -= 1;
        if *n == 0 {
            by.remove(&what);
            if by.is_empty() {
                self.holders.remove(&key);
            }
        }
    }

    /// The index [`Self::holders`] keeps, rebuilt by scanning every sample list.
    #[cfg(test)]
    fn holders_scanned(&self) -> BTreeMap<[usize; 2], BTreeMap<Split, usize>> {
        let mut out: BTreeMap<[usize; 2], BTreeMap<Split, usize>> = BTreeMap::new();
        let lists = self
            .samples
            .iter()
            .map(|(&e, s)| (Split::Edge(e), s))
            .chain(self.cuts.iter().map(|(&f, c)| (Split::Cut(f), &c.samples)));
        for (what, s) in lists {
            for w in s.nodes.windows(2) {
                *out.entry(piece_key(w[0], w[1]))
                    .or_default()
                    .entry(what)
                    .or_default() += 1;
            }
        }
        out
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

    /// The nodes of `face` at its file gaps (spec E4-05, step 6, "File gap"): those of each edge, and of each vertex, whose
    /// tolerance is over `chord` mm.
    pub(crate) fn gap_nodes(&self, face: FaceId, chord: f64) -> BTreeSet<usize> {
        let mut nodes = BTreeSet::new();
        for (at, _) in crate::gap::of_face(self.brep, face, chord) {
            match at {
                crate::GapAt::Edge(e) => {
                    nodes.extend(self.samples.get(&e).into_iter().flat_map(|s| &s.nodes));
                }
                crate::GapAt::Vertex(v) => nodes.extend(self.vertex_node(v)),
            }
        }
        nodes
    }

    /// The tolerance of the edge that holds `piece`, the largest when several do, in mm; 0 for a piece of a face's cut,
    /// which has no tolerance of its own. Sets the piece floor `tol / tan(MESH_PIECE_TURN)` (spec E4-05, step 6,
    /// "Smallest piece", CR #3377).
    pub(crate) fn piece_tolerance(&self, piece: [usize; 2]) -> f64 {
        self.holders.get(&piece).map_or(0.0, |by| {
            by.keys()
                .map(|w| match w {
                    Split::Edge(e) => self.brep.edge(*e).tolerance.length().value(),
                    Split::Cut(_) => 0.0,
                })
                .fold(0.0, f64::max)
        })
    }

    /// Splits the boundary piece whose end nodes are `piece` at its arc-length midpoint on the edge's curve (read off a
    /// polyline of 200 chords between its two parameters): the new parameter, point and node join the edge's samples,
    /// so every face of the edge sees them. Pieces of other edges (or of one closed edge) with the same two end nodes
    /// are split too, each at its own midpoint; the pair does not say which was meant. The cut of a face is split the same way. Returns each split edge or cut and its
    /// new node.
    ///
    /// # Errors
    /// `Error::Failed` when no piece joins the two nodes or a curve cannot be evaluated.
    pub(crate) fn split_piece(&mut self, piece: [usize; 2]) -> Result<Vec<(Split, usize)>, Error> {
        let mut found: Vec<(Split, usize)> = Vec::new();
        let pieces = |s: &EdgeSamples| -> Vec<usize> {
            (0..s.nodes.len() - 1)
                .filter(|&i| piece_key(s.nodes[i], s.nodes[i + 1]) == piece)
                .collect()
        };
        // The lists that hold the piece, edges first, each kind by id: the order a scan of the edges then the cuts
        // finds them in.
        let holders: Vec<Split> = self
            .holders
            .get(&piece)
            .map(|by| by.keys().copied().collect())
            .unwrap_or_default();
        for what in holders {
            let s = match what {
                Split::Edge(e) => &self.samples[&e],
                Split::Cut(f) => &self.cuts[&f].samples,
            };
            found.extend(pieces(s).into_iter().map(|i| (what, i)));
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
        for &(what, i) in found.iter().rev() {
            let node = match what {
                Split::Edge(e) => self.split_at(e, i)?,
                Split::Cut(f) => self.split_cut_at(f, i)?,
            };
            out.push((what, node));
        }
        Ok(out)
    }

    /// Splits each piece of `edges` whose two ends are those of a piece of `given` (its ends and the node of its split, from
    /// another solid's mesh; row graded-surface), in the order given, so a half follows its whole. A piece no edge here
    /// has is another solid's own, and is left out. Returns each piece split and its new node.
    ///
    /// # Errors
    /// `Error::Failed` when an edge cannot be sampled or split.
    pub(crate) fn split_given(
        &mut self,
        edges: impl IntoIterator<Item = EdgeId>,
        given: &[[[f64; 3]; 3]],
    ) -> Result<Vec<([usize; 2], usize)>, Error> {
        let mut done = Vec::new();
        if given.is_empty() {
            return Ok(done);
        }
        for e in edges {
            self.samples(e)?;
        }
        for [a, b, _] in given {
            let at = |p: &[f64; 3]| -> Vec<usize> {
                (0..self.positions.len())
                    .filter(|&i| crate::coincide(crate::xyz(self.positions[i]), *p))
                    .collect()
            };
            let (from, to) = (at(a), at(b));
            let keys: BTreeSet<[usize; 2]> = from
                .iter()
                .flat_map(|&i| to.iter().map(move |&j| piece_key(i, j)))
                .filter(|key| self.holders.contains_key(key))
                .collect();
            for key in keys {
                done.extend(self.split_piece(key)?.into_iter().map(|(_, n)| (key, n)));
            }
        }
        Ok(done)
    }

    /// Splits piece `i` of `edge` (between samples `i` and `i + 1`) at its arc-length midpoint; returns the new node.
    fn split_at(&mut self, edge: EdgeId, i: usize) -> Result<usize, Error> {
        let path = edge_path(self.brep, edge, self.edge_chord(edge));
        let s = &self.samples[&edge];
        let (t, p) = midpoint(&path, s.params[i].value(), s.params[i + 1].value())?;
        let node = self.add_node(p);
        let s = self.samples.get_mut(&edge).expect("the edge was sampled");
        let [a, b] = [s.nodes[i], s.nodes[i + 1]];
        insert_sample(s, i, t, p, node);
        self.release(Split::Edge(edge), piece_key(a, b));
        self.hold(Split::Edge(edge), &[a, node, b]);
        Ok(node)
    }

    /// Splits piece `i` of the cut of `face` at its arc-length midpoint; returns the new node.
    fn split_cut_at(&mut self, face: FaceId, i: usize) -> Result<usize, Error> {
        let cut = &self.cuts[&face];
        let path = cut_path(self.brep, face, cut.ends, self.face_chord(face))?;
        let s = &cut.samples;
        let (t, p) = midpoint(&path, s.params[i].value(), s.params[i + 1].value())?;
        let node = self.add_node(p);
        let s = &mut self.cuts.get_mut(&face).expect("the cut exists").samples;
        let [a, b] = [s.nodes[i], s.nodes[i + 1]];
        insert_sample(s, i, t, p, node);
        self.release(Split::Cut(face), piece_key(a, b));
        self.hold(Split::Cut(face), &[a, node, b]);
        Ok(node)
    }

    /// The cut of `face`: the line in `(u, v)` between the two `ends`, sampled like an edge on first use (the chord
    /// and angle, or the equal pieces of a sized mesh; the curve is the surface along the line). The ends, and so the
    /// samples, are fixed by the first call; a later call returns them whatever `ends` it passes, so a rim split by a
    /// neighbour does not move the cut. Its end nodes must exist already ([`Self::vertex_node`], [`Self::add_node`]).
    ///
    /// # Errors
    /// `Error::Failed` when the surface cannot be evaluated along the line, or a piece needs more than 24 bisections.
    pub(crate) fn cut(&mut self, face: FaceId, ends: [CutEnd; 2]) -> Result<&EdgeSamples, Error> {
        if !self.cuts.contains_key(&face) {
            let path = cut_path(self.brep, face, ends, self.face_chord(face))?;
            let samples = self.sample_path(&path, ends[0].node, ends[1].node)?;
            self.hold(Split::Cut(face), &samples.nodes);
            self.cuts.insert(face, Cut { ends, samples });
        }
        Ok(&self.cuts[&face].samples)
    }

    /// The samples of `face`'s cut when the cache already holds one, without making it.
    pub(crate) fn held_cut(&self, face: FaceId) -> Option<&EdgeSamples> {
        self.cuts.get(&face).map(|c| &c.samples)
    }

    /// The samples of `edge`, made on first use and cached.
    ///
    /// # Errors
    /// `Error::Failed` when the edge's vertex has no node, the curve cannot be evaluated, or a piece needs
    /// more than 24 bisections (the bisection of a piece a sized edge's equal cut still refuses included).
    pub fn samples(&mut self, edge: EdgeId) -> Result<&EdgeSamples, Error> {
        if !self.samples.contains_key(&edge) {
            let made = self.sample(edge)?;
            self.hold(Split::Edge(edge), &made.nodes);
            self.samples.insert(edge, made);
        }
        Ok(&self.samples[&edge])
    }

    fn sample(&mut self, edge: EdgeId) -> Result<EdgeSamples, Error> {
        let [v0, v1] = self.brep.edge(edge).vertices;
        let (Some(n0), Some(n1)) = (self.vertex_node(v0), self.vertex_node(v1)) else {
            return Err(Error::Failed {
                what: "mesh-surf edge",
                detail: format!("edge {}: an end vertex has no node", edge.index()),
            });
        };
        let path = edge_path(self.brep, edge, self.edge_chord(edge));
        self.sample_path(&path, n0, n1)
    }

    /// The samples of `path` from node `n0` to node `n1`, a fresh node for each interior one.
    fn sample_path(&mut self, path: &Path, n0: usize, n1: usize) -> Result<EdgeSamples, Error> {
        let floor = crate::refine::piece_floor(path.tol);
        let mut params = vec![path.domain.0];
        if let Some(h) = self.max_edge {
            params = self.equal_pieces(path, h)?;
            if self.field.is_some() {
                let mut out = vec![params[0]];
                for w in params.windows(2) {
                    self.graded(path, w[0], w[1], floor, 0, &mut out)?;
                }
                params = out;
            }
        } else {
            let mut cuts = vec![path.domain.0];
            cuts.extend(path.knots.iter().copied());
            cuts.push(path.domain.1);
            for w in cuts.windows(2) {
                self.bisect(path, w[0], w[1], 0, &mut params)?;
            }
        }
        let mut points = Vec::with_capacity(params.len());
        for &t in &params {
            let [x, y, z] = (path.eval)(t)?;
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
                self.add_node(*p)
            });
        }
        Ok(EdgeSamples {
            params,
            points,
            nodes,
        })
    }

    /// The parameters of a sized path's pieces (spec E4-05, step 2, sized): the least `n >= ceil(L / h)` for
    /// which `n` pieces of equal arc length are all accepted (chord, angle, `h`), `L` read off a fixed polyline.
    /// The search stops at `64 ceil(L / h)`; a piece still refused there (a tangent break inside it) is bisected.
    fn equal_pieces(&self, path: &Path, h: f64) -> Result<Vec<Param>, Error> {
        let eval = &path.eval;
        let (t0, t1) = (path.domain.0.value(), path.domain.1.value());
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
                detail: format!("{}: arc length {len} mm", path.label),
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
                if !self.accepts(path, w[0], w[1])? {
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
            self.bisect(path, w[0], w[1], 0, &mut out)?;
        }
        Ok(out)
    }

    /// Appends the end parameter of each accepted piece of `[a, b]`, bisecting until the piece meets the
    /// chord and angle (spec E4-05, step 2).
    fn bisect(
        &self,
        path: &Path,
        a: Param,
        b: Param,
        depth: u32,
        out: &mut Vec<Param>,
    ) -> Result<(), Error> {
        if self.accepts(path, a, b)? {
            out.push(b);
            return self.within_budget(path, out);
        }
        if depth >= MAX_DEPTH {
            return Err(Error::Failed {
                what: "mesh-surf edge",
                detail: format!(
                    "{}: a piece still misses the chord after {MAX_DEPTH} bisections",
                    path.label
                ),
            });
        }
        let m = Param::new(0.5 * (a.value() + b.value()));
        self.bisect(path, a, m, depth + 1, out)?;
        self.bisect(path, m, b, depth + 1, out)
    }

    fn accepts(&self, path: &Path, a: Param, b: Param) -> Result<bool, Error> {
        let eval = &path.eval;
        let (pa, pb) = (eval(a)?, eval(b)?);
        let d = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let len2 = d.iter().map(|x| x * x).sum::<f64>();
        if len2 == 0.0 || self.max_edge.is_some_and(|h| len2 > h * h) {
            return Ok(false);
        }
        let at = |k: i32| Param::new(a.value() + f64::from(k) * (b.value() - a.value()) / 4.0);
        // The last is `b` itself: `at(4)` can round past it, outside the edge's domain.
        let ts = [a, at(1), at(2), at(3), b];
        for &t in &ts[1..4] {
            let p = eval(t)?;
            let w = [p[0] - pa[0], p[1] - pa[1], p[2] - pa[2]];
            let s = ((w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / len2).clamp(0.0, 1.0);
            let r: f64 = (0..3).map(|i| (w[i] - s * d[i]).powi(2)).sum();
            if r.sqrt() > path.chord {
                return Ok(false);
            }
        }
        let mut tangents = Vec::with_capacity(5);
        for &t in &ts {
            tangents.push((path.tangent)(t)?);
        }
        for (i, u) in tangents.iter().enumerate() {
            for w in &tangents[i + 1..] {
                let dot = u[0] * w[0] + u[1] * w[1] + u[2] * w[2];
                if dot.clamp(-1.0, 1.0).acos() > self.angle {
                    return self.turn_is_noise(path, pa, pb);
                }
            }
        }
        Ok(true)
    }

    /// Whether the piece from `pa` to `pb` lies within `tol / tan(angle)` of one end of `path`, `tol` its edge's tolerance
    /// (spec E4-05, step 2, "A turn at the very end"). Over that length the tolerance alone can turn the curve by `angle`, so the file
    /// does not say that it turns. An angle finer than the default doesn't widen it: a real curve turns by such an angle over that
    /// length too, and the face's normal test would then refuse what this accepts.
    fn turn_is_noise(&self, path: &Path, pa: [f64; 3], pb: [f64; 3]) -> Result<bool, Error> {
        let limit = path.tol / self.angle.max(MESH_ANGLE.radians()).tan();
        let off = |p: &[f64; 3], q: &[f64; 3]| {
            let d2: f64 = (0..3).map(|i| (p[i] - q[i]).powi(2)).sum();
            d2.sqrt()
        };
        for t in [path.domain.0, path.domain.1] {
            let end = (path.eval)(t)?;
            if off(&pa, &end).max(off(&pb, &end)) < limit {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// A curve to sample: an edge's, or a cut's (the surface along a line in `(u, v)`), over `domain`.
struct Path<'c> {
    /// What errors name: `edge 3`, `cut of face 4`.
    label: String,
    /// The largest sag of a piece's chord from the path (the edge's or the face's, B2 of #3325).
    chord: f64,
    /// The edge's tolerance in mm, 0 for a cut, which has none of its own.
    tol: f64,
    domain: (Param, Param),
    /// The parameters inside the domain where the curve changes piece, which a default sample cuts at.
    knots: Vec<Param>,
    eval: Box<dyn Fn(Param) -> Result<[f64; 3], Error> + 'c>,
    /// The unit tangent.
    tangent: Box<dyn Fn(Param) -> Result<[f64; 3], Error> + 'c>,
}

fn edge_path(brep: &Brep, edge: EdgeId, chord: f64) -> Path<'_> {
    let e = brep.edge(edge);
    let curve = brep.curve3d(e.curve);
    let label = format!("edge {}", edge.index());
    let l2 = label.clone();
    let knots = curve
        .spans()
        .into_iter()
        .filter(|k| *k > e.domain.0 && *k < e.domain.1)
        .collect();
    Path {
        label,
        chord,
        tol: e.tolerance.length().value(),
        domain: e.domain,
        knots,
        eval: Box::new(move |t| {
            curve
                .evaluate(t)
                .map(|p| [p.x.value(), p.y.value(), p.z.value()])
                .map_err(|err| Error::Failed {
                    what: "mesh-surf edge",
                    detail: format!("{l2}: curve: {err}"),
                })
        }),
        tangent: Box::new(move |t| {
            edge_tangent(brep, edge, t).map(|v| [v.x.value(), v.y.value(), v.z.value()])
        }),
    }
}

/// The cut of `face` between `ends`, as the surface along the `(u, v)` line, over parameter `[0, 1]`.
fn cut_path(brep: &Brep, face: FaceId, ends: [CutEnd; 2], chord: f64) -> Result<Path<'_>, Error> {
    let f = brep.face(face);
    let surface = brep.surface(f.surface);
    let periods = surface_periods(brep, f, "mesh-surf face")?;
    let ((u0, _), (v0, _)) = surface.domains();
    let label = format!("cut of face {}", face.index());
    let [a, b] = [ends[0].uv, ends[1].uv];
    let uv_at = move |t: Param| {
        let s = t.value();
        wrap_period(
            periods,
            [
                Param::new(a[0] + (b[0] - a[0]) * s),
                Param::new(a[1] + (b[1] - a[1]) * s),
            ],
            [u0, v0],
        )
    };
    let (l1, l2) = (label.clone(), label.clone());
    Ok(Path {
        label,
        chord,
        tol: 0.0,
        domain: (Param::new(0.0), Param::new(1.0)),
        knots: Vec::new(),
        eval: Box::new(move |t| {
            let w = uv_at(t);
            surface
                .evaluate(w[0], w[1])
                .map(|p| [p.x.value(), p.y.value(), p.z.value()])
                .map_err(|err| Error::Failed {
                    what: "mesh-surf edge",
                    detail: format!("{l1}: surface: {err}"),
                })
        }),
        tangent: Box::new(move |t| {
            let w = uv_at(t);
            let fail = |detail: String| Error::Failed {
                what: "mesh-surf edge",
                detail: format!("{l2}: {detail}"),
            };
            let d = surface
                .partials(w[0], w[1], 1)
                .map_err(|err| fail(format!("surface: {err}")))?;
            let (du, dv) = (b[0] - a[0], b[1] - a[1]);
            let c = [
                d[1].x.value() * du + d[2].x.value() * dv,
                d[1].y.value() * du + d[2].y.value() * dv,
                d[1].z.value() * du + d[2].z.value() * dv,
            ];
            let l = c.iter().map(|x| x * x).sum::<f64>().sqrt();
            if !(l.is_finite() && l > 0.0) {
                return Err(fail("the tangent is zero".to_string()));
            }
            Ok(c.map(|x| x / l))
        }),
    })
}

/// The parameter and point at the arc-length midpoint of `path` between `ta` and `tb` (read off a polyline of 200 chords).
fn midpoint(path: &Path, ta: f64, tb: f64) -> Result<(f64, Point3), Error> {
    let fail = |detail: String| Error::Failed {
        what: "mesh-surf edge",
        detail: format!("{}: {detail}", path.label),
    };
    let eval = |t: f64| (path.eval)(Param::new(t));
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
    Ok((t, p))
}

/// Puts the sample `(t, p, node)` after sample `i`.
fn insert_sample(s: &mut EdgeSamples, i: usize, t: f64, p: Point3, node: usize) {
    s.params.insert(i + 1, Param::new(t));
    s.points.insert(i + 1, p);
    s.nodes.insert(i + 1, node);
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
        one_edge_tol(curve, a, b, rumi_core::tolerance::BREP_DEFAULT)
    }

    /// [`one_edge`], the edge of tolerance `tol`.
    fn one_edge_tol(
        curve: Curve3D,
        a: Point3,
        b: Point3,
        tol: rumi_core::tolerance::DistTol,
    ) -> (Brep, EdgeId, [VertexId; 2]) {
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
        let e = bld.add_edge_tol(c3, dom, [v0, v1], tol);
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
        arc(r, 0.0, std::f64::consts::TAU)
    }

    /// The arc of radius `r` about the origin from angle `t0` to `t1`, the edge's parameter the angle.
    fn arc(r: f64, t0: f64, t1: f64) -> (Brep, EdgeId, [VertexId; 2]) {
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
        let arc = circle_arc_3d(&frame, Length::new(r), Param::new(t0), Param::new(t1)).unwrap();
        let at = |t: f64| p3(r * t.cos(), r * t.sin(), 0.);
        let end = if t1 - t0 == std::f64::consts::TAU {
            at(t0)
        } else {
            at(t1)
        };
        one_edge(arc, at(t0), end)
    }

    /// Given an arc from -1.5 to 0.1, where `a + 4 (b - a) / 4` rounds past the end, outside the edge's domain; when it is
    /// sampled sized; then the last tangent is read at the end itself.
    /// oracle: closed form. Tangents turn by the arc's angle, so the least count of equal pieces turning at most
    /// 0.3 rad each is `ceil(1.6 / 0.3)` = 6; a radius of 0.03 mm keeps the whole arc's sag, `r (1 - cos 0.8)`, under the
    /// 0.01 mm chord, so the first count tried, 1, reads its tangents.
    #[test]
    fn an_edges_last_tangent_is_read_at_its_end() {
        let (r, t0, t1) = (0.03, -1.5_f64, 0.1_f64);
        assert!(
            t0 + 4.0 * (t1 - t0) / 4.0 > t1,
            "the case: the sum rounds past the end"
        );
        let (brep, e, vs) = arc(r, t0, t1);
        let mut cache = EdgeCache::new(&brep, vs, &sized(1.0));
        let s = cache.samples(e).unwrap().clone();
        assert_eq!(s.points.len(), 6 + 1);
        assert_eq!(s.params.last(), Some(&Param::new(t1)));
        let end = p3(r * t1.cos(), r * t1.sin(), 0.);
        let off = dist(s.points.last().unwrap(), &end);
        assert!(
            off < rumi_core::tolerance::COINCIDENT.length().value(),
            "{off}"
        );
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

    /// A 3 mm line and a leg of `leg` mm square to it, the parameter the arc length, the leg first when `first`: sampled at
    /// `h` = 5 mm on an edge of tolerance `tol` mm.
    fn hooked(leg: f64, first: bool, tol: f64) -> Result<EdgeSamples, Error> {
        let ends = [p3(0., 0., 0.), p3(3., 0., 0.), p3(3., leg, 0.)];
        let ([a, m, b], at) = if first {
            ([ends[2], ends[1], ends[0]], leg)
        } else {
            (ends, 3.0)
        };
        let knots = [0.0, 0.0, at, 3.0 + leg, 3.0 + leg]
            .map(Param::new)
            .to_vec();
        let curve = Curve3D::new(1, knots, vec![a, m, b], None).unwrap();
        let tol = rumi_core::tolerance::DistTol::new(Length::new(tol));
        let (brep, e, vs) = one_edge_tol(curve, a, b, tol);
        let mut cache = EdgeCache::new(&brep, vs, &sized(5.0));
        cache.samples(e).cloned()
    }

    /// Given an edge of tolerance 0.001 mm that turns 90 degrees 0.0005 mm from its end; when it is sampled sized; then
    /// the piece with the corner is whole once it lies within `tol / tan(0.3)` = 0.00323 mm of that end, at either end.
    /// oracle: closed form. The search stops at 64 equal pieces, of 3.0005 / 64 = 0.0469 mm; the one with the corner is
    /// halved until it is under 0.00323 mm: 4 times, to 0.00293 mm. So 64 + 4 pieces.
    #[test]
    fn a_turn_within_the_tolerance_of_an_edges_end_is_not_split() {
        for first in [false, true] {
            let s = hooked(0.0005, first, 0.001).unwrap();
            assert_eq!(s.points.len(), 64 + 4 + 1, "leg first: {first}");
            let least = s.points.windows(2).map(|w| dist(&w[0], &w[1]));
            assert!(least.fold(f64::INFINITY, f64::min) > 0.002);
        }
    }

    /// Given the same corner on an edge of tolerance 1e-6 mm, and one twice the limit from the end of an edge of tolerance
    /// 0.001 mm; when each is sampled sized; then both are refused, for the turn is in the file.
    /// oracle: spec E4-05, step 2: only a piece within `tol / tan(angle)` of the edge's end keeps its turn.
    #[test]
    fn a_turn_past_the_tolerance_of_an_edges_end_is_refused() {
        for (leg, tol) in [(0.0005, 1e-6), (2.0 * 0.001 / 0.3_f64.tan(), 0.001)] {
            for first in [false, true] {
                match hooked(leg, first, tol) {
                    Err(Error::Failed { what, .. }) => assert_eq!(what, "mesh-surf edge"),
                    other => panic!("leg {leg}, tolerance {tol}: {other:?}"),
                }
            }
        }
    }

    /// Given a full circle of radius 0.15 mm on an edge of tolerance 0.001 mm; when it is sampled for 0.05 rad, at which that tolerance
    /// could turn a piece as long as these; then no piece turns by more than 0.05 rad, those at the ends included: the face's normal
    /// test refuses a triangle on one that does, and no point inside the face cures it.
    /// oracle: closed-form a chord of length c turns the circle by 2 asin(c / 2r)
    #[test]
    fn a_finer_angle_holds_at_an_edges_ends() {
        let r = 0.15;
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
        let (from, to) = (Param::new(0.0), Param::new(std::f64::consts::TAU));
        let circle = circle_arc_3d(&frame, Length::new(r), from, to).unwrap();
        let tol = rumi_core::tolerance::DistTol::new(Length::new(0.001));
        let (brep, e, vs) = one_edge_tol(circle, p3(r, 0., 0.), p3(r, 0., 0.), tol);
        let params = Params {
            angle: rumi_core::tolerance::AngTol::new(0.05).unwrap(),
            ..sized(1.0)
        };
        let mut cache = EdgeCache::new(&brep, vs, &params);
        let s = cache.samples(e).unwrap();
        for (i, w) in s.points.windows(2).enumerate() {
            let turn = 2.0 * (dist(&w[0], &w[1]) / (2.0 * r)).asin();
            assert!(
                turn <= 0.05,
                "piece {i} of {}: {turn} rad",
                s.points.len() - 1
            );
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

    /// Given an arc of 1.5 rad and a radius of 9 mm to be cut to a chord of 1e-11 mm, so into over 500,000 pieces; when it is sampled,
    /// sized or not; then it is refused by its name and the limit once it has more pieces than a face may have points.
    /// oracle: closed-form a piece of angle t sags by r (1 - cos(t / 2)), so t is at most 2.98e-6 rad
    #[test]
    fn an_edge_of_too_many_pieces_is_refused() {
        let (brep, e, vs) = arc(9.0, 0.0, 1.5);
        for at in [sized(9.0), Params::default()] {
            let params = Params {
                chord: rumi_core::tolerance::DistTol::new(Length::new(1e-11)),
                ..at
            };
            match EdgeCache::new(&brep, vs, &params).samples(e) {
                Err(Error::Failed { what, detail }) => {
                    assert_eq!(what, "mesh-surf edge");
                    assert!(detail.starts_with("edge 0: over 100000 pieces"), "{detail}");
                }
                other => panic!("expected a refusal, got {:?}", other.map(|s| s.nodes.len())),
            }
        }
    }

    /// Given an arc that its chord cuts into 131,072 pieces; when the caller allows 150,000 points in a face; then it is sampled; and when
    /// the caller allows 5, the limit is the default's, since a small number is meant for a face's inside.
    /// oracle: closed-form a piece of angle t sags by r (1 - cos(t / 2)); 1.5 rad halved 17 times is under the t of this chord, 16 times over
    #[test]
    fn the_most_pieces_of_an_edge_can_be_raised_and_not_lowered() {
        let (brep, e, vs) = arc(9.0, 0.0, 1.5);
        let sampled = |most: usize| {
            let params = Params {
                chord: rumi_core::tolerance::DistTol::new(Length::new(1.76e-10)),
                max_points_per_face: most,
                ..Params::default()
            };
            let mut cache = EdgeCache::new(&brep, vs, &params);
            cache.samples(e).map(|s| s.nodes.len() - 1)
        };
        assert_eq!(sampled(150_000).unwrap(), 131_072);
        for few in [5, crate::DEFAULT_FACE_BUDGET] {
            let error = sampled(few).unwrap_err().to_string();
            assert!(error.contains("over 100000 pieces"), "{few}: {error}");
        }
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

    fn first_face(brep: &Brep) -> FaceId {
        brep.loops()[0].face
    }

    /// The diagonal of the one_edge plane face (x and y from -10 to 10 over u, v in [0, 1]), between two fresh nodes.
    fn diagonal(cache: &mut EdgeCache<'_>) -> [CutEnd; 2] {
        let a = cache.add_node(p3(-10., -10., 0.));
        let b = cache.add_node(p3(10., 10., 0.));
        [
            CutEnd {
                node: a,
                uv: [0.0, 0.0],
            },
            CutEnd {
                node: b,
                uv: [1.0, 1.0],
            },
        ]
    }

    #[test]
    fn a_cut_is_sampled_once_and_shared() {
        // oracle: closed form. The diagonal is 20 sqrt(2) = 28.28 mm: ceil(28.28 / 10) = 3 equal pieces.
        let line =
            Curve3D::new(1, line_knots(), vec![p3(0., 0., 0.), p3(5., 0., 0.)], None).unwrap();
        let (brep, _, vs) = one_edge(line, p3(0., 0., 0.), p3(5., 0., 0.));
        let face = first_face(&brep);
        let mut cache = EdgeCache::new(&brep, vs, &sized(10.0));
        let ends = diagonal(&mut cache);
        let first = cache.cut(face, ends).unwrap().clone();
        assert_eq!(first.nodes.len(), 4);
        assert_eq!(
            (first.nodes[0], first.nodes[3]),
            (ends[0].node, ends[1].node)
        );
        let nodes = cache.positions().len();
        // A second use, with other ends, gets the samples of the first and makes no node.
        let other = [ends[1], ends[0]];
        assert_eq!(cache.cut(face, other).unwrap(), &first);
        assert_eq!(cache.positions().len(), nodes);
        // Default sampling of a straight cut is its two ends.
        let mut cache = EdgeCache::new(&brep, vs, &Params::default());
        let ends = diagonal(&mut cache);
        assert_eq!(cache.cut(face, ends).unwrap().nodes.len(), 2);
    }

    #[test]
    fn a_cut_piece_splits_at_its_midpoint() {
        let line =
            Curve3D::new(1, line_knots(), vec![p3(0., 0., 0.), p3(5., 0., 0.)], None).unwrap();
        let (brep, _, vs) = one_edge(line, p3(0., 0., 0.), p3(5., 0., 0.));
        let face = first_face(&brep);
        let mut cache = EdgeCache::new(&brep, vs, &sized(10.0));
        let ends = diagonal(&mut cache);
        let s = cache.cut(face, ends).unwrap().clone();
        let key = piece_key(s.nodes[1], s.nodes[2]);
        let split = cache.split_piece(key).unwrap();
        assert_eq!(split.len(), 1);
        assert_eq!(split[0].0, Split::Cut(face));
        let t = cache.cut(face, ends).unwrap().clone();
        assert_eq!(t.nodes.len(), 5);
        assert_eq!(t.nodes[2], split[0].1);
        // oracle: closed form. The midpoint of a straight piece is the mean of its ends.
        let m = &t.points[2];
        for c in 0..2 {
            let get = |p: &Point3| [p.x.value(), p.y.value()][c];
            let want = 0.5 * (get(&s.points[1]) + get(&s.points[2]));
            assert!((get(m) - want).abs() < rumi_core::tolerance::COINCIDENT.length().value());
        }
        assert_eq!(&cache.positions()[split[0].1], m);
    }

    #[test]
    fn a_cut_survives_a_rim_split() {
        let line =
            Curve3D::new(1, line_knots(), vec![p3(0., 0., 0.), p3(5., 0., 0.)], None).unwrap();
        let (brep, e, vs) = one_edge(line, p3(0., 0., 0.), p3(5., 0., 0.));
        let face = first_face(&brep);
        let mut cache = EdgeCache::new(&brep, vs, &Params::default());
        let rim = cache.samples(e).unwrap().clone();
        let a = cache.add_node(p3(1., 1., 0.));
        let ends = [
            CutEnd {
                node: rim.nodes[0],
                uv: [0.5, 0.5],
            },
            CutEnd {
                node: a,
                uv: [0.9, 0.9],
            },
        ];
        let before = cache.cut(face, ends).unwrap().clone();
        let split = cache
            .split_piece(piece_key(rim.nodes[0], rim.nodes[1]))
            .unwrap();
        assert_eq!(split.len(), 1);
        assert_eq!(split[0].0, Split::Edge(e));
        // The rim has a node more; the cut is the same samples even when asked for with other ends.
        assert_eq!(cache.samples(e).unwrap().nodes.len(), 3);
        let moved = [
            ends[0],
            CutEnd {
                uv: [0.1, 0.1],
                ..ends[1]
            },
        ];
        assert_eq!(cache.cut(face, moved).unwrap(), &before);
    }

    #[test]
    fn the_piece_index_is_the_samples_scanned_after_every_split() {
        // oracle: property. Row uv-step6-speed: `split_piece` finds a piece's edges and cuts from an index of every
        // sample list's pieces (with counts, an edge may hold one piece twice) instead of scanning every list; the
        // index is kept by the sampling and the splits, so after each of them it is the scan's. A line edge at a 1 mm
        // size (five pieces) and a face's cut at 10 mm, then 12 splits taken in turn from the edge's and the cut's
        // current pieces; the index equals a fresh scan at every step, and each split reports what the scan finds.
        let line =
            Curve3D::new(1, line_knots(), vec![p3(0., 0., 0.), p3(5., 0., 0.)], None).unwrap();
        let (brep, e, vs) = one_edge(line, p3(0., 0., 0.), p3(5., 0., 0.));
        let face = first_face(&brep);
        let mut cache = EdgeCache::new(&brep, vs, &sized(1.0));
        assert_eq!(cache.samples(e).unwrap().nodes.len(), 6);
        assert_eq!(cache.holders, cache.holders_scanned());
        let ends = diagonal(&mut cache);
        cache.cut(face, ends).unwrap();
        assert_eq!(cache.holders, cache.holders_scanned());
        for k in 0..12 {
            let (what, s) = if k % 2 == 0 {
                (Split::Edge(e), cache.samples(e).unwrap().clone())
            } else {
                (Split::Cut(face), cache.held_cut(face).unwrap().clone())
            };
            let i = k % (s.nodes.len() - 1);
            let key = piece_key(s.nodes[i], s.nodes[i + 1]);
            let split = cache.split_piece(key).unwrap();
            assert_eq!(
                split.iter().map(|x| x.0).collect::<Vec<_>>(),
                vec![what],
                "split {k}"
            );
            assert_eq!(cache.holders, cache.holders_scanned(), "after split {k}");
            assert!(
                !cache.holders.contains_key(&key),
                "split {k}: its piece is gone"
            );
        }
    }
}
