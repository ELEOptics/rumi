//! The coplanar overlay of two solids' faces (spec E4-09, plan 2470).

use std::collections::{BTreeSet, HashMap, HashSet};

use rumi_core::tolerance::{OVERLAY_AREA_FACTOR, OVERLAY_MIN_ANGLE, OVERLAY_POINT_BUDGET};
use rumi_core::{Error, Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_predicates::{Orientation, orient3d};
use spade::handles::{DirectedEdgeHandle, FixedVertexHandle};
use spade::{
    AngleLimit, ConstrainedDelaunayTriangulation, Point2, RefinementParameters, Triangulation,
};

type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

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
                return Err(not_impl(
                    "mesh-inhouse overlay: shared edge with different nodes",
                ));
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

fn min_angle(t: [Point3; 3]) -> f64 {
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

/// Step 4, nested loops: one CDT of both faces' boundary edges, split back by region.
fn nested(fa: &Face, fb: &Face, max_edge: Length) -> Result<Vec<(Class, [Point3; 3])>, Error> {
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
            .with_angle_limit(AngleLimit::from_rad(OVERLAY_MIN_ANGLE.radians()))
            .with_max_allowed_area(area)
            .with_max_additional_vertices(OVERLAY_POINT_BUDGET)
            .exclude_outer_faces(false),
    );
    if !result.refinement_complete {
        return Err(failed(format!(
            "{name}: the point budget of {OVERLAY_POINT_BUDGET} ran out"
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
        if min_angle(t) < OVERLAY_MIN_ANGLE.radians() {
            return Err(failed(format!(
                "{name}: an overlaid triangle has a {:.2} degree angle, under the {:.0} degree floor",
                min_angle(t).to_degrees(),
                OVERLAY_MIN_ANGLE.radians().to_degrees()
            )));
        }
        out.push((class, t));
    }
    Ok(out)
}

/// Finds the planar faces of different meshes that are exactly coplanar with opposite normals and overlap, and
/// replaces each bonded face's triangles so the two faces share triangles (spec E4-09, steps 3 and 4). `max_edge` is
/// the `h` of the surface meshes.
///
/// # Errors
/// `Error::NotImplemented` for a shared edge with different nodes, crossing boundaries, a face that meets more than
/// one face, a nested overlay on a plane that is not axis-aligned; `Error::Failed` (`what` `"mesh-inhouse overlay"`)
/// for an overlaid triangle under 20 degrees or the point budget run out, naming the faces.
pub fn overlay(meshes: &[SurfaceMesh], max_edge: Length) -> Result<Overlaid, Error> {
    let faces = faces_of(meshes);
    let mut plans: Vec<Plan> = Vec::new();
    for (ia, fa) in faces.iter().enumerate() {
        for fb in &faces[ia + 1..] {
            if fa.mesh >= fb.mesh {
                continue;
            }
            if (0..3).any(|k| fa.hi[k] < fb.lo[k] || fb.hi[k] < fa.lo[k]) {
                continue;
            }
            let coplanar = fb
                .edges
                .iter()
                .flatten()
                .all(|p| orient(fa.plane, *p) == Orientation::Zero);
            if !coplanar {
                continue;
            }
            let Some(x) = meshes[fa.mesh]
                .nodes
                .iter()
                .find(|p| orient(fa.plane, **p) != Orientation::Zero)
            else {
                continue;
            };
            let (sa, sb) = (orient(fa.plane, *x), orient(fb.plane, *x));
            if sb == Orientation::Zero || sa == sb {
                continue;
            }
            check_edges(fa, fb, *x)?;
            let tris: Vec<(Class, [Point3; 3])> = if identical(fa, fb) {
                meshes[fa.mesh].boundary[&fa.tag]
                    .iter()
                    .map(|t| (Class::Shared, t.map(|i| meshes[fa.mesh].nodes[i])))
                    .collect()
            } else {
                nested(fa, fb, max_edge)?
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
    apply(meshes, &plans)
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
    use rumi_core::{Point3, tolerance::OVERLAY_MIN_ANGLE};
    use rumi_validate::{Check, Validate};

    fn pt(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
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
        assert!((total - 100.0).abs() < 1e-9, "{total}");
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
        assert!((face_area(&out.meshes[0], &bond.a.1) - 128.0).abs() < 1e-9);
        assert!((face_area(&out.meshes[1], &bond.b.1) - 60.0).abs() < 1e-9);
        let shared: f64 = bond
            .shared
            .iter()
            .map(|(t, _)| area(&out.meshes[0], *t))
            .sum();
        assert!((shared - 48.0).abs() < 1e-9, "{shared}");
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
}
