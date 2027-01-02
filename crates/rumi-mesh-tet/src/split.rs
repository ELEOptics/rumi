//! The split rounds of spec E4-08 step 1 (CR #3223, CR #3419): where the restoring step leaves interior faces that are not
//! locally Delaunay, every such face is pinned by walls. [`recover_split`] splits the subsegments that pin one (its own
//! edges that the segment between its two apexes does not pass strictly inside), or with none at any face the encroached
//! ones at the faces' nodes, at E4-07 step 6.1's point, and recovers the split surface again, round after round, until the
//! restoring step leaves no face or the cap is reached. Encroachment is decided in `f64`, as refinement decides it
//! (spec E4-08, "The `f64` decision": it only chooses which point goes in).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rumi_core::tolerance::FACET_SPLIT_ROUNDS;
use rumi_core::{Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_predicates::{Orientation, insphere, orient3d};

use crate::flip::facet;
use crate::patch::{Patches, patches};
#[cfg(test)]
use crate::recover::recover_carried;
use crate::recover::recover_carried_within;
use crate::recover::{edge_tags, split_triangle};
use crate::segment::split_point;
use crate::{Recovered, SearchLimits, Steiner, TetError, restore};

/// `recover`, then, while the restoring step (spec E4-08 step 1) would leave interior faces that are not locally
/// Delaunay, a split round: each subsegment that is an edge of such a face and that the segment between the face's two apexes
/// does not pass strictly inside is split at E4-07 step 6.1's point (type-0 rule), and the recovered surface with the splits
/// is recovered again. With no such subsegment at any face, each one at a node of a face pair that a vertex of the tets around
/// either of its ends strictly encroaches (inside its diametral ball) is split instead. At most `max_rounds` rounds; with
/// none it is `recover`.
///
/// A patch that recovery refuses (`UnrecoverableFacet`, E4-07 step 6.2 (5), CR #3294) takes a facet round first: the
/// outline subsegments of that patch that a node of the surface strictly encroaches are split at 6.1's point (type-0
/// rule); with none, the patch's triangles whose diametral sphere a node strictly encroaches are split at their
/// circumcentre inside the patch, or at the outline subsegment that point encroaches (type-1 rule). The carried patches
/// split with them (ADR-0056), and the split surface is recovered again; at most `FACET_SPLIT_ROUNDS` facet rounds,
/// which do not count against `max_rounds`.
///
/// The result is the last round's [`Recovered`], except that `steiner` reports every point past the input's nodes, in
/// node order: each round's recovery points and split points (a split point takes the least tag of the subsegment's
/// triangles, as 6.1's does; a point inside a patch takes the patch's tag). `flips` are the last round's, on its
/// surface.
///
/// # Errors
///
/// As [`recover`](crate::recover()) for any round: `UnrecoverableFacet` when the refused patch has no encroached outline
/// subsegment and no point goes in inside it, or after `FACET_SPLIT_ROUNDS` facet rounds. `NotDelaunayAfterSplits { faces, rounds }` when faces are still left after a round
/// and either `max_rounds` rounds have run or no subsegment can be split. With no round made, faces left are not an
/// error here: `refine` refuses them (`NotDelaunay`).
pub fn recover_split(
    surface: &SurfaceMesh,
    protected: &[&str],
    max_rounds: usize,
) -> Result<Recovered, TetError> {
    rounds(
        surface,
        protected,
        Stop::After(max_rounds),
        SearchLimits::default(),
    )
}

/// [`recover_split`] for the in-house mesher, with the caller's limits on its searches (`Circling` past
/// [`SearchLimits::find_steps_per_tet`]), and with a limit on the rounds that do not help in place of one on all rounds: it
/// gives up after `max_rounds` rounds in a row that leave no fewer faces than the fewest left so far, as `SplitsStalled` (spec
/// E4-08 step 1, CR #3689). The number of faces is whole and falls in between, so the rounds end.
pub fn recover_split_within(
    surface: &SurfaceMesh,
    protected: &[&str],
    max_rounds: u32,
    limits: SearchLimits,
) -> Result<Recovered, TetError> {
    rounds(surface, protected, Stop::WithoutGain(max_rounds), limits)
}

/// When the split rounds give up.
#[derive(Clone, Copy)]
enum Stop {
    /// After this many rounds.
    After(usize),
    /// After this many rounds in a row that leave no fewer faces than the fewest left so far.
    WithoutGain(u32),
}

impl Stop {
    /// Whether the rounds give up, from the faces left by the recovery before the first round and by each round so far.
    fn reached(self, left: &[usize]) -> bool {
        match self {
            Stop::After(most) => left.len() > most,
            Stop::WithoutGain(most) => {
                let fewest = left.iter().min();
                let since = left.iter().position(|f| Some(f) == fewest);
                since.is_some_and(|i| left.len() - 1 - i >= most as usize)
            }
        }
    }
}

/// The split rounds of [`recover_split`] and [`recover_split_within`], until `stop`.
fn rounds(
    surface: &SurfaceMesh,
    protected: &[&str],
    stop: Stop,
    limits: SearchLimits,
) -> Result<Recovered, TetError> {
    let mut work = surface.clone();
    // The points of `work` past the input's nodes, in node order.
    let mut added: Vec<Steiner> = Vec::new();
    // The faces left by the first recovery and by each round.
    let mut left = Vec::new();
    // Step 6.0's patches, carried from round to round as within one (ADR-0056).
    let mut carried: Option<Patches> = None;
    let mut facet_rounds = 0;
    loop {
        // The patches this recovery starts from, kept for a facet round (E4-07 step 6.2 (5)); with none carried they are
        // computed from `work` again, as recovery computes them.
        let kept = carried.clone();
        let mut refused = None;
        let mut r = match recover_carried_within(
            &work,
            protected,
            carried.take(),
            limits.find_steps_per_tet,
            &mut refused,
        ) {
            Err(TetError::UnrecoverableFacet { nodes, tag })
                if facet_rounds < FACET_SPLIT_ROUNDS =>
            {
                let start = kept.unwrap_or_else(|| patches(&work));
                let split = match holding(&work, &start, &nodes, &tag)
                    .or_else(|| of_plane(&start, refused?, &tag))
                {
                    Some(pi) => split_patch(&mut work, start, pi, &mut added),
                    None => None,
                };
                match split {
                    Some(p) => {
                        carried = Some(p);
                        facet_rounds += 1;
                        continue;
                    }
                    None => return Err(TetError::UnrecoverableFacet { nodes, tag }),
                }
            }
            r => r?,
        };
        added.extend(r.steiner.iter().cloned());
        let (faces, segs) = stuck(&r);
        left.push(faces);
        let stopped = stop.reached(&left);
        let next = if faces == 0 || stopped {
            None
        } else {
            split(&r, surface, &segs, &mut added)
        };
        match next {
            Some((w, p)) => {
                work = w;
                carried = Some(p);
            }
            None if faces > 0 && left.len() > 1 => {
                let rounds = left.len() - 1;
                return Err(match stop {
                    Stop::WithoutGain(limit) if stopped => TetError::SplitsStalled {
                        faces,
                        rounds,
                        limit,
                    },
                    _ => TetError::NotDelaunayAfterSplits { faces, rounds },
                });
            }
            None => {
                r.steiner = added;
                return Ok(r);
            }
        }
    }
}

/// E4-07 step 6.2 (5) (CR #3294): the outline subsegments of `outline` that a node of `nodes` strictly encroaches
/// (inside the diametral ball: (p - a) . (p - b) < 0, decided in `f64` as E4-08's "The `f64` decision"), in outline
/// order.
fn encroached_outline(nodes: &[Point3], outline: &[[usize; 2]]) -> Vec<[usize; 2]> {
    let xyz = |q: &Point3| [q.x.value(), q.y.value(), q.z.value()];
    outline
        .iter()
        .copied()
        .filter(|&[a, b]| {
            let (pa, pb) = (xyz(&nodes[a]), xyz(&nodes[b]));
            nodes.iter().enumerate().any(|(i, q)| {
                let pq = xyz(q);
                i != a
                    && i != b
                    && (0..3)
                        .map(|k| (pq[k] - pa[k]) * (pq[k] - pb[k]))
                        .sum::<f64>()
                        < 0.0
            })
        })
        .collect()
}

/// The refused patch by the nodes of its reported triangle: the patch of `start` with tag `tag` holding a
/// triangle that holds every node of `nodes` that `work` has. Recovery reports the least triangle of its own split
/// patch, which can hold a point it added, and each piece of a split triangle keeps a subset of its parent's nodes
/// (CR #3380, the user's "Split the facet fix out", 2026-12-20). `None` when no patch or more than one holds them.
fn holding(work: &SurfaceMesh, start: &Patches, nodes: &[usize; 3], tag: &str) -> Option<usize> {
    let known: Vec<usize> = nodes
        .iter()
        .copied()
        .filter(|&n| n < work.nodes.len())
        .collect();
    let mut found = (0..start.patches.len()).filter(|&i| {
        let p = &start.patches[i];
        p.tag == tag
            && p.triangles
                .iter()
                .any(|t| known.iter().all(|n| t.contains(n)))
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// The patch of `start` with tag `tag` that lies in the plane of the three input nodes `plane`, which no split changes
/// (ADR-0056): the one that carries them, or the one with that triangle. It names the refused patch where two patches of
/// a tag share the nodes [`holding`] looks for, as the two sides of one segment do.
fn of_plane(start: &Patches, plane: [usize; 3], tag: &str) -> Option<usize> {
    let mut of_tag = (0..start.patches.len()).filter(|&i| start.patches[i].tag == tag);
    let seed = |i: &usize| {
        let p = &start.patches[*i];
        p.plane == plane || (p.triangles.iter()).any(|t| plane.iter().all(|n| t.contains(n)))
    };
    of_tag.find(seed)
}

/// A facet round on `work` (E4-07 step 6.2 (5)) for the refused patch `pi` of `start`. Each outline subsegment of that
/// patch that a node encroaches is split at 6.1's point. With none, each triangle of the patch whose diametral sphere a
/// node encroaches is split at its circumcentre inside the patch ([`insert_in_patch`]), or, where that point encroaches an
/// outline subsegment, the subsegment is split instead (Shewchuk 1998, type-1 rule; the user's "(A) Split inside the
/// facet"). `work` and `start` are split with each point and the points appended to `added`. `None` when no point goes
/// in.
fn split_patch(
    work: &mut SurfaceMesh,
    mut start: Patches,
    pi: usize,
    added: &mut Vec<Steiner>,
) -> Option<Patches> {
    let mut any = false;
    for e in encroached_outline(&work.nodes, &start.patches[pi].outline.clone()) {
        any |= split_outline(work, &mut start, e, added);
    }
    if any {
        return Some(start);
    }
    for t in encroached_triangles(&work.nodes, &start.patches[pi].triangles.clone()) {
        // An earlier point of this round may have replaced `t`.
        if !start.patches[pi].triangles.contains(&t) {
            continue;
        }
        let c = circumcentre(&work.nodes, t);
        let hit = encroached_by(&work.nodes, &start.patches[pi].outline, c);
        if hit.is_empty() {
            any |= insert_in_patch(work, &mut start, pi, c, added);
        } else {
            for e in hit {
                any |= split_outline(work, &mut start, e, added);
            }
        }
    }
    any.then_some(start)
}

/// Split the outline subsegment `a`-`b` at 6.1's point, reported under the least tag of its triangles; `work` and
/// `start` are split with it and the point appended to `added`. `false`, changing nothing, when 6.1 gives no point.
fn split_outline(
    work: &mut SurfaceMesh,
    start: &mut Patches,
    [a, b]: [usize; 2],
    added: &mut Vec<Steiner>,
) -> bool {
    let Some(at) = split_point(&work.nodes, [a, b], None) else {
        return false;
    };
    let t = edge_tags(work, a as u32, b as u32)
        .into_iter()
        .next()
        .unwrap_or_default()
        .to_string();
    let m = work.nodes.len();
    work.nodes.push(at);
    for tris in work.boundary.values_mut() {
        *tris = tris
            .iter()
            .flat_map(|&t| split_triangle(t, a, b, m))
            .collect();
    }
    start.split(a, b, m);
    added.push(Steiner { at, tag: t });
    true
}

fn xyz(q: Point3) -> [f64; 3] {
    [q.x.value(), q.y.value(), q.z.value()]
}

fn point(c: [f64; 3]) -> Point3 {
    Point3 {
        x: Length::new(c[0]),
        y: Length::new(c[1]),
        z: Length::new(c[2]),
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The circumcentre of the triangle `t`, in its plane: p0 + s1 e1 + s2 e2, with e1 = p1 - p0, e2 = p2 - p0 and
/// (s1, s2) solving |c - p0| = |c - p1| = |c - p2| (a constructed point, as 6.1's; `f64`).
fn circumcentre(nodes: &[Point3], t: [usize; 3]) -> Point3 {
    let [p0, p1, p2] = t.map(|i| xyz(nodes[i]));
    let (e1, e2) = (sub(p1, p0), sub(p2, p0));
    let (a11, a12, a22) = (dot(e1, e1), dot(e1, e2), dot(e2, e2));
    let det = 2.0 * (a11 * a22 - a12 * a12);
    let (s1, s2) = (a22 * (a11 - a12) / det, a11 * (a22 - a12) / det);
    point([0, 1, 2].map(|k| p0[k] + s1 * e1[k] + s2 * e2[k]))
}

/// The triangles of `tris` whose diametral sphere (centred at the circumcentre, through the corners) a node of `nodes`
/// other than their own strictly encroaches, in `tris` order; decided in `f64`, as E4-08's "The `f64` decision" decides
/// a subfacet's encroachment.
fn encroached_triangles(nodes: &[Point3], tris: &[[usize; 3]]) -> Vec<[usize; 3]> {
    let mut by_x: Vec<(f64, usize)> = nodes
        .iter()
        .enumerate()
        .map(|(i, q)| (q.x.value(), i))
        .collect();
    by_x.sort_by(|a, b| a.0.total_cmp(&b.0));
    tris.iter()
        .copied()
        .filter(|&t| {
            let c = xyz(circumcentre(nodes, t));
            let to_c = |i: usize| sub(xyz(nodes[i]), c);
            let r2 = dot(to_c(t[0]), to_c(t[0]));
            if !r2.is_finite() {
                return false;
            }
            let r = r2.sqrt();
            let lo = by_x.partition_point(|&(x, _)| x < c[0] - r);
            by_x[lo..]
                .iter()
                .take_while(|&&(x, _)| x <= c[0] + r)
                .any(|&(_, i)| !t.contains(&i) && dot(to_c(i), to_c(i)) < r2)
        })
        .collect()
}

/// The subsegments of `outline` whose diametral ball strictly holds `c`, decided in `f64` as [`encroached_outline`].
fn encroached_by(nodes: &[Point3], outline: &[[usize; 2]], c: Point3) -> Vec<[usize; 2]> {
    let c = xyz(c);
    outline
        .iter()
        .copied()
        .filter(|&[a, b]| dot(sub(c, xyz(nodes[a])), sub(c, xyz(nodes[b]))) < 0.0)
        .collect()
}

/// Insert `c` into patch `pi` of `start` and into `work` (E4-07 step 6.2 (5)): Bowyer-Watson in the patch's plane,
/// the outline kept. The cavity is the triangle of the patch holding `c` and the triangles reached from it across edges
/// inside the patch whose circumcircle strictly holds `c`; it is replaced by the fan from `c` to its boundary, in the
/// place of its first triangle in each list, and `c` is reported under the patch's tag (E4-08, "The Steiner tag rule").
/// Every decision is an exact predicate against an apex off the patch's carried plane: a side in the plane is the
/// `orient3d` of the two points, the third and the apex, and a circumcircle holds a point of the plane exactly when the
/// sphere through it and the apex does (`insphere`). `false`, changing nothing, when no triangle of the patch holds `c`
/// or a fan triangle would not be wound as the patch.
fn insert_in_patch(
    work: &mut SurfaceMesh,
    start: &mut Patches,
    pi: usize,
    c: Point3,
    added: &mut Vec<Steiner>,
) -> bool {
    let patch = &start.patches[pi];
    let at = |i: usize| work.nodes[i];
    let apex = {
        let [q0, q1, q2] = patch.plane.map(|i| xyz(at(i)));
        let n = cross(sub(q1, q0), sub(q2, q0));
        let scale = (dot(sub(q1, q0), sub(q1, q0)) / dot(n, n)).sqrt();
        point([0, 1, 2].map(|k| q0[k] + n[k] * scale))
    };
    let side = |a: usize, b: usize, p: Point3| orient3d(at(a), at(b), p, apex);
    let wound = |t: [usize; 3]| side(t[0], t[1], at(t[2]));
    let holds = |t: [usize; 3]| {
        let w = wound(t);
        w != Orientation::Zero && (0..3).all(|e| side(t[e], t[(e + 1) % 3], c) != opposite(w))
    };
    let in_circle = |t: [usize; 3]| match wound(t) {
        Orientation::Positive => insphere(at(t[0]), at(t[1]), at(t[2]), apex, c),
        Orientation::Negative => insphere(at(t[1]), at(t[0]), at(t[2]), apex, c),
        Orientation::Zero => Orientation::Zero,
    } == Orientation::Positive;
    let tris = &patch.triangles;
    let Some(seed) = tris.iter().position(|&t| holds(t)) else {
        return false;
    };
    let key = |a: usize, b: usize| [a.min(b), a.max(b)];
    let mut by_edge: HashMap<[usize; 2], Vec<usize>> = HashMap::new();
    for (k, t) in tris.iter().enumerate() {
        for e in 0..3 {
            by_edge
                .entry(key(t[e], t[(e + 1) % 3]))
                .or_default()
                .push(k);
        }
    }
    let mut cavity: BTreeSet<usize> = BTreeSet::from([seed]);
    let mut stack = vec![seed];
    while let Some(k) = stack.pop() {
        let t = tris[k];
        for e in 0..3 {
            let across = &by_edge[&key(t[e], t[(e + 1) % 3])];
            if across.len() != 2 {
                continue;
            }
            for &j in across {
                if !cavity.contains(&j) && in_circle(tris[j]) {
                    cavity.insert(j);
                    stack.push(j);
                }
            }
        }
    }
    let mut uses: HashMap<[usize; 2], usize> = HashMap::new();
    for &k in &cavity {
        let t = tris[k];
        for e in 0..3 {
            *uses.entry(key(t[e], t[(e + 1) % 3])).or_default() += 1;
        }
    }
    let w = wound(tris[seed]);
    let m = work.nodes.len();
    let mut fan: Vec<[usize; 3]> = Vec::new();
    for &k in &cavity {
        let t = tris[k];
        for e in 0..3 {
            let (a, b) = (t[e], t[(e + 1) % 3]);
            if uses[&key(a, b)] == 1 {
                if side(a, b, c) != w {
                    return false;
                }
                fan.push([a, b, m]);
            }
        }
    }
    let removed: BTreeSet<[usize; 3]> = cavity.iter().map(|&k| tris[k]).collect();
    let replace = |list: &mut Vec<[usize; 3]>| {
        let mut out = Vec::with_capacity(list.len() + fan.len());
        let mut placed = false;
        for &t in list.iter() {
            if !removed.contains(&t) {
                out.push(t);
            } else if !placed {
                out.extend(fan.iter().copied());
                placed = true;
            }
        }
        *list = out;
    };
    let tag = patch.tag.clone();
    work.nodes.push(c);
    if let Some(list) = work.boundary.get_mut(&tag) {
        replace(list);
    }
    replace(&mut start.patches[pi].triangles);
    added.push(Steiner { at: c, tag });
    true
}

fn opposite(o: Orientation) -> Orientation {
    match o {
        Orientation::Positive => Orientation::Negative,
        Orientation::Negative => Orientation::Positive,
        Orientation::Zero => Orientation::Zero,
    }
}

/// The faces the restoring step leaves on `r` (on a copy) and the subsegments a split round splits for them, sorted: those
/// that pin a face ([`pinning`]), and with none at any face the encroached ones at the faces' nodes.
fn stuck(r: &Recovered) -> (usize, BTreeSet<[u32; 2]>) {
    let (mut store, mut patches) = (r.store.clone(), r.patches.clone());
    let faces = restore::restore(&mut store, &mut patches).faces;
    if faces == 0 {
        return (0, BTreeSet::new());
    }
    let tri = &store.tri;
    // The subsegments: per patch, the edges one of its triangles uses.
    let mut segs: HashSet<[u32; 2]> = HashSet::new();
    for p in &patches {
        let mut uses: HashMap<[u32; 2], usize> = HashMap::new();
        for t in &p.triangles {
            for k in 0..3 {
                let (a, b) = (t[k] as u32, t[(k + 1) % 3] as u32);
                *uses.entry([a.min(b), a.max(b)]).or_default() += 1;
            }
        }
        segs.extend(uses.into_iter().filter(|&(_, n)| n == 1).map(|(e, _)| e));
    }
    let bad = restore::violations(&store);
    let pins: BTreeSet<[u32; 2]> = bad
        .iter()
        .flat_map(|&(t, i)| {
            let v = tri.tets[t as usize].v;
            let f = facet(v, i);
            let far = tri.tets[tri.tets[t as usize].adj[i] as usize].v;
            let apex = far.into_iter().find(|u| !f.contains(u));
            apex.map_or(Vec::new(), |e| pinning(&tri.points, f, [v[i], e]))
        })
        .filter(|e| segs.contains(e))
        .collect();
    if !pins.is_empty() {
        return (faces, pins);
    }
    // No subsegment pins a face: the encroached ones at the five nodes of each stuck face pair.
    let mut five: HashSet<u32> = HashSet::new();
    for &(t, i) in &bad {
        let tv = tri.tets[t as usize].v;
        five.extend(tv);
        five.extend(tri.tets[tri.tets[t as usize].adj[i] as usize].v);
    }
    let near: Vec<[u32; 2]> = segs
        .into_iter()
        .filter(|e| five.contains(&e[0]) || five.contains(&e[1]))
        .collect();
    // The vertices of the tets around each end of those subsegments.
    let ends: HashSet<u32> = near.iter().flatten().copied().collect();
    let mut around: HashMap<u32, Vec<u32>> = HashMap::new();
    for t in tri.tets.iter().filter(|t| !t.is_ghost()) {
        for &v in &t.v {
            if ends.contains(&v) {
                around.entry(v).or_default().extend(t.v);
            }
        }
    }
    let xyz = |v: u32| {
        let q = tri.points[v as usize];
        [q.x.value(), q.y.value(), q.z.value()]
    };
    let encroaches = |[a, b]: [u32; 2], p: u32| {
        let (pa, pb, pp) = (xyz(a), xyz(b), xyz(p));
        (0..3)
            .map(|k| (pp[k] - pa[k]) * (pp[k] - pb[k]))
            .sum::<f64>()
            < 0.0
    };
    let out = near
        .into_iter()
        .filter(|e| {
            e.iter()
                .filter_map(|v| around.get(v))
                .flatten()
                .any(|&q| !e.contains(&q) && encroaches(*e, q))
        })
        .collect();
    (faces, out)
}

/// The surface of `r` (its nodes, its patches per tag, `input`'s shells and genus) with each of `segs` split at E4-07
/// step 6.1's point, the points appended to `added`, and `r`'s carried patches split the same way (ADR-0056); `None`
/// when no subsegment can be split (no point off its ends).
fn split(
    r: &Recovered,
    input: &SurfaceMesh,
    segs: &BTreeSet<[u32; 2]>,
    added: &mut Vec<Steiner>,
) -> Option<(SurfaceMesh, Patches)> {
    let mut carried = r.carried.clone();
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
    for p in &r.patches {
        boundary
            .entry(p.tag.clone())
            .or_default()
            .extend(p.triangles.iter().copied());
    }
    let mut next = SurfaceMesh {
        nodes: r.mesh.nodes.clone(),
        boundary,
        shells: input.shells.clone(),
        genus: input.genus.clone(),
    };
    let mut any = false;
    for &[a, b] in segs {
        let Some(at) = split_point(&next.nodes, [a as usize, b as usize], None) else {
            continue;
        };
        let tag = edge_tags(&next, a, b)
            .into_iter()
            .next()
            .unwrap_or_default()
            .to_string();
        let m = next.nodes.len();
        next.nodes.push(at);
        for tris in next.boundary.values_mut() {
            *tris = tris
                .iter()
                .flat_map(|&t| split_triangle(t, a as usize, b as usize, m))
                .collect();
        }
        carried.split(a as usize, b as usize, m);
        added.push(Steiner { at, tag });
        any = true;
    }
    any.then_some((next, carried))
}

/// The edges of the face `f` that pin it (spec E4-08 step 1): those the segment between the apexes `d` and `e` of its two
/// tets does not pass strictly inside, by exact `orient3d`. Past an edge, the 2-3 flip that would remove the face makes an
/// inverted tet, and what removes it is a flip of that edge; with none, the 2-3 flip is there. The segment meets the plane
/// of `f` left of the directed edge x-y exactly when d, e, x, y wind against the face seen from `d`.
fn pinning(points: &[Point3], f: [u32; 3], [d, e]: [u32; 2]) -> Vec<[u32; 2]> {
    let at = |v: u32| points[v as usize];
    let inside = opposite(orient3d(at(f[0]), at(f[1]), at(f[2]), at(d)));
    (0..3)
        .map(|k| [f[k], f[(k + 1) % 3]])
        .filter(|&[x, y]| orient3d(at(d), at(e), at(x), at(y)) != inside)
        .map(|[x, y]| [x.min(y), x.max(y)])
        .collect()
}

/// [`recover_split`] with the subsegments of each round given, for a test that needs one split surface whatever the rule.
#[cfg(test)]
pub(crate) fn recover_with_splits(surface: &SurfaceMesh, rounds: &[&[[u32; 2]]]) -> Recovered {
    let (mut work, mut carried, mut added) = (surface.clone(), None, Vec::new());
    for segs in rounds {
        let r = recover_carried(&work, &[], carried).expect("recovers");
        added.extend(r.steiner.iter().cloned());
        let segs = segs.iter().copied().collect();
        let (next, patches) = split(&r, surface, &segs, &mut added).expect("splits");
        (work, carried) = (next, Some(patches));
    }
    let mut r = recover_carried(&work, &[], carried).expect("recovers");
    added.extend(r.steiner.iter().cloned());
    r.steiner = added;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`split_patch`] on the patch that [`holding`] finds.
    fn facet_split(
        work: &mut SurfaceMesh,
        start: Patches,
        nodes: &[usize; 3],
        tag: &str,
        added: &mut Vec<Steiner>,
    ) -> Option<Patches> {
        let pi = holding(work, &start, nodes, tag)?;
        split_patch(work, start, pi, added)
    }
    use rumi_core::{Length, Point3};

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// Given a tetrahedron's surface, each face its own tag and so its own patch; when a split round splits its edge
    /// 0-1; then the patches carried to the next round are the four faces, the two that held 0-1 each in two halves, and
    /// the segments are the six edges with 0-1 replaced by its halves: the edge from the point to the far vertex of each
    /// split face is inside that face's patch, not a segment.
    /// oracle: closed-form ADR-0056, decision 1: each half of a split triangle joins its parent's patch, whose outline is
    /// updated in place
    #[test]
    fn a_split_round_carries_each_half_in_its_parents_patch() {
        let surface = SurfaceMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
            ],
            boundary: [
                ("a", [0, 2, 1]),
                ("b", [0, 1, 3]),
                ("c", [0, 3, 2]),
                ("d", [1, 2, 3]),
            ]
            .into_iter()
            .map(|(t, f)| (t.to_string(), vec![f]))
            .collect(),
            shells: vec![["a", "b", "c", "d"].map(String::from).to_vec()],
            genus: vec![0],
        };
        let r = crate::recover(&surface, &[]).expect("a tetrahedron recovers");
        assert_eq!(r.mesh.nodes.len(), 4, "no recovery point");
        let segs: BTreeSet<[u32; 2]> = [[0, 1]].into_iter().collect();
        let (next, carried) =
            split(&r, &surface, &segs, &mut Vec::new()).expect("0-1 is split at its midpoint");
        assert_eq!(next.nodes.len(), 5);
        assert_eq!(carried.patches.len(), 4, "one patch per face");
        for patch in &carried.patches {
            assert_eq!(
                patch.triangles, next.boundary[&patch.tag],
                "patch {}: its triangles are the face's",
                patch.tag
            );
        }
        let halves: Vec<usize> = carried
            .patches
            .iter()
            .map(|patch| patch.triangles.len())
            .collect();
        assert_eq!(halves, [2, 2, 1, 1], "faces a and b in halves");
        assert_eq!(
            carried.segments,
            [[0, 2], [0, 3], [0, 4], [1, 2], [1, 3], [1, 4], [2, 3]],
            "segments"
        );
    }

    /// Given the face (0,0,0), (1,0,0), (0,1,0) and two apexes straight above and below one point of its plane; when the edges
    /// that pin it are taken, for every order of the face's corners and both orders of the apexes; then there are none with
    /// the point inside the face, the edges the point is past with it outside, and the edge it is on with it on one.
    /// oracle: closed-form the apex segment meets the plane at (x, y), inside exactly when x > 0, y > 0 and x + y < 1
    #[test]
    fn a_face_is_pinned_by_the_edges_its_apex_segment_does_not_pass_inside() {
        let corners = [p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0)];
        // Edges by corner: 0-1 is y = 0, 0-2 is x = 0, 1-2 is x + y = 1.
        let cases = [
            ((0.25, 0.25), vec![]),
            ((0.5, -0.25), vec![[0, 1]]),
            ((0.75, 0.75), vec![[1, 2]]),
            ((-0.25, -0.25), vec![[0, 1], [0, 2]]),
            ((0.5, 0.0), vec![[0, 1]]),
            ((1.5, -0.25), vec![[0, 1], [1, 2]]),
        ];
        for ((x, y), want) in cases {
            for order in [
                [0, 1, 2],
                [1, 2, 0],
                [2, 0, 1],
                [0, 2, 1],
                [2, 1, 0],
                [1, 0, 2],
            ] {
                for z in [1.0, -1.0] {
                    let points = [
                        corners[0],
                        corners[1],
                        corners[2],
                        p(x, y, z),
                        p(x, y, -2.0 * z),
                    ];
                    let mut got = pinning(&points, order, [3, 4]);
                    got.sort_unstable();
                    assert_eq!(got, want, "({x}, {y}), corners {order:?}, apex at {z}");
                }
            }
        }
    }

    /// Given a patch outline of three subsegments and five nodes: one strictly inside the diametral ball of 0-1, one on
    /// that ball's sphere and the others outside every ball; when the outline's encroached subsegments are taken (E4-07
    /// step 6.2 (5), CR #3294); then only 0-1 is, since a node on the sphere does not strictly encroach.
    /// oracle: closed-form a point p is strictly inside the diametral ball of a-b exactly when (p - a) . (p - b) < 0:
    /// node 2 gives -0.75, node 3 gives 0, and every other pair is positive or zero
    #[test]
    fn a_refused_patchs_split_subsegments_are_those_a_node_strictly_encroaches() {
        let nodes = [
            p(0.0, 0.0, 0.0),
            p(2.0, 0.0, 0.0),
            p(1.0, 0.5, 0.0),
            p(1.0, 1.0, 0.0),
            p(0.0, -5.0, 0.0),
        ];
        let outline = [[0, 1], [1, 4], [4, 0]];
        assert_eq!(encroached_outline(&nodes, &outline), vec![[0, 1]]);
    }

    /// Given a tetrahedron's surface, each face its own patch, whose base face `a` (0, 2, 1) has its vertex 2 inside the
    /// diametral ball of 0-1 and no other outline subsegment encroached; when `a` takes a facet round (E4-07 step 6.2
    /// (5), CR #3294); then 0-1 alone is split, on the segment, the point reported with the least tag of its faces, and
    /// the carried patches of `a` and `b` each hold two halves; and a tag with no patch takes no round.
    /// oracle: closed-form (p - a) . (p - b) for each node and outline subsegment: node 2 on 0-1 gives -0.75, node 3 on
    /// 0-1 gives 0.09, every other pair is positive; ADR-0056, decision 1: each half joins its parent's patch
    #[test]
    fn a_facet_round_splits_only_the_encroached_subsegment_and_carries_the_halves() {
        let mut work = SurfaceMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(2.0, 0.0, 0.0),
                p(1.0, 0.5, 0.0),
                p(1.0, 0.3, 1.0),
            ],
            boundary: [
                ("a", [0, 2, 1]),
                ("b", [0, 1, 3]),
                ("c", [0, 3, 2]),
                ("d", [1, 2, 3]),
            ]
            .into_iter()
            .map(|(t, f)| (t.to_string(), vec![f]))
            .collect(),
            shells: vec![["a", "b", "c", "d"].map(String::from).to_vec()],
            genus: vec![0],
        };
        let mut added = Vec::new();
        let start = patches(&work);
        let carried = facet_split(&mut work, start, &[0, 1, 2], "a", &mut added)
            .expect("0-1 is encroached by node 2");
        assert_eq!(work.nodes.len(), 5);
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].tag, "a");
        let m = &work.nodes[4];
        assert_eq!((m.y.value(), m.z.value()), (0.0, 0.0), "on the segment 0-1");
        assert!(m.x.value() > 0.0 && m.x.value() < 2.0, "inside 0-1: {m:?}");
        let halves: Vec<(&str, usize)> = carried
            .patches
            .iter()
            .map(|patch| (patch.tag.as_str(), patch.triangles.len()))
            .collect();
        assert_eq!(halves, [("a", 2), ("b", 2), ("c", 1), ("d", 1)]);
        for patch in &carried.patches {
            assert_eq!(
                patch.triangles, work.boundary[&patch.tag],
                "patch {}",
                patch.tag
            );
        }
        let start = patches(&work);
        assert!(
            facet_split(&mut work, start, &[0, 1, 2], "z", &mut added).is_none(),
            "no patch z"
        );
    }

    /// Given a square pyramid 10 mm across and 1 mm high, its base `a` (z = 0) two triangles on the diagonal 0-2 and
    /// its apex over the centre; when `a` takes a facet round (E4-07 step 6.2 (5), the user's "(A) Split inside the
    /// facet"); then no outline subsegment is encroached, both base triangles are (the apex is 1 mm from their
    /// circumcentre, inside the radius 50^0.5), and the first is split at its circumcentre (5, 5, 0) inside the patch:
    /// one point under `a`, both triangles replaced by the fan of four from it, each wound as the base (normal -z).
    /// oracle: closed-form a right triangle's circumcentre is its hypotenuse's midpoint, (5, 5, 0), radius 50^0.5;
    /// (c - a) . (c - b) = 25 - 25 = 0 for each outline side, so the point encroaches none; the apex is 26^0.5 > 5 from
    /// each side's midpoint
    #[test]
    fn a_patch_with_no_encroached_outline_is_split_inside_at_an_encroached_triangles_circumcentre()
    {
        let mut work = SurfaceMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(10.0, 0.0, 0.0),
                p(10.0, 10.0, 0.0),
                p(0.0, 10.0, 0.0),
                p(5.0, 5.0, 1.0),
            ],
            boundary: [
                ("a", vec![[0, 2, 1], [0, 3, 2]]),
                ("b", vec![[0, 1, 4]]),
                ("c", vec![[1, 2, 4]]),
                ("d", vec![[2, 3, 4]]),
                ("e", vec![[3, 0, 4]]),
            ]
            .into_iter()
            .map(|(t, f)| (t.to_string(), f))
            .collect(),
            shells: vec![["a", "b", "c", "d", "e"].map(String::from).to_vec()],
            genus: vec![0],
        };
        let start = patches(&work);
        let pa = &start
            .patches
            .iter()
            .find(|x| x.tag == "a")
            .expect("a")
            .outline;
        assert!(encroached_outline(&work.nodes, pa).is_empty());
        assert_eq!(
            encroached_triangles(&work.nodes, &work.boundary["a"]),
            [[0, 2, 1], [0, 3, 2]]
        );
        let mut added = Vec::new();
        let carried = facet_split(&mut work, start, &[0, 1, 2], "a", &mut added)
            .expect("a point inside the base");
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].tag, "a");
        assert_eq!(xyz(added[0].at), [5.0, 5.0, 0.0]);
        let base = &work.boundary["a"];
        assert_eq!(base.len(), 4, "{base:?}");
        for &t in base {
            assert!(t.contains(&5), "{t:?} is a fan triangle");
            let [a, b, c] = t.map(|i| xyz(work.nodes[i]));
            assert!(
                cross(sub(b, a), sub(c, a))[2] < 0.0,
                "{t:?} wound as the base"
            );
        }
        let pa = carried.patches.iter().find(|x| x.tag == "a").expect("a");
        assert_eq!(&pa.triangles, base);
    }

    /// The tetrahedron of the test above, its faces tagged by `tags`.
    fn tetrahedron(tags: [&str; 4]) -> SurfaceMesh {
        let faces = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
        let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = BTreeMap::new();
        for (t, f) in tags.into_iter().zip(faces) {
            boundary.entry(t.to_string()).or_default().push(f);
        }
        let shell: Vec<String> = boundary.keys().cloned().collect();
        SurfaceMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(2.0, 0.0, 0.0),
                p(1.0, 0.5, 0.0),
                p(1.0, 0.3, 1.0),
            ],
            boundary,
            shells: vec![shell],
            genus: vec![0],
        }
    }

    /// Given the tetrahedron above, and a refused triangle [0, 1, 4] of patch `a` whose node 4 is a point the recovery
    /// added, which the facet round's surface does not have (NIST stc_10 ap242-e2's brep:52 under the thin-wall cap
    /// prototype: [167, 168, 191079], the surface holding 191,079 nodes); when `a` takes a facet round (E4-07 step 6.2
    /// (5)); then the patch is found by the triangle's nodes the surface has, 0 and 1, and the round is the one the
    /// triangle [0, 1, 2] takes: 0-1 split. And when two patches of the refused triangle's tag hold those nodes, which
    /// one was refused is not known, so no round is taken.
    /// oracle: closed-form only patch `a` of tag `a` holds both 0 and 1; with faces 0-2-1 and 0-3-2 both tagged `a`, two
    /// patches of `a` (two planes) hold both 0 and 2
    #[test]
    fn a_refused_triangle_holding_a_point_the_recovery_added_finds_its_patch_by_the_nodes_the_surface_has()
     {
        let mut work = tetrahedron(["a", "b", "c", "d"]);
        let mut added = Vec::new();
        let start = patches(&work);
        let carried = facet_split(&mut work, start, &[0, 1, 4], "a", &mut added)
            .expect("patch a holds 0 and 1, and 0-1 is encroached by node 2");
        let mut by_input = tetrahedron(["a", "b", "c", "d"]);
        let mut added_by_input = Vec::new();
        let start = patches(&by_input);
        let expected = facet_split(&mut by_input, start, &[0, 1, 2], "a", &mut added_by_input)
            .expect("0-1 is encroached by node 2");
        assert_eq!(work.nodes, by_input.nodes);
        assert_eq!(work.boundary, by_input.boundary);
        let triangles = |p: &Patches| {
            p.patches
                .iter()
                .map(|x| x.triangles.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(triangles(&carried), triangles(&expected));

        let mut two = tetrahedron(["a", "b", "a", "d"]);
        let start = patches(&two);
        assert_eq!(
            start.patches.iter().filter(|x| x.tag == "a").count(),
            2,
            "faces 0-2-1 and 0-3-2 are two planes"
        );
        assert!(
            facet_split(&mut two, start, &[0, 2, 4], "a", &mut Vec::new()).is_none(),
            "both patches of a hold 0 and 2"
        );
    }
    /// Given the tetrahedron above with two faces of one tag, which share the edge 0-2, and a refused triangle [0, 2, 4]
    /// whose node 4 is a point the recovery added; when the patch is looked for by the plane it carries; then it is the
    /// refused one of the two, before a split of 0-2 and after it.
    /// oracle: spec E4-07 step 6.0 as amended by ADR-0056 (a patch's plane is its seed's three input nodes, set once)
    #[test]
    fn a_refused_patch_that_shares_its_known_nodes_is_found_by_its_plane() {
        let mut two = tetrahedron(["a", "b", "a", "d"]);
        let mut start = patches(&two);
        for split in [false, true] {
            if split {
                assert!(split_outline(&mut two, &mut start, [0, 2], &mut Vec::new()));
            }
            assert_eq!(holding(&two, &start, &[0, 2, 9], "a"), None);
            for pi in (0..4).filter(|&i| start.patches[i].tag == "a") {
                let plane = start.patches[pi].plane;
                assert_eq!(of_plane(&start, plane, "a"), Some(pi), "split {split}");
                assert_eq!(of_plane(&start, plane, "b"), None);
            }
        }
    }

    /// Given the faces left round by round; when the limit is on rounds without gain; then the rounds end 6 after the
    /// fewest, however many came before.
    /// oracle: measurement the first four rows are NIST ctc_02 ap203's at 0.045, 0.048 and 0.06 of its diagonal, and at
    /// 0.03 with CR #3672's rule, each up to its last round with faces (2027-01-01); then the counts of a rule that
    /// #3223 ruled out because it diverges (2 to 253, and a made-up larger one), which ends at round 6 as before
    #[test]
    fn rounds_end_when_six_in_a_row_leave_no_fewer_faces() {
        let (gain, all) = (Stop::WithoutGain(6), Stop::After(6));
        for left in [
            &[7, 9, 5, 2, 1, 1, 2, 1][..],
            &[4, 6, 6, 6, 6, 3, 4, 1, 1, 1],
            &[6, 5, 6, 5, 3, 3, 1],
            &[7, 6, 8, 6, 5, 3, 3, 2, 1],
        ] {
            assert!((1..=left.len()).all(|n| !gain.reached(&left[..n])));
            assert!(all.reached(left), "{left:?}");
        }
        let diverges = [2, 5, 13, 49, 116, 253, 400];
        assert!(!gain.reached(&diverges[..6]));
        assert!(gain.reached(&diverges));
        // An equal count is no gain, and no round is allowed with a limit of 0.
        assert!(gain.reached(&[3, 3, 3, 3, 3, 3, 3]));
        assert!(Stop::WithoutGain(0).reached(&[3]));
        assert!(Stop::After(0).reached(&[3]));
    }
}
