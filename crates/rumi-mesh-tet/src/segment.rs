//! Spec E4-07 step 6.1 (ADR-0040): segment recovery by Si's reference-point rule (Si 2015 section 4.1), on the
//! Delaunay store of the working surface. A segment that is not an edge of the store (and that flips of
//! steps 4 and 5 cannot make one) gets a Steiner point at its split point by a located split, unprotected
//! segments first (ADR-0038). Points go on segments only, never inside a patch or the volume.

use std::collections::{BTreeMap, BTreeSet};

use rumi_core::Point3;
use rumi_mesh::SurfaceMesh;

use crate::TetError;
use crate::flip::Place;
use crate::patch::{Patches, patches};
use crate::recover::{
    EdgeState, Steiner, edge_tags, midpoint, missing_edge, recover_edges_marked, split_triangle,
    surface_edges, unprotected,
};
use crate::triangulation::Triangulation;

type V3 = [f64; 3];

fn xyz(p: &Point3) -> V3 {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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

/// Spec E4-07 step 6.1: until every segment of `work` is an edge of `tri`, recover it by flips (spec steps 4, the
/// recovered ones marked in `st`) and, when flips cannot, split the first missing one by [`split_point`] with the
/// located split, on the first segment with no protected tag, else the first of any tag (ADR-0038). The halves
/// are new segments and every other segment is looked at again, so a segment the point encroaches is requeued
/// by being missing. `work` gets the point as node and its triangles split; `steiner` gets the point under the
/// segment's least tag. At `4 * triangles` points: `UnrecoverableEdge`. Returns the patches of step 6.0, computed
/// once and carried across the splits (ADR-0056).
pub(crate) fn recover_segments(
    tri: &mut Triangulation,
    work: &mut SurfaceMesh,
    protected: &[&str],
    steiner: &mut Vec<Steiner>,
    st: &mut EdgeState,
) -> Result<Patches, TetError> {
    let cap = 4 * work.boundary.values().map(Vec::len).sum::<usize>();
    // Step 6.0 is computed once; each split updates it (ADR-0056).
    let mut found = patches(work);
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
            return Err(missing_edge(work, &all, a, b));
        }
        let tag = edge_tags(work, a, b)
            .into_iter()
            .next()
            .unwrap_or_default()
            .to_string();
        let no_progress = || TetError::NoProgress {
            a: a as usize,
            b: b as usize,
            tag: tag.clone(),
        };
        let seg = [a as usize, b as usize];
        let at = split_point(&tri.points, seg, kinds.type1.get(&seg).copied())
            .ok_or_else(no_progress)?;
        let node = tri.points.len();
        let (t, place) = tri.place(at);
        // Within `COINCIDENT` of a node of the tet holding the point: no progress (step 6.1c).
        let near = tri.tets[t as usize].v.iter().any(|&v| {
            (v as usize) < tri.points.len()
                && crate::within_coincident(&at, &tri.points[v as usize])
        });
        if place == Place::Node || near {
            return Err(no_progress());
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
            return Err(TetError::InvalidSurface {
                detail: format!(
                    "Steiner point on {a}-{b} cannot be inserted: it lies on a node, a recovered surface triangle or edge, or makes a tet flat"
                ),
            });
        }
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
        kinds.split(seg, node);
        steiner.push(Steiner { at, tag });
    }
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
}
