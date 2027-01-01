//! Spec E4-07 step 6.1 (ADR-0040): segment recovery by Si's reference-point rule (Si 2015 section 4.1), on the
//! Delaunay store of the working surface. A segment that is not an edge of the store (and that flips of
//! steps 4 and 5 cannot make one) gets a Steiner point at its split point by a located split, unprotected
//! segments first (ADR-0038), or, crossed by an in-plane edge Si's point would keep, at the crossing on that edge
//! (the crossing split, CR #3185). Where those points come ever closer to a node, as at four nodes nearly in one plane,
//! the recovery starts over and splits the segment there by replacing the tets in the way (the star split, #3331). Points
//! go on segments, or on such an edge at the segment, never inside a patch or the volume.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use rumi_core::Point3;
use rumi_mesh::SurfaceMesh;

use crate::TetError;
use crate::flip::Place;
use crate::patch::{Patches, patches};
use crate::recover::{
    EdgeState, Steiner, edge_tags, midpoint, missing_edge, recover_edges_marked, split_triangle,
    surface_edges, unprotected,
};
use crate::triangulation::{INFINITE, TetId, Triangulation};
use rumi_predicates::Orientation;

type V3 = [f64; 3];

/// The `f64` steps per coordinate (`next_up` / `next_down`) the crossing split searches around the rounded crossing
/// (spec E4-07 step 6.1, CR #3185): a search bound, like `MAX_RING`, not a tolerance. On NIST ctc_04 ap203 the valid
/// point was one step away.
const CROSSING_STEPS: i32 = 4;

fn xyz(p: &Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The cross product `u` x `w`.
fn cross(u: V3, w: V3) -> V3 {
    [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ]
}

/// The dot product, summed in the order x, y, z.
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The distance between `a` and `b`: the square root of the sum of the squared differences, x, y, z.
fn dist(a: V3, b: V3) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// The vertices at which at least two of `segments` (node pairs) form an angle under 60 degrees (Si 2015 p. 11):
/// `dot > 0` and `4 * dot * dot > ww1 * ww2` for the two vectors out of the vertex and their squared lengths.
pub(crate) fn acute_vertices(pts: &[Point3], segments: &[[usize; 2]]) -> BTreeSet<usize> {
    let mut out_of: BTreeMap<usize, Vec<V3>> = BTreeMap::new();
    for &[a, b] in segments {
        let (pa, pb) = (xyz(&pts[a]), xyz(&pts[b]));
        out_of.entry(a).or_default().push(sub(pb, pa));
        out_of.entry(b).or_default().push(sub(pa, pb));
    }
    out_of
        .into_iter()
        .filter(|(_, vs)| {
            vs.iter().enumerate().any(|(i, &u)| {
                vs[i + 1..].iter().any(|&w| {
                    let d = dot(u, w);
                    d > 0. && 4. * d * d > dot(u, u) * dot(w, w)
                })
            })
        })
        .map(|(v, _)| v)
        .collect()
}

/// The point `c + (q - c) * (r / L)`, `L = |q - c|`, per coordinate.
fn along(c: V3, q: V3, r: f64) -> V3 {
    let f = r / dist(q, c);
    [0, 1, 2].map(|i| c[i] + (q[i] - c[i]) * f)
}

/// The split point of the missing (sub)segment `[a, b]` (`a < b`) among the nodes `pts`, spec E4-07 step 6.1: the
/// reference point `p` is the vertex strictly inside the diametric ball that sees the segment under the widest
/// angle (ties to the lowest node id); none gives the rounded midpoint. `type1` is `(ei, ek)` for a type-1 segment
/// (`ei` its end on the acute side, `ek = R(ei)`), `None` for type-0. Rule 1 for type-0 (`ei = a`, `ej = b`),
/// Rule 2 for type-1 and Rule 3 where Rule 2's point is rejected. `None` is `NoProgress`: a zero length, a
/// radius that reaches past the far end, or a point within `COINCIDENT` of an end.
pub(crate) fn split_point(
    pts: &[Point3],
    [a, b]: [usize; 2],
    type1: Option<(usize, usize)>,
) -> Option<Point3> {
    let (pa, pb) = (xyz(&pts[a]), xyz(&pts[b]));
    let d2 = dot(sub(pb, pa), sub(pb, pa));
    if d2 == 0. {
        return None;
    }
    let d = d2.sqrt();
    let m = [0, 1, 2].map(|i| (pa[i] + pb[i]) / 2.);
    // The reference point: least cosine of the angle at the vertex, the lowest id on a tie.
    let mut best: Option<(f64, usize)> = None;
    for (i, q) in pts.iter().enumerate() {
        let q = xyz(q);
        let (u, w) = (sub(pa, q), sub(pb, q));
        let den = (dot(u, u) * dot(w, w)).sqrt();
        if i == a || i == b || den == 0. || dot(sub(q, m), sub(q, m)) >= d2 / 4. {
            continue;
        }
        let cos = dot(u, w) / den;
        if best.is_none_or(|(c, _)| cos < c) {
            best = Some((cos, i));
        }
    }
    let Some((_, p)) = best else {
        let at = midpoint(pts[a], pts[b]);
        return (!crate::within_coincident(&at, &pts[a])
            && !crate::within_coincident(&at, &pts[b]))
        .then_some(at);
    };
    let pp = xyz(&pts[p]);
    let (c, q, r, len) = match type1 {
        None if dist(pa, pp) < d / 2. => (pa, pb, dist(pa, pp), d),
        None if dist(pb, pp) < d / 2. => (pb, pa, dist(pb, pp), d),
        None => (pa, pb, d / 2., d),
        Some((ei, ek)) => {
            let ej = if ei == a { pb } else { pa };
            let (pei, pek) = (xyz(&pts[ei]), xyz(&pts[ek]));
            let len = dist(pek, ej);
            let r2 = dist(pek, pp);
            if r2 >= len {
                return None;
            }
            let v = along(pek, ej, r2);
            let r = if dist(v, ej) < dist(v, pp) {
                // Rule 3, with `v` the rejected point.
                let (ev, pv) = (dist(pei, v), dist(pp, v));
                if pv < ev / 2. {
                    dist(pek, pei) + ev - pv
                } else {
                    dist(pek, pei) + ev / 2.
                }
            } else {
                r2
            };
            (pek, ej, r, len)
        }
    };
    if r >= len {
        return None;
    }
    let v = along(c, q, r);
    let at = Point3 {
        x: rumi_core::Length::new(v[0]),
        y: rumi_core::Length::new(v[1]),
        z: rumi_core::Length::new(v[2]),
    };
    (!crate::within_coincident(&at, &pts[a]) && !crate::within_coincident(&at, &pts[b]))
        .then_some(at)
}

/// What segment recovery changes, as it was before the first point of a try, for the next try.
struct Before {
    tri: Triangulation,
    work: SurfaceMesh,
    steiner: Vec<Steiner>,
    st: EdgeState,
    found: Patches,
}

/// Why a try of segment recovery ended without every segment.
enum Ended {
    /// The next point would fall on a node: where, and the error of a last try.
    Stuck(Point3, TetError),
    /// For any other reason.
    Failed(TetError),
}

impl From<TetError> for Ended {
    fn from(e: TetError) -> Self {
        Self::Failed(e)
    }
}

/// The types of the subsegments (Si 2015 p. 11): which are type-1, and for those `(ei, ek)`. A segment with
/// both ends acute is type-0 until it is split, then its halves are type-1 with `ek` the acute end of each.
struct Kinds {
    acute: BTreeSet<usize>,
    type1: BTreeMap<[usize; 2], (usize, usize)>,
}

impl Kinds {
    /// Decided once, on the segments of step 6.0 at the first round.
    fn new(pts: &[Point3], segments: &[[usize; 2]]) -> Self {
        let acute = acute_vertices(pts, segments);
        let mut type1 = BTreeMap::new();
        for &[x, y] in segments {
            match (acute.contains(&x), acute.contains(&y)) {
                (true, false) => type1.insert([x, y], (x, x)),
                (false, true) => type1.insert([x, y], (y, y)),
                _ => None,
            };
        }
        Self { acute, type1 }
    }

    /// The subsegment `[a, b]` (`a < b`) was split at the new node `v` (`v > b`).
    fn split(&mut self, [a, b]: [usize; 2], v: usize) {
        match self.type1.remove(&[a, b]) {
            // `ei` is the end nearer the acute vertex: the half on that side keeps it, the other has `v`.
            Some((ei, ek)) if ei == a => {
                self.type1.insert([a, v], (a, ek));
                self.type1.insert([b, v], (v, ek));
            }
            Some((_, ek)) => {
                self.type1.insert([a, v], (v, ek));
                self.type1.insert([b, v], (b, ek));
            }
            None if self.acute.contains(&a) && self.acute.contains(&b) => {
                self.type1.insert([a, v], (a, a));
                self.type1.insert([b, v], (b, b));
            }
            None => {}
        }
    }
}

/// [`recover_segments_within`] with the default limit.
#[cfg(test)]
pub(crate) fn recover_segments(
    tri: &mut Triangulation,
    work: &mut SurfaceMesh,
    protected: &[&str],
    steiner: &mut Vec<Steiner>,
    st: &mut EdgeState,
    carried: Option<Patches>,
) -> Result<Patches, TetError> {
    let limit = crate::DEFAULT_SEARCH_STEPS_PER_TET;
    recover_segments_within(tri, work, protected, steiner, st, carried, limit)
}

/// Spec E4-07 step 6.1: until every segment of `work` is an edge of `tri`, recover it by flips (spec steps 4, the
/// recovered ones marked in `st`) and, when flips cannot, split the first missing one by [`split_point`] with the
/// located split (or by [`crossing_split`] on an in-plane crossing edge), on the first segment with no protected tag, else the first of any tag (ADR-0038). The halves
/// are new segments and every other segment is looked at again, so a segment the point encroaches is requeued
/// by being missing. `work` gets the point as node and its triangles split; `steiner` gets the point under the
/// segment's least tag. At `4 * triangles` points: `UnrecoverableEdge`. Returns the patches of step 6.0, computed
/// once and carried across the splits (ADR-0056): `carried` when given (an earlier recovery's, split as `work` was, by
/// E4-08 step 1's split rounds), else computed on `work`. A search for a split point's tet takes at most `limit` steps for each tet stored.
///
/// When a split point falls on a node, the recovery starts over, and the segment is split by [`star_split`] where it ended. It is
/// `NoProgress` when a try ends where an earlier one did.
#[allow(clippy::too_many_arguments)]
pub(crate) fn recover_segments_within(
    tri: &mut Triangulation,
    work: &mut SurfaceMesh,
    protected: &[&str],
    steiner: &mut Vec<Steiner>,
    st: &mut EdgeState,
    carried: Option<Patches>,
    limit: u32,
) -> Result<Patches, TetError> {
    // Step 6.0 is computed once; each split updates it (ADR-0056).
    let mut found = carried.unwrap_or_else(|| patches(work));
    let mut stuck: Vec<Point3> = Vec::new();
    loop {
        let mut before = None;
        let end = try_segments(
            tri,
            work,
            protected,
            steiner,
            st,
            found,
            limit,
            &stuck,
            &mut before,
        );
        match (end, before) {
            (Ok(found), _) => return Ok(found),
            (Err(Ended::Stuck(at, _)), Some(b))
                if !stuck.iter().any(|q| crate::within_coincident(q, &at)) =>
            {
                stuck.push(at);
                (*tri, *work, *steiner, *st, found) = (b.tri, b.work, b.steiner, b.st, b.found);
            }
            (Err(Ended::Stuck(_, e) | Ended::Failed(e)), _) => return Err(e),
        }
    }
}

/// One try of [`recover_segments_within`]: `stuck` is where the earlier ones ended, and `before` gets what there was before this
/// one's first point.
#[allow(clippy::too_many_arguments)]
fn try_segments(
    tri: &mut Triangulation,
    work: &mut SurfaceMesh,
    protected: &[&str],
    steiner: &mut Vec<Steiner>,
    st: &mut EdgeState,
    mut found: Patches,
    limit: u32,
    stuck: &[Point3],
    before: &mut Option<Before>,
) -> Result<Patches, Ended> {
    // The guard that ends the splits (E4-07 step 6.1): the paper gives their number no useful bound.
    let cap = 4 * work.boundary.values().map(Vec::len).sum::<usize>();
    let mut kinds = Kinds::new(&tri.points, &found.segments);
    loop {
        let segments = &found.segments;
        let todo: Vec<[u32; 2]> = segments
            .iter()
            .map(|e| [e[0] as u32, e[1] as u32])
            .filter(|e| !st.marked.contains(e))
            .collect();
        let missing = recover_edges_marked(tri, &todo, st);
        let Some(&[a, b]) = missing
            .iter()
            .find(|&&[a, b]| unprotected(work, protected, a, b))
            .or(missing.first())
        else {
            return Ok(found);
        };
        if steiner.len() >= cap {
            // Past the cap every tag counts as protected, so the error is always the typed one.
            let all: Vec<&str> = work.boundary.keys().map(String::as_str).collect();
            return Err(missing_edge(work, &all, a, b).into());
        }
        let tag = edge_tags(work, a, b)
            .into_iter()
            .next()
            .unwrap_or_default()
            .to_string();
        before.get_or_insert_with(|| Before {
            tri: tri.clone(),
            work: work.clone(),
            steiner: steiner.clone(),
            st: st.clone(),
            found: found.clone(),
        });
        let seg = [a as usize, b as usize];
        let [pa, pb] = seg.map(|i| tri.points[i]);
        let no_progress = |at: Point3, tag: String| {
            let [a, b] = seg;
            Ended::Stuck(at, TetError::NoProgress { a, b, tag })
        };
        let node = tri.points.len();
        // Rumi's star split, where an earlier try ended on this segment.
        if let Some(&q) = stuck.iter().find(|&&q| is_on(q, pa, pb))
            && let Some(v) = star_split(tri, work, &st.marked, [a, b], q)
        {
            commit(
                work,
                &mut found,
                &mut kinds,
                steiner,
                st,
                [a, b],
                node,
                v,
                tag,
            );
            continue;
        }
        let Some(at) = split_point(&tri.points, seg, kinds.type1.get(&seg).copied()) else {
            return Err(no_progress(midpoint(pa, pb), tag));
        };
        let (t, place) = tri.place_within(at, limit)?;
        // Rumi's crossing split (CR #3185): Si's point on a facet holding an in-plane edge that crosses the segment
        // would keep that edge; the point goes on the edge at the crossing instead, when its n-2n is valid.
        if let Some((v, e, n)) = crossing_split(tri, a, b, place)
            && !tri.tets[e as usize]
                .v
                .iter()
                .any(|&w| w != INFINITE && crate::within_coincident(&v, &tri.points[w as usize]))
            && !surface_edges(work).contains(&n)
            && tri.split(e, Place::Edge(n), v)
        {
            commit(
                work,
                &mut found,
                &mut kinds,
                steiner,
                st,
                [a, b],
                node,
                v,
                tag,
            );
            continue;
        }
        // Within `COINCIDENT` of a node of the tet holding the point: no progress (step 6.1c).
        let near = tri.tets[t as usize].v.iter().any(|&v| {
            (v as usize) < tri.points.len()
                && crate::within_coincident(&at, &tri.points[v as usize])
        });
        if place == Place::Node || near {
            return Err(no_progress(at, tag));
        }
        // The point lies on the missing segment: not on a surface edge or triangle already in the store.
        let edges = surface_edges(work);
        let ok = match place {
            Place::Edge(e) => !edges.contains(&e),
            Place::Facet(f) => {
                let mut k = f;
                k.sort_unstable();
                !work.boundary.values().flatten().any(|t| {
                    let mut x = t.map(|i| i as u32);
                    x.sort_unstable();
                    x == k
                })
            }
            Place::Inside | Place::Outside => true,
            Place::Node => unreachable!("returned NoProgress above"),
        };
        if !ok || !tri.split(t, place, at) {
            return Err(Ended::Failed(TetError::InvalidSurface {
                detail: format!(
                    "Steiner point on {a}-{b} cannot be inserted: it lies on a node, a recovered surface triangle or edge, or makes a tet flat"
                ),
            }));
        }
        commit(
            work,
            &mut found,
            &mut kinds,
            steiner,
            st,
            [a, b],
            node,
            at,
            tag,
        );
    }
}

/// The bookkeeping after the point `at` went into the store as `node`, splitting segment `a`-`b` (step 6.1d).
#[expect(
    clippy::too_many_arguments,
    reason = "the loop's state, passed as it is"
)]
fn commit(
    work: &mut SurfaceMesh,
    found: &mut Patches,
    kinds: &mut Kinds,
    steiner: &mut Vec<Steiner>,
    st: &mut EdgeState,
    [a, b]: [u32; 2],
    node: usize,
    at: Point3,
    tag: String,
) {
    st.marked.remove(&[a, b]);
    st.stuck.remove(&[a, b]);
    st.split();
    work.nodes.push(at);
    for tris in work.boundary.values_mut() {
        *tris = tris
            .iter()
            .flat_map(|t| split_triangle(*t, a as usize, b as usize, node))
            .collect();
    }
    found.split(a as usize, b as usize, node);
    kinds.split([a as usize, b as usize], node);
    steiner.push(Steiner { at, tag });
}

/// The crossing of the lines `a`-`b` and `d`-`e` (spec E4-07 step 6.1, crossing split): `d + (e - d) * t` per
/// coordinate, `t = (((a - d) x (b - a)) . ((e - d) x (b - a))) / |(e - d) x (b - a)|^2` (cross products and dots in
/// the order x, y, z, no fused multiply-add). `None` unless `0 < t < 1`.
fn crossing_point(pts: &[Point3], a: u32, b: u32, d: u32, e: u32) -> Option<Point3> {
    let at = |i: u32| xyz(&pts[i as usize]);
    let (pa, pb, pd, pe) = (at(a), at(b), at(d), at(e));
    let ba = sub(pb, pa);
    let (n1, n2) = (cross(sub(pa, pd), ba), cross(sub(pe, pd), ba));
    let t = dot(n1, n2) / dot(n2, n2);
    if !(t > 0.0 && t < 1.0) {
        return None;
    }
    let ed = sub(pe, pd);
    Some(Point3 {
        x: rumi_core::Length::new(pd[0] + ed[0] * t),
        y: rumi_core::Length::new(pd[1] + ed[1] * t),
        z: rumi_core::Length::new(pd[2] + ed[2] * t),
    })
}

/// Whether `q` is between `a` and `b`, within `COINCIDENT` of their line.
fn is_on(q: Point3, a: Point3, b: Point3) -> bool {
    let (from, ab) = (xyz(&a), sub(xyz(&b), xyz(&a)));
    let t = dot(sub(xyz(&q), from), ab) / dot(ab, ab);
    t > 0.0 && t < 1.0 && crate::within_coincident(&q, &point(from, ab, t))
}

/// `from + along * t` per coordinate.
fn point(from: V3, along: V3, t: f64) -> Point3 {
    let [x, y, z] = [0, 1, 2].map(|k| rumi_core::Length::new(from[k] + along[k] * t));
    Point3 { x, y, z }
}

/// Rumi's star split (spec E4-07 step 6.1): the missing segment `a`-`b` is split where it crosses a facet or an edge of
/// the store, nearest to `near` first, and the tets that stand in the way are replaced ([`Triangulation::star_split`]). Si's
/// point keeps those tets: where four nodes are nearly in one plane, the two facets that the segment crosses there stay, and
/// his points come ever closer to them. The point, or `None` when none of them can go in.
fn star_split(
    tri: &mut Triangulation,
    work: &SurfaceMesh,
    kept: &HashSet<[u32; 2]>,
    [a, b]: [u32; 2],
    near: Point3,
) -> Option<Point3> {
    let (facets, edges) = tri.crossings(a, b);
    let pts = &tri.points;
    let [pa, pb] = [a, b].map(|i| xyz(&pts[i as usize]));
    // Where the segment crosses each of them, and the tets that hold it.
    let mut at: Vec<(Point3, Vec<TetId>)> = Vec::new();
    for &(t, i) in &facets {
        let tet = &tri.tets[t as usize];
        let [p, q, r] = crate::flip::facet(tet.v, i).map(|w| xyz(&pts[w as usize]));
        let n = cross(sub(q, p), sub(r, p));
        let s = dot(n, sub(p, pa)) / dot(n, sub(pb, pa));
        if s > 0.0 && s < 1.0 {
            at.push((point(pa, sub(pb, pa), s), vec![t, tet.adj[i]]));
        }
    }
    for &[d, e] in edges.iter().filter(|e| !e.contains(&INFINITE)) {
        if let Some(p) = crossing_point(pts, a, b, d, e)
            && let Some(t) = tri.find_edge(d, e)
            && let Some((ring, _)) = tri.edge_ring(t, d, e)
        {
            at.push((p, ring));
        }
    }
    let far = |p: &Point3| dist(xyz(p), xyz(&near));
    at.sort_by(|(p, _), (q, _)| far(p).total_cmp(&far(q)));
    let walls: HashSet<[u32; 3]> = (work.boundary.values().flatten())
        .map(|t| {
            let mut t = t.map(|i| i as u32);
            t.sort_unstable();
            t
        })
        .collect();
    at.into_iter()
        .find_map(|(p, start)| tri.star_split(start, p, &walls, kept).then_some(p))
}

/// Rumi's crossing split (spec E4-07 step 6.1, CR #3185): when Si's point for the missing segment `a`-`b` lands at
/// `place` on a facet holding an edge `d`-`e` that crosses the segment in its own plane (`orient3d(a, b, d, e)` zero,
/// no facet crossed), a split there keeps that edge, so the point goes on `d`-`e` at the crossing
/// ([`crossing_point`]); if the n-2n on `d`-`e` there makes a finite tet that is not `Positive` (a near-flat tet
/// around the edge), the first point of the `f64` lattice within [`CROSSING_STEPS`] steps per coordinate, ordered by
/// largest step, then sum of squared steps, then the steps, at which every new finite tet is `Positive`. The point, a
/// tet holding `d`-`e`, and the edge; `None` when the rule does not apply or no point is valid.
fn crossing_split(
    tri: &mut Triangulation,
    a: u32,
    b: u32,
    place: Place,
) -> Option<(Point3, TetId, [u32; 2])> {
    let Place::Facet(f) = place else {
        return None;
    };
    let (facets, edges) = tri.crossings(a, b);
    if !facets.is_empty() {
        return None;
    }
    let [d, e] = edges.into_iter().find(|&[d, e]| {
        d != INFINITE
            && e != INFINITE
            && f.contains(&d)
            && f.contains(&e)
            && tri.orientation([a, b, d, e]) == Orientation::Zero
    })?;
    let at = crossing_point(&tri.points, a, b, d, e)?;
    let t = tri.find_edge(d, e)?;
    let (ring, _) = tri.edge_ring(t, d, e)?;
    let finite: Vec<[u32; 4]> = ring
        .iter()
        .map(|&w| tri.tets[w as usize].v)
        .filter(|v| !v.contains(&INFINITE))
        .collect();
    let mut steps: Vec<[i32; 3]> = Vec::new();
    for i in -CROSSING_STEPS..=CROSSING_STEPS {
        for j in -CROSSING_STEPS..=CROSSING_STEPS {
            for k in -CROSSING_STEPS..=CROSSING_STEPS {
                steps.push([i, j, k]);
            }
        }
    }
    steps.sort_by_key(|s| {
        (
            s.iter().map(|x| x.abs()).max(),
            s.iter().map(|x| x * x).sum::<i32>(),
            *s,
        )
    });
    let step = |x: f64, n: i32| {
        (0..n.abs()).fold(x, |y, _| if n > 0 { y.next_up() } else { y.next_down() })
    };
    let x = tri.points.len() as u32;
    for s in steps {
        let p = Point3 {
            x: rumi_core::Length::new(step(at.x.value(), s[0])),
            y: rumi_core::Length::new(step(at.y.value(), s[1])),
            z: rumi_core::Length::new(step(at.z.value(), s[2])),
        };
        // Each finite tet of the ring becomes two, `x` in place of `d` and in place of `e` (6.1c's n-2n).
        tri.points.push(p);
        let valid = finite.iter().all(|v| {
            [d, e].iter().all(|&from| {
                tri.orientation(v.map(|y| if y == from { x } else { y })) == Orientation::Positive
            })
        });
        tri.points.pop();
        if valid {
            return Some((p, t, [d, e]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{Length, Point3};
    use rumi_mesh::SurfaceMesh;
    use std::collections::BTreeMap;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A fan-triangulated `n`-gon slab: rim nodes `0..n` at z = 0 and `n..2n` at z = 1, the centres `2n`, `2n + 1`.
    fn slab(n: usize) -> SurfaceMesh {
        let mut nodes = Vec::new();
        for z in [0., 1.] {
            for k in 0..n {
                let a = std::f64::consts::TAU * k as f64 / n as f64;
                nodes.push(p(a.cos(), a.sin(), z));
            }
        }
        let (c0, c1) = (nodes.len(), nodes.len() + 1);
        nodes.push(p(0., 0., 0.));
        nodes.push(p(0., 0., 1.));
        let bottom = (0..n).map(|k| [c0, (k + 1) % n, k]).collect();
        let top = (0..n).map(|k| [c1, n + k, n + (k + 1) % n]).collect();
        let mut side = Vec::new();
        for k in 0..n {
            let k1 = (k + 1) % n;
            side.push([k, k1, n + k1]);
            side.push([k, n + k1, n + k]);
        }
        let boundary: BTreeMap<String, Vec<[usize; 3]>> = [
            ("bottom".to_string(), bottom),
            ("side".to_string(), side),
            ("top".to_string(), top),
        ]
        .into();
        SurfaceMesh {
            nodes,
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        }
    }

    fn near(q: Point3, want: Point3) -> bool {
        // A closed-form position, rounded by a few ulps of `sqrt`: far inside `COINCIDENT`.
        dist(xyz(&q), xyz(&want)) <= rumi_core::tolerance::COINCIDENT.length().value()
    }

    /// Distance from `q` to the segment `a`-`b`.
    fn dist_to_segment(q: Point3, a: Point3, b: Point3) -> f64 {
        let v = |u: Point3| [u.x.value(), u.y.value(), u.z.value()];
        let (q, a, b) = (v(q), v(a), v(b));
        let ab: Vec<f64> = (0..3).map(|i| b[i] - a[i]).collect();
        let aq: Vec<f64> = (0..3).map(|i| q[i] - a[i]).collect();
        let t = (ab.iter().zip(&aq).map(|(x, y)| x * y).sum::<f64>()
            / ab.iter().map(|x| x * x).sum::<f64>())
        .clamp(0., 1.);
        (0..3)
            .map(|i| (aq[i] - t * ab[i]).powi(2))
            .sum::<f64>()
            .sqrt()
    }

    /// Run step 6.1 on `surface` from its Delaunay store; the final working surface and the points.
    fn run(surface: &SurfaceMesh, protected: &[&str]) -> (SurfaceMesh, Vec<Steiner>) {
        let mut work = surface.clone();
        let mut tri = crate::delaunay(&work.nodes).unwrap();
        let mut steiner = Vec::new();
        recover_segments(
            &mut tri,
            &mut work,
            protected,
            &mut steiner,
            &mut EdgeState::default(),
            None,
        )
        .expect("segments recover");
        let edges = crate::recover::surface_edges(&work);
        for s in crate::patch::patches(&work).segments {
            assert!(
                tri.find_edge(s[0] as u32, s[1] as u32).is_some(),
                "segment {s:?} is not an edge"
            );
        }
        assert!(!edges.is_empty());
        (work, steiner)
    }

    // oracle: study section 5's prediction. A fan-triangulated cocircular slab: every segment is an edge, every
    // Steiner point is on a segment of the input, and the rim (the caps' outlines) gets none.
    #[test]
    fn a_16_gon_slab_recovers_its_segments_with_no_point_on_the_rim() {
        let n = 16;
        let s = slab(n);
        let original = crate::patch::patches(&s).segments;
        let (_, steiner) = run(&s, &[]);
        let rim = |e: &[usize; 2]| e[1] < 2 * n && (e[1] < n || e[0] >= n);
        for pt in &steiner {
            let on: Vec<[usize; 2]> = original
                .iter()
                .copied()
                .filter(|e| {
                    dist_to_segment(pt.at, s.nodes[e[0]], s.nodes[e[1]])
                        <= rumi_core::tolerance::COINCIDENT.length().value()
                })
                .collect();
            assert!(!on.is_empty(), "{:?} is on no segment", pt.at);
            assert!(on.iter().all(|e| !rim(e)), "{:?} is on the rim", pt.at);
        }
    }

    fn schoenhardt() -> SurfaceMesh {
        let ang = |k: usize, twist: f64| (k as f64 * 120. + twist).to_radians();
        let mut nodes = Vec::new();
        for (z, twist) in [(0., 0.), (1., 30.)] {
            for k in 0..3 {
                nodes.push(p(ang(k, twist).cos(), ang(k, twist).sin(), z));
            }
        }
        let mut boundary = BTreeMap::new();
        boundary.insert("bot".to_string(), vec![[0, 2, 1]]);
        boundary.insert("top".to_string(), vec![[3, 4, 5]]);
        for i in 0..3 {
            let j = (i + 1) % 3;
            boundary.insert(format!("s{i}a"), vec![[i, j, 3 + j]]);
            boundary.insert(format!("s{i}b"), vec![[i, 3 + j, 3 + i]]);
        }
        SurfaceMesh {
            nodes,
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        }
    }

    // oracle: closed form (Cheng, Dey and Shewchuk 2012, ch. 5). Schönhardt's prism has no tetrahedralization
    // without a Steiner point; with one tag per triangle and all protected (the last resort) exactly one point goes
    // on a quad diagonal Delaunay lacks, reported with that diagonal's least tag.
    #[test]
    fn schoenhardts_prism_gets_one_point_on_a_diagonal_with_its_tag() {
        let s = schoenhardt();
        let all: Vec<&str> = s.boundary.keys().map(String::as_str).collect();
        let (_, steiner) = run(&s, &all);
        assert_eq!(steiner.len(), 1, "{steiner:?}");
        let on_diagonal = (0..3).any(|i| {
            let (a, b) = (s.nodes[i], s.nodes[3 + (i + 1) % 3]);
            steiner[0].tag == format!("s{i}a")
                && dist_to_segment(steiner[0].at, a, b)
                    <= rumi_core::tolerance::COINCIDENT.length().value()
        });
        assert!(on_diagonal, "{:?}", steiner[0]);
    }

    // oracle: closed form, spec E4-07 step 6.1 Rule 2 (Si 2015 Fig. 9 middle). Segment (0,0,0)-(10,0,0) with the
    // acute end at the origin (ei = ek) and one encroaching vertex p = (4, 1, 0): v is on the segment at distance
    // |ek - p| = sqrt(17) from ek.
    #[test]
    fn an_acute_end_splits_at_the_distance_of_the_reference_point_from_it() {
        let pts = [p(0., 0., 0.), p(10., 0., 0.), p(4., 1., 0.)];
        let v = split_point(&pts, [0, 1], Some((0, 0))).expect("progress");
        let want = p(17f64.sqrt(), 0., 0.);
        assert!(near(v, want), "{v:?}");
    }

    // oracle: closed form, Rule 3 (Fig. 9 right). p = (8, 2, 0) makes Rule 2's v = (sqrt(68), 0, 0) closer to ej
    // than to p, so it is rejected and the radius is |ek - ei| + |ei - v'| - |p - v'| (here |p - v'| < |ei - v'| / 2).
    #[test]
    fn a_rejected_rule_2_point_falls_to_rule_3() {
        let pts = [p(0., 0., 0.), p(10., 0., 0.), p(8., 2., 0.)];
        let v = split_point(&pts, [0, 1], Some((0, 0))).expect("progress");
        let v1 = 68f64.sqrt();
        let want = p(v1 - ((8. - v1).powi(2) + 4.).sqrt(), 0., 0.);
        assert!(near(v, want), "{v:?}");
    }

    // oracle: spec E4-07 step 6.1 "types and acute vertices": the angle test is `cos > 1/2` between segments
    // out of a vertex. 50 degrees at the origin is acute, 70 is not.
    #[test]
    fn two_segments_closer_than_60_degrees_make_their_vertex_acute() {
        let rad = |d: f64| d.to_radians();
        let at = |d: f64| p(rad(d).cos(), rad(d).sin(), 0.);
        let acute = acute_vertices(&[p(0., 0., 0.), p(1., 0., 0.), at(50.)], &[[0, 1], [0, 2]]);
        assert_eq!(acute.into_iter().collect::<Vec<_>>(), vec![0]);
        let acute = acute_vertices(&[p(0., 0., 0.), p(1., 0., 0.), at(70.)], &[[0, 1], [0, 2]]);
        assert!(acute.is_empty());
    }

    /// The store of `pts` and the place of `at` in it.
    fn store_and_place(pts: &[Point3], at: Point3) -> (Triangulation, Place) {
        let tri = crate::delaunay(pts).unwrap();
        let (_, place) = tri.place(at);
        (tri, place)
    }

    /// Whether every finite tet of `tri` is `Positive`.
    fn all_positive(tri: &Triangulation) -> bool {
        tri.tets
            .iter()
            .filter(|t| !t.is_ghost())
            .all(|t| tri.orientation(t.v) == rumi_predicates::Orientation::Positive)
    }

    // oracle: closed form, spec E4-07 step 6.1 "crossing split" (CR #3185), the rule alone (`crossing_split` and its
    // n-2n; step 4's edge removal would clear this store, so `recover_segments` never reaches it: the notch test
    // below runs the rule through step 6.1). The segment (0,0,0)-(0,0,4) lies in the hull plane y = 0 and the hull
    // edge (-1,0,2)-(1,0,2.1) crosses it at (0, 0, 2.05) (the plane's 2D Delaunay keeps that edge: the angles opposite
    // it sum to about 108 degrees). A point at the segment's midpoint lands on a hull facet holding the crossing edge,
    // so the rule puts it on that edge at the crossing, within `COINCIDENT` of (0, 0, 2.05); its n-2n removes the edge
    // and makes both halves of the segment edges.
    #[test]
    fn a_segment_crossed_by_an_in_plane_hull_edge_is_split_on_that_edge_at_the_crossing() {
        let pts = [
            p(0., 0., 0.),
            p(0., 0., 4.),
            p(-1., 0., 2.),
            p(1., 0., 2.1),
            p(0.2, 2., 1.),
            p(-0.3, 2.5, 3.),
            p(0., 3., 2.),
        ];
        let (mut tri, place) = store_and_place(&pts, midpoint(pts[0], pts[1]));
        let (facets, edges) = tri.crossings(0, 1);
        assert!(
            facets.is_empty() && edges == vec![[2, 3]],
            "{facets:?} {edges:?}"
        );
        assert!(
            matches!(place, Place::Facet(f) if f.contains(&2) && f.contains(&3)),
            "{place:?}"
        );
        let (v, t, edge) = crossing_split(&mut tri, 0, 1, place).expect("a crossing split");
        assert_eq!(edge, [2, 3]);
        assert!(near(v, p(0., 0., 2.05)), "{v:?}");
        assert!(tri.split(t, Place::Edge(edge), v));
        let node = (tri.points.len() - 1) as u32;
        assert!(tri.find_edge(2, 3).is_none(), "the crossing edge is gone");
        assert!(tri.find_edge(0, node).is_some() && tri.find_edge(node, 1).is_some());
        assert!(all_positive(&tri));
    }

    // oracle: property, from NIST ctc_04 ap203's notch (CR #3185). The crossing edge d-e (y = 0) and its mirror
    // d'-e' (y = 2) are one ulp off a planar rectangle (e'.z is one ulp below e.z), so the store holds a near-flat
    // tet on the four. The n-2n on d-e at the rounded crossing with the segment (x = 158.218901500028) makes that tet
    // negative; the crossing split takes instead a point a few `f64` steps from it at which the n-2n keeps every
    // tet `Positive`.
    #[test]
    fn a_crossing_edge_in_a_near_flat_tet_is_split_at_a_nearby_point_that_keeps_every_tet_positive()
    {
        let x = 158.218901500028;
        let pts = [
            p(x, 0., 7.5),
            p(x, 0., 12.90213115280805),
            p(155.086636628073, 0., 10.201065576404025),
            p(160.23008041978, 0., 10.370714531959027),
            p(155.086636628073, 2., 10.201065576404025),
            p(160.23008041978, 2., 10.370714531959026),
            p(x, 2., 7.5),
            p(x, 2., 12.90213115280805),
        ];
        let (mut tri, place) = store_and_place(&pts, midpoint(pts[0], pts[1]));
        let sliver = tri.tets.iter().any(|t| {
            let mut v = t.v;
            v.sort_unstable();
            v == [2, 3, 4, 5]
        });
        assert!(sliver, "the store holds the near-flat tet");
        let plain = crossing_point(&tri.points, 0, 1, 2, 3).expect("the lines cross");
        let mut refused = tri.clone();
        let t = refused.find_edge(2, 3).unwrap();
        assert!(
            !refused.split(t, Place::Edge([2, 3]), plain),
            "the rounded crossing makes a tet that is not Positive"
        );
        let (v, t, edge) = crossing_split(&mut tri, 0, 1, place).expect("a crossing split");
        assert_eq!(edge, [2, 3]);
        assert_ne!(v, plain);
        assert!(near(v, plain), "{v:?}");
        assert!(tri.split(t, Place::Edge(edge), v));
        let node = (tri.points.len() - 1) as u32;
        assert!(tri.find_edge(0, node).is_some() && tri.find_edge(node, 1).is_some());
        assert!(all_positive(&tri));
    }

    // oracle: property, from NIST ctc_04 ap203's notch (CR #3185, E4-07 step 6.1's crossing split). A prism on the
    // diamond a, e, b, d (y = 0) and its copy at y = 2 (e'.z one ulp below e.z, as on ap203), the front split along
    // a-b into two tags so a-b is a segment, and the store's hull edge d-e crosses it. Flips cannot recover a-b (the
    // near-flat tet on d, e, e', d'), and before the crossing split Si's points converged on the crossing into
    // `NoProgress`; with it, step 6.1 recovers every segment, its first point within `COINCIDENT` of the crossing
    // (x = 158.218901500028, y = 0, z = 10.304378742750972).
    #[test]
    fn a_notch_segment_crossed_by_a_hull_edge_in_a_near_flat_tet_is_recovered_by_the_crossing_split()
     {
        let x = 158.218901500028;
        let nodes = vec![
            p(x, 0., 7.5),
            p(x, 0., 12.90213115280805),
            p(155.086636628073, 0., 10.201065576404025),
            p(160.23008041978, 0., 10.370714531959027),
            p(155.086636628073, 2., 10.201065576404025),
            p(160.23008041978, 2., 10.370714531959026),
            p(x, 2., 7.5),
            p(x, 2., 12.90213115280805),
        ];
        let tags: [(&str, Vec<[usize; 3]>); 7] = [
            ("f1", vec![[0, 3, 1]]),
            ("f2", vec![[0, 1, 2]]),
            ("g", vec![[6, 5, 7], [6, 7, 4]]),
            ("s1", vec![[0, 3, 5], [0, 5, 6]]),
            ("s2", vec![[3, 1, 7], [3, 7, 5]]),
            ("s3", vec![[1, 2, 4], [1, 4, 7]]),
            ("s4", vec![[2, 0, 6], [2, 6, 4]]),
        ];
        // Wound outward: the prism is convex, so a triangle faces away from the centroid.
        let v = |i: usize| xyz(&nodes[i]);
        let c = (0..8).fold([0.; 3], |s, i| {
            [
                s[0] + v(i)[0] / 8.,
                s[1] + v(i)[1] / 8.,
                s[2] + v(i)[2] / 8.,
            ]
        });
        let out = |t: [usize; 3]| {
            let (u, w) = (sub(v(t[1]), v(t[0])), sub(v(t[2]), v(t[0])));
            let n = [
                u[1] * w[2] - u[2] * w[1],
                u[2] * w[0] - u[0] * w[2],
                u[0] * w[1] - u[1] * w[0],
            ];
            if dot(n, sub(v(t[0]), c)) > 0. {
                t
            } else {
                [t[0], t[2], t[1]]
            }
        };
        let boundary: BTreeMap<String, Vec<[usize; 3]>> = tags
            .into_iter()
            .map(|(k, ts)| (k.to_string(), ts.into_iter().map(out).collect()))
            .collect();
        let s = SurfaceMesh {
            nodes,
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        };
        let (_, steiner) = run(&s, &[]);
        assert!(!steiner.is_empty());
        assert!(
            near(steiner[0].at, p(x, 0., 10.304378742750972)),
            "{:?}",
            steiner[0]
        );
    }

    /// A surface with one tag for each triangle, so that every edge is a segment: the outside of `tets`, each triangle turned
    /// away from its tet.
    fn surface_of(nodes: Vec<Point3>, tets: &[[usize; 4]]) -> SurfaceMesh {
        let mut faces: BTreeMap<[usize; 3], [usize; 3]> = BTreeMap::new();
        for t in tets {
            for i in 0..4 {
                let f: Vec<usize> = (0..4).filter(|&j| j != i).map(|j| t[j]).collect();
                let [a, b, c, d] = [f[0], f[1], f[2], t[i]].map(|k| nodes[k]);
                let out = match rumi_predicates::orient3d(a, b, c, d) {
                    Orientation::Positive => [f[0], f[2], f[1]],
                    _ => [f[0], f[1], f[2]],
                };
                let mut key = [f[0], f[1], f[2]];
                key.sort_unstable();
                if faces.remove(&key).is_none() {
                    faces.insert(key, out);
                }
            }
        }
        let boundary: BTreeMap<String, Vec<[usize; 3]>> = (faces.into_values().enumerate())
            .map(|(i, f)| (format!("t{i}"), vec![f]))
            .collect();
        SurfaceMesh {
            nodes,
            shells: vec![boundary.keys().cloned().collect()],
            boundary,
            genus: vec![0],
        }
    }

    /// Given the notch of `a_notch_segment_crossed_by_a_hull_edge...` with a segment on its back as well, straight behind the front
    /// one; when its segments are recovered; then both are.
    /// oracle: property every segment is an edge of the store afterwards
    #[test]
    fn a_segment_straight_behind_a_split_one_is_recovered() {
        let x = 158.218901500028;
        let nodes = vec![
            p(x, 0., 7.5),
            p(x, 0., 12.90213115280805),
            p(155.086636628073, 0., 10.201065576404025),
            p(160.23008041978, 0., 10.370714531959027),
            p(155.086636628073, 2., 10.201065576404025),
            p(160.23008041978, 2., 10.370714531959026),
            p(x, 2., 7.5),
            p(x, 2., 12.90213115280805),
        ];
        // The two halves of the prism, on the two sides of the plane of both segments.
        let wedge = |a: usize, b: usize| [[0, 1, a, b], [0, 1, b, 7], [0, 6, 7, b]];
        let tets = [wedge(3, 5), wedge(2, 4)].concat();
        let (_, steiner) = run(&surface_of(nodes, &tets), &[]);
        let at: Vec<V3> = steiner.iter().map(|s| xyz(&s.at)).collect();
        assert_eq!(at.len(), 2, "{at:?}");
        for (v, y) in at.into_iter().zip([0.0, 2.0]) {
            assert!(
                near(p(v[0], v[1], v[2]), p(x, y, 10.304378742750972)),
                "{v:?}"
            );
        }
    }

    /// Given a ridge (0, 1) just over the edge between its two side nodes (2, 3), and two nodes (4, 5) that make a near-flat
    /// tet with those, the mirror images of each other; when its segments are recovered; then one point on the ridge, where
    /// it goes through that tet, is enough.
    /// oracle: closed-form the plane of the four nodes meets the ridge at y = 50.304847; from NIST ftc_06 rd at 0.052 of its
    /// diagonal, where points were put on the ridge ever closer to that place until the mesh was refused
    #[test]
    fn a_segment_through_a_near_flat_tet_gets_one_point_there() {
        let nodes = vec![
            p(114.3, 51.2690362195043, -96.51999999999313),
            p(114.3, 49.226031692066265, -96.51999999999305),
            p(113.599908927101, 50.240801316519594, -96.54146054528425),
            p(115.00009107289898, 50.24080131651961, -96.54146054528425),
            p(113.56352812063035, 53.9300518851096, -95.30526484068552),
            p(115.03647187936963, 53.9300518851096, -95.30526484068552),
        ];
        let tets = [[0, 1, 2, 4], [0, 1, 3, 4], [0, 3, 4, 5], [1, 3, 4, 5]];
        let (_, steiner) = run(&surface_of(nodes, &tets), &[]);
        let at: Vec<V3> = steiner.iter().map(|s| xyz(&s.at)).collect();
        assert_eq!(at.len(), 1, "{at:?}");
        assert!(
            near(
                steiner[0].at,
                p(114.3, 50.30484726702981, -96.5199999999931)
            ),
            "{at:?}"
        );
    }
}
