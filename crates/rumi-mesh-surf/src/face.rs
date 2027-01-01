//! Per-face constrained Delaunay triangulation in parameter space (spec E4-05, algorithm step 3).

use crate::Params;
use crate::edges::{CutEnd, EdgeCache};
use crate::refine::{UvScale, insert_uv};
use rumi_brep::query::{closest_point, surface_periods, turns, wrap_period};
use rumi_brep::{Brep, FaceId, LoopId, LoopKind, TrimKind};
use rumi_core::Error;
use rumi_core::tolerance::COINCIDENT;
use rumi_core::units::{Length, Param, Point3, Vector3};
use rumi_predicates::{Orientation, orient3d};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

/// One boundary point of a face before it is inserted: its unwrapped uv, its mesh node, and where it came from.
struct Pt {
    uv: [f64; 2],
    node: usize,
    origin: Origin,
}

/// A boundary point's source, for the message when two nodes share a uv: a pole's vertex index, an edge's
/// index and sample index, or a cut's sample index.
#[derive(Clone, Copy)]
enum Origin {
    Pole(usize),
    Sample(usize, usize),
    Cut(usize),
}

/// Triangulates `face` from the edge samples of its loops: each loop's samples become uv constraints, spade's
/// CDT triangulates them, and the faces between the outer loop and the holes are kept. A triangle is three
/// node ids of `cache`, wound counter-clockwise seen from the face's outward normal. Points are then
/// inserted inside the face until each triangle meets `params`' chord and angle (`refine`). A seam edge is two trims over
/// one sample list, so its nodes are shared; a singular trim (a pole) adds one point at the vertex's node, and a
/// triangle with two equal nodes is dropped. A face with two loops that turn once in one closed direction, opposite
/// ways (no seam edge), has them joined by a cut into one ring. A sized face with a pole is triangulated in a projected chart
/// instead (`chart::triangulate`, spec step 4).
///
/// A sample's uv is the pcurve at the edge parameter mapped linearly into the trim's domain, the map
/// `PcurveOnEdge` validates. Only a sample whose surface point misses its 3D point by more than the edge
/// tolerance (at least `BREP_DEFAULT`) is placed by closest-point inversion instead, and `Error::Failed` when
/// the inverted point is farther than that and the chord together: never a silent snap (spec E4-05 step 3).
///
/// # Errors
/// `Error::NotImplemented` for a trim without an edge that is not singular; `Error::Failed` when a curve or surface cannot be
/// evaluated, the CDT rejects a point, two different nodes sit at one uv, a loop crosses another constraint, the
/// face is over its insertion budget, its turning loops are not one `+1` and one `-1`, or there is no free cut (the line
/// from every start point of the `Outer` turning loop to the other rim's nearest sample meets a hole).
pub fn triangulate(
    brep: &Brep,
    face: FaceId,
    cache: &mut EdgeCache<'_>,
    params: &Params,
) -> Result<Vec<[usize; 3]>, Error> {
    let fail = |detail: String| Error::Failed {
        what: "mesh-surf face",
        detail: format!("face {}: {detail}", face.index()),
    };
    let f = brep.face(face);
    let surface = brep.surface(f.surface);
    // A closed direction stays unwrapped, so a loop across its domain end keeps its trims joined: each point
    // is moved by whole periods to the one nearest the loop's previous point (spec E4-05 step 3, Closed
    // surfaces). An open direction is clamped.
    let periods = surface_periods(brep, f, "mesh-surf face")?;
    let ((u0, u1), (v0, v1)) = surface.domains();
    let (lo, hi) = ([u0.value(), v0.value()], [u1.value(), v1.value()]);
    let fit = |uv: [f64; 2], prev: Option<[f64; 2]>| {
        [0, 1].map(|k| match (periods[k], prev) {
            (Some(p), Some(q)) => uv[k] + p.value() * ((q[k] - uv[k]) / p.value()).round(),
            (Some(_), None) => uv[k],
            (None, _) => uv[k].clamp(lo[k], hi[k]),
        })
    };
    // The surface point at an unwrapped uv.
    let eval = |u: f64, v: f64| {
        let w = wrap_period(periods, [Param::new(u), Param::new(v)], [u0, v0]);
        surface.evaluate(w[0], w[1])
    };
    // Each loop's points in travel order, as unwrapped uv with their mesh node and where they came from, and
    // their (u, v) box. They are inserted only once the outer ring's uv box has given the face's scale (step 4).
    // A loop's first point is moved by whole periods to the copy nearest `prev`, when given.
    type Ring = (Vec<Pt>, ([f64; 2], [f64; 2]));
    let build = |cache: &mut EdgeCache<'_>,
                 l: LoopId,
                 mut prev: Option<[f64; 2]>|
     -> Result<Ring, Error> {
        let mut ring: Vec<Pt> = Vec::new();
        let mut seen = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for &t in &brep.loop_(l).trims {
            let trim = brep.trim(t);
            let Some(eid) = trim.edge else {
                if trim.kind != TrimKind::Singular {
                    return Err(Error::NotImplemented {
                        what: "rumi-mesh-surf::face::triangulate trim without an edge that is not singular",
                    });
                }
                // A pole: its one point is the pcurve at the domain start, at the vertex's node; the constraint
                // to the next trim's first point is the pole's segment in uv.
                let Some(node) = cache.vertex_node(trim.vertices[0]) else {
                    return Err(fail("a pole's vertex has no node".to_string()));
                };
                let uv = brep
                    .curve2d(trim.curve)
                    .evaluate(trim.domain.0)
                    .map_err(|e| fail(format!("pcurve: {e}")))?;
                let raw = [uv.x.value(), uv.y.value()];
                let [pu, pv] = fit(raw, prev);
                // The pole's segment runs to the pcurve's end: the next point is placed against that, moved
                // by the same whole periods as the start.
                let end = brep
                    .curve2d(trim.curve)
                    .evaluate(trim.domain.1)
                    .map_err(|e| fail(format!("pcurve: {e}")))?;
                let end = [end.x.value(), end.y.value()];
                prev = Some([0, 1].map(|k| {
                    end[k]
                        + (if periods[k].is_some() {
                            [pu, pv][k] - raw[k]
                        } else {
                            0.0
                        })
                }));
                ring.push(Pt {
                    uv: [pu, pv],
                    node,
                    origin: Origin::Pole(trim.vertices[0].index()),
                });
                for k in 0..2 {
                    seen.0[k] = seen.0[k].min([pu, pv][k]);
                    seen.1[k] = seen.1[k].max([pu, pv][k]);
                }
                continue;
            };
            let edge = brep.edge(eid);
            let tol = edge
                .tolerance
                .length()
                .value()
                .max(rumi_core::tolerance::BREP_DEFAULT.length().value());
            let samples = cache.samples(eid)?;
            let (a, z) = (edge.domain.0.value(), edge.domain.1.value());
            let (ta, tz) = (trim.domain.0.value(), trim.domain.1.value());
            let pcurve = brep.curve2d(trim.curve);
            let n = samples.params.len();
            // Travel order; the last sample is the next trim's first.
            let order: Vec<usize> = if trim.reversed {
                (1..n).rev().collect()
            } else {
                (0..n - 1).collect()
            };
            for i in order {
                let s = (samples.params[i].value() - a) / (z - a);
                let tp = if trim.reversed {
                    tz - s * (tz - ta)
                } else {
                    ta + s * (tz - ta)
                };
                let uv = pcurve
                    .evaluate(Param::new(tp))
                    .map_err(|e| fail(format!("pcurve: {e}")))?;
                let guess = [uv.x.value(), uv.y.value()];
                let [mut u, mut v] = fit(guess, prev);
                let p = samples.points[i];
                // The distance in mm from the surface point at (u, v) to the sample's 3D point.
                let miss = |u: f64, v: f64| -> Result<f64, Error> {
                    let q = eval(u, v).map_err(|e| fail(format!("surface: {e}")))?;
                    Ok([
                        q.x.value() - p.x.value(),
                        q.y.value() - p.y.value(),
                        q.z.value() - p.z.value(),
                    ]
                    .iter()
                    .map(|d| d * d)
                    .sum::<f64>()
                    .sqrt())
                };
                if miss(u, v)? > tol {
                    let c = closest_point(brep, face, p)?;
                    [u, v] = fit(
                        [c.uv.0.value(), c.uv.1.value()],
                        Some(prev.unwrap_or(guess)),
                    );
                    let d = miss(u, v)?;
                    // An edge's tolerance is the largest distance over its own samples, so this one may be farther off (#2776
                    // cause 3). By the chord it may be: beside the edge the mesh is within the chord plus the tolerance
                    // (ADR-0093).
                    let chord = params.chord.length().value();
                    if d > tol + chord {
                        return Err(fail(format!(
                            "edge {} sample {i} is {d} mm off the face, past the tolerance {tol} mm and the chord {chord} mm",
                            eid.index()
                        )));
                    }
                }
                prev = Some([u, v]);
                ring.push(Pt {
                    uv: [u, v],
                    node: samples.nodes[i],
                    origin: Origin::Sample(eid.index(), i),
                });
                for k in 0..2 {
                    seen.0[k] = seen.0[k].min([u, v][k]);
                    seen.1[k] = seen.1[k].max([u, v][k]);
                }
            }
        }
        Ok((ring, seen))
    };
    // Two loops that turn once in one direction, opposite ways (a full-turn face with no seam edge), are
    // joined into one ring below.
    let turning: Vec<[i32; 2]> = if periods.iter().any(Option::is_some) {
        f.loops
            .iter()
            .map(|&l| turns(brep, l))
            .collect::<Result<_, _>>()?
    } else {
        vec![[0; 2]; f.loops.len()]
    };
    let pair = (0..2).find_map(|k| {
        let find = |n: i32| turning.iter().position(|t| t[k] == n && t[1 - k] == 0);
        match (find(1), find(-1), periods[k]) {
            // The cut starts at the `Outer` rim, whatever its place in `f.loops` (the `+1` loop when neither is).
            (Some(a), Some(b), Some(w)) => {
                let outer = |n: usize| brep.loop_(f.loops[n]).kind == LoopKind::Outer;
                let (ia, ib) = if outer(b) && !outer(a) {
                    (b, a)
                } else {
                    (a, b)
                };
                Some((k, ia, ib, w.value()))
            }
            _ => None,
        }
    });
    // As `mass::cut_term`: loops that turn are exactly one `+1` and one `-1`, or the face is failed.
    let turners = turning.iter().filter(|t| **t != [0; 2]).count();
    if turners > 0 && (turners != 2 || pair.is_none()) {
        return Err(fail(format!(
            "its turning loops {:?} are not two that turn once in one direction, in opposite senses",
            turning.iter().filter(|t| **t != [0; 2]).collect::<Vec<_>>()
        )));
    }
    let mut rings: Vec<Vec<Pt>> = Vec::new();
    // The (u, v) bounding box of the outer ring as unwrapped, whose centre seeds each hole loop.
    let mut outer_box: Option<([f64; 2], [f64; 2])> = None;
    let centre = |(a, b): ([f64; 2], [f64; 2])| [0, 1].map(|k| 0.5 * (a[k] + b[k]));
    if let Some((k, ia, ib, period)) = pair {
        let (ra, box_a) = build(cache, f.loops[ia], None)?;
        let (rb, _) = build(cache, f.loops[ib], None)?;
        let mut holes = Vec::new();
        for (n, &l) in f.loops.iter().enumerate() {
            if n != ia && n != ib {
                holes.push(build(cache, l, Some(centre(box_a)))?.0);
            }
        }
        let joined = join_rims(
            face,
            cache,
            Rims {
                k,
                period,
                turn: turning[ia][k],
            },
            (&ra, &rb),
            &holes,
        )?;
        let mut seen = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for q in &joined {
            for j in 0..2 {
                seen.0[j] = seen.0[j].min(q.uv[j]);
                seen.1[j] = seen.1[j].max(q.uv[j]);
            }
        }
        outer_box = Some(seen);
        rings.push(joined);
        // A hole is moved by whole periods to the copy in the joined ring's strip, by the centre of its box.
        for mut h in holes {
            let (lo, hi) = h
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                    (lo.min(q.uv[k]), hi.max(q.uv[k]))
                });
            let n = ((centre(seen)[k] - 0.5 * (lo + hi)) / period).round();
            for q in &mut h {
                q.uv[k] += n * period;
            }
            rings.push(h);
        }
    } else {
        for &l in &f.loops {
            let outer = brep.loop_(l).kind == LoopKind::Outer;
            // A hole loop's first point is moved by whole periods to the copy nearest the outer ring's centre
            // (spec E4-05 step 3, Closed surfaces); the outer loop starts unseeded.
            let seed = match outer_box {
                Some(b) if !outer => Some(centre(b)),
                _ => None,
            };
            let (ring, seen) = build(cache, l, seed)?;
            if outer && outer_box.is_none() && !ring.is_empty() {
                outer_box = Some(seen);
            }
            rings.push(ring);
        }
    }
    // Step 4, sized: a face with a pole is triangulated in a projected chart, not in (u, v), and so is a sphere face that
    // ends near one.
    if params.sizing.is_some() {
        let boundary: Vec<Vec<crate::chart::Boundary>> = rings
            .iter()
            .map(|r| {
                r.iter()
                    .map(|p| crate::chart::Boundary {
                        uv: p.uv,
                        node: p.node,
                        pole: matches!(p.origin, Origin::Pole(_)),
                    })
                    .collect()
            })
            .collect();
        if boundary.iter().flatten().any(|p| p.pole) {
            return crate::chart::triangulate(brep, face, &boundary, cache, params);
        }
        if let Some(tris) = crate::chart::near_a_pole(brep, face, &boundary, cache, params)? {
            return Ok(tris);
        }
    }
    // Step 4: the CDT runs in uv scaled by the mean |S_u| and |S_v| over the outer ring's box.
    let mut scale = match outer_box {
        Some(b) => UvScale::of_face(brep, face, b)?,
        None => UvScale::unscaled(brep, face)?,
    };
    let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> =
        ConstrainedDelaunayTriangulation::new();
    // The mesh node of each CDT vertex, by vertex index.
    let mut node_of: Vec<usize> = Vec::new();
    for pts in rings {
        let mut ring = Vec::with_capacity(pts.len());
        for pt in &pts {
            let [x, y] = scale.to_cdt(pt.uv);
            let h = insert_uv(&mut cdt, x, y).map_err(|e| fail(format!("insert: {e}")))?;
            // spade returns the existing vertex for an insert at a known uv: the nodes must agree.
            if h.index() >= node_of.len() {
                node_of.resize(h.index() + 1, pt.node);
            } else if node_of[h.index()] != pt.node {
                let at = match pt.origin {
                    Origin::Pole(v) => format!("pole vertex {v} (node {})", pt.node),
                    Origin::Sample(e, i) => format!("edge {e} sample {i} (node {})", pt.node),
                    Origin::Cut(i) => format!("cut sample {i} (node {})", pt.node),
                };
                return Err(fail(format!(
                    "{at} is at the uv of node {}",
                    node_of[h.index()]
                )));
            }
            ring.push(h);
        }
        for (k, &h) in ring.iter().enumerate() {
            let next = ring[(k + 1) % ring.len()];
            if h == next {
                continue;
            }
            if !cdt.can_add_constraint(h, next) {
                return Err(fail("a loop crosses another constraint".to_string()));
            }
            cdt.add_constraint(h, next);
        }
    }
    // The node count before the face adds any point: the insertion budget counts from here.
    let boundary = node_of.len();
    // Steps 5 and 6: sized, spade's area, step 6 and spade again until it adds nothing; else step 6 alone.
    crate::refine::run(
        brep,
        face,
        &mut cdt,
        &mut scale,
        &mut node_of,
        boundary,
        cache,
        params,
    )?;
    // A face that asked for a boundary piece to be split is discarded by the caller: no triangles, no flip pass.
    if cache.has_asks() {
        return Ok(Vec::new());
    }
    let mut tris = Vec::new();
    // The flip pass (sized only), on CDT vertex indices: a pole sliver takes no part, and the loop's segments
    // (boundary pieces, seam pieces) are the CDT's constraint edges.
    let kept = crate::refine::kept(&mut cdt);
    let kept = crate::refine::flip_pass(brep, face, &cdt, kept, &node_of, cache, params)?;
    for [a, b, c] in kept.into_iter().map(|t| t.map(|v| node_of[v])) {
        // A pole sliver: two corners at the pole's one node, so its other two edges coincide in 3D.
        if a == b || b == c || a == c {
            continue;
        }
        tris.push(if f.reversed { [a, c, b] } else { [a, b, c] });
    }
    Ok(tris)
}

/// Which closed direction the joined rims turn in, its period, and how many periods the first rim turns (`+1` or `-1`).
struct Rims {
    k: usize,
    period: f64,
    turn: i32,
}

/// The side of `p` of the line `a` to `b` in uv, exact: `orient3d` of the points lifted to `z = 0` and `p` lifted
/// to `z = 1` (there is no `orient2d`), counter-clockwise `a`, `b`, `p` positive.
fn side(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> Orientation {
    let lift = |q: [f64; 2], z: f64| Point3 {
        x: Length::new(q[0]),
        y: Length::new(q[1]),
        z: Length::new(z),
    };
    orient3d(lift(a, 0.0), lift(b, 0.0), lift(p, 0.0), lift(p, 1.0))
}

/// Whether the segments `p q` and `r s` share a point: they cross, or one touches the other (a collinear overlap included).
fn meets(p: [f64; 2], q: [f64; 2], r: [f64; 2], s: [f64; 2]) -> bool {
    // `x`, known collinear with `a b`, lies between its ends.
    let within = |a: [f64; 2], b: [f64; 2], x: [f64; 2]| {
        (0..2).all(|k| x[k] >= a[k].min(b[k]) && x[k] <= a[k].max(b[k]))
    };
    let (o1, o2, o3, o4) = (side(p, q, r), side(p, q, s), side(r, s, p), side(r, s, q));
    let opposite =
        |a: Orientation, b: Orientation| a != Orientation::Zero && b != Orientation::Zero && a != b;
    (opposite(o1, o2) && opposite(o3, o4))
        || (o1 == Orientation::Zero && within(p, q, r))
        || (o2 == Orientation::Zero && within(p, q, s))
        || (o3 == Orientation::Zero && within(r, s, p))
        || (o4 == Orientation::Zero && within(r, s, q))
}

/// Whether the segment `a c` meets the hole `ring` (closed) at any of its copies a whole `period` apart in
/// direction `k`.
fn crosses(ring: &[Pt], k: usize, period: f64, a: [f64; 2], c: [f64; 2]) -> bool {
    let (lo, hi) = ring
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
            (lo.min(q.uv[k]), hi.max(q.uv[k]))
        });
    let (slo, shi) = (a[k].min(c[k]), a[k].max(c[k]));
    let (first, last) = (
        ((slo - hi) / period).ceil() as i64,
        ((shi - lo) / period).floor() as i64,
    );
    (first..=last).any(|n| {
        let at = |q: &Pt| {
            let mut uv = q.uv;
            uv[k] += n as f64 * period;
            uv
        };
        (0..ring.len()).any(|i| meets(a, c, at(&ring[i]), at(&ring[(i + 1) % ring.len()])))
    })
}

/// A turning rim of a face, to test a cut against: its nodes, the shift from its last node on to its first, a whole
/// period, and at each node the lengths `(|S_u|, |S_v|)`, mm per unit of `u` and of `v`.
struct RimTest<'a> {
    rim: &'a [Pt],
    close: [f64; 2],
    scale: Vec<[f64; 2]>,
}

impl RimTest<'_> {
    /// Whether the cut from `a` to `c` meets the rim, at any of its copies a whole `period` apart in direction `k`,
    /// anywhere but at the cut's two end nodes `ends` (spec E4-05, step 3, "The cut"; CR #3428): it crosses or touches one
    /// of the rim's segments that holds neither end, or passes within `COINCIDENT` of another node, in mm: the `(u, v)`
    /// difference scaled to length on the surface at that node. A segment at an end can meet the cut again only along
    /// it, which its other node shows.
    fn meets(&self, k: usize, period: f64, a: [f64; 2], c: [f64; 2], ends: [usize; 2]) -> bool {
        let (slo, shi) = (a[k].min(c[k]), a[k].max(c[k]));
        // The whole periods that can bring a stretch `lo..hi` of the rim onto the cut's, one more each way for a node
        // a hair outside it.
        let copies = |lo: f64, hi: f64| {
            let first = ((slo - hi) / period).ceil() as i64 - 1;
            let last = ((shi - lo) / period).floor() as i64 + 1;
            (first..=last).map(|n| n as f64 * period)
        };
        let shifted = |mut uv: [f64; 2], by: f64| {
            uv[k] += by;
            uv
        };
        let n = self.rim.len();
        (0..n).any(|i| {
            let q = &self.rim[i];
            if !ends.contains(&q.node) {
                let on = |by| {
                    distance(shifted(q.uv, by), a, c, self.scale[i]) <= COINCIDENT.length().value()
                };
                if copies(q.uv[k], q.uv[k]).any(on) {
                    return true;
                }
            }
            let r = &self.rim[(i + 1) % n];
            if ends.contains(&q.node) || ends.contains(&r.node) {
                return false;
            }
            let to = if i + 1 == n {
                [r.uv[0] + self.close[0], r.uv[1] + self.close[1]]
            } else {
                r.uv
            };
            copies(q.uv[k].min(to[k]), q.uv[k].max(to[k]))
                .any(|by| meets(a, c, shifted(q.uv, by), shifted(to, by)))
        })
    }
}

/// The lengths `(|S_u|, |S_v|)` of the face's surface at each of `pts`.
///
/// # Errors
/// `Error::Failed` when the surface cannot be evaluated.
fn lengths(brep: &Brep, face: FaceId, pts: &[Pt]) -> Result<Vec<[f64; 2]>, Error> {
    let f = brep.face(face);
    let surface = brep.surface(f.surface);
    let periods = surface_periods(brep, f, "mesh-surf face")?;
    let ((u0, u1), (v0, v1)) = surface.domains();
    let norm = |v: &Vector3| v.x.value().hypot(v.y.value()).hypot(v.z.value());
    pts.iter()
        .map(|q| {
            let w = wrap_period(periods, q.uv.map(Param::new), [u0, v0]);
            // An open direction is clamped to the domain, as the boundary uv is.
            let u = w[0].value().clamp(u0.value(), u1.value());
            let v = w[1].value().clamp(v0.value(), v1.value());
            let d = surface
                .partials(Param::new(u), Param::new(v), 1)
                .map_err(|e| Error::Failed {
                    what: "mesh-surf face",
                    detail: format!("face {}: surface: {e}", face.index()),
                })?;
            Ok([norm(&d[1]), norm(&d[2])])
        })
        .collect()
}

/// The distance in mm of `q` from the segment `a c`, all in `(u, v)`, with `scale` the mm per unit of each.
fn distance(q: [f64; 2], a: [f64; 2], c: [f64; 2], scale: [f64; 2]) -> f64 {
    let mm = |p: [f64; 2]| [0, 1].map(|d| (p[d] - a[d]) * scale[d]);
    let (q, c) = (mm(q), mm(c));
    let len2 = c[0] * c[0] + c[1] * c[1];
    let t = if len2 > 0.0 {
        ((q[0] * c[0] + q[1] * c[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (q[0] - t * c[0]).hypot(q[1] - t * c[1])
}

/// The one closed ring of a face with two turning rims `a` (the `Outer` one) and `b` (opposite ways, in direction
/// `rims.k`): `a` from its start `a0`, then the cut a period on, then `b` from the cut's end all the way round, then
/// the cut back. The cut is the line in uv from the first start of `a` (`a0` first, the next points after it) to the
/// point of `b` nearest it in `u` modulo the period (spec E4-05), moved by whole periods to the copy nearest the start, that meets no hole of `holes`
/// at any of its periods, and neither rim but at its own two ends ([`RimTest::meets`]). Its samples are the face's cut in `cache` ([`EdgeCache::cut`]), so both copies share the
/// nodes. A cut the cache already holds is the one used, whatever starts it.
///
/// # Errors
/// `Error::Failed` when every start's line meets a hole or a rim, the surface cannot be evaluated or the cut cannot be sampled.
fn join_rims(
    face: FaceId,
    cache: &mut EdgeCache<'_>,
    rims: Rims,
    (a, b): (&[Pt], &[Pt]),
    holes: &[Vec<Pt>],
) -> Result<Vec<Pt>, Error> {
    let Rims { k, period, turn } = rims;
    let fail = |detail: String| Error::Failed {
        what: "mesh-surf face",
        detail: format!("face {}: {detail}", face.index()),
    };
    // `c` moved by whole periods in `k` to the copy nearest `from`.
    let near = |c: [f64; 2], from: [f64; 2]| {
        let mut c = c;
        c[k] += period * ((from[k] - c[k]) / period).round();
        c
    };
    let ends = |i: usize, j: usize| {
        let uv = a[i].uv;
        [
            CutEnd {
                node: a[i].node,
                uv,
            },
            CutEnd {
                node: b[j].node,
                uv: near(b[j].uv, uv),
            },
        ]
    };
    // A cut held already is the one used: no rim evaluation or start search.
    let samples = if let Some(held) = cache.held_cut(face) {
        held.clone()
    } else {
        // `a` turns `turn` periods from its first node round to it again, and `b` the other way.
        let rim = |rim, turns: i32| -> Result<RimTest<'_>, Error> {
            let mut close = [0.0; 2];
            close[k] = f64::from(turns) * period;
            Ok(RimTest {
                rim,
                close,
                scale: lengths(cache.brep, face, rim)?,
            })
        };
        let rims = [rim(a, turn)?, rim(b, -turn)?];
        let mut chosen = None;
        for (i, start) in a.iter().enumerate() {
            // The distance in `k` to the copy of `q` nearest the start, whole periods apart.
            let gap = |q: &Pt| (near(q.uv, start.uv)[k] - start.uv[k]).abs();
            let j = (0..b.len())
                .min_by(|&x, &y| gap(&b[x]).total_cmp(&gap(&b[y])))
                .ok_or_else(|| fail("a rim has no points".to_string()))?;
            let c = near(b[j].uv, start.uv);
            let ends = [start.node, b[j].node];
            if !holes.iter().any(|h| crosses(h, k, period, start.uv, c))
                && !rims.iter().any(|r| r.meets(k, period, start.uv, c, ends))
            {
                chosen = Some((i, j));
                break;
            }
        }
        let Some((i, j)) = chosen else {
            return Err(fail(
                "no free cut: the line from every point of the first rim to the second meets a hole or a rim"
                    .to_string(),
            ));
        };
        cache.cut(face, ends(i, j))?.clone()
    };
    // A cut made earlier (a rim split since) keeps its ends: find them among the rims' points by node.
    let find = |ring: &[Pt], node: usize| {
        ring.iter()
            .position(|q| q.node == node)
            .ok_or_else(|| fail(format!("the cut's end node {node} is not on a rim")))
    };
    let last = samples.nodes.len() - 1;
    let (i, j) = (find(a, samples.nodes[0])?, find(b, samples.nodes[last])?);
    let [CutEnd { uv: from, .. }, CutEnd { uv: to, .. }] = ends(i, j);
    let turned = f64::from(turn) * period;
    let shifted = |mut uv: [f64; 2], by: f64| {
        uv[k] += by;
        uv
    };
    let on_cut = |t: f64| [0, 1].map(|d| from[d] + (to[d] - from[d]) * t);
    let mut out = Vec::new();
    for t in 0..a.len() {
        let q = &a[(i + t) % a.len()];
        let by = if i + t >= a.len() { turned } else { 0.0 };
        out.push(Pt {
            uv: shifted(q.uv, by),
            node: q.node,
            origin: q.origin,
        });
    }
    out.push(Pt {
        uv: shifted(from, turned),
        node: a[i].node,
        origin: a[i].origin,
    });
    for m in 1..last {
        out.push(Pt {
            uv: shifted(on_cut(samples.params[m].value()), turned),
            node: samples.nodes[m],
            origin: Origin::Cut(m),
        });
    }
    let moved = to[k] - b[j].uv[k];
    for t in 0..b.len() {
        let q = &b[(j + t) % b.len()];
        let by = moved + if j + t >= b.len() { 0.0 } else { turned };
        out.push(Pt {
            uv: shifted(q.uv, by),
            node: q.node,
            origin: q.origin,
        });
    }
    out.push(Pt {
        uv: to,
        node: b[j].node,
        origin: b[j].origin,
    });
    for m in (1..last).rev() {
        out.push(Pt {
            uv: on_cut(samples.params[m].value()),
            node: samples.nodes[m],
            origin: Origin::Cut(m),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refine::Cdt;
    use rumi_brep::{BrepBuilder, BrepError, LoopKind, NoChecker, TrimInput, TrimKind, VertexId};
    use rumi_core::units::{Length, Param, Point2, Point3, Ratio};
    use rumi_nurbs::{Curve2D, Curve3D, Surface};
    use std::f64::consts::{FRAC_PI_2, TAU};

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// oracle: spec spade 2.15.1, `InsertionError::TooSmall`: a nonzero coordinate under `MIN_ALLOWED_VALUE`.
    /// A fitted pcurve along a domain edge evaluates to 1.19e-58 where the exact value is 0 (triplet face 5).
    #[test]
    fn a_sub_minimum_uv_coordinate_inserts() {
        let mut cdt = Cdt::new();
        let h = insert_uv(&mut cdt, 1.2920420609627106, 1.1916896226341108e-58).unwrap();
        assert_eq!(cdt.vertex(h).position().y, 0.0);
        // The same point again is the same vertex.
        assert_eq!(insert_uv(&mut cdt, 1.2920420609627106, 0.0).unwrap(), h);
    }

    fn knots() -> Vec<Param> {
        vec![
            Param::new(0.0),
            Param::new(0.0),
            Param::new(1.0),
            Param::new(1.0),
        ]
    }

    /// The plane z = 0 over 0..10 mm in x and y, as a bilinear patch on the unit parameter square (uv = xy / 10),
    /// with one outer loop and one inner loop, each a polygon given in mm in its travel direction.
    fn plane_face(
        reversed: bool,
        outer: &[[f64; 2]],
        inner: &[[f64; 2]],
        lift: f64,
    ) -> (Brep, FaceId) {
        plane_face_over(reversed, outer, inner, lift, 0.0)
    }

    /// `plane_face`, with the first outer edge's pcurve fitted `over` below the domain (v = -over), as an
    /// exported pcurve can be.
    fn plane_face_over(
        reversed: bool,
        outer: &[[f64; 2]],
        inner: &[[f64; 2]],
        lift: f64,
        over: f64,
    ) -> (Brep, FaceId) {
        try_plane_face_over(reversed, outer, inner, lift, over).unwrap()
    }

    /// `plane_face_over`, with `build()`'s refusal returned instead of unwrapped.
    fn try_plane_face_over(
        reversed: bool,
        outer: &[[f64; 2]],
        inner: &[[f64; 2]],
        lift: f64,
        over: f64,
    ) -> Result<(Brep, FaceId), BrepError> {
        let mut b = BrepBuilder::new(NoChecker);
        let net = vec![
            vec![p3(0., 0., 0.), p3(0., 10., 0.)],
            vec![p3(10., 0., 0.), p3(10., 10., 0.)],
        ];
        let s = b.add_surface(
            Surface::new(1, 1, knots(), knots(), net, None::<Vec<Vec<Ratio>>>).unwrap(),
        );
        let mut loops = Vec::new();
        for (kind, poly) in [(LoopKind::Outer, outer), (LoopKind::Inner, inner)] {
            let vs: Vec<VertexId> = poly
                .iter()
                .map(|p| b.add_vertex(p3(p[0], p[1], 0.)))
                .collect();
            let mut trims = Vec::new();
            for i in 0..poly.len() {
                let (j, a, z) = ((i + 1) % poly.len(), poly[i], poly[(i + 1) % poly.len()]);
                // The first outer edge is a quadratic whose middle control point is `lift` mm off the face: the
                // ends stay on it (the builder checks only those), the middle bulges.
                let (degree, k, net) = if kind == LoopKind::Outer && i == 0 {
                    let k = [0., 0., 0., 1., 1., 1.].map(Param::new).to_vec();
                    let m = p3((a[0] + z[0]) / 2., (a[1] + z[1]) / 2., lift);
                    (2, k, vec![p3(a[0], a[1], 0.), m, p3(z[0], z[1], 0.)])
                } else {
                    (1, knots(), vec![p3(a[0], a[1], 0.), p3(z[0], z[1], 0.)])
                };
                let c3 = b.add_curve3d(Curve3D::new(degree, k, net, None).unwrap());
                let shift = if kind == LoopKind::Outer && i == 0 {
                    over
                } else {
                    0.0
                };
                let uv = |q: [f64; 2]| Point2 {
                    x: Length::new(q[0] / 10.0),
                    y: Length::new(q[1] / 10.0 - shift),
                };
                let c2 = b.add_curve2d(Curve2D::new(1, knots(), vec![uv(a), uv(z)], None).unwrap());
                let e = b.add_edge(c3, (Param::new(0.0), Param::new(1.0)), [vs[i], vs[j]]);
                trims.push(b.add_trim(TrimInput {
                    edge: Some(e),
                    vertices: [vs[i], vs[j]],
                    reversed: false,
                    kind: None,
                    curve: c2,
                    domain: (Param::new(0.0), Param::new(1.0)),
                }));
            }
            loops.push(b.add_loop(kind, trims));
        }
        let f = b.add_face(s, reversed, loops, None);
        Ok((b.build()?, f))
    }

    /// The signed area of the triangles in the xy plane, in mm^2, and the area of their absolute values.
    fn areas(cache: &EdgeCache<'_>, tris: &[[usize; 3]]) -> (f64, f64) {
        let p = cache.positions();
        let xy = |i: usize| [p[i].x.value(), p[i].y.value()];
        let (mut signed, mut abs) = (0.0, 0.0);
        for t in tris {
            let (a, b, c) = (xy(t[0]), xy(t[1]), xy(t[2]));
            let two = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            signed += 0.5 * two;
            abs += 0.5 * two.abs();
        }
        (signed, abs)
    }

    fn run(reversed: bool) -> (f64, f64, usize) {
        let outer = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]];
        let inner = [[3., 3.], [3., 7.], [7., 7.], [7., 3.]];
        let (brep, f) = plane_face(reversed, &outer, &inner, 0.0);
        let verts: Vec<VertexId> = (0..8)
            .map(|i| {
                brep.edge(
                    brep.trim(brep.loop_(brep.face(f).loops[i / 4]).trims[i % 4])
                        .edge
                        .unwrap(),
                )
                .vertices[0]
            })
            .collect();
        let mut cache = EdgeCache::new(&brep, verts, &Params::default());
        let tris = triangulate(&brep, f, &mut cache, &Params::default()).unwrap();
        let (s, a) = areas(&cache, &tris);
        (s, a, tris.len())
    }

    /// An area bound in mm^2: the total boundary length (40 + 16 mm) times `COINCIDENT`, since a boundary
    /// point off by `COINCIDENT` moves the area by at most that much per unit of boundary.
    fn area_tol() -> f64 {
        56.0 * rumi_core::tolerance::COINCIDENT.length().value()
    }

    #[test]
    fn a_square_with_a_square_hole_has_area_outer_minus_hole() {
        // oracle: closed form, 10 x 10 minus 4 x 4 = 84 mm^2; the plane's normal is +Z, so the signed area is positive
        let (signed, abs, n) = run(false);
        assert!((abs - 84.0).abs() < area_tol(), "area {abs}");
        assert!((signed - 84.0).abs() < area_tol(), "signed {signed}");
        assert_eq!(n, 8);
    }

    #[test]
    fn a_reversed_face_has_its_triangles_wound_the_other_way() {
        let (signed, abs, _) = run(true);
        assert!((abs - 84.0).abs() < area_tol(), "area {abs}");
        assert!((signed + 84.0).abs() < area_tol(), "signed {signed}");
    }

    #[test]
    fn an_edge_sample_off_the_face_beyond_the_tolerance_is_failed_not_snapped() {
        // oracle: the first outer edge bulges 0.25 mm off the plane at its middle (a quadratic with its middle
        // control point 0.5 mm up), far past the import ceiling (1e-3 mm): `build()` measures the edge-to-face
        // gap and refuses it, so no mesher sees an off-face edge (#1156)
        let outer = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]];
        let inner = [[3., 3.], [3., 7.], [7., 7.], [7., 3.]];
        let err = try_plane_face_over(false, &outer, &inner, 0.5, 0.0).unwrap_err();
        assert!(
            matches!(&err, BrepError::ToleranceAboveCeiling { entity, .. } if *entity == "edge"),
            "{err:?}"
        );
    }

    #[test]
    fn an_edge_pcurve_just_past_the_domain_is_kept_inside_it() {
        // oracle: closed form, the plane maps (u, v) to (10 u, 10 v, 0) on [0, 1]^2, so the bottom edge's
        // pcurve at v = -1e-8 is 1e-7 mm below the domain, inside the edge tolerance (BREP_DEFAULT, 1e-6 mm);
        // every CDT uv must be in [0, 1]
        let outer = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]];
        let (brep, f) = plane_face_over(
            false,
            &outer,
            &[[3., 3.], [3., 7.], [7., 7.], [7., 3.]],
            0.0,
            1e-8,
        );
        let verts: Vec<VertexId> = (0..8)
            .map(|i| {
                brep.edge(
                    brep.trim(brep.loop_(brep.face(f).loops[i / 4]).trims[i % 4])
                        .edge
                        .unwrap(),
                )
                .vertices[0]
            })
            .collect();
        let mut cache = EdgeCache::new(&brep, verts, &Params::default());
        let tris = triangulate(&brep, f, &mut cache, &Params::default()).unwrap();
        assert!(!tris.is_empty());
        for t in tris.iter().flatten() {
            let p = cache.positions()[*t];
            assert!(
                (0.0..=10.0).contains(&p.x.value()) && (0.0..=10.0).contains(&p.y.value()),
                "node {t} at {p:?}"
            );
        }
    }

    #[test]
    fn two_different_nodes_at_one_uv_are_failed() {
        // oracle: the inner triangle's first vertex is a second B-rep vertex at the outer square's corner (0, 0),
        // so two nodes land on one uv
        let outer = [[0., 0.], [10., 0.], [10., 10.], [0., 10.]];
        let inner = [[0., 0.], [4., 1.], [1., 4.]];
        let (brep, f) = plane_face(false, &outer, &inner, 0.0);
        let verts: Vec<VertexId> = (0..7)
            .map(|i| {
                let (l, k) = if i < 4 { (0, i) } else { (1, i - 4) };
                brep.edge(
                    brep.trim(brep.loop_(brep.face(f).loops[l]).trims[k])
                        .edge
                        .unwrap(),
                )
                .vertices[0]
            })
            .collect();
        let mut cache = EdgeCache::new(&brep, verts, &Params::default());
        let err = triangulate(&brep, f, &mut cache, &Params::default()).unwrap_err();
        assert!(
            matches!(&err, Error::Failed { detail, .. } if detail.contains("is at the uv of node")),
            "{err:?}"
        );
    }

    /// A radius 10, height 12 mm cylinder band with no seam edge: the bottom rim (`v = 0`) turns `+1` from `u = 0`, the
    /// top rim (`v = 12`) turns `-1` from `u = pi/2 + 2 pi`; with `hole`, a clockwise rectangle over `u` in the
    /// first pair (multiples of pi/2) and `v` in the second, each edge one trim, its arcs quarter turns.
    fn seam_free_cylinder(hole: Option<([f64; 2], [f64; 2])>) -> (Brep, FaceId) {
        seam_free_cylinder_with(hole, false, false)
    }

    /// `seam_free_cylinder`, and with `third` a further `+1` rim loop at `v = 6`, a third turning loop, and with
    /// `outer_last` the loops listed in the reverse order (the `Outer` rim after the `Inner` one).
    fn seam_free_cylinder_with(
        hole: Option<([f64; 2], [f64; 2])>,
        third: bool,
        outer_last: bool,
    ) -> (Brep, FaceId) {
        use rumi_core::units::Vector3;
        use rumi_nurbs::{Frame, circle_arc_3d, cylinder_patch};
        let (r, h) = (10.0, 12.0);
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let dir = |x: f64, y: f64, z: f64| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let frame = Frame {
            origin: p3(0., 0., 0.),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let surf = cylinder_patch(
            &frame,
            Length::new(r),
            (p(0.), p(TAU)),
            (Length::new(0.), Length::new(h)),
        )
        .unwrap();
        let at = |u: f64, v: f64| surf.evaluate(p(u.rem_euclid(TAU)), p(v)).unwrap();
        let sid = b.add_surface(surf.clone());
        // An arc of the circle of constant `v`, counter-clockwise from angle `from` over `sweep`.
        let arc = |b: &mut BrepBuilder, from: f64, sweep: f64, v: f64| {
            let f = Frame {
                origin: p3(0., 0., v),
                x_axis: dir(from.cos(), from.sin(), 0.),
                z_axis: dir(0., 0., 1.),
            };
            b.add_curve3d(circle_arc_3d(&f, Length::new(r), p(0.), p(sweep)).unwrap())
        };
        let line2 = |b: &mut BrepBuilder, a: [f64; 2], z: [f64; 2]| {
            let q = |v: [f64; 2]| Point2 {
                x: Length::new(v[0]),
                y: Length::new(v[1]),
            };
            b.add_curve2d(Curve2D::new(1, knots(), vec![q(a), q(z)], None).unwrap())
        };
        let trim = |edge, vertices, reversed, curve| TrimInput {
            edge: Some(edge),
            vertices,
            reversed,
            kind: None,
            curve,
            domain: (p(0.), p(1.)),
        };
        let mut loops = Vec::new();
        let mut rims = vec![(0.0, 0.0, false), (FRAC_PI_2 + TAU, h, true)];
        if third {
            rims.push((0.0, 0.5 * h, false));
        }
        for (u, v, down) in rims {
            let c3 = arc(&mut b, u, TAU, v);
            let vx = b.add_vertex(at(u, v));
            let e = b.add_edge(c3, (p(0.), p(TAU)), [vx, vx]);
            let end = if down { u - TAU } else { u + TAU };
            let c2 = line2(&mut b, [u, v], [end, v]);
            let t = b.add_trim(trim(e, [vx, vx], down, c2));
            let kind = if down {
                LoopKind::Inner
            } else {
                LoopKind::Outer
            };
            loops.push(b.add_loop(kind, vec![t]));
        }
        if let Some(([u0, u1], [v0, v1])) = hole {
            let mut trims = Vec::new();
            // One trim over an edge made from the lower-left end `lo` to `hi` (a line, or an arc when the
            // heights agree), travelled from `from` to `to`.
            let mut piece = |b: &mut BrepBuilder, lo: [f64; 2], hi: [f64; 2], from: [f64; 2]| {
                let reversed = from != lo;
                let to = if reversed { lo } else { hi };
                let (c3, dom) = if lo[1] == hi[1] {
                    (
                        arc(b, lo[0], hi[0] - lo[0], lo[1]),
                        (p(0.), p(hi[0] - lo[0])),
                    )
                } else {
                    let (a, z) = (at(lo[0], lo[1]), at(hi[0], hi[1]));
                    let c = Curve3D::new(1, knots(), vec![a, z], None).unwrap();
                    (b.add_curve3d(c), (p(0.), p(1.)))
                };
                let vs = [
                    b.add_vertex(at(lo[0], lo[1])),
                    b.add_vertex(at(hi[0], hi[1])),
                ];
                let e = b.add_edge(c3, dom, vs);
                let c2 = line2(b, from, to);
                let vertices = if reversed { [vs[1], vs[0]] } else { vs };
                trims.push(b.add_trim(trim(e, vertices, reversed, c2)));
            };
            // The arcs are quarter turns, so each edge's parameter is the surface's.
            let n = ((u1 - u0) / FRAC_PI_2).round() as usize;
            let step = |i: usize| u0 + FRAC_PI_2 * i as f64;
            piece(&mut b, [u0, v0], [u0, v1], [u0, v0]);
            for i in 0..n {
                piece(&mut b, [step(i), v1], [step(i + 1), v1], [step(i), v1]);
            }
            piece(&mut b, [u1, v0], [u1, v1], [u1, v1]);
            for i in (0..n).rev() {
                piece(&mut b, [step(i), v0], [step(i + 1), v0], [step(i + 1), v0]);
            }
            loops.push(b.add_loop(LoopKind::Inner, trims));
        }
        if outer_last {
            loops.reverse();
        }
        let f = b.add_face(sid, false, loops, None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        (b.build().unwrap(), f)
    }

    /// A radius 10 mm sphere cap above latitude `lat0`, with no seam edge: its rim turns `+1` as one trim, and
    /// its pole is a loop of one `Singular` trim turning `-1`.
    fn pole_cap(lat0: f64) -> (Brep, FaceId) {
        use rumi_core::units::Vector3;
        use rumi_nurbs::{Frame, circle_arc_3d, sphere_patch};
        let r = 10.0;
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let dir = |x: f64, y: f64, z: f64| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let frame = Frame {
            origin: p3(0., 0., 0.),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let sid = b.add_surface(
            sphere_patch(
                &frame,
                Length::new(r),
                (p(0.), p(TAU)),
                (p(lat0), p(FRAC_PI_2)),
            )
            .unwrap(),
        );
        let uv = |u: f64, v: f64| Point2 {
            x: Length::new(u),
            y: Length::new(v),
        };
        let mut line = |a: [f64; 2], z: [f64; 2]| {
            b.add_curve2d(
                Curve2D::new(1, knots(), vec![uv(a[0], a[1]), uv(z[0], z[1])], None).unwrap(),
            )
        };
        let (c_rim, c_pole) = (
            line([0., lat0], [TAU, lat0]),
            line([TAU, FRAC_PI_2], [0., FRAC_PI_2]),
        );
        let rim_frame = Frame {
            origin: p3(0., 0., r * lat0.sin()),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let c3 = b.add_curve3d(
            circle_arc_3d(&rim_frame, Length::new(r * lat0.cos()), p(0.), p(TAU)).unwrap(),
        );
        let vr = b.add_vertex(p3(r * lat0.cos(), 0., r * lat0.sin()));
        let vp = b.add_vertex(p3(0., 0., r));
        let e = b.add_edge(c3, (p(0.), p(TAU)), [vr, vr]);
        let mk = |edge, v, kind, curve| TrimInput {
            edge,
            vertices: [v, v],
            reversed: false,
            kind,
            curve,
            domain: (p(0.), p(1.)),
        };
        let t_rim = b.add_trim(mk(Some(e), vr, None, c_rim));
        let t_pole = b.add_trim(mk(None, vp, Some(TrimKind::Singular), c_pole));
        let l_rim = b.add_loop(LoopKind::Outer, vec![t_rim]);
        let l_pole = b.add_loop(LoopKind::Inner, vec![t_pole]);
        let f = b.add_face(sid, false, vec![l_rim, l_pole], None);
        let sh = b.add_shell(vec![f], 0);
        b.add_solid(vec![sh]);
        (b.build().unwrap(), f)
    }

    /// oracle: closed form. The cap of a radius 10 mm sphere above latitude 60 degrees has area 2 pi r^2 (1 - sin 60);
    /// the pole's node is a corner of the mesh.
    #[test]
    fn a_pole_loop_meshes() {
        let params = Params::default();
        let (brep, f) = pole_cap(60f64.to_radians());
        let vs: Vec<VertexId> = brep
            .face(f)
            .loops
            .iter()
            .flat_map(|&l| brep.loop_(l).trims.clone())
            .flat_map(|t| crate::trim_vertices(&brep, t))
            .collect();
        let mut cache = EdgeCache::new(&brep, vs, &params);
        let tris = triangulate(&brep, f, &mut cache, &params).unwrap();
        let (area, _, ok) = mesh_facts(&cache, &tris);
        let exact = TAU * 100.0 * (1.0 - 60f64.to_radians().sin());
        assert!(within_chord(area, exact), "{area} against {exact}");
        assert!(ok);
        let pole = brep
            .trim(brep.loop_(brep.face(f).loops[1]).trims[0])
            .vertices[0];
        let node = cache.vertex_node(pole).unwrap();
        assert!(tris.iter().any(|t| t.contains(&node)));
    }

    /// The area of `tris` in mm^2, and whether each edge is used once or twice with no directed edge twice.
    fn mesh_facts(cache: &EdgeCache<'_>, tris: &[[usize; 3]]) -> (f64, usize, bool) {
        let p = cache.positions();
        let v = |i: usize| [p[i].x.value(), p[i].y.value(), p[i].z.value()];
        let mut area = 0.0;
        let mut directed = std::collections::BTreeSet::new();
        let mut uses = std::collections::BTreeMap::new();
        let mut ok = true;
        for t in tris {
            let (a, b, c) = (v(t[0]), v(t[1]), v(t[2]));
            let (d, e) = (
                [0, 1, 2].map(|k| b[k] - a[k]),
                [0, 1, 2].map(|k| c[k] - a[k]),
            );
            let x = [
                d[1] * e[2] - d[2] * e[1],
                d[2] * e[0] - d[0] * e[2],
                d[0] * e[1] - d[1] * e[0],
            ];
            area += 0.5 * x.iter().map(|q| q * q).sum::<f64>().sqrt();
            for k in 0..3 {
                let (i, j) = (t[k], t[(k + 1) % 3]);
                ok &= directed.insert((i, j));
                *uses.entry((i.min(j), i.max(j))).or_insert(0) += 1;
            }
        }
        ok &= uses.values().all(|&n| n <= 2);
        (area, uses.values().filter(|&&n| n == 1).count(), ok)
    }

    /// The cylinder band meshed with `params`: its area, its once-used edges (the rims' pieces, and a hole's), and
    /// whether the edge counts are sound.
    fn mesh_band(hole: Option<([f64; 2], [f64; 2])>, params: &Params) -> (f64, usize, bool, usize) {
        let (brep, f) = seam_free_cylinder(hole);
        let vs: Vec<VertexId> = brep.edges().iter().flat_map(|e| e.vertices).collect();
        let mut cache = EdgeCache::new(&brep, vs, params);
        let mut tris = triangulate(&brep, f, &mut cache, params).unwrap();
        // A face that asks for a piece to be split is redone after the split, as `mesh` does.
        while cache.has_asks() {
            for piece in cache.take_asks() {
                cache.split_piece(piece).unwrap();
            }
            tris = triangulate(&brep, f, &mut cache, params).unwrap();
        }
        let mut pieces = 0;
        for &l in &brep.face(f).loops {
            for &t in &brep.loop_(l).trims {
                let e = brep.trim(t).edge.unwrap();
                pieces += cache.samples(e).unwrap().nodes.len() - 1;
            }
        }
        let (area, free, ok) = mesh_facts(&cache, &tris);
        (area, free, ok, pieces)
    }

    fn within_chord(area: f64, exact: f64) -> bool {
        (area - exact).abs() <= rumi_core::tolerance::MESH_OCCT_REL.ratio().value() * exact
    }

    /// oracle: closed form. The lateral area of a radius 10, height 12 mm cylinder is 2 pi 10 12; every edge but the
    /// two rims' pieces joins two triangles, and the cut's nodes are shared by both sides.
    #[test]
    fn a_seam_free_cylinder_meshes() {
        let (area, free, ok, pieces) = mesh_band(None, &Params::default());
        assert!(within_chord(area, std::f64::consts::TAU * 120.0), "{area}");
        assert_eq!(free, pieces);
        assert!(ok);
    }

    /// oracle: as `a_seam_free_cylinder_meshes`, the same face sized to 5 mm edges.
    #[test]
    fn a_sized_seam_free_cylinder_meshes() {
        let params = Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(5.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        };
        let (area, free, ok, pieces) = mesh_band(None, &params);
        assert!(within_chord(area, std::f64::consts::TAU * 120.0), "{area}");
        assert_eq!(free, pieces);
        assert!(ok);
    }

    /// oracle: closed form. A hole over `u` in `[-pi/2, pi/2]` and `v` in `[4, 8]` (10 * pi * 4 mm^2) lies on the
    /// line from the first rim's first point, so the cut starts at another. The area is the band's less the hole's.
    #[test]
    fn the_cut_moves_off_a_hole() {
        let hole = Some(([-FRAC_PI_2, FRAC_PI_2], [4.0, 8.0]));
        let params = Params::default();
        let (brep, f) = seam_free_cylinder(hole);
        let vs: Vec<VertexId> = brep.edges().iter().flat_map(|e| e.vertices).collect();
        let mut cache = EdgeCache::new(&brep, vs, &params);
        let tris = triangulate(&brep, f, &mut cache, &params).unwrap();
        let first_rim = brep.trim(brep.loop_(brep.face(f).loops[0]).trims[0]);
        let first = cache.vertex_node(brep.edge(first_rim.edge.unwrap()).vertices[0]);
        let end = |node: usize| crate::edges::CutEnd { node, uv: [0.0; 2] };
        // The cut is fixed already: its ends are the ones the mesher chose.
        let cut = cache.cut(f, [end(0), end(0)]).unwrap();
        assert_ne!(Some(cut.nodes[0]), first);
        let (area, _, ok) = mesh_facts(&cache, &tris);
        assert!(ok);
        let exact = std::f64::consts::TAU * 120.0 - 10.0 * std::f64::consts::PI * 4.0;
        assert!(within_chord(area, exact), "{area}");
    }

    /// A radius 10 mm cylinder on `z = 0`, 12 mm high over `y > 0` and 6 mm over `y < 0`, as one solid, and its side face:
    /// the bottom rim (`v = 0`) turns `+1` from `u = 0`; the top one starts at `(2 pi, 12)`, goes down a step to `v = 6`,
    /// back to `u = pi`, up a step to `v = 12` and back to `u = 0`. The first step's low corner lies `lean` mm around the
    /// cylinder from `u = 2 pi` in the side's pcurves, as a file's round-off puts it.
    fn stepped_cylinder(lean: f64) -> (Brep, FaceId) {
        use rumi_core::units::Vector3;
        use rumi_nurbs::{Frame, circle_arc_3d, cylinder_patch};
        use std::f64::consts::PI;
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let r = Length::new(10.0);
        let dir = |x: f64, y: f64, z: f64| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let frame = |z: f64| Frame {
            origin: p3(0., 0., z),
            x_axis: dir(1., 0., 0.),
            z_axis: dir(0., 0., 1.),
        };
        let arc = |z: f64, from: f64, to: f64| circle_arc_3d(&frame(z), r, p(from), p(to)).unwrap();
        let line = |a, z| Curve3D::new(1, knots(), vec![a, z], None).unwrap();
        let ends = [
            p3(10., 0., 0.),
            p3(10., 0., 12.),
            p3(10., 0., 6.),
            p3(-10., 0., 6.),
            p3(-10., 0., 12.),
        ];
        let v = ends.map(|q| b.add_vertex(q));
        // Every edge: its curve and its ends.
        let curves = [
            (arc(0., 0., TAU), 0, 0),
            (line(ends[1], ends[2]), 1, 2),
            (arc(6., PI, TAU), 3, 2),
            (line(ends[3], ends[4]), 3, 4),
            (arc(12., 0., PI), 1, 4),
            (line(ends[3], ends[2]), 3, 2),
            (line(ends[4], ends[1]), 4, 1),
        ];
        let e = curves.map(|(c, a, z)| {
            let dom = c.domain();
            let c = b.add_curve3d(c);
            (b.add_edge(c, dom, [v[a], v[z]]), [v[a], v[z]])
        });
        let q2 = |q: [f64; 2]| Point2 {
            x: Length::new(q[0]),
            y: Length::new(q[1]),
        };
        // One trim of edge `i`, backwards when `back`, along the pcurve `c`.
        let trim = |b: &mut BrepBuilder, i: usize, back: bool, c: Curve2D| {
            let ((edge, [a, z]), dom) = (e[i], c.domain());
            let curve = b.add_curve2d(c);
            b.add_trim(TrimInput {
                edge: Some(edge),
                vertices: if back { [z, a] } else { [a, z] },
                reversed: back,
                kind: None,
                curve,
                domain: dom,
            })
        };
        let seg = |a, z| Curve2D::new(1, knots(), vec![q2(a), q2(z)], None).unwrap();
        // The side.
        let height = (Length::new(0.), Length::new(12.));
        let side = b.add_surface(cylinder_patch(&frame(0.), r, (p(0.), p(TAU)), height).unwrap());
        // The patch's `u` is not the arc length over 10: at a quarter turn's end `|S_u|` is `10 * 2 sqrt(2) / pi`.
        let low = TAU + lean / (10. * 2. * std::f64::consts::SQRT_2 / PI);
        let bottom = trim(&mut b, 0, false, seg([0., 0.], [TAU, 0.]));
        let top = vec![
            trim(&mut b, 1, false, seg([TAU, 12.], [low, 6.])),
            trim(&mut b, 2, true, seg([low, 6.], [PI, 6.])),
            trim(&mut b, 3, false, seg([PI, 6.], [PI, 12.])),
            trim(&mut b, 4, true, seg([PI, 12.], [0., 12.])),
        ];
        let loops = vec![
            b.add_loop(LoopKind::Outer, vec![bottom]),
            b.add_loop(LoopKind::Inner, top),
        ];
        let mut faces = vec![b.add_face(side, false, loops, None)];
        // A plane whose (u, v) is `at(u, v)`, u and v over [-20, 20].
        let plane = |b: &mut BrepBuilder, at: &dyn Fn(f64, f64) -> Point3| {
            let k = || [-20., -20., 20., 20.].map(Param::new).to_vec();
            let net = vec![
                vec![at(-20., -20.), at(-20., 20.)],
                vec![at(20., -20.), at(20., 20.)],
            ];
            b.add_surface(Surface::new(1, 1, k(), k(), net, None::<Vec<Vec<Ratio>>>).unwrap())
        };
        // An arc about the origin of a plane's (u, v), exact, as the arc in space is.
        let round = |from: f64, to: f64| {
            let c = arc(0., from, to);
            let net = c.control_points();
            let flat = net.iter().map(|q| Point2 { x: q.x, y: q.y });
            Curve2D::new(c.degree(), c.knots().to_vec(), flat.collect(), c.weights()).unwrap()
        };
        let mut cap = |b: &mut BrepBuilder, s, reversed, trims| {
            let l = b.add_loop(LoopKind::Outer, trims);
            faces.push(b.add_face(s, reversed, vec![l], None));
        };
        let s = plane(&mut b, &|u, v| p3(u, v, 0.));
        let t = vec![trim(&mut b, 0, true, round(0., TAU))];
        cap(&mut b, s, true, t);
        let s = plane(&mut b, &|u, v| p3(u, v, 6.));
        let t = vec![
            trim(&mut b, 2, false, round(PI, TAU)),
            trim(&mut b, 5, true, seg([10., 0.], [-10., 0.])),
        ];
        cap(&mut b, s, false, t);
        let s = plane(&mut b, &|u, v| p3(u, v, 12.));
        let t = vec![
            trim(&mut b, 4, false, round(0., PI)),
            trim(&mut b, 6, false, seg([-10., 0.], [10., 0.])),
        ];
        cap(&mut b, s, false, t);
        // The wall between the two heights faces -y: u is x, v is z.
        let s = plane(&mut b, &|u, v| p3(u, 0., v));
        let t = vec![
            trim(&mut b, 5, false, seg([-10., 6.], [10., 6.])),
            trim(&mut b, 1, true, seg([10., 6.], [10., 12.])),
            trim(&mut b, 6, true, seg([10., 12.], [-10., 12.])),
            trim(&mut b, 3, true, seg([-10., 12.], [-10., 6.])),
        ];
        cap(&mut b, s, false, t);
        let f = faces[0];
        let sh = b.add_shell(faces, 0);
        b.add_solid(vec![sh]);
        (b.build().unwrap(), f)
    }

    /// Given a cylinder side whose top rim has a step along the axis at the angle where the cut starts, straight or leaning by
    /// up to the edge's own tolerance either way; when it is meshed; then the cut does not run along the step (NIST stc_06 e3's face 21).
    /// oracle: closed form. The area is the side's under its stepped rim, `10 (pi 6 + pi 12)` mm^2.
    #[test]
    fn the_cut_keeps_off_a_step_in_a_rim() {
        let exact = 10. * std::f64::consts::PI * (6. + 12.);
        for lean in [0.0, 1e-12, -1e-12, 9e-7, -9e-7] {
            for params in [Params::default(), sized_params(5.0)] {
                let (brep, f) = stepped_cylinder(lean);
                let vs: Vec<VertexId> = brep.edges().iter().flat_map(|e| e.vertices).collect();
                let mut cache = EdgeCache::new(&brep, vs, &params);
                let mesh = |cache: &mut EdgeCache<'_>| {
                    triangulate(&brep, f, cache, &params)
                        .unwrap_or_else(|e| panic!("lean {lean:e}, {:?}: {e:?}", params.sizing))
                };
                let mut tris = mesh(&mut cache);
                // A face that asks for a piece to be split gives no triangles and is redone, as `mesh` does.
                while cache.has_asks() {
                    for piece in cache.take_asks() {
                        cache.split_piece(piece).unwrap();
                    }
                    tris = mesh(&mut cache);
                }
                let (area, _, ok) = mesh_facts(&cache, &tris);
                assert!(ok, "lean {lean:e}");
                assert!(
                    within_chord(area, exact),
                    "lean {lean:e}: {area} against {exact}"
                );
            }
        }
    }

    /// Given two rims on a cylinder of radius 10 mm, the second with a step whose low corner is a set length beside the line
    /// from the first start; when they are joined; then that start is refused where the corner is within `COINCIDENT` of
    /// the line and taken where it is not.
    /// oracle: spec E4-05 step 3, the length in mm: `|S_u|` times the difference in `u`, at a quarter turn's end
    /// `10 * 2 sqrt(2) / pi` for this patch. Read as mm, the angles 1e-7 and 1.2e-7 would both be within 1e-6.
    #[test]
    fn a_rim_node_is_on_the_cut_by_its_distance_in_mm() {
        let c = rumi_core::tolerance::COINCIDENT.length().value();
        let speed = 10. * 2. * std::f64::consts::SQRT_2 / std::f64::consts::PI;
        let pt = |(node, [u, v]): (usize, [f64; 2])| Pt {
            uv: [u, v],
            node,
            origin: Origin::Cut(0),
        };
        for (off, taken) in [(0.9 * c, false), (1.1 * c, true)] {
            let (brep, f) = seam_free_cylinder(None);
            let mut cache = EdgeCache::new(&brep, Vec::new(), &Params::default());
            let a = [0., 1., 2., 3., 4., 5.].map(|u| [u, 0.]);
            let b = [
                [TAU, 12.],
                [TAU - off / speed, 6.],
                [5., 6.],
                [4., 6.],
                [3., 6.],
                [3., 12.],
                [2., 12.],
                [1., 12.],
            ];
            let a: Vec<Pt> = (100..).zip(a).map(pt).collect();
            let b: Vec<Pt> = (200..).zip(b).map(pt).collect();
            let rims = Rims {
                k: 0,
                period: TAU,
                turn: 1,
            };
            join_rims(f, &mut cache, rims, (&a, &b), &[]).unwrap();
            let cut = cache.held_cut(f).expect("a cut");
            assert_eq!(cut.nodes[0] == 100, taken, "{off:e} mm off");
        }
    }

    fn sized_params(h: f64) -> Params {
        Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(h),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        }
    }

    /// oracle: closed form. A hole over every `u` (`[0, 2 pi]`) and `v` in `[4, 8]` lies on every line from the
    /// first rim to the second, whatever its start.
    #[test]
    fn a_face_with_no_free_cut_is_failed() {
        let hole = Some(([0.0, TAU], [4.0, 8.0]));
        let (brep, f) = seam_free_cylinder(hole);
        let vs: Vec<VertexId> = brep.edges().iter().flat_map(|e| e.vertices).collect();
        let mut cache = EdgeCache::new(&brep, vs, &Params::default());
        let err = triangulate(&brep, f, &mut cache, &Params::default()).unwrap_err();
        assert!(
            matches!(&err, Error::Failed { detail, .. } if detail.contains("no free cut")),
            "{err:?}"
        );
    }

    /// oracle: closed form. A hole over every `u` meets every line a search would try, so the search fails with "no
    /// free cut"; a cut the cache holds already is taken first, so the search never runs, and the face fails on the
    /// crossing instead (the held cut at `u = 0` runs through the hole that spans every `u`).
    #[test]
    fn a_held_cut_is_taken_without_the_search() {
        let hole = Some(([0.0, TAU], [4.0, 8.0]));
        let params = Params::default();
        let (brep, f) = seam_free_cylinder(hole);
        let vs: Vec<VertexId> = brep.edges().iter().flat_map(|e| e.vertices).collect();
        let mut cache = EdgeCache::new(&brep, vs, &params);
        let rim = |l: usize| {
            let t = brep.trim(brep.loop_(brep.face(f).loops[l]).trims[0]);
            cache
                .vertex_node(brep.edge(t.edge.unwrap()).vertices[0])
                .unwrap()
        };
        let (n0, n1) = (rim(0), rim(1));
        let end = |node, v| crate::edges::CutEnd { node, uv: [0.0, v] };
        cache.cut(f, [end(n0, 0.0), end(n1, 12.0)]).unwrap();
        let err = triangulate(&brep, f, &mut cache, &params);
        assert!(
            matches!(&err, Err(Error::Failed { detail, .. }) if detail.contains("crosses another constraint")),
            "{err:?}"
        );
    }

    /// oracle: `mass::cut_term`'s rule. Three loops that turn (`+1`, `-1`, `+1`) do not pair, so the face is failed as
    /// `mass` fails it, not meshed with the third as a hole.
    #[test]
    fn three_turning_loops_are_failed() {
        let (brep, f) = seam_free_cylinder_with(None, true, false);
        let vs: Vec<VertexId> = brep.edges().iter().flat_map(|e| e.vertices).collect();
        let mut cache = EdgeCache::new(&brep, vs, &Params::default());
        let err = triangulate(&brep, f, &mut cache, &Params::default()).unwrap_err();
        assert!(
            matches!(&err, Error::Failed { detail, .. } if detail.contains("turning loops")),
            "{err:?}"
        );
    }

    /// oracle: spec E4-05, the cut: it starts at the first node of the `Outer` loop whatever its place in `f.loops`.
    /// The `Outer` rim is the bottom one (`u = 0`, `v = 0`); here it is listed second.
    #[test]
    fn the_cut_starts_at_the_outer_rim() {
        let params = Params::default();
        let (brep, f) = seam_free_cylinder_with(None, false, true);
        let vs: Vec<VertexId> = brep.edges().iter().flat_map(|e| e.vertices).collect();
        let mut cache = EdgeCache::new(&brep, vs, &params);
        triangulate(&brep, f, &mut cache, &params).unwrap();
        let outer = brep
            .face(f)
            .loops
            .iter()
            .find(|&&l| brep.loop_(l).kind == LoopKind::Outer)
            .unwrap();
        let first = brep.trim(brep.loop_(*outer).trims[0]);
        let first = cache.vertex_node(brep.edge(first.edge.unwrap()).vertices[0]);
        let end = |node: usize| crate::edges::CutEnd { node, uv: [0.0; 2] };
        let cut = cache.cut(f, [end(0), end(0)]).unwrap();
        assert_eq!(Some(cut.nodes[0]), first);
    }

    /// oracle: spec E4-05, the cut: it ends at the sample of the other rim nearest the start in `u` modulo the
    /// period. The start is `(0, 0)`; the rim has `(0.1, 12)`, 0.1 away in `u`, and `(1, 0.5)`, nearer in 3D when
    /// `(u, v)` is read as a point (a slanted rim).
    #[test]
    fn the_cut_ends_nearest_in_u() {
        let params = Params::default();
        let (brep, f) = seam_free_cylinder(None);
        let mut cache = EdgeCache::new(&brep, Vec::new(), &params);
        let pt = |u: f64, v: f64, node: usize| Pt {
            uv: [u, v],
            node,
            origin: Origin::Cut(0),
        };
        let a = [pt(0.0, 0.0, 100)];
        let b = [pt(0.1, 12.0, 200), pt(1.0, 0.5, 201)];
        let rims = Rims {
            k: 0,
            period: TAU,
            turn: 1,
        };
        join_rims(f, &mut cache, rims, (&a, &b), &[]).unwrap();
        let end = |node: usize| crate::edges::CutEnd { node, uv: [0.0; 2] };
        let cut = cache.cut(f, [end(0), end(0)]).unwrap();
        assert_eq!(cut.nodes.last(), Some(&200));
    }

    #[test]
    fn the_sphere_meshes_with_one_node_per_pole_and_the_seam_shared() {
        // oracle: closed form, a sphere of R = 10 mm at the origin has poles (0, 0, +-10); a seam whose nodes are
        // shared makes the surface closed, which the surface checks (run on `mesh`'s result) verify
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/sphere.step");
        let model = rumi_step::read(
            &std::fs::read(path).unwrap(),
            rumi_core::tolerance::IMPORT_BOOLEAN,
            rumi_validate::BrepChecks,
        )
        .unwrap();
        let brep = &model.solids[0].brep;
        let solid = brep.solid_ids().next().unwrap();
        let params = Params {
            chord: rumi_core::tolerance::DistTol::new(Length::new(0.5)),
            angle: rumi_core::tolerance::AngTol::new(0.5).unwrap(),
            max_points_per_face: 10_000,
            sizing: None,
        };
        let coincident = rumi_core::tolerance::COINCIDENT.length().value();
        let m = crate::mesh(brep, solid, &params).unwrap();
        let at = |z: f64| {
            m.nodes
                .iter()
                .filter(|p| {
                    p.x.value().hypot(p.y.value()) < coincident
                        && (p.z.value() - z).abs() < coincident
                })
                .count()
        };
        assert_eq!((at(10.0), at(-10.0)), (1, 1));
        let used: std::collections::BTreeSet<usize> =
            m.boundary.values().flatten().flatten().copied().collect();
        assert!(
            used.contains(
                &m.nodes
                    .iter()
                    .position(|p| (p.z.value() - 10.0).abs() < coincident)
                    .unwrap()
            )
        );
        let report = rumi_validate::Validate::validate(&m);
        assert!(report.is_pass(), "{report}");
    }

    /// oracle: closed form. A 10 mm by 0.5 mm rectangle triangulates as two right triangles, each with a 2.9 degree
    /// corner between a long side and the diagonal, which is not an input corner (CR #3377, ADR-0087: the triangle
    /// (0, 0), (10, 0), (5, 0.5) this test used is all input corners). Sized with a 20 degree floor, a triangle's
    /// circumcentre is the diagonal's midpoint (5, 0.25), inside its long side's diametral sphere (radius 5 mm), so that
    /// piece is asked to be split. A face that asks is discarded by `mesh`, so it returns no triangles (and runs no flip
    /// pass on them).
    #[test]
    fn an_asking_face_returns_no_triangles() {
        let outer = [[0., 0.], [10., 0.], [10., 0.5], [0., 0.5]];
        let (brep, f) = plane_face(false, &outer, &[], 0.0);
        let verts: Vec<VertexId> = (0..outer.len())
            .map(|i| {
                brep.edge(
                    brep.trim(brep.loop_(brep.face(f).loops[0]).trims[i])
                        .edge
                        .unwrap(),
                )
                .vertices[0]
            })
            .collect();
        let params = Params {
            sizing: Some(crate::Sizing {
                max_edge: Length::new(100.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..Params::default()
        };
        let mut cache = EdgeCache::new(&brep, verts, &params);
        let tris = triangulate(&brep, f, &mut cache, &params).unwrap();
        assert!(cache.has_asks(), "the face asked for nothing");
        assert!(tris.is_empty(), "{} triangles", tris.len());
    }

    #[test]
    fn an_edge_sample_a_round_off_past_its_tolerance_triangulates() {
        // oracle: `rumi-core::tolerance::COINCIDENT`, the distance below which two points are one: `nist_ftc_07_asme1_rd`
        // face 71 has an edge (194) whose builder tolerance is the maximum over its own samples, and the mesher's
        // sample is 3e-14 mm farther (#2776 cause 3).
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/nist/nist_ftc_07_asme1_rd.stp");
        let model = rumi_step::read(
            &std::fs::read(path).unwrap(),
            rumi_core::tolerance::IMPORT_BOOLEAN,
            rumi_validate::BrepChecks,
        )
        .unwrap();
        let brep = &model.solids[0].brep;
        let solid = brep.solid_ids().next().unwrap();
        let f = brep
            .solid(solid)
            .shells
            .iter()
            .flat_map(|&s| brep.shell(s).faces.iter().copied())
            .find(|f| f.index() == 71)
            .unwrap();
        let mut vertices = Vec::new();
        for &l in &brep.face(f).loops {
            for &t in &brep.loop_(l).trims {
                if let Some(e) = brep.trim(t).edge {
                    vertices.extend(brep.edge(e).vertices);
                }
            }
        }
        let mut cache = EdgeCache::new(brep, vertices, &Params::default());
        let tris = triangulate(brep, f, &mut cache, &Params::default()).unwrap();
        assert!(!tris.is_empty());
    }
}
