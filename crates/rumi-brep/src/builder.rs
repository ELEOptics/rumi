//! `BrepBuilder`: collects entities, then `build()` resolves every id and derives the back-references.

use crate::*;
use rumi_core::tolerance::{BREP_DEFAULT, BREP_FLOOR, IMPORT_BOOLEAN, KNOT_ROUND_OFF};
use rumi_core::units::{Length, Vector3};
use std::sync::Arc;

/// Why `build()` refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum BrepError {
    /// An id names no entity in its arena.
    #[error("{entity} {id} is referenced but was never added")]
    DanglingReference {
        /// Arena the id points into, e.g. `"edge"`.
        entity: &'static str,
        /// The index.
        id: u32,
    },
    /// A domain with `start >= end`, or outside its curve's domain.
    #[error("{entity} {id} has an empty or out-of-range domain")]
    DomainEmpty {
        /// Entity kind.
        entity: &'static str,
        /// Its index.
        id: u32,
    },
    /// A vertex or edge tolerance is below `BREP_FLOOR` (ADR-0027).
    #[error("{entity} {id} has tolerance {} mm, below the floor", .value.length().value())]
    ToleranceBelowFloor {
        /// Entity kind, `"vertex"` or `"edge"`.
        entity: &'static str,
        /// Its index.
        id: u32,
        /// The tolerance given.
        value: DistTol,
    },
    /// A gap `build()` would widen to (vertex-to-edge-end or edge-to-face) exceeds the ceiling: the model needs healing, not a wider tolerance.
    #[error(
        "{entity} {id} needs tolerance {} mm, above the ceiling {} mm",
        .needed.length().value(), .ceiling.length().value()
    )]
    ToleranceAboveCeiling {
        /// Entity kind, `"vertex"` or `"edge"`.
        entity: &'static str,
        /// Its index.
        id: u32,
        /// The tolerance it has.
        value: DistTol,
        /// The tolerance the gap needs.
        needed: DistTol,
        /// The ceiling in force.
        ceiling: DistTol,
    },
    /// An entity is not in exactly one owner, or an input disagrees with itself.
    #[error("mismatch: {0}")]
    Mismatch(String),
}

impl From<BrepError> for rumi_core::Error {
    fn from(e: BrepError) -> Self {
        rumi_core::Error::Failed {
            what: "brep",
            detail: e.to_string(),
        }
    }
}

/// A trim as the caller states it; `loop_` and, with `kind: None`, the kind are derived.
#[derive(Debug, Clone, PartialEq)]
pub struct TrimInput {
    /// The edge; `None` for a singular trim.
    pub edge: Option<EdgeId>,
    /// Start and end vertex in loop travel direction.
    pub vertices: [VertexId; 2],
    /// The 3D edge runs opposite to the trim.
    pub reversed: bool,
    /// `None` derives `Boundary`, `Mated`, `Seam` or `Singular` at `build()`.
    pub kind: Option<TrimKind>,
    /// The pcurve.
    pub curve: Curve2DId,
    /// Sub-interval of the pcurve's domain.
    pub domain: (Param, Param),
}

/// A tolerance `build()` raised to cover a vertex-to-edge-end or an edge-to-face gap (ADR-0027 propagation).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Widened {
    /// Entity kind, `"vertex"` or `"edge"`.
    pub entity: &'static str,
    /// Its index.
    pub id: u32,
    /// The tolerance it was given.
    pub from: DistTol,
    /// The tolerance it gets.
    pub to: DistTol,
}

/// A vertex `heal` moved to where its edges end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    /// The vertex index.
    pub vertex: u32,
    /// Its point before.
    pub before: Point3,
    /// Its point after.
    pub after: Point3,
    /// `|after - before|`, at most the heal tolerance.
    pub distance: Length,
}

/// What `BrepBuilder::heal` changed (spec E3-10); `widened` is filled by the caller from `build()`'s widenings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HealReport {
    /// One entry per moved vertex, in vertex order.
    pub moved: Vec<Moved>,
    /// What `build()` widened after the move.
    pub widened: Vec<Widened>,
}

/// Collects entities; ids may be given before their targets are added, `build()` checks them.
#[derive(Debug)]
pub struct BrepBuilder {
    brep: Brep,
    kinds: Vec<Option<TrimKind>>,
    ceiling: Option<DistTol>,
    /// Edge widenings recorded by `widen_edge`, in call order.
    recorded: Vec<(EdgeId, DistTol)>,
}

fn push<T>(v: &mut Vec<T>, x: T) -> u32 {
    v.push(x);
    u32::try_from(v.len() - 1).expect("arena index fits u32")
}

fn dangling(entity: &'static str, id: u32, len: usize) -> Result<(), BrepError> {
    if (id as usize) < len {
        Ok(())
    } else {
        Err(BrepError::DanglingReference { entity, id })
    }
}

fn non_empty(entity: &'static str, id: u32, d: (Param, Param)) -> Result<(), BrepError> {
    if d.0.value() < d.1.value() {
        Ok(())
    } else {
        Err(BrepError::DomainEmpty { entity, id })
    }
}

fn within(
    entity: &'static str,
    id: u32,
    d: (Param, Param),
    of: (Param, Param),
) -> Result<(), BrepError> {
    // A domain on a knot boundary may differ by round-off, relative to the knot scale (E1-05, as
    // `rumi_nurbs::basis::span_index` applies it).
    let (first, last) = (of.0.value(), of.1.value());
    let slack = KNOT_ROUND_OFF.param().value() * first.abs().max(last.abs()).max(last - first);
    if d.0.value() >= of.0.value() - slack && d.1.value() <= of.1.value() + slack {
        Ok(())
    } else {
        Err(BrepError::DomainEmpty { entity, id })
    }
}

/// A given tolerance must lie in `[BREP_FLOOR, ceiling]`. Above the ceiling, `needed` is the given value.
fn in_range(
    entity: &'static str,
    id: u32,
    value: DistTol,
    ceiling: DistTol,
) -> Result<(), BrepError> {
    if value < BREP_FLOOR {
        Err(BrepError::ToleranceBelowFloor { entity, id, value })
    } else if value > ceiling {
        Err(BrepError::ToleranceAboveCeiling {
            entity,
            id,
            value,
            needed: value,
            ceiling,
        })
    } else {
        Ok(())
    }
}

/// The distance between two points: the one expression `VertexOnEdge` and `LoopClosure` (`rumi-validate`) and
/// `build()`'s widening share, so that a tolerance widened to a gap covers it to the last bit. Not `hypot`, whose last
/// bit differs from one platform's math library to the next.
pub fn point_gap(a: Point3, b: Point3) -> Length {
    let d = |p: Length, q: Length| p.value() - q.value();
    let (dx, dy, dz) = (d(a.x, b.x), d(a.y, b.y), d(a.z, b.z));
    Length::new((dx * dx + dy * dy + dz * dz).sqrt())
}

fn dist(a: Point3, b: Point3) -> f64 {
    point_gap(a, b).value()
}

/// Edge-curve samples per span when measuring an edge's gap to a face. Dense, because a fitted pcurve can
/// overshoot an open direction of the domain between sparse samples, past the trim's `ParamTol` (CR #1676).
const FACE_GAP_SAMPLES: usize = 64;

/// Samples of `PcurveOnEdge` (spec E1-06): `s = k / N`, `k = 0..=N`. Not a tolerance.
pub const PCURVE_EDGE_SAMPLES: usize = 8;

/// The largest distance from the edge's 3D curve to the surface of the face whose loop holds `trim`,
/// over `FACE_GAP_SAMPLES` per span. Each sample's surface point is the nearer of the pcurve's uv and
/// the surface's inverse of the sample from there. A sample that cannot be evaluated contributes nothing;
/// `None` when no sample evaluates, so the gap is unknown, not 0.
fn edge_face_gap(
    b: &Brep,
    e: &Edge,
    trim: &Trim,
    surface: &Surface,
    period: [Option<Param>; 2],
) -> Option<f64> {
    let curve = &b.curves3d[e.curve.index()];
    let pcurve = &b.curves2d[trim.curve.index()];
    let ((u0, u1), (v0, v1)) = surface.domains();
    let (a, z) = (e.domain.0.value(), e.domain.1.value());
    let (ta, tz) = (trim.domain.0.value(), trim.domain.1.value());
    let mut knots = vec![a];
    knots.extend(
        curve
            .spans()
            .iter()
            .map(|k| k.value())
            .filter(|k| *k > a && *k < z),
    );
    knots.push(z);
    let mut samples: Vec<f64> = knots
        .windows(2)
        .flat_map(|w| {
            (0..FACE_GAP_SAMPLES)
                .map(move |i| w[0] + (w[1] - w[0]) * i as f64 / FACE_GAP_SAMPLES as f64)
        })
        .collect();
    samples.push(z);
    let mut worst: Option<f64> = None;
    for t in samples {
        let s = (t - a) / (z - a);
        let tp = if trim.reversed {
            tz - s * (tz - ta)
        } else {
            ta + s * (tz - ta)
        };
        let (Ok(p), Ok(uv)) = (
            curve.evaluate(Param::new(t)),
            pcurve.evaluate(Param::new(tp)),
        ) else {
            continue;
        };
        let clamp = |x: f64, lo: Param, hi: Param| Param::new(x.clamp(lo.value(), hi.value()));
        // Whole periods into the domain in a closed direction, clamped in an open one.
        let w = crate::query::wrap_period(
            period,
            [Param::new(uv.x.value()), Param::new(uv.y.value())],
            [u0, v0],
        );
        let guess = (clamp(w[0].value(), u0, u1), clamp(w[1].value(), v0, v1));
        let miss = |uv: (Param, Param)| surface.evaluate(uv.0, uv.1).ok().map(|q| dist(p, q));
        let mut gap = miss(guess);
        if let Ok(inv) = surface.invert(p, guess) {
            gap = match (gap, miss(inv)) {
                (Some(g), Some(h)) => Some(g.min(h)),
                (g, h) => g.or(h),
            };
        }
        if let Some(g) = gap {
            worst = Some(worst.map_or(g, |w| w.max(g)));
        }
    }
    worst
}

/// Why [`pcurve_edge_sample_gap`] has no distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleGapError {
    /// The pcurve or the edge curve does not evaluate at the sample.
    Curve,
    /// The surface does not evaluate at the pcurve's wrapped uv.
    Surface,
}

/// The distance, at sample `k` (`s = k / PCURVE_EDGE_SAMPLES` over the trim, the edge end it pairs with
/// reversed when the trim is), from the pcurve's surface point (its uv wrapped by `period`, no inversion)
/// to the edge curve: the one expression `PcurveOnEdge` (`rumi-validate`) and `build()`'s widening share.
pub fn pcurve_edge_sample_gap(
    b: &Brep,
    e: &Edge,
    trim: &Trim,
    surface: &Surface,
    period: [Option<Param>; 2],
    k: usize,
) -> Result<Length, SampleGapError> {
    let curve = &b.curves3d[e.curve.index()];
    let pcurve = &b.curves2d[trim.curve.index()];
    let ((u0, _), (v0, _)) = surface.domains();
    let (a, z) = (e.domain.0.value(), e.domain.1.value());
    let (ta, tz) = (trim.domain.0.value(), trim.domain.1.value());
    let s = k as f64 / PCURVE_EDGE_SAMPLES as f64;
    let tk = ta + s * (tz - ta);
    let ek = if trim.reversed {
        z - s * (z - a)
    } else {
        a + s * (z - a)
    };
    let (Ok(uv), Ok(q)) = (
        pcurve.evaluate(Param::new(tk)),
        curve.evaluate(Param::new(ek)),
    ) else {
        return Err(SampleGapError::Curve);
    };
    let w = crate::query::wrap_period(
        period,
        [Param::new(uv.x.value()), Param::new(uv.y.value())],
        [u0, v0],
    );
    let p = surface
        .evaluate(w[0], w[1])
        .map_err(|_| SampleGapError::Surface)?;
    let (dx, dy, dz) = (
        p.x.value() - q.x.value(),
        p.y.value() - q.y.value(),
        p.z.value() - q.z.value(),
    );
    Ok(Length::new((dx * dx + dy * dy + dz * dz).sqrt()))
}

/// The largest [`pcurve_edge_sample_gap`] over the checker's samples. `None` when no sample evaluates.
fn pcurve_edge_gap(
    b: &Brep,
    e: &Edge,
    trim: &Trim,
    surface: &Surface,
    period: [Option<Param>; 2],
) -> Option<f64> {
    (0..=PCURVE_EDGE_SAMPLES)
        .filter_map(|k| pcurve_edge_sample_gap(b, e, trim, surface, period, k).ok())
        .map(Length::value)
        .reduce(f64::max)
}

/// The tolerances that must rise to cover each vertex-to-edge-end gap and each edge-to-face gap, edges
/// first. An edge or vertex with an unresolved id or an unevaluable curve end contributes nothing;
/// `build()` has rejected those before it calls this. An edge no sample of which evaluates on a face is
/// `BrepError::Mismatch`: its gap is unknown, never 0.
fn widenings(b: &Brep) -> Result<Vec<Widened>, BrepError> {
    let mut edge_need = vec![0.0_f64; b.edges.len()];
    let mut vertex_need = vec![0.0_f64; b.vertices.len()];
    for (fi, f) in b.faces.iter().enumerate() {
        let Some(surface) = b.surfaces.get(f.surface.index()) else {
            continue;
        };
        let Ok(period) = crate::query::surface_periods(b, f, "brep build") else {
            continue;
        };
        for l in &f.loops {
            let Some(l) = b.loops.get(l.index()) else {
                continue;
            };
            for t in &l.trims {
                let Some(trim) = b.trims.get(t.index()) else {
                    continue;
                };
                let Some(eid) = trim.edge else { continue };
                let Some(e) = b.edges.get(eid.index()) else {
                    continue;
                };
                if b.curves3d.get(e.curve.index()).is_some()
                    && b.curves2d.get(trim.curve.index()).is_some()
                {
                    let i = eid.index();
                    let gap = edge_face_gap(b, e, trim, surface, period).ok_or_else(|| {
                        BrepError::Mismatch(format!(
                            "edge {i} has no sample that evaluates on face {fi}"
                        ))
                    })?;
                    edge_need[i] = edge_need[i].max(gap);
                    // The checker's pcurve-to-edge distance joins only an edge that widens for its face gap.
                    if gap > e.tolerance.length().value()
                        && let Some(g) = pcurve_edge_gap(b, e, trim, surface, period)
                    {
                        edge_need[i] = edge_need[i].max(g);
                    }
                }
            }
        }
    }
    for (i, e) in b.edges.iter().enumerate() {
        let (Some(c), [Some(v0), Some(v1)]) = (
            b.curves3d.get(e.curve.index()),
            e.vertices.map(|v| b.vertices.get(v.index())),
        ) else {
            continue;
        };
        let (Ok(p0), Ok(p1)) = (c.evaluate(e.domain.0), c.evaluate(e.domain.1)) else {
            continue;
        };
        for (v, vid, p) in [(v0, e.vertices[0], p0), (v1, e.vertices[1], p1)] {
            let gap = dist(v.point, p);
            edge_need[i] = edge_need[i].max(gap);
            vertex_need[vid.index()] = vertex_need[vid.index()].max(gap);
        }
    }
    let mut out = Vec::new();
    let mut push = |entity: &'static str, id: usize, from: DistTol, need: f64| {
        if need > from.length().value() {
            out.push(Widened {
                entity,
                id: u32::try_from(id).expect("arena index fits u32"),
                from,
                to: DistTol::new(Length::new(need)),
            });
        }
    };
    for (i, e) in b.edges.iter().enumerate() {
        push("edge", i, e.tolerance, edge_need[i]);
    }
    for (i, v) in b.vertices.iter().enumerate() {
        push("vertex", i, v.tolerance, vertex_need[i]);
    }
    Ok(out)
}

/// The geometric widenings and the recorded ones, an edge in both at the larger, largest `to` first.
fn all_widenings(b: &Brep, recorded: &[(EdgeId, DistTol)]) -> Result<Vec<Widened>, BrepError> {
    let mut out = widenings(b)?;
    for &(edge, to) in recorded {
        dangling("edge", edge.0, b.edges.len())?;
        let from = b.edges[edge.index()].tolerance;
        match out
            .iter_mut()
            .find(|w| w.entity == "edge" && w.id == edge.0)
        {
            Some(w) if to > w.to => w.to = to,
            Some(_) => {}
            None if to > from => out.push(Widened {
                entity: "edge",
                id: edge.0,
                from,
                to,
            }),
            None => {}
        }
    }
    out.sort_by(|a, b| b.to.partial_cmp(&a.to).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

/// Raises a trim's `ParamTol` to cover its pcurve end's gap to the next trim's start in a loop, where the two
/// surface points are within the sum of the two edges' tolerances (CR #1684). `ParamTol` is the edge tolerance over
/// the surface's largest scale (or the knot round-off floor), so on a surface whose scale is smaller where the
/// trims meet it is far below the parameter gap two pcurves within tolerance of one vertex can have. A gap whose
/// surface points are farther apart than that is no fit's rounding (a period off, a wrong pcurve): it stays for
/// the checker to refuse. So does a gap of half a period or more in a closed direction (CR #1728): a whole period
/// maps to the same 3D point and passes the reach test. The closing joint of a loop that turns in a direction is
/// measured modulo that period instead: its remainder is the gap.
fn widen_loop_closure(brep: &mut Brep) {
    for li in 0..brep.loops.len() {
        let ids = brep.loops[li].trims.clone();
        let face = &brep.faces[brep.loops[li].face.index()];
        let surface = &brep.surfaces[face.surface.index()];
        let period = crate::query::surface_periods(brep, face, "brep build")
            .map_or([None; 2], |p| p.map(|p| p.map(Param::value)));
        let n = ids.len();
        // The directions a loop turns in (`query::turns`): its closing joint is a whole period and a remainder,
        // and the remainder is the gap to widen to. A loop that does not turn, or does not measure, has none.
        let turning = crate::query::turns(brep, LoopId(li as u32)).unwrap_or([0; 2]);
        for k in 0..n {
            let (ti, tj) = (ids[k].index(), ids[(k + 1) % n].index());
            let (i, j) = (&brep.trims[ti], &brep.trims[tj]);
            let (Some(ei), Some(ej)) = (i.edge, j.edge) else {
                continue;
            };
            let (Ok(a), Ok(z)) = (
                brep.curves2d[i.curve.index()].evaluate(i.domain.1),
                brep.curves2d[j.curve.index()].evaluate(j.domain.0),
            ) else {
                continue;
            };
            // A pcurve end a hair past the seam of a closed direction is off the knot range, though its 3D point is
            // on the surface: wrap it into the range to evaluate. An open direction is not clamped (an end outside
            // it stays an error, so an open loop is left to the checker).
            let ((u0, _), (v0, _)) = surface.domains();
            let lo = [u0.value(), v0.value()];
            let at = |c: [f64; 2]| {
                let w = |d: usize| match period[d] {
                    Some(p) if p > 0.0 => lo[d] + (c[d] - lo[d]).rem_euclid(p),
                    _ => c[d],
                };
                surface.evaluate(Param::new(w(0)), Param::new(w(1)))
            };
            let (Ok(pa), Ok(pz)) = (
                at([a.x.value(), a.y.value()]),
                at([z.x.value(), z.y.value()]),
            ) else {
                continue;
            };
            let reach = brep.edges[ei.index()].tolerance.length().value()
                + brep.edges[ej.index()].tolerance.length().value();
            if dist(pa, pz) > reach {
                continue;
            }
            let mut gap = [
                (a.x.value() - z.x.value()).abs(),
                (a.y.value() - z.y.value()).abs(),
            ];
            for (d, g) in gap.iter_mut().enumerate() {
                if let Some(p) = period[d].filter(|_| k + 1 == n && turning[d] != 0) {
                    *g = (*g - (*g / p).round() * p).abs();
                }
            }
            for (d, &g) in gap.iter().enumerate() {
                // A gap of half a period or more in a closed direction is a pcurve on the wrong branch (CR #1728):
                // it maps to the same 3D point, so the reach test passes it; the checker must see it.
                if period[d].is_some_and(|p| g >= p / 2.0) {
                    continue;
                }
                let have = brep.trims[ti].tolerance[d]
                    .param()
                    .value()
                    .max(brep.trims[tj].tolerance[d].param().value());
                if g > have {
                    brep.trims[ti].tolerance[d] = ParamTol::new(Param::new(g));
                }
            }
        }
    }
}

/// The largest `|S_u|` and `|S_v|` (mm per unit parameter) over a 5 x 5 grid of the surface domain.
fn surface_scale(s: &Surface) -> Result<[f64; 2], BrepError> {
    const GRID: usize = 5;
    let ((u0, u1), (v0, v1)) = s.domains();
    let at = |a: Param, z: Param, i: usize| {
        Param::new(a.value() + (z.value() - a.value()) * i as f64 / (GRID - 1) as f64)
    };
    let norm = |v: Vector3| v.x.value().hypot(v.y.value()).hypot(v.z.value());
    let mut g = [0.0_f64; 2];
    for i in 0..GRID {
        for j in 0..GRID {
            let p = s
                .partials(at(u0, u1, i), at(v0, v1, j), 1)
                .map_err(|e| BrepError::Mismatch(format!("surface partials: {e}")))?;
            g[0] = g[0].max(norm(p[1]));
            g[1] = g[1].max(norm(p[2]));
        }
    }
    Ok(g)
}

impl BrepBuilder {
    /// An empty builder with the default ceiling, `IMPORT_BOOLEAN`. `build()` stores `checker` on the `Brep`;
    /// pass `NoChecker` for no checking.
    pub fn new(checker: impl BrepChecker + 'static) -> Self {
        Self {
            brep: Brep {
                checker: Arc::new(checker),
                ..Brep::empty()
            },
            kinds: Vec::new(),
            ceiling: None,
            recorded: Vec::new(),
        }
    }

    /// Set the tolerance ceiling (an importer raises it with its import tolerance).
    pub fn with_ceiling(mut self, ceiling: DistTol) -> Self {
        self.ceiling = Some(ceiling);
        self
    }

    /// The ceiling in force.
    pub fn ceiling(&self) -> DistTol {
        self.ceiling.unwrap_or(IMPORT_BOOLEAN)
    }

    /// Add a 3D curve.
    pub fn add_curve3d(&mut self, c: Curve3D) -> Curve3DId {
        Curve3DId(push(&mut self.brep.curves3d, c))
    }
    /// Add a pcurve.
    pub fn add_curve2d(&mut self, c: Curve2D) -> Curve2DId {
        Curve2DId(push(&mut self.brep.curves2d, c))
    }
    /// Add a surface.
    pub fn add_surface(&mut self, s: Surface) -> SurfaceId {
        SurfaceId(push(&mut self.brep.surfaces, s))
    }
    /// Record that edge `edge` is widened to `to`, for a gap the caller measured (a loop that closes only within
    /// `to`). `build()` keeps it when it lies in `[BREP_FLOOR, ceiling]` (else `ToleranceBelowFloor` or
    /// `ToleranceAboveCeiling`) and never tightens; `widened()` lists it beside the geometric widenings.
    pub fn widen_edge(&mut self, edge: EdgeId, to: DistTol) {
        self.recorded.push((edge, to));
    }

    /// The tolerances `build()` would widen, from the entities added so far; empty while an id is unresolved, and also
    /// when an edge's gap to a face cannot be measured (no sample evaluates), which `build()` reports as `Mismatch`.
    /// Largest `to` first.
    pub fn widened(&self) -> Vec<Widened> {
        all_widenings(&self.brep, &self.recorded).unwrap_or_default()
    }

    /// Move each vertex whose edges' ends lie within `heal` of each other, but not within the vertex's tolerance
    /// of its point, to the midpoint of the farthest pair of those ends (spec E3-10). Tolerances, curves, pcurves and surfaces are
    /// untouched; call it before `build()`, which widens what is left.
    pub fn heal(&mut self, heal: DistTol) -> Result<HealReport, BrepError> {
        if heal < BREP_FLOOR {
            return Err(BrepError::ToleranceBelowFloor {
                entity: "heal",
                id: 0,
                value: heal,
            });
        }
        let b = &self.brep;
        let mut ends: Vec<Vec<Point3>> = vec![Vec::new(); b.vertices.len()];
        for e in &b.edges {
            dangling("curve3d", e.curve.0, b.curves3d.len())?;
            for v in e.vertices {
                dangling("vertex", v.0, b.vertices.len())?;
            }
            let c = b.curve3d(e.curve);
            let (Ok(p0), Ok(p1)) = (c.evaluate(e.domain.0), c.evaluate(e.domain.1)) else {
                continue;
            };
            ends[e.vertices[0].index()].push(p0);
            ends[e.vertices[1].index()].push(p1);
        }
        let h = heal.length().value();
        let mut moves = Vec::new();
        for (i, (v, pts)) in b.vertices.iter().zip(&ends).enumerate() {
            let tol = v.tolerance.length().value();
            if pts.iter().all(|p| dist(v.point, *p) <= tol) {
                continue;
            }
            // the farthest pair of ends sets the gap; their midpoint minimises the larger distance to both
            let mut pair = (pts[0], pts[0], 0.0);
            for p in pts {
                for q in pts {
                    let d = dist(*p, *q);
                    if d > pair.2 {
                        pair = (*p, *q, d);
                    }
                }
            }
            let (p, q, gap) = pair;
            let mid = |f: fn(&Point3) -> f64| (f(&p) + f(&q)) / 2.0;
            let after = Point3 {
                x: Length::new(mid(|p| p.x.value())),
                y: Length::new(mid(|p| p.y.value())),
                z: Length::new(mid(|p| p.z.value())),
            };
            let apart = gap > h;
            let far = pts.iter().any(|p| dist(*p, v.point) > h);
            if !apart && !far {
                moves.push((i, after));
            }
        }
        let mut moved = Vec::new();
        for (i, after) in moves {
            let before = self.brep.vertices[i].point;
            self.brep.vertices[i].point = after;
            moved.push(Moved {
                vertex: u32::try_from(i).expect("arena index fits u32"),
                before,
                after,
                distance: Length::new(dist(before, after)),
            });
        }
        Ok(HealReport {
            moved,
            widened: Vec::new(),
        })
    }

    /// Add a vertex with the programmatic default tolerance, `BREP_DEFAULT`.
    pub fn add_vertex(&mut self, point: Point3) -> VertexId {
        self.add_vertex_tol(point, BREP_DEFAULT)
    }
    /// Add a vertex with an explicit tolerance (an importer's import tolerance).
    pub fn add_vertex_tol(&mut self, point: Point3, tolerance: DistTol) -> VertexId {
        let v = Vertex {
            point,
            tolerance,
            edges: Vec::new(),
        };
        VertexId(push(&mut self.brep.vertices, v))
    }
    /// Add an edge with the default tolerance, `BREP_DEFAULT`.
    pub fn add_edge(
        &mut self,
        curve: Curve3DId,
        domain: (Param, Param),
        vertices: [VertexId; 2],
    ) -> EdgeId {
        self.add_edge_tol(curve, domain, vertices, BREP_DEFAULT)
    }
    /// Add an edge with an explicit tolerance (an importer's import tolerance).
    pub fn add_edge_tol(
        &mut self,
        curve: Curve3DId,
        domain: (Param, Param),
        vertices: [VertexId; 2],
        tolerance: DistTol,
    ) -> EdgeId {
        let e = Edge {
            curve,
            domain,
            vertices,
            trims: Vec::new(),
            tolerance,
        };
        EdgeId(push(&mut self.brep.edges, e))
    }
    /// Add a trim.
    pub fn add_trim(&mut self, t: TrimInput) -> TrimId {
        self.kinds.push(t.kind);
        let trim = Trim {
            edge: t.edge,
            vertices: t.vertices,
            reversed: t.reversed,
            kind: t.kind.unwrap_or(TrimKind::Boundary),
            loop_: LoopId(u32::MAX),
            curve: t.curve,
            domain: t.domain,
            tolerance: [KNOT_ROUND_OFF; 2],
        };
        TrimId(push(&mut self.brep.trims, trim))
    }
    /// Add a loop of trims in travel order.
    pub fn add_loop(&mut self, kind: LoopKind, trims: Vec<TrimId>) -> LoopId {
        let l = Loop {
            trims,
            kind,
            face: FaceId(u32::MAX),
        };
        LoopId(push(&mut self.brep.loops, l))
    }
    /// Add a face; `loops` are outer first.
    pub fn add_face(
        &mut self,
        surface: SurfaceId,
        reversed: bool,
        loops: Vec<LoopId>,
        tag: Option<String>,
    ) -> FaceId {
        let f = Face {
            surface,
            reversed,
            loops,
            tag,
        };
        FaceId(push(&mut self.brep.faces, f))
    }
    /// Add a shell.
    pub fn add_shell(&mut self, faces: Vec<FaceId>, genus: u32) -> ShellId {
        ShellId(push(&mut self.brep.shells, Shell { faces, genus }))
    }
    /// Add a solid; the first shell is the outer one.
    pub fn add_solid(&mut self, shells: Vec<ShellId>) -> SolidId {
        SolidId(push(&mut self.brep.solids, Solid { shells }))
    }

    /// Resolve every id, derive the back-references and trim kinds, and return the B-rep.
    pub fn build(self) -> Result<Brep, BrepError> {
        let ceiling = self.ceiling();
        let Self {
            mut brep,
            kinds,
            recorded,
            ..
        } = self;
        let b = &brep;
        for (i, e) in (0u32..).zip(&b.edges) {
            dangling("curve3d", e.curve.0, b.curves3d.len())?;
            for v in e.vertices {
                dangling("vertex", v.0, b.vertices.len())?;
            }
            non_empty("edge", i, e.domain)?;
            within("edge", i, e.domain, b.curve3d(e.curve).domain())?;
        }
        for (i, t) in (0u32..).zip(&b.trims) {
            if let Some(e) = t.edge {
                dangling("edge", e.0, b.edges.len())?;
            } else if t.kind != TrimKind::Singular && kinds[i as usize].is_some() {
                return Err(BrepError::Mismatch(format!(
                    "trim {i} has no edge but is not singular"
                )));
            }
            for v in t.vertices {
                dangling("vertex", v.0, b.vertices.len())?;
            }
            dangling("curve2d", t.curve.0, b.curves2d.len())?;
            non_empty("trim", i, t.domain)?;
            within("trim", i, t.domain, b.curve2d(t.curve).domain())?;
        }
        for l in &b.loops {
            for t in &l.trims {
                dangling("trim", t.0, b.trims.len())?;
            }
        }
        for f in &b.faces {
            dangling("surface", f.surface.0, b.surfaces.len())?;
            for l in &f.loops {
                dangling("loop", l.0, b.loops.len())?;
            }
        }
        for s in &b.shells {
            for f in &s.faces {
                dangling("face", f.0, b.faces.len())?;
            }
        }
        for s in &b.solids {
            for sh in &s.shells {
                dangling("shell", sh.0, b.shells.len())?;
            }
        }

        // Tolerances: the floor, then widening to the vertex-to-edge-end and edge-to-face gaps within the ceiling.
        for (i, v) in (0u32..).zip(&b.vertices) {
            in_range("vertex", i, v.tolerance, ceiling)?;
        }
        for (i, e) in (0u32..).zip(&b.edges) {
            in_range("edge", i, e.tolerance, ceiling)?;
        }
        for &(e, to) in &recorded {
            dangling("edge", e.0, b.edges.len())?;
            in_range("edge", e.0, to, ceiling)?;
        }
        let widened = all_widenings(b, &recorded)?;
        for w in &widened {
            if w.to > ceiling {
                return Err(BrepError::ToleranceAboveCeiling {
                    entity: w.entity,
                    id: w.id,
                    value: w.from,
                    needed: w.to,
                    ceiling,
                });
            }
        }
        for w in &widened {
            match w.entity {
                "edge" => brep.edges[w.id as usize].tolerance = w.to,
                _ => brep.vertices[w.id as usize].tolerance = w.to,
            }
        }

        // Ownership: a face in at most one shell, a shell in at most one solid.
        let mut face_shell: Vec<Option<u32>> = vec![None; brep.faces.len()];
        for (si, s) in (0u32..).zip(&brep.shells) {
            for f in &s.faces {
                if let Some(first) = face_shell[f.index()].replace(si) {
                    return Err(BrepError::Mismatch(format!(
                        "face {} is in shells {first} and {si}",
                        f.0
                    )));
                }
            }
        }
        let mut shell_solid: Vec<Option<u32>> = vec![None; brep.shells.len()];
        for (si, s) in (0u32..).zip(&brep.solids) {
            for sh in &s.shells {
                if let Some(first) = shell_solid[sh.index()].replace(si) {
                    return Err(BrepError::Mismatch(format!(
                        "shell {} is in solids {first} and {si}",
                        sh.0
                    )));
                }
            }
        }

        // Back-references: each trim in exactly one loop, each loop in exactly one face.
        let mut trim_loop: Vec<Option<LoopId>> = vec![None; brep.trims.len()];
        for (li, l) in (0u32..).zip(&brep.loops) {
            for t in &l.trims {
                if trim_loop[t.index()].replace(LoopId(li)).is_some() {
                    return Err(BrepError::Mismatch(format!("trim {} is in two loops", t.0)));
                }
            }
        }
        let mut loop_face: Vec<Option<FaceId>> = vec![None; brep.loops.len()];
        for (fi, f) in (0u32..).zip(&brep.faces) {
            for l in &f.loops {
                if loop_face[l.index()].replace(FaceId(fi)).is_some() {
                    return Err(BrepError::Mismatch(format!("loop {} is in two faces", l.0)));
                }
            }
        }
        for (i, slot) in trim_loop.iter().enumerate() {
            brep.trims[i].loop_ =
                slot.ok_or_else(|| BrepError::Mismatch(format!("trim {i} is in no loop")))?;
        }
        for (i, slot) in loop_face.iter().enumerate() {
            brep.loops[i].face =
                slot.ok_or_else(|| BrepError::Mismatch(format!("loop {i} is in no face")))?;
        }
        for ti in 0..brep.trims.len() {
            if let Some(e) = brep.trims[ti].edge {
                brep.edges[e.index()].trims.push(TrimId(ti as u32));
            }
        }
        for ei in 0..brep.edges.len() {
            let [a, z] = brep.edges[ei].vertices;
            brep.vertices[a.index()].edges.push(EdgeId(ei as u32));
            if z != a {
                brep.vertices[z.index()].edges.push(EdgeId(ei as u32));
            }
        }
        // Trim ParamTol: the edge (a singular trim: its vertex) tolerance over the surface scale.
        let mut scales: Vec<Option<[f64; 2]>> = vec![None; brep.surfaces.len()];
        for i in 0..brep.trims.len() {
            let t = &brep.trims[i];
            let dist_tol = match t.edge {
                Some(e) => brep.edges[e.index()].tolerance,
                None => brep.vertices[t.vertices[0].index()].tolerance,
            };
            let face = &brep.faces[brep.loops[t.loop_.index()].face.index()];
            let si = face.surface.index();
            let g = match scales[si] {
                Some(g) => g,
                None => *scales[si].insert(surface_scale(brep.surface(face.surface))?),
            };
            let floor = KNOT_ROUND_OFF.param().value();
            // A surface with no first derivative anywhere has no scale; take the floor.
            let tol = g.map(|g| {
                let p = if g > 0.0 {
                    dist_tol.length().value() / g
                } else {
                    floor
                };
                ParamTol::new(Param::new(p.max(floor)))
            });
            brep.trims[i].tolerance = tol;
        }
        widen_loop_closure(&mut brep);
        for (i, k) in kinds.iter().enumerate() {
            if k.is_some() {
                continue;
            }
            let t = &brep.trims[i];
            brep.trims[i].kind = match t.edge {
                None => TrimKind::Singular,
                Some(e) => {
                    let users = &brep.edges[e.index()].trims;
                    match users.len() {
                        1 => TrimKind::Boundary,
                        _ if users.iter().all(|u| brep.trims[u.index()].loop_ == t.loop_) => {
                            TrimKind::Seam
                        }
                        _ => TrimKind::Mated,
                    }
                }
            };
        }
        brep.debug_check("build");
        Ok(brep)
    }
}

#[cfg(test)]
mod tests {
    // oracle: spec E1-06 preconditions (every input id must name an entity already added)
    use super::*;
    use rumi_core::tolerance::{BREP_FLOOR, NURBS_ORACLE};
    use rumi_core::units::{Length, Point2, Ratio};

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
    fn line3() -> Curve3D {
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ];
        Curve3D::new(1, k, vec![p3(0., 0., 0.), p3(1., 0., 0.)], None).unwrap()
    }
    fn line2() -> Curve2D {
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ];
        Curve2D::new(1, k, vec![p2(0., 0.), p2(1., 0.)], None).unwrap()
    }
    fn plane() -> Surface {
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ];
        let net = vec![
            vec![p3(0., 0., 0.), p3(0., 1., 0.)],
            vec![p3(1., 0., 0.), p3(1., 1., 0.)],
        ];
        Surface::new(1, 1, k.clone(), k, net, None::<Vec<Vec<Ratio>>>).unwrap()
    }
    const DOM: (Param, Param) = (Param::new(0.0), Param::new(1.0));

    #[test]
    fn one_face_one_loop_builds() {
        let mut b = BrepBuilder::new(NoChecker);
        let c3 = b.add_curve3d(line3());
        let c2 = b.add_curve2d(line2());
        let s = b.add_surface(plane());
        let v0 = b.add_vertex(p3(0., 0., 0.));
        let v1 = b.add_vertex(p3(1., 0., 0.));
        let e = b.add_edge(c3, DOM, [v0, v1]);
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        let f = b.add_face(s, false, vec![l], Some("bottom".into()));
        let brep = b.build().expect("builds");
        assert_eq!(brep.faces().len(), 1);
        assert_eq!(brep.trim(t).loop_, l);
        assert_eq!(brep.loop_(l).face, f);
        assert_eq!(brep.edge(e).trims, vec![t]);
        assert_eq!(brep.vertex(v1).edges, vec![e]);
        assert_eq!(brep.trim(t).kind, TrimKind::Boundary);
    }

    /// Two single-trim faces on one edge's geometry; returns the builder and both face ids.
    fn two_faces() -> (BrepBuilder, [FaceId; 2]) {
        let mut b = BrepBuilder::new(NoChecker);
        let c3 = b.add_curve3d(line3());
        let s = b.add_surface(plane());
        let v0 = b.add_vertex(p3(0., 0., 0.));
        let v1 = b.add_vertex(p3(1., 0., 0.));
        let e = b.add_edge(c3, DOM, [v0, v1]);
        let mut faces = Vec::new();
        for _ in 0..2 {
            let c2 = b.add_curve2d(line2());
            let t = b.add_trim(TrimInput {
                edge: Some(e),
                vertices: [v0, v1],
                reversed: false,
                kind: None,
                curve: c2,
                domain: DOM,
            });
            let l = b.add_loop(LoopKind::Outer, vec![t]);
            faces.push(b.add_face(s, false, vec![l], None));
        }
        (b, [faces[0], faces[1]])
    }

    // oracle: BrepError::Mismatch, "not in exactly one owner"
    #[test]
    fn face_in_two_shells_is_a_mismatch() {
        let (mut b, [f0, f1]) = two_faces();
        b.add_shell(vec![f0, f1], 0);
        b.add_shell(vec![f0], 0);
        assert!(matches!(b.build(), Err(BrepError::Mismatch(_))));
    }

    // oracle: BrepError::Mismatch, "not in exactly one owner"
    #[test]
    fn shell_in_two_solids_is_a_mismatch() {
        let (mut b, [f0, f1]) = two_faces();
        let sh = b.add_shell(vec![f0, f1], 0);
        b.add_solid(vec![sh]);
        b.add_solid(vec![sh]);
        assert!(matches!(b.build(), Err(BrepError::Mismatch(_))));
    }

    #[test]
    fn domain_round_off_on_a_long_curve_builds() {
        // oracle: spec E1-05 KNOT_ROUND_OFF, relative to the knot scale
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(250.0),
            Param::new(250.0),
        ];
        let long = Curve3D::new(1, k, vec![p3(0., 0., 0.), p3(1., 0., 0.)], None).unwrap();
        let mut b = BrepBuilder::new(NoChecker);
        let c3 = b.add_curve3d(long);
        let c2 = b.add_curve2d(line2());
        let s = b.add_surface(plane());
        let v0 = b.add_vertex(p3(0., 0., 0.));
        let v1 = b.add_vertex(p3(1., 0., 0.));
        let e = b.add_edge(
            c3,
            (Param::new(0.0), Param::new(250.0 * (1.0 + 1e-13))),
            [v0, v1],
        );
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        b.add_face(s, false, vec![l], None);
        b.build().expect("round-off at the domain end is accepted");
    }

    #[test]
    fn trim_on_a_missing_edge_is_an_error() {
        let mut b = BrepBuilder::new(NoChecker);
        let c2 = b.add_curve2d(line2());
        let s = b.add_surface(plane());
        let v0 = b.add_vertex(p3(0., 0., 0.));
        let t = b.add_trim(TrimInput {
            edge: Some(EdgeId(7)),
            vertices: [v0, v0],
            reversed: false,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        b.add_face(s, false, vec![l], None);
        let err = b.build().unwrap_err();
        assert_eq!(
            err,
            BrepError::DanglingReference {
                entity: "edge",
                id: 7
            }
        );
        let core: rumi_core::Error = err.into();
        assert!(matches!(
            core,
            rumi_core::Error::Failed { what: "brep", .. }
        ));
    }

    /// One square-ish face: a line edge from `(0,0,0)` to `(1,0,0)`, its end vertex placed at `end`,
    /// on a plane scaled to `scale_u` in u.
    fn one_edge(
        b: &mut BrepBuilder,
        end: Point3,
        scale_u: f64,
        tols: Option<DistTol>,
    ) -> (VertexId, VertexId, EdgeId, TrimId) {
        let c3 = b.add_curve3d(line3());
        let c2 = b.add_curve2d(line2());
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ];
        let net = vec![
            vec![p3(0., 0., 0.), p3(0., 1., 0.)],
            vec![p3(scale_u, 0., 0.), p3(scale_u, 1., 0.)],
        ];
        let s =
            b.add_surface(Surface::new(1, 1, k.clone(), k, net, None::<Vec<Vec<Ratio>>>).unwrap());
        let (v0, v1) = match tols {
            Some(t) => (
                b.add_vertex_tol(p3(0., 0., 0.), t),
                b.add_vertex_tol(end, t),
            ),
            None => (b.add_vertex(p3(0., 0., 0.)), b.add_vertex(end)),
        };
        let e = b.add_edge(c3, DOM, [v0, v1]);
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        b.add_face(s, false, vec![l], None);
        (v0, v1, e, t)
    }

    #[test]
    fn vertex_gap_widens_edge_tolerance() {
        // oracle: spec E1-06 Tolerances (widen to the gap, never tighten)
        let gap = DistTol::new(Length::new(3e-6));
        let mut b = BrepBuilder::new(NoChecker);
        let (v0, v1, e, _) = one_edge(&mut b, p3(1. + 3e-6, 0., 0.), 1.0, None);
        let w = b.widened();
        let brep = b.build().expect("gap is under the ceiling");
        let near = |a: DistTol, want: DistTol| {
            (a.length().value() - want.length().value()).abs()
                <= NURBS_ORACLE.ratio().value() * want.length().value()
        };
        assert!(near(brep.edge(e).tolerance, gap), "edge widened to the gap");
        assert!(near(brep.vertex(v1).tolerance, gap), "far vertex widened");
        assert_eq!(brep.vertex(v0).tolerance, BREP_DEFAULT, "near vertex kept");
        let mut listed: Vec<_> = w.iter().map(|x| (x.entity, x.id)).collect();
        listed.sort();
        assert_eq!(listed, vec![("edge", e.0), ("vertex", v1.0)]);
        assert!(w.iter().all(|x| x.from == BREP_DEFAULT && near(x.to, gap)));
    }

    #[test]
    fn edge_with_no_evaluable_face_sample_is_a_mismatch() {
        // oracle: spec E1-06 Propagation (an unmeasurable edge-to-face gap is refused, not taken as 0)
        let mut b = BrepBuilder::new(NoChecker);
        let c3 = b.add_curve3d(line3());
        let c2 = b.add_curve2d(line2());
        let s = b.add_surface(plane());
        let v0 = b.add_vertex(p3(0., 0., 0.));
        let v1 = b.add_vertex(p3(1., 0., 0.));
        let e = b.add_edge(c3, DOM, [v0, v1]);
        // `build()` rejects a trim domain outside its pcurve's, so the unevaluable trim is set on the
        // arena after: the gap measure is what is under test.
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        b.brep.trims[t.index()].domain = (Param::new(5.0), Param::new(6.0));
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        b.add_face(s, false, vec![l], None);
        match widenings(&b.brep) {
            Err(BrepError::Mismatch(m)) => {
                assert!(
                    m.contains("edge 0") && m.contains("face 0"),
                    "names both: {m}"
                )
            }
            other => panic!("wanted Mismatch, got {other:?}"),
        }
    }

    #[test]
    fn edge_widens_to_its_gap_to_the_face() {
        // oracle: closed-form (the plane z = 0; an edge line at z = 1.2e-3 mm is 1.2e-3 mm off it) and
        // spec E4-05 step 3 via CR #1153 (an edge tolerance states the export's real gap)
        const GAP: f64 = 1.2e-3;
        let build = |ceiling: DistTol| {
            let mut b = BrepBuilder::new(NoChecker).with_ceiling(ceiling);
            let k = vec![
                Param::new(0.0),
                Param::new(0.0),
                Param::new(1.0),
                Param::new(1.0),
            ];
            let c3 = b.add_curve3d(
                Curve3D::new(1, k, vec![p3(0., 0., GAP), p3(1., 0., GAP)], None).unwrap(),
            );
            let c2 = b.add_curve2d(line2());
            let s = b.add_surface(plane());
            let v0 = b.add_vertex(p3(0., 0., GAP));
            let v1 = b.add_vertex(p3(1., 0., GAP));
            let e = b.add_edge(c3, DOM, [v0, v1]);
            let t = b.add_trim(TrimInput {
                edge: Some(e),
                vertices: [v0, v1],
                reversed: false,
                kind: None,
                curve: c2,
                domain: DOM,
            });
            let l = b.add_loop(LoopKind::Outer, vec![t]);
            b.add_face(s, false, vec![l], None);
            (b.build(), e)
        };
        let (brep, e) = build(DistTol::new(Length::new(2e-3)));
        let tol = brep.expect("under a 2 um ceiling").edge(e).tolerance;
        assert!(
            (tol.length().value() - GAP).abs() <= NURBS_ORACLE.ratio().value() * GAP,
            "edge widened to the gap, got {tol:?}"
        );
        match build(IMPORT_BOOLEAN).0 {
            Err(BrepError::ToleranceAboveCeiling { entity, .. }) => assert_eq!(entity, "edge"),
            other => panic!("wanted ToleranceAboveCeiling under 1 um, got {other:?}"),
        }
    }

    /// A plane edge along x at height `z`, its pcurve along v = `off`, built under a 2 um ceiling.
    fn pcurve_off_edge(z: f64, off: f64) -> (Brep, EdgeId) {
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(DistTol::new(Length::new(2e-3)));
        let k = vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ];
        let c3 = b.add_curve3d(
            Curve3D::new(1, k.clone(), vec![p3(0., 0., z), p3(1., 0., z)], None).unwrap(),
        );
        let c2 = b.add_curve2d(Curve2D::new(1, k, vec![p2(0., off), p2(1., off)], None).unwrap());
        let s = b.add_surface(plane());
        let v0 = b.add_vertex(p3(0., 0., z));
        let v1 = b.add_vertex(p3(1., 0., z));
        let e = b.add_edge(c3, DOM, [v0, v1]);
        let t = b.add_trim(TrimInput {
            edge: Some(e),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        let l = b.add_loop(LoopKind::Outer, vec![t]);
        b.add_face(s, false, vec![l], None);
        (b.build().expect("under the ceiling"), e)
    }

    #[test]
    fn off_surface_edge_widens_to_the_pcurve_to_edge_distance_the_checker_measures() {
        // oracle: closed-form (plane z = 0 maps uv to xy; the edge at z = 1e-3 over y = 0 is 1e-3 mm off
        // the face, its pcurve point (x, 1.2e-3, 0) is hypot(1.2e-3, 1e-3) from it at every sample) and CR #1663
        const Z: f64 = 1.0e-3;
        const OFF: f64 = 1.2e-3;
        let (brep, e) = pcurve_off_edge(Z, OFF);
        let tol = brep.edge(e).tolerance.length().value();
        let want = OFF.hypot(Z);
        assert!(
            (tol - want).abs() <= NURBS_ORACLE.ratio().value() * want,
            "edge widened to {tol}, wanted {want}"
        );
        // The checker's samples, as `rumi-validate`'s `PcurveOnEdge` takes them.
        let (e, t) = (brep.edge(e), &brep.trims()[0]);
        for k in 0..=8 {
            let s = f64::from(k) / 8.0;
            let uv = brep.curve2d(t.curve).evaluate(Param::new(s)).unwrap();
            let q = brep.curve3d(e.curve).evaluate(Param::new(s)).unwrap();
            let p = brep
                .surface(brep.face(brep.loop_(t.loop_).face).surface)
                .evaluate(Param::new(uv.x.value()), Param::new(uv.y.value()))
                .unwrap();
            assert!(dist(p, q) <= tol, "sample {k}: {} over {tol}", dist(p, q));
        }
    }

    #[test]
    fn widened_edge_passes_the_checkers_own_distance_to_the_last_bit() {
        // oracle: spec E1-06 (`PcurveOnEdge` measures sqrt(dx^2 + dy^2 + dz^2) <= tolerance) and CR #1674; the
        // plane maps uv to xy, so the sample gap is sqrt(off^2 + z^2) for many (z, off), where hypot and the
        // sqrt expression round apart for some
        for i in 1..400_u32 {
            let z = 1.0e-4 * (1.0 + 0.0137 * f64::from(i));
            let off = 1.0e-4 * (1.0 + 0.0291 * f64::from(i));
            let (brep, e) = pcurve_off_edge(z, off);
            let tol = brep.edge(e).tolerance.length().value();
            let gap = (off * off + z * z).sqrt();
            assert!(gap <= tol, "z {z:e}, off {off:e}: gap {gap:e} over {tol:e}");
        }
    }

    #[test]
    fn widened_vertex_passes_the_checkers_own_distance_to_the_last_bit() {
        // oracle: spec E1-06 (`VertexOnEdge` and `LoopClosure` measure sqrt(dx^2 + dy^2 + dz^2) <= tolerance); the
        // edge ends at exactly (1, 0, 0), so the gap is that of the vertex's own coordinates, and nested hypots
        // round apart from the sqrt expression for some of them, for others on another platform
        for i in 1..400_u32 {
            let off = |k: f64| 1.0e-4 * (1.0 + k * f64::from(i));
            let at = p3(1.0 + off(0.0137), off(0.0291), off(0.0173));
            let mut b = BrepBuilder::new(NoChecker).with_ceiling(DistTol::new(Length::new(2e-3)));
            let (_, v1, e, _) = one_edge(&mut b, at, 1.0, None);
            let brep = b.build().expect("the gap is under the ceiling");
            let (dx, dy, dz) = (at.x.value() - 1.0, at.y.value(), at.z.value());
            let gap = (dx * dx + dy * dy + dz * dz).sqrt();
            for tol in [brep.vertex(v1).tolerance, brep.edge(e).tolerance] {
                let tol = tol.length().value();
                assert!(gap <= tol, "offset {i}: gap {gap:e} over {tol:e}");
            }
        }
    }

    #[test]
    fn on_surface_edge_with_an_off_edge_pcurve_is_not_widened_by_the_pcurve_distance() {
        // oracle: closed-form (the edge lies on z = 0, so its face gap is 0; the pcurve 1.2e-3 mm off it
        // does not widen it) and CR #1665 (the existing fixtures keep today's behaviour)
        let (on, e_on) = pcurve_off_edge(0.0, 0.0);
        let (off, e_off) = pcurve_off_edge(0.0, 1.2e-3);
        assert_eq!(off.edge(e_off).tolerance, on.edge(e_on).tolerance);
    }

    #[test]
    fn heal_moves_a_vertex_within_the_heal_tolerance_and_keeps_its_tolerance() {
        // oracle: closed-form (the vertex goes to the edge end, 1e-2 mm away)
        let tol = DistTol::new(Length::new(1e-3));
        let heal = DistTol::new(Length::new(2e-2));
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(tol);
        let (_, v1, _, _) = one_edge(&mut b, p3(1. + 1e-2, 0., 0.), 1.0, Some(tol));
        let r = b.heal(heal).expect("heals");
        assert_eq!(r.moved.len(), 1);
        let m = r.moved[0];
        assert_eq!(m.vertex, v1.0);
        assert!((m.distance.value() - 1e-2).abs() <= BREP_DEFAULT.length().value());
        assert!(dist(m.after, p3(1., 0., 0.)) <= BREP_DEFAULT.length().value());
        assert!(b.widened().is_empty());
        let brep = b.build().expect("builds at the 1e-3 mm ceiling");
        assert_eq!(brep.vertex(v1).tolerance, tol);
    }

    #[test]
    fn heal_leaves_a_vertex_past_the_heal_tolerance() {
        // oracle: closed-form (3e-2 mm is past the 2e-2 mm heal tolerance)
        let tol = DistTol::new(Length::new(1e-3));
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(tol);
        one_edge(&mut b, p3(1. + 3e-2, 0., 0.), 1.0, Some(tol));
        let r = b.heal(DistTol::new(Length::new(2e-2))).expect("runs");
        assert!(r.moved.is_empty());
        assert!(matches!(
            b.build(),
            Err(BrepError::ToleranceAboveCeiling { .. })
        ));
    }

    /// Three line edges ending at one vertex, as at a cube corner; edge `k` ends at `ends[k]`, the vertex at `at`.
    fn corner(at: Point3, ends: [Point3; 3], tol: DistTol) -> (BrepBuilder, VertexId) {
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(tol);
        let v = b.add_vertex_tol(at, tol);
        let starts = [p3(0., 0., 0.), p3(1., 1., 0.), p3(1., 0., 1.)];
        for (s, end) in starts.into_iter().zip(ends) {
            let k = vec![
                Param::new(0.0),
                Param::new(0.0),
                Param::new(1.0),
                Param::new(1.0),
            ];
            let c = b.add_curve3d(Curve3D::new(1, k, vec![s, end], None).unwrap());
            let w = b.add_vertex_tol(s, tol);
            b.add_edge_tol(c, DOM, [w, v], tol);
        }
        (b, v)
    }

    #[test]
    fn heal_moves_a_vertex_shared_by_three_edges_to_their_common_end() {
        // oracle: closed-form (three ends at (1,0,0); the vertex is 1e-2 mm off)
        let tol = DistTol::new(Length::new(1e-3));
        let end = p3(1., 0., 0.);
        let (mut b, v) = corner(p3(1. + 1e-2, 0., 0.), [end; 3], tol);
        let r = b.heal(DistTol::new(Length::new(2e-2))).expect("heals");
        assert_eq!(r.moved.len(), 1);
        let m = r.moved[0];
        assert_eq!(m.vertex, v.0);
        assert!((m.distance.value() - 1e-2).abs() <= BREP_DEFAULT.length().value());
        assert!(dist(m.after, end) <= BREP_DEFAULT.length().value());
        let brep = b.build().expect("builds at the 1e-3 mm ceiling");
        assert_eq!(brep.vertex(v).tolerance, tol);
    }

    #[test]
    fn heal_leaves_a_shared_vertex_whose_edge_ends_are_past_the_heal_tolerance_apart() {
        // oracle: closed-form (one end 3e-2 mm from the others, past the 2e-2 mm heal tolerance)
        let tol = DistTol::new(Length::new(1e-3));
        let end = p3(1., 0., 0.);
        let (mut b, _) = corner(
            p3(1. + 1e-2, 0., 0.),
            [end, end, p3(1. + 3e-2, 0., 0.)],
            tol,
        );
        let r = b.heal(DistTol::new(Length::new(2e-2))).expect("runs");
        assert!(r.moved.is_empty());
    }

    #[test]
    fn heal_moves_a_vertex_to_the_midpoint_of_its_farthest_ends() {
        // oracle: closed-form (ends at x = 1, 1, 1 + 1.2e-2: the farthest pair is 1 and 1 + 1.2e-2, whose
        // midpoint is 1 + 6e-3; the centroid 1 + 4e-3 is 2e-3 past the 1e-3 mm vertex tolerance from the outlier)
        let tol = DistTol::new(Length::new(1e-3));
        let end = p3(1., 0., 0.);
        let (mut b, v) = corner(
            p3(1. + 1e-2, 0., 0.),
            [end, end, p3(1. + 1.2e-2, 0., 0.)],
            tol,
        );
        let r = b.heal(DistTol::new(Length::new(2e-2))).expect("heals");
        assert_eq!(r.moved.len(), 1);
        let m = r.moved[0];
        assert_eq!(m.vertex, v.0);
        assert!(dist(m.after, p3(1. + 6e-3, 0., 0.)) <= BREP_DEFAULT.length().value());
    }

    #[test]
    fn gap_above_ceiling_is_an_error() {
        // oracle: spec E1-06 Tolerances (needed above the ceiling is an error, not a wider tolerance)
        let mut b = BrepBuilder::new(NoChecker);
        one_edge(&mut b, p3(1. + 2e-3, 0., 0.), 1.0, None);
        let err = b.build().unwrap_err();
        match err {
            BrepError::ToleranceAboveCeiling {
                entity,
                needed,
                ceiling,
                ..
            } => {
                assert_eq!(entity, "edge");
                assert!(needed > IMPORT_BOOLEAN);
                assert_eq!(ceiling, IMPORT_BOOLEAN);
            }
            other => panic!("wanted ToleranceAboveCeiling, got {other:?}"),
        }
        // A raised ceiling admits the same gap.
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(DistTol::new(Length::new(1e-2)));
        one_edge(&mut b, p3(1. + 2e-3, 0., 0.), 1.0, None);
        b.build().expect("under the raised ceiling");
    }

    #[test]
    fn tolerance_below_floor_is_an_error() {
        // oracle: spec E1-06 Tolerances (BREP_FLOOR)
        let below = DistTol::new(Length::new(BREP_FLOOR.length().value() * 0.5));
        let mut b = BrepBuilder::new(NoChecker);
        one_edge(&mut b, p3(1., 0., 0.), 1.0, Some(below));
        assert_eq!(
            b.build().unwrap_err(),
            BrepError::ToleranceBelowFloor {
                entity: "vertex",
                id: 0,
                value: below
            }
        );
    }

    #[test]
    fn trim_param_tol_is_edge_tol_over_surface_scale() {
        // oracle: closed-form, a plane scaled by 2 in u has |S_u| = 2 and |S_v| = 1
        let mut b = BrepBuilder::new(NoChecker);
        let (_, _, e, t) = one_edge(&mut b, p3(1., 0., 0.), 2.0, None);
        let brep = b.build().unwrap();
        let edge_tol = brep.edge(e).tolerance.length().value();
        let [u, v] = brep.trim(t).tolerance;
        let rel = NURBS_ORACLE.ratio().value();
        assert!((u.param().value() - edge_tol / 2.0).abs() <= rel * edge_tol / 2.0);
        assert!((v.param().value() - edge_tol).abs() <= rel * edge_tol);
    }

    /// A two-trim loop at the small end of a patch whose `|S_u|` is 1000 at `v = 0` and 1 at `v = 1`: the first
    /// trim's pcurve ends at `u = 0.5`, the second's starts `du` past it. Returns the first trim's `ParamTol` in u.
    fn loop_at_the_small_end(du: f64) -> (f64, f64) {
        loop_at_the_small_end_with(du, DistTol::new(Length::new(1e-3)))
    }

    fn loop_at_the_small_end_with(du: f64, tol: DistTol) -> (f64, f64) {
        let (b, _, [t_a, t_b]) = small_end_loop(du, tol);
        let brep = b.build().expect("builds");
        (
            brep.trim(t_a).tolerance[0].param().value(),
            brep.trim(t_b).tolerance[0].param().value(),
        )
    }

    fn small_end_loop(du: f64, tol: DistTol) -> (BrepBuilder, [EdgeId; 2], [TrimId; 2]) {
        let mut b = BrepBuilder::new(NoChecker);
        let k = vec![Param::new(0.0); 2]
            .into_iter()
            .chain(vec![Param::new(1.0); 2])
            .collect::<Vec<_>>();
        let net = vec![
            vec![p3(0., 0., 0.), p3(0., 1., 0.)],
            vec![p3(1000., 0., 0.), p3(1., 1., 0.)],
        ];
        let s = b.add_surface(
            Surface::new(1, 1, k.clone(), k.clone(), net, None::<Vec<Vec<Ratio>>>).unwrap(),
        );
        let line = |a: f64, z: f64| {
            Curve3D::new(1, k.clone(), vec![p3(a, 1., 0.), p3(z, 1., 0.)], None).unwrap()
        };
        let pline =
            |a: f64, z: f64| Curve2D::new(1, k.clone(), vec![p2(a, 1.), p2(z, 1.)], None).unwrap();
        let (c_a, c_b) = (b.add_curve3d(line(0., 0.5)), b.add_curve3d(line(0.5, 0.)));
        let (p_a, p_b) = (
            b.add_curve2d(pline(0., 0.5)),
            b.add_curve2d(pline(0.5 + du, 0.)),
        );
        let v0 = b.add_vertex_tol(p3(0., 1., 0.), tol);
        let v1 = b.add_vertex_tol(p3(0.5, 1., 0.), tol);
        let e_a = b.add_edge_tol(c_a, DOM, [v0, v1], tol);
        let e_b = b.add_edge_tol(c_b, DOM, [v1, v0], tol);
        let trim = |edge, vertices, curve| TrimInput {
            edge: Some(edge),
            vertices,
            reversed: false,
            kind: None,
            curve,
            domain: DOM,
        };
        let t_a = b.add_trim(trim(e_a, [v0, v1], p_a));
        let t_b = b.add_trim(trim(e_b, [v1, v0], p_b));
        let l = b.add_loop(LoopKind::Outer, vec![t_a, t_b]);
        b.add_face(s, false, vec![l], None);
        (b, [e_a, e_b], [t_a, t_b])
    }

    #[test]
    fn a_recorded_widening_is_listed_and_covers_the_loop() {
        // oracle: closed form, S(u, 1) = (u, 1, 0), so a pcurve gap du at v = 1 is du mm; the unwidened edges' reach
        // (2e-3 mm) is far under 0.5 mm, so only a recorded widening lets the loop-closure widening cover the gap.
        // A 1 mm ceiling, above the 0.6 mm widening.
        let ceiling = DistTol::new(Length::new(1.0));
        let tol = DistTol::new(Length::new(1e-3));
        let (b, _, [t_a, _]) = small_end_loop(0.5, tol);
        assert!(b.widened().is_empty());
        let (b, [e_a, e_b], _) = small_end_loop(0.5, tol);
        let mut b = b.with_ceiling(ceiling);
        let (small, big) = (
            DistTol::new(Length::new(0.4)),
            DistTol::new(Length::new(0.6)),
        );
        b.widen_edge(e_a, small);
        b.widen_edge(e_b, big);
        let w = b.widened();
        assert_eq!(
            w.iter().map(|w| (w.entity, w.id, w.to)).collect::<Vec<_>>(),
            vec![("edge", e_b.0, big), ("edge", e_a.0, small)],
            "listed, largest first"
        );
        let brep = b.build().expect("builds with the widened edges");
        assert_eq!(brep.edge(e_a).tolerance, small);
        assert_eq!(brep.edge(e_b).tolerance, big);
        assert!(brep.trim(t_a).tolerance[0].param().value() >= 0.999 * 0.5);
    }

    #[test]
    fn a_recorded_widening_over_the_ceiling_is_refused() {
        // oracle: spec E1-06 Tolerances (a tolerance above the ceiling is an error)
        let (mut b, [e_a, _], _) = small_end_loop(0.5, DistTol::new(Length::new(1e-3)));
        let to = DistTol::new(Length::new(0.5));
        b.widen_edge(e_a, to);
        match b.build().unwrap_err() {
            BrepError::ToleranceAboveCeiling { entity, needed, .. } => {
                assert_eq!((entity, needed), ("edge", to));
            }
            other => panic!("wanted ToleranceAboveCeiling, got {other:?}"),
        }
    }

    #[test]
    fn loop_closure_gap_within_the_edge_tolerances_widens_the_trim_param_tol() {
        // oracle: closed form, S(u, 1) = (u, 1, 0), so a pcurve gap du at v = 1 is du mm. CR #1684: ParamTol is
        // the edge tolerance over the patch's largest |S_u| (1e-3 / 1000 = 1e-6), so a gap of 5e-4 mm (inside
        // the two edges' 2e-3) failed the loop-closure check; a gap of 5e-3 mm is no rounding and still fails.
        let (a, _) = loop_at_the_small_end(5e-4);
        assert!(a >= 0.999 * 5e-4, "widened to the gap: {a}");
        let (a, b) = loop_at_the_small_end(5e-3);
        assert!(
            a < 5e-3 && b < 5e-3,
            "a gap past the tolerances is left: {a} {b}"
        );
    }

    #[test]
    fn loop_closure_gap_of_a_period_in_a_closed_direction_is_not_widened() {
        // oracle: closed form, a square prism closed in u (period 4): S(0, v) = S(4, v), so a pcurve a whole
        // period off meets its neighbour in 3D. CR #1728: the widening must leave that gap to the checker.
        let ku = vec![0., 0., 1., 2., 3., 4., 4.]
            .into_iter()
            .map(Param::new)
            .collect();
        let kv = vec![0., 0., 1., 1.].into_iter().map(Param::new).collect();
        let c = [(0., 0.), (1., 0.), (1., 1.), (0., 1.), (0., 0.)];
        let net = c
            .iter()
            .map(|&(x, y)| vec![p3(x, y, 0.), p3(x, y, 1.)])
            .collect();
        let mut b = BrepBuilder::new(NoChecker);
        let s = b.add_surface(Surface::new(1, 1, ku, kv, net, None::<Vec<Vec<Ratio>>>).unwrap());
        let k = || {
            vec![0., 0., 1., 2., 2.]
                .into_iter()
                .map(Param::new)
                .collect::<Vec<_>>()
        };
        let dom = (Param::new(0.0), Param::new(2.0));
        let line3 = |q: [(f64, f64); 3]| {
            let pts = q.iter().map(|&(x, y)| p3(x, y, 0.)).collect();
            Curve3D::new(1, k(), pts, None).unwrap()
        };
        let line2 = |u0: f64| {
            let pts = (0..3).map(|i| p2(u0 + i as f64, 0.)).collect();
            Curve2D::new(1, k(), pts, None).unwrap()
        };
        let c_a = b.add_curve3d(line3([c[2], c[3], c[4]]));
        let c_b = b.add_curve3d(line3([c[0], c[1], c[2]]));
        // The first trim ends at u = 4, the second starts at u = 0: a period apart.
        let (p_a, p_b) = (b.add_curve2d(line2(2.)), b.add_curve2d(line2(0.)));
        let (v0, v1) = (b.add_vertex(p3(1., 1., 0.)), b.add_vertex(p3(0., 0., 0.)));
        let e_a = b.add_edge(c_a, dom, [v0, v1]);
        let e_b = b.add_edge(c_b, dom, [v1, v0]);
        let trim = |edge, vertices, curve| TrimInput {
            edge: Some(edge),
            vertices,
            reversed: false,
            kind: None,
            curve,
            domain: dom,
        };
        let t_a = b.add_trim(trim(e_a, [v0, v1], p_a));
        let t_b = b.add_trim(trim(e_b, [v1, v0], p_b));
        let l = b.add_loop(LoopKind::Outer, vec![t_a, t_b]);
        b.add_face(s, false, vec![l], None);
        let brep = b.build().expect("builds");
        // Unwidened, `rumi-validate`'s LoopClosure (gap 4 > ParamTol) reports it.
        let have = brep.trim(t_a).tolerance[0].param().value();
        assert!(have < 1.0, "u ParamTol stays unwidened: {have}");
    }

    #[test]
    fn a_loop_gap_beyond_the_edges_tolerances_is_left_for_the_checker() {
        // oracle: closed form, S(u, 1) = (u, 1, 0), so a pcurve gap du at v = 1 is du mm. Specs E1-06, E3-06: the
        // reach is the sum of the two edges' tolerances (2e-6 mm), not the ceiling; a 5e-4 mm gap is left.
        let (a, b) = loop_at_the_small_end_with(5e-4, DistTol::new(Length::new(1e-6)));
        assert!(
            a < 5e-4 && b < 5e-4,
            "a gap past the tolerances is left: {a} {b}"
        );
    }

    #[test]
    fn a_loop_gap_over_the_seam_of_a_closed_direction_widens_the_trims() {
        // oracle: closed form, a square prism closed in u (period 4), S(u, v) = (u, 0, v) along its first side, so a
        // pcurve end 4e-3 past the seam (u = 4.004, off the knot range) is the point at u = 0.004: 4e-3 mm from
        // the next trim's start at u = 4 (the point at u = 0). Within the edges' summed tolerances (2 x 3e-3 mm,
        // the ceiling only admitting them), it widens; evaluating the end must wrap it into the range instead
        // of failing and skipping the gap.
        let ku = vec![0., 0., 1., 2., 3., 4., 4.]
            .into_iter()
            .map(Param::new)
            .collect();
        let kv = vec![0., 0., 1., 1.].into_iter().map(Param::new).collect();
        let c = [(0., 0.), (1., 0.), (1., 1.), (0., 1.), (0., 0.)];
        let net = c
            .iter()
            .map(|&(x, y)| vec![p3(x, y, 0.), p3(x, y, 1.)])
            .collect();
        let tol = DistTol::new(Length::new(3e-3));
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(tol);
        let s = b.add_surface(Surface::new(1, 1, ku, kv, net, None::<Vec<Vec<Ratio>>>).unwrap());
        let k = || {
            vec![0., 0., 1., 2., 2.]
                .into_iter()
                .map(Param::new)
                .collect::<Vec<_>>()
        };
        let dom = (Param::new(0.0), Param::new(2.0));
        let line3 = |q: [(f64, f64); 3]| {
            let pts = q.iter().map(|&(x, y)| p3(x, y, 0.)).collect();
            Curve3D::new(1, k(), pts, None).unwrap()
        };
        let line2 = |u0: f64, du: f64| {
            let pts = (0..3).map(|i| p2(u0 + du * i as f64, 0.)).collect();
            Curve2D::new(1, k(), pts, None).unwrap()
        };
        let c_a = b.add_curve3d(line3([c[2], c[3], c[4]]));
        let c_b = b.add_curve3d(line3([c[4], c[3], c[2]]));
        let (p_a, p_b) = (
            b.add_curve2d(line2(2.004, 1.)),
            b.add_curve2d(line2(4., -1.)),
        );
        let (v0, v1) = (
            b.add_vertex_tol(p3(1., 1., 0.), tol),
            b.add_vertex_tol(p3(0., 0., 0.), tol),
        );
        let e_a = b.add_edge_tol(c_a, dom, [v0, v1], tol);
        let e_b = b.add_edge_tol(c_b, dom, [v1, v0], tol);
        let trim = |edge, vertices, curve| TrimInput {
            edge: Some(edge),
            vertices,
            reversed: false,
            kind: None,
            curve,
            domain: dom,
        };
        let t_a = b.add_trim(trim(e_a, [v0, v1], p_a));
        let t_b = b.add_trim(trim(e_b, [v1, v0], p_b));
        let l = b.add_loop(LoopKind::Outer, vec![t_a, t_b]);
        b.add_face(s, false, vec![l], None);
        let brep = b.build().expect("builds");
        let have = brep.trim(t_a).tolerance[0].param().value();
        assert!(
            have >= 0.999 * 4e-3,
            "u ParamTol widened to the gap: {have}"
        );
    }

    #[test]
    fn a_turning_loops_remainder_widens_its_trims() {
        // oracle: closed form, a square prism closed in u (period 4), S(u, v) = (u, 0, v) along its first side. A
        // loop of two arcs, u 0 to 2 and 2 to 4.004, travels one period and 4e-3 more: its closing joint is a
        // period and a remainder of 4e-3 mm, within the edges' summed 2 x 3e-3 mm. The remainder widens the
        // trims; the half-period skip alone would leave the gap of 4.004.
        let ku = vec![0., 0., 1., 2., 3., 4., 4.]
            .into_iter()
            .map(Param::new)
            .collect();
        let kv = vec![0., 0., 1., 1.].into_iter().map(Param::new).collect();
        let c = [(0., 0.), (1., 0.), (1., 1.), (0., 1.), (0., 0.)];
        let net = c
            .iter()
            .map(|&(x, y)| vec![p3(x, y, 0.), p3(x, y, 1.)])
            .collect();
        let tol = DistTol::new(Length::new(3e-3));
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(tol);
        let s = b.add_surface(Surface::new(1, 1, ku, kv, net, None::<Vec<Vec<Ratio>>>).unwrap());
        let k = || {
            vec![0., 0., 1., 2., 2.]
                .into_iter()
                .map(Param::new)
                .collect::<Vec<_>>()
        };
        let dom = (Param::new(0.0), Param::new(2.0));
        let line3 = |q: [(f64, f64); 3]| {
            let pts = q.iter().map(|&(x, y)| p3(x, y, 0.)).collect();
            Curve3D::new(1, k(), pts, None).unwrap()
        };
        let line2 = |u0: f64, du: f64| {
            let pts = (0..3).map(|i| p2(u0 + du * i as f64, 0.)).collect();
            Curve2D::new(1, k(), pts, None).unwrap()
        };
        let c_a = b.add_curve3d(line3([c[0], c[1], c[2]]));
        let c_b = b.add_curve3d(line3([c[2], c[3], c[4]]));
        let (p_a, p_b) = (
            b.add_curve2d(line2(0., 1.)),
            b.add_curve2d(line2(2., 1.002)),
        );
        let (v0, v1) = (
            b.add_vertex_tol(p3(0., 0., 0.), tol),
            b.add_vertex_tol(p3(1., 1., 0.), tol),
        );
        let e_a = b.add_edge_tol(c_a, dom, [v0, v1], tol);
        let e_b = b.add_edge_tol(c_b, dom, [v1, v0], tol);
        let trim = |edge, vertices, curve| TrimInput {
            edge: Some(edge),
            vertices,
            reversed: false,
            kind: None,
            curve,
            domain: dom,
        };
        let t_a = b.add_trim(trim(e_a, [v0, v1], p_a));
        let t_b = b.add_trim(trim(e_b, [v1, v0], p_b));
        let l = b.add_loop(LoopKind::Outer, vec![t_a, t_b]);
        b.add_face(s, false, vec![l], None);
        let brep = b.build().expect("builds");
        let have = brep.trim(t_b).tolerance[0].param().value();
        assert!(
            have >= 0.999 * 4e-3,
            "u ParamTol widened to the remainder: {have}"
        );
    }

    /// A two-trim loop across the seam of a cylinder of radius `R` (angle `u` over TAU, height `v` over 0..1),
    /// with its vertices on the seam: the first trim's pcurve runs at `u = TAU + gap / 2`, the second's at
    /// `u = TAU - gap / 2`. Returns the build result and the first trim's id.
    fn seam_loop_on_a_small_cylinder(
        gap: f64,
        ceiling: DistTol,
    ) -> (Result<Brep, BrepError>, TrimId) {
        const R: f64 = 0.06;
        let tau = std::f64::consts::TAU;
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let mut ring = Vec::new();
        for k in 0..4 {
            let a = k as f64 * tau / 4.0;
            ring.push((a.cos(), a.sin(), 1.0));
            let m = a + tau / 8.0;
            ring.push((m.cos() / w, m.sin() / w, w));
        }
        ring.push((1.0, 0.0, 1.0));
        let mut ku = vec![0.0; 3];
        for k in 1..4 {
            ku.extend([k as f64 * tau / 4.0; 2]);
        }
        ku.extend([tau; 3]);
        let net = ring
            .iter()
            .map(|&(x, y, _)| vec![p3(R * x, R * y, 0.), p3(R * x, R * y, 1.)])
            .collect();
        let weights = ring
            .iter()
            .map(|&(_, _, w)| vec![Ratio::new(w); 2])
            .collect();
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(ceiling);
        let s = b.add_surface(
            Surface::new(
                2,
                1,
                ku.into_iter().map(Param::new).collect(),
                [0., 0., 1., 1.].map(Param::new).to_vec(),
                net,
                Some(weights),
            )
            .unwrap(),
        );
        let g2 = gap / 2.0;
        let k = || [0., 0., 1., 1.].map(Param::new).to_vec();
        let dom = (Param::new(0.0), Param::new(1.0));
        let line3 = |a: Point3, z: Point3| Curve3D::new(1, k(), vec![a, z], None).unwrap();
        let line2 = |u: f64, v0: f64, v1: f64| {
            Curve2D::new(1, k(), vec![p2(u, v0), p2(u, v1)], None).unwrap()
        };
        let (x, y) = (R * g2.cos(), R * g2.sin());
        let c_a = b.add_curve3d(line3(p3(x, y, 0.), p3(x, y, 1.)));
        let c_b = b.add_curve3d(line3(p3(x, -y, 1.), p3(x, -y, 0.)));
        let p_a = b.add_curve2d(line2(tau + g2, 0., 1.));
        let p_b = b.add_curve2d(line2(tau - g2, 1., 0.));
        let (v0, v1) = (b.add_vertex(p3(R, 0., 0.)), b.add_vertex(p3(R, 0., 1.)));
        let e_a = b.add_edge(c_a, dom, [v0, v1]);
        let e_b = b.add_edge(c_b, dom, [v1, v0]);
        let trim = |edge, vertices, curve| TrimInput {
            edge: Some(edge),
            vertices,
            reversed: false,
            kind: None,
            curve,
            domain: dom,
        };
        let t_a = b.add_trim(trim(e_a, [v0, v1], p_a));
        let t_b = b.add_trim(trim(e_b, [v1, v0], p_b));
        let l = b.add_loop(LoopKind::Outer, vec![t_a, t_b]);
        b.add_face(s, false, vec![l], None);
        (b.build(), t_a)
    }

    #[test]
    fn a_small_radius_loop_gap_within_the_ceiling_widens_the_trims() {
        // oracle: closed form, S(u, v) = (R cos u, R sin u, v) with R = 0.06 mm. Two pcurves at u = TAU -+ gap / 2
        // across the seam are 2 R sin(gap / 2) ~ 0.0395 mm apart for gap = 0.6588 rad, and each edge is
        // R sin(gap / 2) ~ 0.0198 mm off its vertex: within a 0.127 mm ceiling, past a 0.01 mm one. The end at
        // TAU + gap / 2 is off the knot range and must be wrapped to evaluate; the trims' u ParamTol widens to
        // the gap.
        let gap = 0.6588;
        let (brep, t_a) = seam_loop_on_a_small_cylinder(gap, DistTol::new(Length::new(0.127)));
        let brep = brep.expect("builds under the 0.127 mm ceiling");
        let have = brep.trim(t_a).tolerance[0].param().value();
        assert!(have >= 0.999 * gap, "u ParamTol widened to the gap: {have}");
        match seam_loop_on_a_small_cylinder(gap, DistTol::new(Length::new(0.01))).0 {
            Err(BrepError::ToleranceAboveCeiling { ceiling, .. }) => {
                assert_eq!(ceiling, DistTol::new(Length::new(0.01)));
            }
            other => panic!("a gap above the ceiling is refused: {other:?}"),
        }
    }

    #[test]
    fn trims_on_one_surface_share_its_param_tol() {
        // oracle: spec E1-06 Tolerances (g is a property of the surface, so equal edge tolerances give equal ParamTol)
        let mut b = BrepBuilder::new(NoChecker);
        let c3 = b.add_curve3d(line3());
        let c2 = b.add_curve2d(line2());
        let s = b.add_surface(plane());
        let v0 = b.add_vertex(p3(0., 0., 0.));
        let v1 = b.add_vertex(p3(1., 0., 0.));
        let ea = b.add_edge(c3, DOM, [v0, v1]);
        let eb = b.add_edge(c3, DOM, [v0, v1]);
        let ta = b.add_trim(TrimInput {
            edge: Some(ea),
            vertices: [v0, v1],
            reversed: false,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        let tb = b.add_trim(TrimInput {
            edge: Some(eb),
            vertices: [v1, v0],
            reversed: true,
            kind: None,
            curve: c2,
            domain: DOM,
        });
        let l = b.add_loop(LoopKind::Outer, vec![ta, tb]);
        b.add_face(s, false, vec![l], None);
        let brep = b.build().unwrap();
        assert_eq!(
            brep.edge(ea).tolerance.length().value(),
            brep.edge(eb).tolerance.length().value()
        );
        assert_eq!(brep.trim(ta).tolerance, brep.trim(tb).tolerance);
    }

    #[test]
    fn explicit_tolerance_above_ceiling_is_an_error() {
        // oracle: spec E1-06 Outputs (a tolerance outside [BREP_FLOOR, ceiling] is an error)
        let above = DistTol::new(Length::new(2.0 * IMPORT_BOOLEAN.length().value()));
        let mut b = BrepBuilder::new(NoChecker);
        one_edge(&mut b, p3(1., 0., 0.), 1.0, Some(above));
        assert_eq!(
            b.build().unwrap_err(),
            BrepError::ToleranceAboveCeiling {
                entity: "vertex",
                id: 0,
                value: above,
                needed: above,
                ceiling: IMPORT_BOOLEAN
            }
        );
    }

    struct Counting(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl BrepChecker for Counting {
        fn check(&self, _: &Brep) -> Result<(), CheckFailure> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
    }

    #[test]
    fn build_stores_the_checker() {
        // oracle: spec ADR-0026 Decision (BrepBuilder::new takes the checker; the Brep holds it)
        let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let b = BrepBuilder::new(Counting(count.clone()));
        let brep = b.build().expect("empty builds");
        // CR #810: a debug build runs the checker once at the end of `build()`; a release build never does.
        let at_build = usize::from(cfg!(debug_assertions));
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), at_build);
        brep.checker.check(&brep).expect("counting passes");
        assert_eq!(
            count.load(std::sync::atomic::Ordering::SeqCst),
            at_build + 1
        );
        let plain = BrepBuilder::new(NoChecker).build().unwrap();
        assert_eq!(brep, plain, "the checker is outside equality");
        assert_eq!(format!("{brep:?}"), format!("{plain:?}"));
        assert_eq!(Brep::empty(), plain);
    }

    #[test]
    fn move_vertex_runs_the_checker_only_in_debug() {
        // oracle: spec ADR-0026 (debug builds run the stored checker after a mutation; release builds never do)
        use std::sync::atomic::Ordering::SeqCst;
        let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut b = BrepBuilder::new(Counting(count.clone()));
        let v = b.add_vertex(p3(0., 0., 0.));
        let mut brep = b.build().expect("one vertex builds");
        let after_build = count.load(SeqCst);
        brep.move_vertex(v, p3(1., 0., 0.));
        assert_eq!(
            count.load(SeqCst),
            after_build + usize::from(cfg!(debug_assertions))
        );
    }
}
