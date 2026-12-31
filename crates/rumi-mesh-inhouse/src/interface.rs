//! The coplanar overlay of two solids' faces (spec E4-09, plan 2470).

use std::collections::{BTreeSet, HashMap, HashSet};

use rumi_core::tolerance::{
    AngTol, COINCIDENT, DistTol, MESH_CHORD, OVERLAY_AREA_FACTOR, OVERLAY_MIN_ANGLE,
    OVERLAY_POINT_BUDGET,
};
use rumi_core::{Error, Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_predicates::{Orientation, orient3d};
use rumi_validate::{Check, Validate};
use spade::handles::{DirectedEdgeHandle, FixedVertexHandle};
use spade::{
    AngleLimit, ConstrainedDelaunayTriangulation, Point2, RefinementParameters, Triangulation,
};

type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

/// The refusal of a shared edge that two solids sampled apart (spec E4-09, step 3).
pub(crate) const DIFFERENT_NODES: &str = "mesh-inhouse overlay: shared edge with different nodes";

/// One bonded pair of faces: a face is `(index into meshes, tag)`; each pair of `shared` is one shared triangle as
/// node ids of mesh `a` and mesh `b`, the second reversed.
#[derive(Debug, Clone, PartialEq)]
pub struct Bond {
    /// The face of the lower-indexed mesh.
    pub a: (usize, String),
    /// The face of the higher-indexed mesh.
    pub b: (usize, String),
    /// The shared triangles.
    pub shared: Vec<([usize; 3], [usize; 3])>,
}

/// The meshes after the overlay, and what it bonded.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlaid {
    /// The input meshes with each bonded face's triangles replaced.
    pub meshes: Vec<SurfaceMesh>,
    /// The bonded face pairs.
    pub bonds: Vec<Bond>,
}

/// Which faces a triangle of an overlaid pair belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Shared,
    OnlyA,
    OnlyB,
}

type Key = [u64; 3];

fn coords(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

/// Exact coordinate identity: `-0.0` is `0.0`, no tolerance.
fn key(p: Point3) -> Key {
    coords(p).map(|c| (c + 0.0).to_bits())
}

fn point(c: [f64; 3]) -> Point3 {
    Point3 {
        x: Length::new(c[0]),
        y: Length::new(c[1]),
        z: Length::new(c[2]),
    }
}

fn not_impl(what: &'static str) -> Error {
    Error::NotImplemented { what }
}

/// A planar face of one mesh with its boundary loops.
struct Face {
    mesh: usize,
    tag: String,
    /// The largest triangle of the face, outward: its plane is the face's.
    plane: [Point3; 3],
    /// The directed boundary edges (a triangle's edge whose reverse no triangle of the face has).
    edges: Vec<[Point3; 2]>,
    /// The face's triangles.
    tris: Vec<[Point3; 3]>,
    lo: [f64; 3],
    hi: [f64; 3],
}

fn faces_of(meshes: &[SurfaceMesh]) -> Vec<Face> {
    let mut out = Vec::new();
    for (mi, m) in meshes.iter().enumerate() {
        for (tag, tris) in &m.boundary {
            if tris.is_empty() {
                continue;
            }
            // The reference triangle: the largest by a float measure (a choice of reference, verified exactly below).
            let cross2 = |t: &[usize; 3]| {
                let [a, b, c] = t.map(|i| coords(m.nodes[i]));
                let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let n = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                n[0] * n[0] + n[1] * n[1] + n[2] * n[2]
            };
            let Some(best) = tris
                .iter()
                .max_by(|a, b| cross2(a).total_cmp(&cross2(b)))
                .filter(|t| cross2(t) > 0.0)
            else {
                continue;
            };
            let plane = best.map(|i| m.nodes[i]);
            let planar = tris
                .iter()
                .flatten()
                .all(|&i| orient3d(plane[0], plane[1], plane[2], m.nodes[i]) == Orientation::Zero);
            if !planar {
                continue;
            }
            let directed: BTreeSet<(usize, usize)> = tris
                .iter()
                .flat_map(|t| (0..3).map(move |k| (t[k], t[(k + 1) % 3])))
                .collect();
            let edges: Vec<[Point3; 2]> = directed
                .iter()
                .filter(|(a, b)| !directed.contains(&(*b, *a)))
                .map(|&(a, b)| [m.nodes[a], m.nodes[b]])
                .collect();
            if edges.is_empty() {
                continue;
            }
            let mut lo = [f64::MAX; 3];
            let mut hi = [f64::MIN; 3];
            for &i in tris.iter().flatten() {
                for (k, c) in coords(m.nodes[i]).into_iter().enumerate() {
                    lo[k] = lo[k].min(c);
                    hi[k] = hi[k].max(c);
                }
            }
            out.push(Face {
                mesh: mi,
                tag: tag.clone(),
                plane,
                edges,
                tris: tris.iter().map(|t| t.map(|i| m.nodes[i])).collect(),
                lo,
                hi,
            });
        }
    }
    out
}

fn orient(p: [Point3; 3], x: Point3) -> Orientation {
    orient3d(p[0], p[1], p[2], x)
}

/// `q` is strictly inside the segment `p0 p1` (collinear by `x`'s predicate, between by coordinates).
fn inside_segment(p0: Point3, p1: Point3, q: Point3, x: Point3) -> bool {
    if key(q) == key(p0) || key(q) == key(p1) || orient3d(p0, p1, q, x) != Orientation::Zero {
        return false;
    }
    let (a, b, c) = (coords(p0), coords(p1), coords(q));
    (0..3).all(|k| a[k].min(b[k]) <= c[k] && c[k] <= a[k].max(b[k]))
}

/// Step 3: the boundary edges of two coplanar faces, `x` an off-plane point.
fn check_edges(fa: &Face, fb: &Face, x: Point3) -> Result<(), Error> {
    for [p0, p1] in &fa.edges {
        for [q0, q1] in &fb.edges {
            let same = (key(*p0) == key(*q0) && key(*p1) == key(*q1))
                || (key(*p0) == key(*q1) && key(*p1) == key(*q0));
            if same {
                continue;
            }
            if inside_segment(*q0, *q1, *p0, x)
                || inside_segment(*q0, *q1, *p1, x)
                || inside_segment(*p0, *p1, *q0, x)
                || inside_segment(*p0, *p1, *q1, x)
            {
                return Err(not_impl(DIFFERENT_NODES));
            }
            let side = |a: Point3, b: Point3, c: Point3| orient3d(a, b, c, x);
            let (s0, s1) = (side(*p0, *p1, *q0), side(*p0, *p1, *q1));
            let (t0, t1) = (side(*q0, *q1, *p0), side(*q0, *q1, *p1));
            let opposite = |a: Orientation, b: Orientation| {
                a != Orientation::Zero && b != Orientation::Zero && a != b
            };
            if opposite(s0, s1) && opposite(t0, t1) {
                return Err(not_impl("mesh-inhouse overlay: crossing boundaries"));
            }
        }
    }
    Ok(())
}

/// What one bonded pair becomes: triangles in the winding that is outward for the first face.
struct Plan {
    a: (usize, String),
    b: (usize, String),
    tris: Vec<(Class, [Point3; 3])>,
}

fn failed(detail: String) -> Error {
    Error::Failed {
        what: "mesh-inhouse overlay",
        detail,
    }
}

/// The smallest angle of a triangle, in rad.
pub(crate) fn min_angle(t: [Point3; 3]) -> f64 {
    let p = t.map(coords);
    (0..3)
        .map(|k| {
            let (a, b, c) = (p[k], p[(k + 1) % 3], p[(k + 2) % 3]);
            let u: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
            let dot: f64 = (0..3).map(|i| u[i] * v[i]).sum();
            let n = |w: [f64; 3]| w.iter().map(|x| x * x).sum::<f64>().sqrt();
            (dot / (n(u) * n(v))).clamp(-1.0, 1.0).acos()
        })
        .fold(f64::MAX, f64::min)
}

/// The two faces are the same region: every boundary edge of `fa` is a boundary edge of `fb` reversed, and the reverse.
fn identical(fa: &Face, fb: &Face) -> bool {
    let set = |f: &Face, rev: bool| -> BTreeSet<(Key, Key)> {
        f.edges
            .iter()
            .map(|[p, q]| {
                if rev {
                    (key(*q), key(*p))
                } else {
                    (key(*p), key(*q))
                }
            })
            .collect()
    };
    set(fa, false) == set(fb, true)
}

/// Whether the interiors of two coplanar faces overlap (spec E4-09 part 3 step 4: a pair whose interiors do not
/// overlap is not a bond). They do iff some triangle of `fa` and some triangle of `fb` have overlapping interiors,
/// and two coplanar triangles have disjoint interiors iff an edge of one separates them: every vertex of the other
/// has `orient3d` against `x` (an off-plane point) zero or opposite to the edge's own third vertex. Exact, no
/// projection; O(triangles of `fa` times triangles of `fb`).
fn overlaps(fa: &Face, fb: &Face, x: Point3) -> bool {
    overlaps_counting(fa, fb, x, true, &mut 0)
}

/// `overlaps`; `prune` skips a triangle pair whose coordinate boxes are disjoint on some axis (exact comparison of
/// the stored coordinates: such triangles cannot share an interior point), and `tested` counts the pairs that reach
/// the predicates.
fn overlaps_counting(fa: &Face, fb: &Face, x: Point3, prune: bool, tested: &mut usize) -> bool {
    let span = |t: &[Point3; 3]| -> ([f64; 3], [f64; 3]) {
        let c = t.map(coords);
        (
            std::array::from_fn(|k| c.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min)),
            std::array::from_fn(|k| c.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max)),
        )
    };
    let disjoint = |(slo, shi): &([f64; 3], [f64; 3]), t: &[Point3; 3]| {
        let (tlo, thi) = span(t);
        (0..3).any(|k| shi[k] < tlo[k] || thi[k] < slo[k])
    };
    // An edge of `s` separates `s` from `t`. A triangle with no area has own sign `Zero`, so every edge separates it:
    // it overlaps nothing.
    let separates = |s: &[Point3; 3], t: &[Point3; 3]| {
        (0..3).any(|k| {
            let (p, q, r) = (s[k], s[(k + 1) % 3], s[(k + 2) % 3]);
            let own = orient3d(p, q, r, x);
            t.iter().all(|v| {
                let o = orient3d(p, q, *v, x);
                o == Orientation::Zero || o != own
            })
        })
    };
    fa.tris.iter().any(|s| {
        // `prune` is a test switch: the box test must change the work, never the answer, and the
        // tests count the pairs that reach the predicates with and without it.
        let sbox = prune.then(|| span(s));
        fb.tris.iter().any(|t| {
            if sbox.as_ref().is_some_and(|b| disjoint(b, t)) {
                return false;
            }
            *tested += 1;
            !separates(s, t) && !separates(t, s)
        })
    })
}

/// Step 4, nested loops: one CDT of both faces' boundary edges, split back by region, aiming for `angle` and with
/// no triangle under the lesser of it and `OVERLAY_MIN_ANGLE`, with at most `budget` points added.
fn nested(
    fa: &Face,
    fb: &Face,
    max_edge: Length,
    angle: AngTol,
    budget: usize,
) -> Result<Vec<(Class, [Point3; 3])>, Error> {
    let name = format!("{}:{} and {}:{}", fa.mesh, fa.tag, fb.mesh, fb.tag);
    let all_nodes = || fa.edges.iter().chain(&fb.edges).flatten();
    let first = coords(*all_nodes().next().expect("a face has an edge"));
    let axis = (0..3)
        .find(|&k| {
            all_nodes().all(|p| (coords(*p)[k] + 0.0).to_bits() == (first[k] + 0.0).to_bits())
        })
        .ok_or(not_impl("mesh-inhouse overlay: plane not axis-aligned"))?;
    let c = first[axis];
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let lift = |x: f64, y: f64| {
        let mut p = [0.0; 3];
        p[axis] = c;
        p[u] = x;
        p[v] = y;
        point(p)
    };
    // A positive normal along `axis` is counter-clockwise in (u, v). The face's own outward triangle says which.
    let mut above = coords(fa.plane[0]);
    above[axis] = c + 1.0;
    let a_up = orient(fa.plane, point(above)) == Orientation::Positive;

    let mut cdt = Cdt::new();
    let mut at: HashMap<(u64, u64), usize> = HashMap::new();
    let mut vertex = |cdt: &mut Cdt, p: Point3| -> Result<usize, Error> {
        let q = coords(p);
        let k = ((q[u] + 0.0).to_bits(), (q[v] + 0.0).to_bits());
        if let Some(&i) = at.get(&k) {
            return Ok(i);
        }
        let h = cdt
            .insert(Point2::new(q[u], q[v]))
            .map_err(|e| failed(format!("{name}: {e:?}")))?;
        at.insert(k, h.index());
        Ok(h.index())
    };
    let mut in_a: HashSet<(usize, usize)> = HashSet::new();
    let mut in_b: HashSet<(usize, usize)> = HashSet::new();
    let mut pairs = Vec::new();
    for (f, set) in [(fa, 0), (fb, 1)] {
        for [p, q] in &f.edges {
            let (i, j) = (vertex(&mut cdt, *p)?, vertex(&mut cdt, *q)?);
            let e = (i.min(j), i.max(j));
            if set == 0 { &mut in_a } else { &mut in_b }.insert(e);
            pairs.push(e);
        }
    }
    pairs.sort_unstable();
    pairs.dedup();
    for (i, j) in pairs {
        cdt.add_constraint(
            FixedVertexHandle::from_index(i),
            FixedVertexHandle::from_index(j),
        );
    }
    let h = max_edge.value();
    let area = OVERLAY_AREA_FACTOR.ratio().value() * 3f64.sqrt() / 4.0 * h * h;
    let result = cdt.refine(
        RefinementParameters::<f64>::default()
            .keep_constraint_edges()
            .with_angle_limit(AngleLimit::from_rad(angle.radians()))
            .with_max_allowed_area(area)
            .with_max_additional_vertices(budget)
            .exclude_outer_faces(false),
    );
    if !result.refinement_complete {
        // Under the default of one face, a larger limit here would be a smaller one there, so the least that helps both is named.
        let least = rumi_mesh_surf::DEFAULT_FACE_BUDGET;
        let larger = if budget < least {
            format!("a max_face_points of {least} or more")
        } else {
            "a larger max_face_points".into()
        };
        return Err(failed(format!(
            "{name}: the point budget of {budget} ran out; {larger} may avoid it"
        )));
    }
    // Flood fill from the unbounded face: crossing an edge of a face's boundary toggles its membership.
    let edge_of = |e: DirectedEdgeHandle<'_, Point2<f64>, (), spade::CdtEdge<()>, ()>| {
        let [x, y] = e.vertices().map(|w| w.fix().index());
        (x.min(y), x.max(y))
    };
    let cross = |state: (bool, bool), e: (usize, usize)| {
        (state.0 ^ in_a.contains(&e), state.1 ^ in_b.contains(&e))
    };
    let mut state: HashMap<usize, (bool, bool)> = HashMap::new();
    let mut queue = Vec::new();
    for f in cdt.inner_faces() {
        for e in f.adjacent_edges() {
            if e.rev().face().as_inner().is_none() {
                state
                    .entry(f.fix().index())
                    .or_insert_with(|| cross((false, false), edge_of(e)));
            }
        }
        if state.contains_key(&f.fix().index()) {
            queue.push(f.fix());
        }
    }
    while let Some(fix) = queue.pop() {
        let f = cdt.face(fix);
        let here = state[&fix.index()];
        for e in f.adjacent_edges() {
            if let Some(n) = e.rev().face().as_inner()
                && let std::collections::hash_map::Entry::Vacant(slot) =
                    state.entry(n.fix().index())
            {
                slot.insert(cross(here, edge_of(e)));
                queue.push(n.fix());
            }
        }
    }
    let mut out = Vec::new();
    for f in cdt.inner_faces() {
        let class = match state.get(&f.fix().index()) {
            Some((true, true)) => Class::Shared,
            Some((true, false)) => Class::OnlyA,
            Some((false, true)) => Class::OnlyB,
            _ => continue,
        };
        let mut t = f.vertices().map(|w| {
            let q = w.position();
            lift(q.x, q.y)
        });
        if !a_up {
            t.swap(1, 2);
        }
        let floor = angle.radians().min(OVERLAY_MIN_ANGLE.radians());
        if min_angle(t) < floor {
            // Rounded down: the floor is the caller's `min_angle_deg` where that is under the default, so only an angle under this one helps.
            let least = (min_angle(t).to_degrees() * 100.0).floor() / 100.0;
            let hint = if least > 0.0 {
                format!("; it may mesh with a min_angle_deg under {least:.2}")
            } else {
                String::new()
            };
            return Err(failed(format!(
                "{name}: an overlaid triangle has a {least:.2} degree angle, under the {:.0} degree floor{hint}",
                floor.to_degrees()
            )));
        }
        out.push((class, t));
    }
    Ok(out)
}

/// A face of one mesh that is axis-aligned within `COINCIDENT` on one axis (spec E4-09 part 3 step 1).
struct Flat {
    mesh: usize,
    axis: usize,
    /// The nodes of the face, ascending.
    nodes: Vec<usize>,
    lo: [f64; 3],
    hi: [f64; 3],
    /// Which side of its plane the face's outward triangle faces along `axis` (`orient3d`).
    up: i8,
}

fn flats_of(meshes: &[SurfaceMesh]) -> Vec<Flat> {
    let eps = COINCIDENT.length().value();
    let mut out = Vec::new();
    for (mi, m) in meshes.iter().enumerate() {
        for tris in m.boundary.values() {
            let nodes: BTreeSet<usize> = tris.iter().flatten().copied().collect();
            if nodes.is_empty() {
                continue;
            }
            let mut lo = [f64::MAX; 3];
            let mut hi = [f64::MIN; 3];
            for &i in &nodes {
                for (k, c) in coords(m.nodes[i]).into_iter().enumerate() {
                    lo[k] = lo[k].min(c);
                    hi[k] = hi[k].max(c);
                }
            }
            let flat: Vec<usize> = (0..3).filter(|&k| hi[k] - lo[k] <= eps).collect();
            let [axis] = flat[..] else { continue };
            // The side of the plane the largest triangle (a float choice of reference) faces, by `orient3d`
            // against the corner lifted one unit along the axis: well clear of the `COINCIDENT` band.
            let area2 = |t: &[usize; 3]| {
                let [p, q, r] = t.map(|i| coords(m.nodes[i]));
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                ((q[u] - p[u]) * (r[v] - p[v]) - (q[v] - p[v]) * (r[u] - p[u])).abs()
            };
            let Some(best) = tris.iter().max_by(|x, y| area2(x).total_cmp(&area2(y))) else {
                continue;
            };
            let t = best.map(|i| m.nodes[i]);
            let mut above = coords(t[0]);
            above[axis] += 1.0;
            let up = match orient3d(t[0], t[1], t[2], point(above)) {
                Orientation::Positive => 1,
                Orientation::Negative => -1,
                Orientation::Zero => continue,
            };
            out.push(Flat {
                mesh: mi,
                axis,
                nodes: nodes.into_iter().collect(),
                lo,
                hi,
                up,
            });
        }
    }
    out
}

/// Step 1, the axis-aligned route: faces of two meshes that are axis-aligned on one axis, within `COINCIDENT` of one
/// coordinate `c` (the lower mesh's first node) and of opposite normals have that coordinate set to `c`. All pairs are
/// decided on the stored coordinates before any node moves. Returns the meshes (unchanged when nothing moves).
fn project(meshes: &[SurfaceMesh]) -> Result<Vec<SurfaceMesh>, Error> {
    let eps = COINCIDENT.length().value();
    let flats = flats_of(meshes);
    // (mesh, node, axis) -> the coordinate it is set to.
    let mut target: HashMap<(usize, usize, usize), f64> = HashMap::new();
    for (ia, fa) in flats.iter().enumerate() {
        for fb in &flats[ia + 1..] {
            let k = fa.axis;
            if fa.mesh == fb.mesh
                || fb.axis != k
                || fa.up == fb.up
                || (0..3).any(|d| fa.hi[d] + eps < fb.lo[d] || fb.hi[d] + eps < fa.lo[d])
            {
                continue;
            }
            let (lower, upper) = if fa.mesh < fb.mesh {
                (fa, fb)
            } else {
                (fb, fa)
            };
            let c = coords(meshes[lower.mesh].nodes[lower.nodes[0]])[k] + 0.0;
            let within = |f: &Flat| {
                f.nodes
                    .iter()
                    .all(|&i| (coords(meshes[f.mesh].nodes[i])[k] - c).abs() <= eps)
            };
            if !(within(lower) && within(upper)) {
                continue;
            }
            for f in [lower, upper] {
                for &i in &f.nodes {
                    if let Some(old) = target.insert((f.mesh, i, k), c)
                        && old.to_bits() != c.to_bits()
                    {
                        return Err(not_impl(
                            "mesh-inhouse overlay: a face meets more than one face",
                        ));
                    }
                }
            }
        }
    }
    let mut out = meshes.to_vec();
    let mut moved = false;
    for ((m, i, k), c) in target {
        let p = coords(out[m].nodes[i]);
        if p[k].to_bits() != c.to_bits() {
            let mut q = p;
            q[k] = c;
            out[m].nodes[i] = point(q);
            moved = true;
        }
    }
    if moved {
        keep_surface(meshes, &out, "the projection")?;
    }
    Ok(out)
}

/// An off-plane point of `fa`'s mesh when `fa` and `fb` (faces of two meshes) can bond: their boxes meet, `fb`'s
/// boundary is in `fa`'s plane (`orient3d`, exact) and their outward normals are opposite. `None` otherwise.
fn opposite_coplanar(meshes: &[SurfaceMesh], fa: &Face, fb: &Face) -> Option<Point3> {
    if fa.mesh >= fb.mesh || (0..3).any(|k| fa.hi[k] < fb.lo[k] || fb.hi[k] < fa.lo[k]) {
        return None;
    }
    let coplanar = fb
        .edges
        .iter()
        .flatten()
        .all(|p| orient(fa.plane, *p) == Orientation::Zero);
    if !coplanar {
        return None;
    }
    let x = *meshes[fa.mesh]
        .nodes
        .iter()
        .find(|p| orient(fa.plane, **p) != Orientation::Zero)?;
    let (sa, sb) = (orient(fa.plane, x), orient(fb.plane, x));
    (sb != Orientation::Zero && sa != sb).then_some(x)
}

/// The nodes of `other`'s boundary between the ends of `fa`'s boundary edge `[p, q]`, in order from `p` to `q`,
/// when the two faces sample one curve differently there: `other` (whose winding is opposite) runs from `q` back
/// to `p` through one or more nodes that are not on `fa`'s boundary, each strictly off the line `p q` (`orient3d`
/// against `x`: a node on the line is a straight edge's, which step 3 refuses), within `chord` of the segment
/// (the largest chord the surface mesher held the curved edges to, `MESH_CHORD` unless the caller's or a sized mesh's
/// is larger, so two samplings of one curve are within it of each other's chords; B2 of #3325) and in order along it ([`ahead`], exact, against the faces' plane `plane`). Empty when the
/// edge is `other`'s too, or the nodes are not such a run.
#[cfg(test)]
fn run_between(
    p: Point3,
    q: Point3,
    on_a: &HashSet<Key>,
    next_b: &HashMap<Key, Vec<Point3>>,
    x: Point3,
    plane: [Point3; 3],
) -> Vec<Point3> {
    run_between_at(p, q, on_a, next_b, x, plane, MESH_CHORD.length().value())
}

/// [`run_between`] of samplings within `chord` of their curve (B2 of #3325).
fn run_between_at(
    p: Point3,
    q: Point3,
    on_a: &HashSet<Key>,
    next_b: &HashMap<Key, Vec<Point3>>,
    x: Point3,
    plane: [Point3; 3],
    chord: f64,
) -> Vec<Point3> {
    let mut path = Vec::new();
    let mut at = key(q);
    // A run longer than `other`'s boundary is a walk round a loop that does not come back to `p`.
    for _ in 0..next_b.len() {
        let Some([n]) = next_b.get(&at).map(Vec::as_slice) else {
            return Vec::new();
        };
        if key(*n) == key(p) {
            break;
        }
        if on_a.contains(&key(*n)) {
            return Vec::new();
        }
        path.push(*n);
        at = key(*n);
    }
    if path.is_empty() || next_b.get(&at).is_none_or(|n| key(n[0]) != key(p)) {
        return Vec::new();
    }
    path.reverse();
    let (a, b) = (coords(p), coords(q));
    let d: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
    let len2: f64 = d.iter().map(|c| c * c).sum();
    let mut last = p;
    for n in &path {
        if orient3d(p, q, *n, x) == Orientation::Zero || !ahead(p, q, last, *n, plane) {
            return Vec::new();
        }
        // The distance from the line, a tolerance decision (the order above is the topological one).
        let c = coords(*n);
        let t = (0..3).map(|k| (c[k] - a[k]) * d[k]).sum::<f64>() / len2;
        let off: f64 = (0..3)
            .map(|k| (c[k] - a[k] - t * d[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        if off > chord {
            return Vec::new();
        }
        last = *n;
    }
    if !ahead(p, q, last, q, plane) {
        return Vec::new();
    }
    path
}

/// The unit normal of the triangle `t` (right-handed, `(b - a) x (c - a)`), or zero for a triangle of no area.
fn unit_normal(t: [Point3; 3]) -> [f64; 3] {
    let [a, b, c] = t.map(coords);
    let u: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
    let v: [f64; 3] = std::array::from_fn(|k| c[k] - a[k]);
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = n.iter().map(|c| c * c).sum::<f64>().sqrt();
    if len > 0.0 {
        n.map(|c| c / len)
    } else {
        [0.0; 3]
    }
}

/// `n` is strictly ahead of `m` going from `p` to `q`, `(n - m) . (q - p) > 0`, decided by `orient3d` (ADR-0007): the
/// plane through `m` normal to `p q` is spanned at `m` by the unit normal `up` of `plane` (the face's, which holds
/// `p q`) and by `up x (q - p)`, each `|q - p|` long, and `n` ahead of `m` is on its `Negative` side
/// (`up x (up x d) = -d` for `up` normal to `d`).
fn ahead(p: Point3, q: Point3, m: Point3, n: Point3, plane: [Point3; 3]) -> bool {
    let (a, b, o) = (coords(p), coords(q), coords(m));
    let d: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
    let len = d.iter().map(|c| c * c).sum::<f64>().sqrt();
    let up = unit_normal(plane);
    let side = [
        up[1] * d[2] - up[2] * d[1],
        up[2] * d[0] - up[0] * d[2],
        up[0] * d[1] - up[1] * d[0],
    ];
    let along_up = point(std::array::from_fn(|k| o[k] + up[k] * len));
    let along_side = point(std::array::from_fn(|k| o[k] + side[k]));
    orient3d(m, along_up, along_side, n) == Orientation::Negative
}

/// A point off the triangle `t` on the side its normal points to, a longest edge from its centroid: `t`'s side of
/// it, by `orient3d`, is `Positive` unless `t` has no area.
fn above(t: [Point3; 3]) -> Point3 {
    let [a, b, c] = t.map(coords);
    let len = |u: [f64; 3], v: [f64; 3]| (0..3).map(|k| (u[k] - v[k]).powi(2)).sum::<f64>().sqrt();
    let longest = len(a, b).max(len(b, c)).max(len(c, a));
    let n = unit_normal(t);
    point(std::array::from_fn(|k| {
        (a[k] + b[k] + c[k]) / 3.0 + n[k] * longest
    }))
}

/// Step 2: two coplanar faces of opposite normals whose boundaries are two samplings of one curve get the union of
/// both samplings (row `own-meshers`, 2026-12-08). Two solids' surfaces are meshed apart, and each solid's surface
/// mesher splits boundary pieces its own faces ask for (`rumi-mesh-surf`, step 6), so the circle a spacer's end and a
/// retainer's end share is a different polyline in each: overlaid as nested loops, the strip between the two
/// polylines is triangles of a degree or two. Each node of one face's run that the other's edge `[p, q]` skips
/// ([`run_between`]) is put into that edge in the other mesh: the two triangles on the edge, the face's and its
/// neighbour's, are each split into a fan from their third node, and a fan triangle that faces the other way from
/// the triangle it replaces (`orient3d` against the planar face's off-plane node, or against a point off the
/// neighbour's triangle along its normal) is `Failed`. The loops are then identical and bond as identical loops do. Nodes are matched by exact coordinates (ADR-0007): the two runs meet at nodes both solids
/// have, the curve's first samples.
#[cfg(test)]
fn conform(meshes: &[SurfaceMesh]) -> Result<Vec<SurfaceMesh>, Error> {
    conform_at(meshes, MESH_CHORD.length().value())
}

/// [`conform`] of samplings within `chord` of their curves (B2 of #3325).
fn conform_at(meshes: &[SurfaceMesh], chord: f64) -> Result<Vec<SurfaceMesh>, Error> {
    let faces = faces_of(meshes);
    // (mesh, the edge's two nodes as keys from `p` to `q`) -> the nodes to put between them, from `p`, and the
    // off-plane point that orients the planar face the edge bounds.
    type Inserts = HashMap<(Key, Key), (Vec<Point3>, Point3)>;
    let mut inserts: Vec<Inserts> = vec![HashMap::new(); meshes.len()];
    for (ia, fa) in faces.iter().enumerate() {
        for fb in &faces[ia + 1..] {
            let Some(x) = opposite_coplanar(meshes, fa, fb) else {
                continue;
            };
            for (f, g) in [(fa, fb), (fb, fa)] {
                let on_f: HashSet<Key> = f.edges.iter().flatten().map(|p| key(*p)).collect();
                let on_g: HashSet<Key> = g.edges.iter().flatten().map(|p| key(*p)).collect();
                let mut next_g: HashMap<Key, Vec<Point3>> = HashMap::new();
                for [p, q] in &g.edges {
                    next_g.entry(key(*p)).or_default().push(*q);
                }
                for [p, q] in &f.edges {
                    if !on_g.contains(&key(*p)) || !on_g.contains(&key(*q)) {
                        continue;
                    }
                    let run = run_between_at(*p, *q, &on_f, &next_g, x, f.plane, chord);
                    if run.is_empty() {
                        continue;
                    }
                    let edge = (key(*p), key(*q));
                    if inserts[f.mesh].insert(edge, (run, x)).is_some() {
                        return Err(not_impl(
                            "mesh-inhouse overlay: a face meets more than one face",
                        ));
                    }
                }
            }
        }
    }
    if inserts.iter().all(HashMap::is_empty) {
        return Ok(meshes.to_vec());
    }
    let mut out = meshes.to_vec();
    for (mi, m) in out.iter_mut().enumerate() {
        if inserts[mi].is_empty() {
            continue;
        }
        let mut id_of: HashMap<Key, usize> = HashMap::new();
        for (i, p) in m.nodes.iter().enumerate() {
            id_of.entry(key(*p)).or_insert(i);
        }
        // Each edge to split, and the triangles split on it.
        let mut split: HashMap<(Key, Key), usize> = HashMap::new();
        for tris in m.boundary.values_mut() {
            let mut next = Vec::with_capacity(tris.len());
            // A triangle with two edges to split (at a corner of the loop) is split on one, and the fan
            // triangle that holds the other goes round again.
            let mut work: Vec<[usize; 3]> = tris.iter().rev().copied().collect();
            while let Some(t) = work.pop() {
                let corners = t.map(|i| m.nodes[i]);
                let hit = (0..3).find_map(|k| {
                    let (a, b) = (key(corners[k]), key(corners[(k + 1) % 3]));
                    if let Some((run, x)) = inserts[mi].get(&(a, b)) {
                        Some((k, (a, b), run.clone(), Some(*x)))
                    } else {
                        inserts[mi].get(&(b, a)).map(|(run, _)| {
                            (
                                k,
                                (b, a),
                                run.iter().rev().copied().collect::<Vec<_>>(),
                                None,
                            )
                        })
                    }
                });
                let Some((k, edge, run, x)) = hit else {
                    next.push(t);
                    continue;
                };
                *split.entry(edge).or_default() += 1;
                let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                let mut chain = vec![a];
                for p in &run {
                    let id = *id_of.entry(key(*p)).or_insert_with(|| {
                        m.nodes.push(*p);
                        m.nodes.len() - 1
                    });
                    chain.push(id);
                }
                chain.push(b);
                // Each fan triangle faces the way the triangle it replaces did, against an off-plane point: the
                // planar face's own, or, on the neighbour (a curved face or another plane), a point off the
                // triangle along its normal.
                let off = x.unwrap_or_else(|| above(corners));
                let own = orient3d(corners[0], corners[1], corners[2], off);
                for w in chain.windows(2) {
                    let fan = [w[0], w[1], c];
                    let new = orient3d(m.nodes[fan[0]], m.nodes[fan[1]], m.nodes[fan[2]], off);
                    if new != own {
                        return Err(failed(format!(
                            "mesh {mi}: a node put into a boundary edge to match the other solid's sampling \
                             turns a triangle over"
                        )));
                    }
                    work.push(fan);
                }
            }
            *tris = next;
        }
        if let Some(edge) = inserts[mi]
            .keys()
            .find(|e| split.get(*e).copied().unwrap_or(0) != 2)
        {
            return Err(failed(format!(
                "mesh {mi}: a boundary edge to split to match the other solid's sampling has {} triangles, not the \
                 two of a closed surface",
                split.get(edge).copied().unwrap_or(0)
            )));
        }
    }
    keep_surface(meshes, &out, "matching the samplings of a shared curve")?;
    Ok(out)
}

/// A mesh the step broke: it passed `Check::SURFACE` before and does not now (an open input never passed).
fn keep_surface(before: &[SurfaceMesh], after: &[SurfaceMesh], step: &str) -> Result<(), Error> {
    let passes = |m: &SurfaceMesh| {
        let r = m.validate();
        r.is_pass() && Check::SURFACE.iter().all(|c| r.ran().contains(c))
    };
    for (i, (b, a)) in before.iter().zip(after).enumerate() {
        if passes(b) && !passes(a) {
            return Err(failed(format!(
                "mesh {i} fails Check::SURFACE after {step}: {}",
                a.validate()
            )));
        }
    }
    Ok(())
}

/// Two faces that face each other, each as `(mesh, tag)`, the lower-indexed mesh first.
pub(crate) type Facing = ((usize, String), (usize, String));

/// The face pairs of different meshes [`overlay`] would try to bond, before it does: planar, coplanar after the
/// projection, with opposite normals and overlapping boxes, as `(mesh, tag)` of the lower-indexed mesh first. B2 of
/// #3325 meshes both faces of a pair, and every face next to them, at one chord, so the two samplings of a shared rim are
/// one sampling.
///
/// # Errors
/// The projection's, as [`overlay`]'s.
pub(crate) fn facing(input: &[SurfaceMesh]) -> Result<Vec<Facing>, Error> {
    let projected = project(input)?;
    let faces = faces_of(&projected);
    let mut pairs = Vec::new();
    for (ia, fa) in faces.iter().enumerate() {
        for fb in &faces[ia + 1..] {
            for (a, b) in [(fa, fb), (fb, fa)] {
                if opposite_coplanar(&projected, a, b).is_some() {
                    pairs.push(((a.mesh, a.tag.clone()), (b.mesh, b.tag.clone())));
                }
            }
        }
    }
    Ok(pairs)
}

/// Finds the planar faces of different meshes that are coplanar (axis-aligned faces within `COINCIDENT` are first
/// projected onto one coordinate, nodes moving by at most `COINCIDENT`) with opposite normals and overlap, and
/// replaces each bonded face's triangles so the two faces share triangles (spec E4-09, steps 3 and 4). `max_edge` is
/// the `h` of the surface meshes. Two such faces whose loops are two samplings of one curve (they meet at common
/// nodes and differ by nodes strictly off each other's chords, within `MESH_CHORD` of them) first get the union of
/// both samplings, each missing node put into the other mesh's edge (step 2, `conform`), so their loops are
/// identical.
///
/// # Errors
/// `Error::NotImplemented` for a shared edge with different nodes, crossing boundaries, a face that meets more than
/// one face (or a node two pairs project to different coordinates), a nested overlay on a plane that is not
/// axis-aligned; `Error::Failed` (`what` `"mesh-inhouse overlay"`) for an overlaid triangle under 20 degrees, the
/// point budget run out, a node put into an edge that turns a triangle over, or a projection, a sampling match or an
/// overlay that breaks `Check::SURFACE` on a mesh that passed it, naming the mesh.
pub fn overlay(input: &[SurfaceMesh], max_edge: Length) -> Result<Overlaid, Error> {
    overlay_at(input, max_edge, MESH_CHORD)
}

/// [`overlay`] of surfaces whose curved edges were sampled within `chord`, the largest chord in use (B1's sized chord,
/// or the caller's, B2 of #3325): two samplings of one curve are matched within it rather than within `MESH_CHORD`.
///
/// # Errors
/// As [`overlay`].
pub fn overlay_at(
    input: &[SurfaceMesh],
    max_edge: Length,
    chord: DistTol,
) -> Result<Overlaid, Error> {
    overlay_angled(input, max_edge, chord, OVERLAY_MIN_ANGLE)
}

/// [`overlay_at`] aiming for `angle`, the surfaces' own smallest angle, in an overlaid triangle.
///
/// # Errors
/// As [`overlay`], for an overlaid triangle under 20 degrees, or under `angle` where that is less. Two boundaries close together can keep a
/// triangle from the angle aimed for, so one between 20 degrees and a larger `angle` is kept.
pub fn overlay_angled(
    input: &[SurfaceMesh],
    max_edge: Length,
    chord: DistTol,
    angle: AngTol,
) -> Result<Overlaid, Error> {
    overlay_budgeted(input, max_edge, chord, angle, OVERLAY_POINT_BUDGET)
}

/// [`overlay_angled`] with at most `budget` points added on two faces that bond.
///
/// # Errors
/// As [`overlay_angled`].
pub(crate) fn overlay_budgeted(
    input: &[SurfaceMesh],
    max_edge: Length,
    chord: DistTol,
    angle: AngTol,
    budget: usize,
) -> Result<Overlaid, Error> {
    let projected = conform_at(&project(input)?, chord.length().value())?;
    let meshes = &projected[..];
    let faces = faces_of(meshes);
    let mut plans: Vec<Plan> = Vec::new();
    for (ia, fa) in faces.iter().enumerate() {
        for fb in &faces[ia + 1..] {
            let Some(x) = opposite_coplanar(meshes, fa, fb) else {
                continue;
            };
            check_edges(fa, fb, x)?;
            if !overlaps(fa, fb, x) {
                continue;
            }
            let tris: Vec<(Class, [Point3; 3])> = if identical(fa, fb) {
                meshes[fa.mesh].boundary[&fa.tag]
                    .iter()
                    .map(|t| (Class::Shared, t.map(|i| meshes[fa.mesh].nodes[i])))
                    .collect()
            } else {
                nested(fa, fb, max_edge, angle, budget)?
            };
            if tris.iter().any(|(c, _)| *c == Class::Shared) {
                plans.push(Plan {
                    a: (fa.mesh, fa.tag.clone()),
                    b: (fb.mesh, fb.tag.clone()),
                    tris,
                });
            }
        }
    }
    let mut seen: HashSet<&(usize, String)> = HashSet::new();
    for p in &plans {
        for f in [&p.a, &p.b] {
            if !seen.insert(f) {
                return Err(not_impl(
                    "mesh-inhouse overlay: a face meets more than one face",
                ));
            }
        }
    }
    let out = apply(meshes, &plans)?;
    keep_surface(input, &out.meshes, "the overlay")?;
    Ok(out)
}

fn apply(input: &[SurfaceMesh], plans: &[Plan]) -> Result<Overlaid, Error> {
    let mut meshes = input.to_vec();
    let mut ids: Vec<HashMap<Key, usize>> = input
        .iter()
        .map(|m| {
            let mut map = HashMap::new();
            for (i, p) in m.nodes.iter().enumerate() {
                map.entry(key(*p)).or_insert(i);
            }
            map
        })
        .collect();
    let before: Vec<BTreeSet<usize>> = input
        .iter()
        .map(|m| m.boundary.values().flatten().flatten().copied().collect())
        .collect();
    let mut bonds = Vec::new();
    for plan in plans {
        let mut id = |m: usize, p: Point3| -> usize {
            *ids[m].entry(key(p)).or_insert_with(|| {
                meshes[m].nodes.push(p);
                meshes[m].nodes.len() - 1
            })
        };
        let (mut ta, mut tb, mut shared) = (Vec::new(), Vec::new(), Vec::new());
        for (class, t) in &plan.tris {
            let rev = [t[0], t[2], t[1]];
            let a = (class != &Class::OnlyB).then(|| t.map(|p| id(plan.a.0, p)));
            let b = (class != &Class::OnlyA).then(|| rev.map(|p| id(plan.b.0, p)));
            if let Some(a) = a {
                ta.push(a);
            }
            if let Some(b) = b {
                tb.push(b);
            }
            if let (Some(a), Some(b)) = (a, b) {
                shared.push((a, b));
            }
        }
        meshes[plan.a.0].boundary.insert(plan.a.1.clone(), ta);
        meshes[plan.b.0].boundary.insert(plan.b.1.clone(), tb);
        bonds.push(Bond {
            a: plan.a.clone(),
            b: plan.b.clone(),
            shared,
        });
    }
    // Drop the nodes the replaced faces left unused; the ids of the rest close up.
    let mut remap: Vec<Vec<usize>> = Vec::new();
    for (mi, m) in meshes.iter_mut().enumerate() {
        let after: BTreeSet<usize> = m.boundary.values().flatten().flatten().copied().collect();
        let mut map = vec![usize::MAX; m.nodes.len()];
        let mut nodes = Vec::new();
        for (i, p) in m.nodes.iter().enumerate() {
            if before[mi].contains(&i) && !after.contains(&i) {
                continue;
            }
            map[i] = nodes.len();
            nodes.push(*p);
        }
        m.nodes = nodes;
        for t in m.boundary.values_mut().flatten() {
            *t = t.map(|i| map[i]);
        }
        remap.push(map);
    }
    for b in &mut bonds {
        for (ta, tb) in &mut b.shared {
            *ta = ta.map(|i| remap[b.a.0][i]);
            *tb = tb.map(|i| remap[b.b.0][i]);
        }
    }
    Ok(Overlaid { meshes, bonds })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::{
        Point3,
        tolerance::{OVERLAY_MIN_ANGLE, OVERLAY_TEST_AREA_ABS},
    };
    use rumi_validate::{Check, Validate};

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// A face of the unit-spaced grid of `n` by `n` squares in z = 0, two triangles a square.
    fn grid_face(n: usize, dx: f64) -> Face {
        let mut tris = Vec::new();
        for i in 0..n {
            for j in 0..n {
                let (x, y) = (dx + i as f64, j as f64);
                let (a, b) = (pt(x, y, 0.0), pt(x + 1.0, y, 0.0));
                let (c, d) = (pt(x + 1.0, y + 1.0, 0.0), pt(x, y + 1.0, 0.0));
                tris.push([a, b, c]);
                tris.push([a, c, d]);
            }
        }
        Face {
            mesh: 0,
            tag: "g".into(),
            plane: tris[0],
            edges: Vec::new(),
            tris,
            lo: [dx, 0.0, 0.0],
            hi: [dx + n as f64, n as f64, 0.0],
        }
    }

    #[test]
    fn overlaps_skips_pairs_with_disjoint_boxes_and_agrees() {
        let x = pt(0.0, 0.0, 1.0);
        // Partly overlapping, disjoint, and touching along a side: the same answer with and without the skip.
        for dx in [0.0, 2.5, 4.0, 9.0] {
            let (fa, fb) = (grid_face(4, 0.0), grid_face(4, dx));
            let (mut all, mut some) = (0, 0);
            let slow = overlaps_counting(&fa, &fb, x, false, &mut all);
            let fast = overlaps_counting(&fa, &fb, x, true, &mut some);
            assert_eq!(slow, fast, "dx {dx}");
            assert!(some <= all);
        }
        // Two far-apart faces: no pair reaches the predicates.
        let (fa, fb) = (grid_face(6, 0.0), grid_face(6, 100.0));
        let mut tested = 0;
        assert!(!overlaps_counting(&fa, &fb, x, true, &mut tested));
        assert_eq!(tested, 0);
    }

    /// Given a 4 by 4 grid face and a copy shifted by `dx` in x; when tested for overlap from a point above;
    /// then it overlaps for dx 0 and 2.5, and not for 4 (a shared side) or 9 (apart).
    /// oracle: closed-form interval overlap of [0,4] and [dx,dx+4]
    #[test]
    fn overlaps_matches_interval_overlap_of_shifted_grids() {
        let x = pt(0.0, 0.0, 1.0);
        for (dx, want) in [(0.0, true), (2.5, true), (4.0, false), (9.0, false)] {
            for prune in [false, true] {
                let (fa, fb) = (grid_face(4, 0.0), grid_face(4, dx));
                let mut tested = 0;
                assert_eq!(
                    overlaps_counting(&fa, &fb, x, prune, &mut tested),
                    want,
                    "dx {dx}, prune {prune}"
                );
            }
        }
    }

    /// Given a triangle with no area (collinear, a repeated vertex, a point) inside an overlapping grid face; when
    /// tested for overlap as the first or the second face, with and without the box skip; then false.
    /// oracle: closed-form, a set of no area has no interior
    #[test]
    fn a_flat_triangle_overlaps_nothing() {
        let x = pt(0.0, 0.0, 1.0);
        let (a, b, c) = (pt(0.5, 0.5, 0.0), pt(1.5, 0.5, 0.0), pt(2.5, 0.5, 0.0));
        for flat in [[a, b, c], [a, b, b], [a, a, a]] {
            let mut one = grid_face(1, 0.0);
            one.tris = vec![flat];
            for prune in [false, true] {
                let grid = grid_face(4, 0.0);
                assert!(!overlaps_counting(&one, &grid, x, prune, &mut 0));
                assert!(!overlaps_counting(&grid, &one, x, prune, &mut 0));
            }
        }
    }

    fn area(m: &SurfaceMesh, t: [usize; 3]) -> f64 {
        let p: Vec<[f64; 3]> = t
            .iter()
            .map(|&i| {
                [
                    m.nodes[i].x.value(),
                    m.nodes[i].y.value(),
                    m.nodes[i].z.value(),
                ]
            })
            .collect();
        let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let v = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let c = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        0.5 * (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt()
    }

    fn min_angle(m: &SurfaceMesh, t: [usize; 3]) -> f64 {
        let p = t.map(|i| {
            [
                m.nodes[i].x.value(),
                m.nodes[i].y.value(),
                m.nodes[i].z.value(),
            ]
        });
        (0..3)
            .map(|k| {
                let (a, b, c) = (p[k], p[(k + 1) % 3], p[(k + 2) % 3]);
                let u: Vec<f64> = (0..3).map(|i| b[i] - a[i]).collect();
                let v: Vec<f64> = (0..3).map(|i| c[i] - a[i]).collect();
                let dot: f64 = (0..3).map(|i| u[i] * v[i]).sum();
                let nu: f64 = u.iter().map(|x| x * x).sum::<f64>().sqrt();
                let nv: f64 = v.iter().map(|x| x * x).sum::<f64>().sqrt();
                (dot / (nu * nv)).acos()
            })
            .fold(f64::MAX, f64::min)
    }

    fn face_area(m: &SurfaceMesh, tag: &str) -> f64 {
        m.boundary[tag].iter().map(|&t| area(m, t)).sum()
    }

    /// A mesh of one planar face `tag` at `z` (`pts` in the plane, `tris` counter-clockwise from +z, reversed when
    /// `up` is false) and one off-plane triangle `off`, so the mesh has a node off the plane.
    fn patch(pts: &[[f64; 2]], tris: &[[usize; 3]], z: f64, up: bool) -> SurfaceMesh {
        let mut nodes: Vec<Point3> = pts.iter().map(|p| pt(p[0], p[1], z)).collect();
        let off = nodes.len();
        let dz = if up { -1.0 } else { 1.0 };
        nodes.push(pt(0.0, 0.0, z + dz));
        nodes.push(pt(1.0, 0.0, z + dz));
        nodes.push(pt(0.0, 1.0, z + dz));
        let face: Vec<[usize; 3]> = tris
            .iter()
            .map(|t| if up { *t } else { [t[0], t[2], t[1]] })
            .collect();
        let mut boundary = std::collections::BTreeMap::new();
        boundary.insert("face".to_string(), face);
        boundary.insert("off".to_string(), vec![[off, off + 1, off + 2]]);
        SurfaceMesh {
            nodes,
            boundary,
            ..SurfaceMesh::default()
        }
    }

    fn square(lo: f64, hi: f64, z: f64, up: bool) -> SurfaceMesh {
        patch(
            &[[lo, lo], [hi, lo], [hi, hi], [lo, hi]],
            &[[0, 1, 2], [0, 2, 3]],
            z,
            up,
        )
    }

    /// The corners and unit-spaced nodes of the square `[lo, hi]` counter-clockwise from `(lo, lo)`: the loop of a
    /// face meshed at h = 1.
    fn ring(lo: f64, hi: f64) -> Vec<[f64; 2]> {
        let n = (hi - lo) as usize;
        let mut out = Vec::new();
        for k in 0..n {
            out.push([lo + k as f64, lo]);
        }
        for k in 0..n {
            out.push([hi, lo + k as f64]);
        }
        for k in 0..n {
            out.push([hi - k as f64, hi]);
        }
        for k in 0..n {
            out.push([lo, hi - k as f64]);
        }
        out
    }

    /// A square annulus in the plane z = 0: outer `[o0, o1]`, hole `[i0, i1]`, unit-spaced loops, the ring between
    /// them triangulated as a strip.
    fn annulus(o0: f64, o1: f64, i0: f64, i1: f64, up: bool) -> SurfaceMesh {
        let mut pts = ring(o0, o1);
        let no = pts.len();
        pts.extend(ring(i0, i1));
        let ni = pts.len() - no;
        let (mut i, mut j) = (0, 0);
        let mut tris = Vec::new();
        while i < no || j < ni {
            let (oi, oj) = (i % no, j % ni);
            if j >= ni || (i < no && (i + 1) * ni <= (j + 1) * no) {
                tris.push([oi, (i + 1) % no, no + oj]);
                i += 1;
            } else {
                tris.push([oi, no + (j + 1) % ni, no + oj]);
                j += 1;
            }
        }
        patch(&pts, &tris, 0.0, up)
    }

    fn h(v: f64) -> Length {
        Length::new(v)
    }

    /// Given the two_slab solids meshed alone; when overlaid; then their z = 30 faces are one bond whose shared
    /// triangles are the first's reversed, cover 100 mm^2, and both meshes still pass `Check::SURFACE`.
    /// oracle: fixture two_slab.step (10 x 10 faces on z = 30), closed-form area
    #[test]
    fn identical_faces_share_triangles() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/two_slab.step");
        let bytes = std::fs::read(path).unwrap();
        let model = rumi_step::read(
            &bytes,
            rumi_core::tolerance::DistTol::new(rumi_core::tolerance::IMPORT_BOOLEAN.length()),
            rumi_validate::BrepChecks,
        )
        .unwrap();
        let params = rumi_mesh_surf::Params {
            sizing: Some(rumi_mesh_surf::Sizing {
                max_edge: h(5.0),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..rumi_mesh_surf::Params::default()
        };
        let meshes: Vec<SurfaceMesh> = model
            .solids
            .iter()
            .map(|s| {
                rumi_mesh_surf::mesh(&s.brep, s.brep.solid_ids().next().unwrap(), &params).unwrap()
            })
            .collect();
        assert_eq!(meshes.len(), 2);
        let out = overlay(&meshes, h(5.0)).expect("overlay");
        assert_eq!(out.bonds.len(), 1);
        let bond = &out.bonds[0];
        assert!(!bond.shared.is_empty());
        let (ma, mb) = (&out.meshes[bond.a.0], &out.meshes[bond.b.0]);
        let mut total = 0.0;
        for (ta, tb) in &bond.shared {
            assert_eq!(
                [ta[0], ta[2], ta[1]].map(|i| ma.nodes[i]),
                tb.map(|i| mb.nodes[i])
            );
            total += area(ma, *ta);
        }
        assert!((total - 100.0).abs() < OVERLAY_TEST_AREA_ABS, "{total}");
        for m in &out.meshes {
            let r = m.validate();
            assert!(r.is_pass(), "{r}");
            for c in Check::SURFACE {
                assert!(r.ran().contains(&c), "{c}");
            }
        }
    }

    /// Given two nested square annuli, outer 12 and hole 4 against outer 8 and hole 2 (plane z = 0, opposite
    /// normals); when overlaid; then each face's area is its closed form, the shared triangles cover 48, and every
    /// triangle is at or above the overlay angle floor.
    /// oracle: closed-form areas 128, 60, 48
    #[test]
    fn nested_annuli_cover_each_face_once() {
        let a = annulus(0.0, 12.0, 4.0, 8.0, true);
        let b = annulus(2.0, 10.0, 5.0, 7.0, false);
        let out = overlay(&[a, b], h(1.0)).expect("overlay");
        assert_eq!(out.bonds.len(), 1);
        let bond = &out.bonds[0];
        assert_eq!((bond.a.0, bond.b.0), (0, 1));
        assert!((face_area(&out.meshes[0], &bond.a.1) - 128.0).abs() < OVERLAY_TEST_AREA_ABS);
        assert!((face_area(&out.meshes[1], &bond.b.1) - 60.0).abs() < OVERLAY_TEST_AREA_ABS);
        let shared: f64 = bond
            .shared
            .iter()
            .map(|(t, _)| area(&out.meshes[0], *t))
            .sum();
        assert!((shared - 48.0).abs() < OVERLAY_TEST_AREA_ABS, "{shared}");
        for (m, tag) in [(0, &bond.a.1), (1, &bond.b.1)] {
            for t in &out.meshes[m].boundary[tag] {
                let ang = min_angle(&out.meshes[m], *t);
                assert!(ang >= OVERLAY_MIN_ANGLE.radians(), "{ang}");
            }
        }
        for (ta, tb) in &bond.shared {
            assert_eq!(
                [ta[0], ta[2], ta[1]].map(|i| out.meshes[0].nodes[i]),
                tb.map(|i| out.meshes[1].nodes[i])
            );
        }
    }

    /// Given a square face with an extra node on one edge against the same square without it; when overlaid; then
    /// `NotImplemented`.
    /// oracle: spec E4-09 step 3 (shared edge with different nodes)
    #[test]
    fn a_shared_edge_with_different_nodes_is_not_implemented() {
        let a = patch(
            &[
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 10.0],
                [0.0, 10.0],
                [5.0, 0.0],
            ],
            &[[0, 4, 3], [4, 1, 2], [4, 2, 3]],
            0.0,
            true,
        );
        let b = square(0.0, 10.0, 0.0, false);
        let err = overlay(&[a, b], h(5.0)).unwrap_err();
        assert!(
            matches!(err, Error::NotImplemented { what } if what.contains("different nodes")),
            "{err:?}"
        );
    }

    /// Given two squares whose boundaries cross; when overlaid; then `NotImplemented`.
    /// oracle: spec E4-09 step 3 (crossing boundaries)
    #[test]
    fn crossing_boundaries_are_not_implemented() {
        let a = square(0.0, 10.0, 0.0, true);
        let b = square(5.0, 15.0, 0.0, false);
        let err = overlay(&[a, b], h(5.0)).unwrap_err();
        assert!(
            matches!(err, Error::NotImplemented { what } if what.contains("crossing")),
            "{err:?}"
        );
    }

    use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN};

    /// The longest side of a test face, mm: the area bound is COINCIDENT times it.
    const SIDE_MM: f64 = 12.0;

    fn coincident() -> f64 {
        COINCIDENT.length().value()
    }

    fn surf_meshes(file: &str, max_edge: f64) -> (Vec<String>, Vec<SurfaceMesh>) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(file);
        let bytes = std::fs::read(path).unwrap();
        let model = rumi_step::read(
            &bytes,
            rumi_core::tolerance::DistTol::new(IMPORT_BOOLEAN.length()),
            rumi_validate::BrepChecks,
        )
        .unwrap();
        let params = rumi_mesh_surf::Params {
            sizing: Some(rumi_mesh_surf::Sizing {
                max_edge: h(max_edge),
                min_angle: rumi_core::units::Angle::new(20f64.to_radians()),
            }),
            ..rumi_mesh_surf::Params::default()
        };
        let names = model.solids.iter().map(|s| s.product.clone()).collect();
        let meshes = model
            .solids
            .iter()
            .map(|s| {
                rumi_mesh_surf::mesh(&s.brep, s.brep.solid_ids().next().unwrap(), &params).unwrap()
            })
            .collect();
        (names, meshes)
    }

    /// `m` with every node whose z is exactly `from` moved to `to`.
    fn moved_z(m: &SurfaceMesh, from: f64, to: f64) -> SurfaceMesh {
        let mut out = m.clone();
        for p in &mut out.nodes {
            if p.z.value() == from {
                p.z = Length::new(to);
            }
        }
        out
    }

    fn two_slab(dz0: f64, dz1: f64) -> Vec<SurfaceMesh> {
        let (_, m) = surf_meshes("two_slab.step", 5.0);
        vec![
            moved_z(&m[0], 30.0, 30.0 + dz0),
            moved_z(&m[1], 30.0, 30.0 + dz1),
        ]
    }

    /// Given a closed mesh that passes `Check::SURFACE` and a copy with one boundary triangle dropped; when the step
    /// is checked; then `Failed` names mesh 1, an unchanged pair passes, and an open input is never blamed.
    /// oracle: fixture two_slab.step, Check::SURFACE
    #[test]
    fn a_mesh_that_passed_and_fails_now_is_failed() {
        let (_, m) = surf_meshes("two_slab.step", 5.0);
        let mut broken = m[1].clone();
        broken.boundary.values_mut().next().unwrap().pop();
        let ok = keep_surface(&m, &m.clone(), "the overlay");
        assert!(ok.is_ok(), "{ok:?}");
        let after = [m[0].clone(), broken.clone()];
        let err = keep_surface(&m, &after, "the overlay").unwrap_err();
        let Error::Failed { what, detail } = err else {
            panic!("{err:?}")
        };
        assert_eq!(what, "mesh-inhouse overlay");
        assert!(
            detail.starts_with("mesh 1 fails Check::SURFACE after the overlay"),
            "{detail}"
        );
        assert!(keep_surface(&[broken.clone()], &[broken], "the overlay").is_ok());
    }

    fn checked(ms: &[SurfaceMesh]) {
        for m in ms {
            let r = m.validate();
            assert!(r.is_pass(), "{r}");
            for c in Check::SURFACE {
                assert!(r.ran().contains(&c), "{c}");
            }
        }
    }

    /// Given the two_slab z = 30 faces an ulp, then a fraction of COINCIDENT apart, and a pair 2 x COINCIDENT apart;
    /// when overlaid; then the first two bond, the third is unchanged and unbonded, `Check::SURFACE` passes on both
    /// meshes and no node moves by more than COINCIDENT.
    /// oracle: spec E4-09 part 3 step 1 (CR 2529)
    #[test]
    fn near_coplanar_faces_bond() {
        let e = coincident();
        let ulp = 30f64.next_up() - 30.0;
        for (dz, bonds) in [(ulp, 1), (0.5 * e, 1), (2.0 * e, 0)] {
            let input = two_slab(0.0, dz);
            let out = overlay(&input, h(5.0)).expect("overlay");
            assert_eq!(out.bonds.len(), bonds, "{dz}");
            checked(&out.meshes);
            if bonds == 0 {
                assert_eq!(out.meshes, input, "{dz}");
            }
            near_input(&input, &out.meshes);
        }
    }

    /// Every output node has an input node (of either mesh) at the same x and y, at most COINCIDENT away in z.
    fn near_input(input: &[SurfaceMesh], out: &[SurfaceMesh]) {
        let e = coincident();
        for q in out.iter().flat_map(|m| &m.nodes) {
            assert!(
                input
                    .iter()
                    .flat_map(|m| &m.nodes)
                    .any(|p| (p.x, p.y) == (q.x, q.y) && (p.z.value() - q.z.value()).abs() <= e),
                "{q:?} moved"
            );
        }
    }

    /// Given the z = 30 faces half a COINCIDENT apart; when overlaid; then the bond is identical loops, only z of
    /// the moved nodes differs from the input and by at most COINCIDENT, and the neighbours' triangles follow.
    /// oracle: spec E4-09 part 3 step 1
    #[test]
    fn faces_within_coincident_share_triangles() {
        let e = coincident();
        let input = two_slab(0.0, 0.5 * e);
        let before = input.clone();
        let out = overlay(&input, h(5.0)).expect("overlay");
        assert_eq!(input, before);
        assert_eq!(out.bonds.len(), 1);
        checked(&out.meshes);
        let mut near = 0;
        near_input(&input, &out.meshes);
        for (i, m) in out.meshes.iter().enumerate() {
            let bond_tag = if i == 0 {
                &out.bonds[0].a.1
            } else {
                &out.bonds[0].b.1
            };
            for (tag, tris) in &m.boundary {
                if tag == bond_tag {
                    continue;
                }
                for &n in tris.iter().flatten() {
                    let z = m.nodes[n].z.value();
                    if (z - 30.0).abs() <= e {
                        near += 1;
                        assert_eq!(z, 30.0, "a neighbour's node did not follow");
                    }
                }
            }
        }
        assert!(near > 0);
    }

    /// Given the faces a quarter COINCIDENT either side of 30, in both orders; when overlaid; then every bonded node
    /// is at mesh 0's z.
    /// oracle: spec E4-09 part 3 step 1 (c is the lower mesh's node)
    #[test]
    fn c_is_the_lower_meshs_node() {
        let q = 0.25 * coincident();
        for (d0, d1) in [(q, -q), (-q, q)] {
            let out = overlay(&two_slab(d0, d1), h(5.0)).expect("overlay");
            assert_eq!(out.bonds.len(), 1);
            let b = &out.bonds[0];
            for (ta, tb) in &b.shared {
                for &n in ta {
                    assert_eq!(out.meshes[0].nodes[n].z.value(), 30.0 + d0);
                }
                for &n in tb {
                    assert_eq!(out.meshes[1].nodes[n].z.value(), 30.0 + d0);
                }
            }
        }
    }

    /// Given the nested annuli with the second at half a COINCIDENT above; when overlaid; then the same areas.
    /// oracle: closed-form areas 128, 60, 48
    #[test]
    fn nested_annuli_within_coincident_bond() {
        let tol = coincident() * SIDE_MM;
        let a = annulus(0.0, 12.0, 4.0, 8.0, true);
        let b = moved_z(
            &annulus(2.0, 10.0, 5.0, 7.0, false),
            0.0,
            0.5 * coincident(),
        );
        let out = overlay(&[a, b], h(1.0)).expect("overlay");
        assert_eq!(out.bonds.len(), 1);
        let bond = &out.bonds[0];
        assert!((face_area(&out.meshes[0], &bond.a.1) - 128.0).abs() < tol);
        assert!((face_area(&out.meshes[1], &bond.b.1) - 60.0).abs() < tol);
        let shared: f64 = bond
            .shared
            .iter()
            .map(|(t, _)| area(&out.meshes[0], *t))
            .sum();
        assert!((shared - 48.0).abs() < tol, "{shared}");
    }

    /// Given the annuli 2 x COINCIDENT apart; when overlaid; then no bond and no node moved.
    /// oracle: spec E4-09 part 3 step 1
    #[test]
    fn a_pair_beyond_coincident_is_not_a_bond() {
        let a = annulus(0.0, 12.0, 4.0, 8.0, true);
        let b = moved_z(
            &annulus(2.0, 10.0, 5.0, 7.0, false),
            0.0,
            2.0 * coincident(),
        );
        let out = overlay(&[a.clone(), b.clone()], h(1.0)).expect("overlay");
        assert!(out.bonds.is_empty());
        assert_eq!(out.meshes, vec![a, b]);
    }

    /// Given two squares on a tilted plane (not axis-aligned) half a COINCIDENT apart; when overlaid; then no bond
    /// and no node moved.
    /// oracle: spec E4-09 part 3 step 1 (a tilted near-coplanar pair is not a pair)
    #[test]
    fn a_tilted_near_coplanar_pair_is_not_a_bond() {
        let tilt = |mut m: SurfaceMesh, dz: f64| {
            for p in m.nodes.iter_mut().take(4) {
                p.z = Length::new(1e-3 * p.x.value() + dz);
            }
            m
        };
        let a = tilt(square(0.0, 10.0, 0.0, true), 0.0);
        let b = tilt(square(0.0, 10.0, 0.0, false), 0.5 * coincident());
        let out = overlay(&[a.clone(), b.clone()], h(5.0)).expect("overlay");
        assert!(out.bonds.is_empty());
        assert_eq!(out.meshes, vec![a, b]);
    }

    /// The square annulus `[0, 8]` with hole `[2, 6]` at z = 0, corners only.
    fn coarse_annulus(up: bool) -> SurfaceMesh {
        let pts = [
            [0.0, 0.0],
            [8.0, 0.0],
            [8.0, 8.0],
            [0.0, 8.0],
            [2.0, 2.0],
            [6.0, 2.0],
            [6.0, 6.0],
            [2.0, 6.0],
        ];
        let tris: Vec<[usize; 3]> = (0..4)
            .flat_map(|i| {
                let j = (i + 1) % 4;
                [[i, j, 4 + i], [j, 4 + j, 4 + i]]
            })
            .collect();
        patch(&pts, &tris, 0.0, up)
    }

    /// The face's nodes of `m` moved onto the exact plane z = x.
    fn onto_slope(mut m: SurfaceMesh) -> SurfaceMesh {
        let ids: BTreeSet<usize> = m.boundary["face"].iter().flatten().copied().collect();
        for i in ids {
            m.nodes[i].z = Length::new(m.nodes[i].x.value());
        }
        m
    }

    /// Given a square annulus (hole 2..6) and a square strictly inside its hole, opposite normals, on z = 0 and on
    /// the exact plane z = x; when overlaid; then Ok, no bond, meshes unchanged.
    /// oracle: spec E4-09 part 3 step 4 (such a pair is not a bond)
    #[test]
    fn a_face_in_the_others_hole_is_not_a_bond() {
        for tilted in [false, true] {
            for side in [2.0, 3.0, 3.8] {
                let lo = 4.0 - side / 2.0;
                let mut a = coarse_annulus(true);
                let mut b = square(lo, lo + side, 0.0, false);
                if tilted {
                    (a, b) = (onto_slope(a), onto_slope(b));
                }
                let out = overlay(&[a.clone(), b.clone()], h(4.0)).expect("overlay");
                assert!(out.bonds.is_empty(), "tilted {tilted}, side {side}");
                assert_eq!(out.meshes, vec![a, b]);
            }
        }
    }

    /// Given two thin disjoint triangles on z = 0 whose bounding boxes overlap; when overlaid; then Ok, no bond,
    /// meshes unchanged.
    /// oracle: spec E4-09 part 3 step 4
    #[test]
    fn disjoint_loops_are_not_a_bond() {
        let a = patch(
            &[[0.0, 0.0], [10.0, 0.0], [0.0, 1.0]],
            &[[0, 1, 2]],
            0.0,
            true,
        );
        let b = patch(
            &[[10.0, 0.5], [10.0, 1.2], [0.0, 1.2]],
            &[[0, 1, 2]],
            0.0,
            false,
        );
        let out = overlay(&[a.clone(), b.clone()], h(4.0)).expect("overlay");
        assert!(out.bonds.is_empty());
        assert_eq!(out.meshes, vec![a, b]);
    }

    /// Given a square and a triangle on three of its corners, opposite normals, on z = 0; when overlaid; then the
    /// pair is not skipped: it reaches the overlay as it did before the overlap guard.
    /// oracle: spec E4-09 part 3 step 4 (every vertex shared, interiors overlap)
    #[test]
    fn a_triangle_on_three_of_the_squares_corners_is_not_skipped() {
        let a = square(0.0, 4.0, 0.0, true);
        let b = patch(
            &[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]],
            &[[0, 1, 2]],
            0.0,
            false,
        );
        let out = overlay(&[a, b], h(4.0));
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(out.expect("overlay").bonds.len(), 1);
    }

    /// Given three faces at z = 0, 0.8 and 1.6 COINCIDENT, the middle overlapping both; when overlaid; then
    /// `NotImplemented`.
    /// oracle: spec E4-09 part 3 step 4 (a chain)
    #[test]
    fn a_chain_is_not_implemented() {
        let e = coincident();
        let ms = [
            square(0.0, 10.0, 0.0, true),
            square(0.0, 10.0, 0.8 * e, false),
            square(0.0, 10.0, 1.6 * e, true),
        ];
        let err = overlay(&ms, h(5.0)).unwrap_err();
        assert_eq!(
            err,
            Error::NotImplemented {
                what: "mesh-inhouse overlay: a face meets more than one face"
            }
        );
    }

    /// Given the same plane at z = 0.0 and z = -0.0; when overlaid; then one bond.
    /// oracle: spec E4-09 part 3 step 1 (c compared as a coordinate, not by bits)
    #[test]
    fn a_plane_at_zero_and_negative_zero_bonds() {
        let out = overlay(
            &[square(0.0, 10.0, 0.0, true), square(0.0, 10.0, -0.0, false)],
            h(5.0),
        )
        .expect("overlay");
        assert_eq!(out.bonds.len(), 1);
    }

    /// The sized surface meshes (1 mm) of a spacer and a retainer of radii 9 and 12 mm, 2.5 mm long, the retainer on
    /// the spacer's end (z = 2.5 mm).
    fn rings() -> Vec<SurfaceMesh> {
        let ring = |name: &str, z: f64| {
            rumi_parts::Ring {
                name: name.into(),
                frame: rumi_parts::Frame {
                    origin: pt(0.0, 0.0, z),
                    ..rumi_parts::axis_frame()
                },
                inner_radius: h(9.0),
                outer_radius: h(12.0),
                length: h(2.5),
            }
            .build(rumi_validate::BrepChecks)
            .expect("the ring builds")
        };
        [ring("spacer", 0.0), ring("retainer", 2.5)]
            .iter()
            .map(|p| crate::sized_surface_of(&p.brep, h(1.0)).expect("the ring's surface"))
            .collect()
    }

    /// The boundary nodes of `tag` in `m`, as exact coordinate keys.
    fn loop_keys(m: &SurfaceMesh, tag: &str) -> BTreeSet<Key> {
        let tris = &m.boundary[tag];
        let directed: BTreeSet<(usize, usize)> = tris
            .iter()
            .flat_map(|t| (0..3).map(move |k| (t[k], t[(k + 1) % 3])))
            .collect();
        directed
            .iter()
            .filter(|(a, b)| !directed.contains(&(*b, *a)))
            .flat_map(|&(a, b)| [key(m.nodes[a]), key(m.nodes[b])])
            .collect()
    }

    /// Given a spacer and a retainer on its end, meshed apart at 1 mm (the diagnosis of the overlay's 1.17 degree
    /// triangle, `agent_docs/knowledge/11-quirks.md`, 2026-12-08); when the boundary nodes of the spacer's `end1`
    /// and the retainer's `end0` (the same annulus) are compared; then they are the same set. Before ADR-0085 (CR
    /// #3375, flat faces) each solid's surface mesher split a boundary piece of the circles the other did not (144
    /// nodes and 145, 144 in common): with the circles' samples exactly in their planes, both split the same pieces
    /// (144 of 144, by x, y and z).
    /// oracle: property (the same B-rep circle, sampled by two solids' edge caches)
    #[test]
    fn two_rings_sample_their_common_circles_alike() {
        let m = rings();
        let a = loop_keys(&m[0], "spacer:end1");
        let b = loop_keys(&m[1], "retainer:end0");
        let common = a.intersection(&b).count();
        let (a, b) = (xy(&a), xy(&b));
        println!(
            "spacer:end1 {} loop nodes, retainer:end0 {}, {} in common by x and y, {common} by x, y and z",
            a.len(),
            b.len(),
            a.intersection(&b).count()
        );
        assert!(!a.is_empty(), "no loop node");
        assert_eq!(a, b, "the loops are not the same nodes");
    }

    /// The x and y of each key: the projection onto the common plane moves z only, by at most `COINCIDENT`.
    fn xy(keys: &BTreeSet<Key>) -> BTreeSet<[u64; 2]> {
        keys.iter().map(|k| [k[0], k[1]]).collect()
    }

    /// Given the spacer's and the retainer's surfaces of `rings` (their common annulus sampled differently until
    /// ADR-0085, alike since: the union is then either sampling, and the union path is not reached here); when
    /// overlaid; then one bond, the spacer's `end1` with the retainer's `end0`, both loops are the union of the two
    /// samplings (by x and y: the projection onto one plane moves z only, and no node is new), the shared
    /// triangles are every triangle of both faces, the retainer's the spacer's reversed, they cover the annulus'
    /// area within the chord's sag along its circles, and both meshes pass `Check::SURFACE`.
    /// oracle: closed-form annulus area `pi (12^2 - 9^2)`; property `Check::SURFACE`
    #[test]
    fn two_samplings_of_one_circle_bond_on_their_union() {
        let input = rings();
        let union: BTreeSet<[u64; 2]> = xy(&loop_keys(&input[0], "spacer:end1"))
            .union(&xy(&loop_keys(&input[1], "retainer:end0")))
            .copied()
            .collect();
        let out = overlay(&input, h(1.0)).expect("overlay");
        assert_eq!(out.bonds.len(), 1);
        let bond = &out.bonds[0];
        assert_eq!(
            (bond.a.clone(), bond.b.clone()),
            (
                (0, "spacer:end1".to_string()),
                (1, "retainer:end0".to_string())
            )
        );
        let (a, b) = (
            loop_keys(&out.meshes[0], "spacer:end1"),
            loop_keys(&out.meshes[1], "retainer:end0"),
        );
        assert_eq!(a, b, "the two loops are one set of nodes");
        assert_eq!(xy(&a), union);
        assert_eq!(
            bond.shared.len(),
            out.meshes[0].boundary["spacer:end1"].len()
        );
        assert_eq!(
            bond.shared.len(),
            out.meshes[1].boundary["retainer:end0"].len()
        );
        let mut total = 0.0;
        for (ta, tb) in &bond.shared {
            assert_eq!(
                [ta[0], ta[2], ta[1]].map(|i| out.meshes[0].nodes[i]),
                tb.map(|i| out.meshes[1].nodes[i])
            );
            total += area(&out.meshes[0], *ta);
        }
        let exact = std::f64::consts::PI * (12.0 * 12.0 - 9.0 * 9.0);
        // A chord of sag s cuts at most s times its length off the face: the two circles' lengths times the chord.
        let sag = MESH_CHORD.length().value() * 2.0 * std::f64::consts::PI * (12.0 + 9.0);
        assert!((total - exact).abs() <= sag, "{total} against {exact}");
        let inputs: BTreeSet<[u64; 2]> = input
            .iter()
            .flat_map(|m| m.nodes.iter().map(|p| key(*p)))
            .map(|k| [k[0], k[1]])
            .collect();
        for m in &out.meshes {
            assert!(m.nodes.iter().all(|p| {
                let k = key(*p);
                inputs.contains(&[k[0], k[1]])
            }));
        }
        checked(&out.meshes);
        println!(
            "two rings: {} loop nodes after the overlay, {} shared triangles, {total:.4} mm^2 against {exact:.4}",
            union.len(),
            bond.shared.len()
        );
    }

    /// A mesh of the nodes `pts` (mm) and the triangles of each tag.
    fn tri_mesh(pts: &[[f64; 3]], faces: &[(&str, &[[usize; 3]])]) -> SurfaceMesh {
        SurfaceMesh {
            nodes: pts.iter().map(|q| pt(q[0], q[1], q[2])).collect(),
            boundary: faces
                .iter()
                .map(|(tag, tris)| (tag.to_string(), tris.to_vec()))
                .collect(),
            ..SurfaceMesh::default()
        }
    }

    /// The edge `P Q` from (0, 0, 0) to (2, 0, 0) of face `a` (mesh 0, z = 0, outward +z, its third node `c`, with
    /// the triangles `more` of other tags, and a node below the plane); and face `b` (z = 0, outward -z), whose
    /// boundary runs from `Q` back to `P` through `N` = (1, 0.005, 0), 0.005 mm off the chord, so `conform` puts `N`
    /// into `a`'s edge `P Q`.
    fn sampled_edge(
        c: [f64; 3],
        more: &[(&str, &[[usize; 3]])],
        extra: &[[f64; 3]],
    ) -> [SurfaceMesh; 2] {
        let mut pts = vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], c];
        pts.extend_from_slice(extra);
        pts.push([0.0, 0.0, -1.0]);
        let mut faces: Vec<(&str, &[[usize; 3]])> = vec![("a", &[[0, 1, 2]])];
        faces.extend_from_slice(more);
        let a = tri_mesh(&pts, &faces);
        let b = tri_mesh(
            &[
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [1.0, 0.005, 0.0],
                [1.0, 1.0, 0.0],
            ],
            &[("b", &[[1, 2, 3], [2, 0, 3]])],
        );
        [a, b]
    }

    /// Given a face `a` whose edge `P Q` the face `b` of another mesh samples with one more node, and a third mesh
    /// with the same face as `b`; when the samplings are matched; then `Error::NotImplemented`: one edge would take
    /// the nodes of two faces.
    /// oracle: spec E4-09 step 2 (a face that meets more than one face is not implemented)
    #[test]
    fn an_edge_two_faces_sample_is_not_implemented() {
        let [a, b] = sampled_edge([1.0, 0.5, 0.0], &[], &[]);
        match conform(&[a, b.clone(), b]) {
            Err(Error::NotImplemented { what }) => {
                assert!(what.contains("more than one face"), "{what}");
            }
            other => panic!("expected NotImplemented, got {:?}", other.map(|m| m.len())),
        }
    }

    /// Given a face `a` of one triangle, the edge `P Q` on no other triangle of its mesh (an open surface), which
    /// `b` samples with one more node; when the samplings are matched; then `Error::Failed` naming the edge's one
    /// triangle, not the two of a closed surface.
    /// oracle: spec E4-09 step 2 (an edge of a closed surface is on two triangles)
    #[test]
    fn an_edge_of_one_triangle_is_not_split() {
        let [a, b] = sampled_edge([1.0, 0.5, 0.0], &[], &[]);
        match conform(&[a, b]) {
            Err(Error::Failed { detail, .. }) => {
                assert!(detail.contains("has 1 triangles"), "{detail}");
            }
            other => panic!("expected Failed, got {:?}", other.map(|m| m.len())),
        }
    }

    /// Given a face `a` whose triangle on `P Q` has its third node 0.001 mm off the edge, under the 0.005 mm the node
    /// `b` adds is off it; when the samplings are matched; then `Error::Failed`: the node would turn the planar
    /// face's triangle over.
    /// oracle: property `orient3d` of a fan triangle against the face's own
    #[test]
    fn a_node_past_the_third_corner_turns_the_face_over() {
        let [a, b] = sampled_edge([1.0, 0.001, 0.0], &[], &[]);
        match conform(&[a, b]) {
            Err(Error::Failed { detail, .. }) => {
                assert!(detail.contains("turns a triangle over"), "{detail}");
            }
            other => panic!("expected Failed, got {:?}", other.map(|m| m.len())),
        }
    }

    /// Given a face `a` and, on the other side of `P Q`, a neighbour triangle `Q P D` of another face whose corner
    /// `D` = (1, 0.001, -0.001) is nearer the edge than the node `b` adds (0.005 mm in the plane z = 0); when the
    /// samplings are matched; then `Error::Failed`: the node would turn the neighbour's triangle over (checked
    /// against a point off it along its normal, as the planar face's are against its off-plane node).
    /// oracle: property `orient3d` of a fan triangle against the triangle it replaces
    #[test]
    fn a_node_that_turns_the_neighbour_over_is_failed() {
        let [a, b] = sampled_edge(
            [1.0, 0.5, 0.0],
            &[("side", &[[1, 0, 3]])],
            &[[1.0, 0.001, -0.001]],
        );
        match conform(&[a, b]) {
            Err(Error::Failed { detail, .. }) => {
                assert!(detail.contains("turns a triangle over"), "{detail}");
            }
            other => panic!("expected Failed, got {:?}", other.map(|m| m.len())),
        }
    }

    /// Given the edge from P = (0, 0, 0) to Q = (2, 0, 0) of a face in z = 0 and another boundary from Q back to
    /// P through two nodes 0.004 mm off the edge; when the run between P and Q is read; then it is the two nodes,
    /// from P, when they go from P to Q (x = 0.5, then 1.5), and empty when they go back (1.5, then 0.5) or stand
    /// level (1.0 twice: neither ahead of the other).
    /// oracle: closed-form order of the nodes' x along P Q
    #[test]
    fn a_run_is_read_only_in_order_along_its_edge() {
        let (p, q) = (pt(0.0, 0.0, 0.0), pt(2.0, 0.0, 0.0));
        let plane = [p, q, pt(0.0, 1.0, 0.0)];
        let x = pt(0.0, 0.0, -1.0);
        let on_a: HashSet<Key> = [key(p), key(q)].into_iter().collect();
        let run = |first: f64, second: f64| {
            // The other boundary runs Q, then the node at `second`, then the one at `first`, then P.
            let (m2, m1) = (pt(second, 0.004, 0.0), pt(first, 0.004, 0.0));
            let next: HashMap<Key, Vec<Point3>> =
                [(key(q), vec![m2]), (key(m2), vec![m1]), (key(m1), vec![p])]
                    .into_iter()
                    .collect();
            run_between(p, q, &on_a, &next, x, plane)
        };
        assert_eq!(
            run(0.5, 1.5),
            vec![pt(0.5, 0.004, 0.0), pt(1.5, 0.004, 0.0)]
        );
        assert!(run(1.5, 0.5).is_empty());
        let level = {
            let (m2, m1) = (pt(1.0, 0.004, 0.0), pt(1.0, 0.002, 0.0));
            let next: HashMap<Key, Vec<Point3>> =
                [(key(q), vec![m2]), (key(m2), vec![m1]), (key(m1), vec![p])]
                    .into_iter()
                    .collect();
            run_between(p, q, &on_a, &next, x, plane)
        };
        assert!(level.is_empty(), "{level:?}");
    }

    /// Given the triplet meshed at 1 mm, solid by solid; when overlaid; then three bonds, each lens with the barrel.
    /// oracle: ADR-0022 (each lens seats on the barrel), spec E4-09
    #[test]
    fn triplet_lenses_bond_the_barrel() {
        let (names, meshes) = surf_meshes("triplet.step", 1.0);
        let barrel = names.iter().position(|n| n == "barrel").expect("barrel");
        let out = overlay(&meshes, h(1.0)).expect("overlay");
        assert_eq!(out.bonds.len(), 3);
        let mut lenses: Vec<usize> = out
            .bonds
            .iter()
            .map(|b| {
                assert!(b.a.0 == barrel || b.b.0 == barrel, "{b:?}");
                assert!(!b.shared.is_empty());
                b.a.0 + b.b.0 - barrel
            })
            .collect();
        lenses.sort_unstable();
        lenses.dedup();
        assert_eq!(lenses.len(), 3);
        checked(&out.meshes);
    }
}
