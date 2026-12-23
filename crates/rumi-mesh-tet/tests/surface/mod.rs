//! Reads a named STEP fixture and meshes each solid's surface, as `rumi-mesh-surf`'s `tests/fixtures.rs` does.
//! A helper of this crate's own: it names fixtures rather than globbing `fixtures/step/*.step`, which reaches
//! `gap.step`, a file with a gap that `rumi_step::read` reads and reports in `widened`.
//!
//! oracle: fixture fixtures/step/*.step as named by each caller (the bar: `fixtures/step/bar.geo`, a 10 x 10 x 100 mm box)

#![allow(dead_code)] // each test binary that includes this module uses part of it

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rumi_brep::query::closest_point;
use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_core::units::{Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_surf::{Params, mesh};
use rumi_mesh_tet::{Flip, Steiner};
use rumi_predicates::{Orientation, orient3d};
use rumi_step::StepModel;
use rumi_validate::BrepChecks;

/// The model read from `fixtures/step/<stem>.step`.
/// The Cooke alone reads at `IMPORT_COOKE` (its export lies up to 1.253 um off its faces, #1152).
pub fn read_model(stem: &str) -> StepModel {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{stem}.step"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let import = if stem.starts_with("Cooke") {
        IMPORT_COOKE
    } else {
        IMPORT_BOOLEAN
    };
    rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

/// The model read from `fixtures/step/<stem>.step` and the `SurfaceMesh` of each of its solids, in order.
pub fn read(stem: &str) -> (StepModel, Vec<SurfaceMesh>) {
    let model = read_model(stem);
    let params = Params::default();
    let surfaces = model
        .solids
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let solid = s.brep.solid_ids().next().unwrap();
            mesh(&s.brep, solid, &params).unwrap_or_else(|e| panic!("{stem} solid {k}: {e}"))
        })
        .collect();
    (model, surfaces)
}

/// One face renamed to its `opt:<k>` tag: the solid whose surface holds it and its old `brep:<i>` key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Renamed {
    pub solid: usize,
    pub from: String,
    pub to: String,
}

/// Renames, in `surfaces`, the key of the face nearest each probe of `fixtures/step/<stem>.faces.json` to the
/// probe's `opt:<k>`, nearest by `rumi_brep::query::closest_point` over every face of every solid of `model`
/// (the Gmsh path's tests match probes the same way). Returns the renames in the file's key order.
///
/// oracle: fixture fixtures/step/<stem>.faces.json (recorded probe points, ADR-0023)
pub fn rename_opt(
    stem: &str,
    model: &rumi_step::StepModel,
    surfaces: &mut [SurfaceMesh],
) -> Vec<Renamed> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{stem}.faces.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let probes: BTreeMap<String, [f64; 3]> =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out = Vec::new();
    for (to, [x, y, z]) in probes {
        let at = Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mut best: Option<(f64, usize, String)> = None;
        for (k, s) in model.solids.iter().enumerate() {
            let brep = &s.brep;
            for &shell in &brep.solid(brep.solid_ids().next().unwrap()).shells {
                for &f in &brep.shell(shell).faces {
                    let d = closest_point(brep, f, at)
                        .unwrap_or_else(|e| panic!("{stem} {to}: {e}"))
                        .distance
                        .value();
                    if best.as_ref().is_none_or(|b| d < b.0) {
                        let key = brep
                            .face(f)
                            .tag
                            .clone()
                            .unwrap_or_else(|| format!("brep:{}", f.index()));
                        best = Some((d, k, key));
                    }
                }
            }
        }
        let (_, solid, from) = best.unwrap_or_else(|| panic!("{stem} {to}: the model has no face"));
        let s = &mut surfaces[solid];
        let tris = s
            .boundary
            .remove(&from)
            .unwrap_or_else(|| panic!("{stem} {to}: solid {solid} has no tag {from}"));
        assert!(
            s.boundary.insert(to.clone(), tris).is_none(),
            "{to} is taken"
        );
        for tag in s.shells.iter_mut().flatten().filter(|t| **t == from) {
            tag.clone_from(&to);
        }
        out.push(Renamed { solid, from, to });
    }
    out
}

/// A surface's triangles per tag.
pub type Boundary = BTreeMap<String, Vec<[usize; 3]>>;

/// The input surface after `flips` applied in report order, checking each as it goes: its old edge is an edge
/// of exactly two triangles of the current surface, both of the flip's tag; its new edge is the quad's other
/// diagonal and not yet an edge; the quad's far node is on the outer side of the triangle it leaves
/// (`orient3d` positive, so the new diagonal is the hull's) and both new triangles keep the outward winding.
/// Returns the boundary and the flip count per tag.
///
/// oracle: property, ADR-0039 and spec E4-07 step 1: the flip is checked against the predicates, not read
/// from `recover`'s code
pub fn apply_flips(surface: &SurfaceMesh, flips: &[Flip]) -> (Boundary, BTreeMap<String, usize>) {
    let key = |a: usize, b: usize| [a.min(b), a.max(b)];
    let mut tris: Vec<(String, [usize; 3])> = Vec::new();
    for (tag, ts) in &surface.boundary {
        tris.extend(ts.iter().map(|&t| (tag.clone(), t)));
    }
    let mut edges: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
    for (i, (_, t)) in tris.iter().enumerate() {
        for j in 0..3 {
            edges.entry(key(t[j], t[(j + 1) % 3])).or_default().push(i);
        }
    }
    let n = &surface.nodes;
    let mut per_tag: BTreeMap<String, usize> = BTreeMap::new();
    for (f, flip) in flips.iter().enumerate() {
        let users = edges.get(&flip.old).cloned().unwrap_or_default();
        let [i, j] = users[..] else {
            panic!(
                "flip {f} {flip:?}: old edge has {} triangles, not 2",
                users.len()
            )
        };
        assert!(
            tris[i].0 == flip.tag && tris[j].0 == flip.tag,
            "flip {f} {flip:?}: its triangles carry {} and {}",
            tris[i].0,
            tris[j].0
        );
        let rot = |t: [usize; 3]| {
            let k = (0..3)
                .find(|&k| key(t[k], t[(k + 1) % 3]) == flip.old)
                .expect("the triangle holds the edge");
            (t[k], t[(k + 1) % 3], t[(k + 2) % 3])
        };
        let (a, b, c) = rot(tris[i].1);
        let (b2, a2, d) = rot(tris[j].1);
        assert_eq!((a, b), (a2, b2), "flip {f} {flip:?}: inconsistent winding");
        assert!(c != d, "flip {f} {flip:?}: degenerate quad");
        assert_eq!(
            flip.new,
            key(c, d),
            "flip {f} {flip:?}: not the other diagonal"
        );
        assert!(
            edges.get(&flip.new).is_none_or(Vec::is_empty),
            "flip {f} {flip:?}: new edge exists"
        );
        let o = |p: usize, q: usize, r: usize, s: usize| orient3d(n[p], n[q], n[r], n[s]);
        assert_eq!(
            o(a, b, c, d),
            Orientation::Positive,
            "flip {f} {flip:?}: not on the hull's side"
        );
        assert_eq!(
            o(a, d, c, b),
            Orientation::Negative,
            "flip {f} {flip:?}: adc is wound inward"
        );
        assert_eq!(
            o(b, c, d, a),
            Orientation::Negative,
            "flip {f} {flip:?}: bcd is wound inward"
        );
        tris[i].1 = [a, d, c];
        tris[j].1 = [b, c, d];
        edges.remove(&flip.old);
        for (x, y, z) in [(a, d, c), (b, c, d)] {
            for (p, q) in [(x, y), (y, z), (z, x)] {
                if let Some(u) = edges.get_mut(&key(p, q)) {
                    u.retain(|&w| w != i && w != j);
                }
            }
        }
        for idx in [i, j] {
            let t = tris[idx].1;
            for e in 0..3 {
                edges
                    .entry(key(t[e], t[(e + 1) % 3]))
                    .or_default()
                    .push(idx);
            }
        }
        *per_tag.entry(flip.tag.clone()).or_default() += 1;
    }
    let mut boundary: BTreeMap<String, Vec<[usize; 3]>> = surface
        .boundary
        .keys()
        .map(|t| (t.clone(), Vec::new()))
        .collect();
    for (tag, t) in tris {
        boundary.get_mut(&tag).expect("tag").push(t);
    }
    (boundary, per_tag)
}

/// One patch of the replay: its tag and its triangles (node triples).
struct ReplayPatch {
    tag: String,
    tris: Vec<[usize; 3]>,
}

fn sorted_edge(a: usize, b: usize) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

fn sub(a: Point3, b: Point3) -> [f64; 3] {
    [
        a.x.value() - b.x.value(),
        a.y.value() - b.y.value(),
        a.z.value() - b.z.value(),
    ]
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

/// The patches of spec E4-07 step 6.0 on `boundary`: grown from the lowest-index triangle left, across shared
/// edges, taking a triangle of the same tag whose vertices are all exactly coplanar (`orient3d` zero) with the
/// patch's first triangle. Triangles are indexed tag by tag in map order.
fn patches_of(nodes: &[Point3], boundary: &Boundary) -> Vec<ReplayPatch> {
    let tris: Vec<(&String, [usize; 3])> = boundary
        .iter()
        .flat_map(|(tag, ts)| ts.iter().map(move |&t| (tag, t)))
        .collect();
    let mut by_edge: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
    for (i, (_, t)) in tris.iter().enumerate() {
        for j in 0..3 {
            by_edge
                .entry(sorted_edge(t[j], t[(j + 1) % 3]))
                .or_default()
                .push(i);
        }
    }
    let mut taken = vec![false; tris.len()];
    let mut patches = Vec::new();
    for seed in 0..tris.len() {
        if taken[seed] {
            continue;
        }
        taken[seed] = true;
        let (tag, base) = tris[seed];
        let mut members = vec![seed];
        let mut next = 0;
        while next < members.len() {
            let t = tris[members[next]].1;
            next += 1;
            for j in 0..3 {
                for &o in &by_edge[&sorted_edge(t[j], t[(j + 1) % 3])] {
                    if taken[o] || tris[o].0 != tag {
                        continue;
                    }
                    let coplanar = tris[o].1.iter().all(|&v| {
                        orient3d(nodes[base[0]], nodes[base[1]], nodes[base[2]], nodes[v])
                            == Orientation::Zero
                    });
                    if coplanar {
                        taken[o] = true;
                        members.push(o);
                    }
                }
            }
        }
        patches.push(ReplayPatch {
            tag: tag.clone(),
            tris: members.iter().map(|&m| tris[m].1).collect(),
        });
    }
    patches
}

/// The edges used by exactly one triangle of `tris`, sorted pairs.
fn outline(tris: &[[usize; 3]]) -> BTreeSet<[usize; 2]> {
    let mut count: BTreeMap<[usize; 2], usize> = BTreeMap::new();
    for t in tris {
        for j in 0..3 {
            *count.entry(sorted_edge(t[j], t[(j + 1) % 3])).or_default() += 1;
        }
    }
    count
        .into_iter()
        .filter(|&(_, c)| c == 1)
        .map(|(e, _)| e)
        .collect()
}

/// The segments of `patches`: edges that are not shared by exactly two triangles of one patch, with the tags
/// of the triangles on them (spec step 6.0).
fn segments_of(patches: &[ReplayPatch]) -> BTreeMap<[usize; 2], BTreeSet<String>> {
    let mut inside: BTreeMap<[usize; 2], usize> = BTreeMap::new();
    let mut tags: BTreeMap<[usize; 2], BTreeSet<String>> = BTreeMap::new();
    for p in patches {
        let mut own: BTreeMap<[usize; 2], usize> = BTreeMap::new();
        for t in &p.tris {
            for j in 0..3 {
                let e = sorted_edge(t[j], t[(j + 1) % 3]);
                *own.entry(e).or_default() += 1;
                tags.entry(e).or_default().insert(p.tag.clone());
            }
        }
        for (e, c) in own {
            if c == 2 {
                *inside.entry(e).or_default() += 1;
            }
        }
    }
    tags.into_iter()
        .filter(|(e, _)| !inside.contains_key(e))
        .collect()
}

/// A patch's identity: its tag and outline.
type PatchKey = (String, BTreeSet<[usize; 2]>);

/// A patch's key (tag and outline) and area (the sum of its triangle areas).
fn key_and_area(nodes: &[Point3], tag: &str, tris: &[[usize; 3]]) -> (PatchKey, f64) {
    let area = tris
        .iter()
        .map(|t| {
            let c = cross(sub(nodes[t[1]], nodes[t[0]]), sub(nodes[t[2]], nodes[t[0]]));
            0.5 * dot(c, c).sqrt()
        })
        .sum();
    ((tag.to_string(), outline(tris)), area)
}

/// Per-patch replay (ADR-0040, spec E4-07 steps 6.0 to 6.3): from `flipped`, the surface after
/// the flips, the patches (same tag, edge-connected, exactly coplanar by `orient3d`) and their segments are
/// computed in closed form. Each Steiner point is replayed in order: it lies on exactly one current segment,
/// within `COINCIDENT` of it and strictly between its ends, the point's tag is one of the segment's tags, and
/// it splits the segment (each triangle on it becomes two halves, in the same patch; patch membership is kept,
/// not recomputed, because a rounded point is not exactly coplanar). `boundary` must then give the same patches:
/// the triangles of one tag joined across edges that are not segments form groups, and per tag and outline the
/// groups equal the patches, with the area equal within `COINCIDENT` squared and every node within
/// `COINCIDENT` of the patch's plane. The triangles inside a patch are not compared. Node `surface.nodes.len() + i`
/// is Steiner point `i`.
///
/// oracle: closed-form (a patch's outline, plane and area from the nodes) and the spec's step 6.0 to 6.3
pub fn replay_patches(
    surface: &SurfaceMesh,
    flipped: &Boundary,
    steiner: &[Steiner],
    boundary: &Boundary,
) {
    let mut nodes = surface.nodes.clone();
    let mut patches = patches_of(&nodes, flipped);
    let tol = COINCIDENT.length().value();
    for (i, s) in steiner.iter().enumerate() {
        let segments = segments_of(&patches);
        let hits: Vec<([usize; 2], &BTreeSet<String>)> = segments
            .iter()
            .filter(|&(&[a, b], _)| {
                let ab = sub(nodes[b], nodes[a]);
                let ap = sub(s.at, nodes[a]);
                let t = dot(ap, ab) / dot(ab, ab);
                let c = cross(ap, ab);
                let off = dot(c, c).sqrt() / dot(ab, ab).sqrt();
                let (da, db) = (
                    dot(ap, ap).sqrt(),
                    dot(sub(s.at, nodes[b]), sub(s.at, nodes[b])).sqrt(),
                );
                t > 0.0 && t < 1.0 && off <= tol && da > tol && db > tol
            })
            .map(|(e, tags)| (*e, tags))
            .collect();
        assert_eq!(
            hits.len(),
            1,
            "Steiner point {i} {:?}: segments at its position {:?}",
            s.at,
            hits.iter().map(|h| h.0).collect::<Vec<_>>()
        );
        let ([a, b], tags) = hits[0];
        assert!(
            tags.contains(&s.tag),
            "Steiner point {i} reports tag {} but its segment is on {tags:?}",
            s.tag
        );
        let n = nodes.len();
        for p in &mut patches {
            let mut next = Vec::with_capacity(p.tris.len() + 1);
            for &t in &p.tris {
                let rot = (0..3).find(|&j| sorted_edge(t[j], t[(j + 1) % 3]) == [a, b]);
                if let Some(j) = rot {
                    let (u, v, c) = (t[j], t[(j + 1) % 3], t[(j + 2) % 3]);
                    next.push([u, n, c]);
                    next.push([n, v, c]);
                } else {
                    next.push(t);
                }
            }
            p.tris = next;
        }
        nodes.push(s.at);
    }
    let segments = segments_of(&patches);
    let mut want: BTreeMap<PatchKey, (f64, [usize; 3])> = BTreeMap::new();
    for p in &patches {
        let (key, area) = key_and_area(&nodes, &p.tag, &p.tris);
        want.insert(key, (area, p.tris[0]));
    }
    // The mesh's groups: triangles of one tag joined across edges that are not segments.
    let mut got: BTreeMap<PatchKey, (f64, Vec<[usize; 3]>)> = BTreeMap::new();
    for (tag, tris) in boundary {
        let mut by_edge: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
        for (k, t) in tris.iter().enumerate() {
            for j in 0..3 {
                by_edge
                    .entry(sorted_edge(t[j], t[(j + 1) % 3]))
                    .or_default()
                    .push(k);
            }
        }
        let mut seen = vec![false; tris.len()];
        for seed in 0..tris.len() {
            if seen[seed] {
                continue;
            }
            seen[seed] = true;
            let mut group = vec![seed];
            let mut next = 0;
            while next < group.len() {
                let t = tris[group[next]];
                next += 1;
                for j in 0..3 {
                    let e = sorted_edge(t[j], t[(j + 1) % 3]);
                    if segments.contains_key(&e) {
                        continue;
                    }
                    for &o in &by_edge[&e] {
                        if !seen[o] {
                            seen[o] = true;
                            group.push(o);
                        }
                    }
                }
            }
            let members: Vec<[usize; 3]> = group.iter().map(|&k| tris[k]).collect();
            let (key, area) = key_and_area(&nodes, tag, &members);
            assert!(
                got.insert(key.clone(), (area, members)).is_none(),
                "two mesh patches of {tag} have the outline {:?}",
                key.1
            );
        }
    }
    for key in want.keys() {
        assert!(
            got.contains_key(key),
            "no mesh patch of {} has the outline {:?} (mesh outlines of that tag: {:?})",
            key.0,
            key.1,
            got.keys()
                .filter(|k| k.0 == key.0)
                .map(|k| &k.1)
                .collect::<Vec<_>>()
        );
    }
    for key in got.keys() {
        assert!(
            want.contains_key(key),
            "the mesh has a patch of {} with the outline {:?} that the replayed surface lacks",
            key.0,
            key.1
        );
    }
    for (key, (area, first)) in &want {
        let (got_area, members) = &got[key];
        assert!(
            (area - got_area).abs() <= tol * tol,
            "patch of {} with outline {:?}: area {area} replayed, {got_area} in the mesh",
            key.0,
            key.1
        );
        let [p, q, r] = *first;
        let normal = cross(sub(nodes[q], nodes[p]), sub(nodes[r], nodes[p]));
        let len = dot(normal, normal).sqrt();
        for &v in members.iter().flatten() {
            let d = dot(sub(nodes[v], nodes[p]), normal) / len;
            assert!(
                d.abs() <= tol,
                "patch of {} with outline {:?}: node {v} is {d} off the plane",
                key.0,
                key.1
            );
        }
    }
}

/// The closest point to `p` on triangle `abc` (Ericson, Real-Time Collision Detection, 5.1.5), as a distance.
fn distance_to_triangle(p: Point3, a: Point3, b: Point3, c: Point3) -> f64 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let at = |t: [f64; 3]| {
        let q = sub(p, a);
        let r = [q[0] - t[0], q[1] - t[1], q[2] - t[2]];
        dot(r, r).sqrt()
    };
    if d1 <= 0.0 && d2 <= 0.0 {
        return at([0.0; 3]);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return at(ab);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return at([ab[0] * v, ab[1] * v, ab[2] * v]);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return at(ac);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return at([ac[0] * w, ac[1] * w, ac[2] * w]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        return at([ab[0] + bc[0] * w, ab[1] + bc[1] * w, ab[2] + bc[2] * w]);
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    at([
        ab[0] * v + ac[0] * w,
        ab[1] * v + ac[1] * w,
        ab[2] * v + ac[2] * w,
    ])
}

/// The area of `tris` per `nodes`.
fn area(nodes: &[Point3], tris: &[[usize; 3]]) -> f64 {
    tris.iter()
        .map(|t| {
            let c = cross(sub(nodes[t[1]], nodes[t[0]]), sub(nodes[t[2]], nodes[t[0]]));
            0.5 * dot(c, c).sqrt()
        })
        .sum()
}

/// Checks a refined boundary against its input (spec E4-08, Outputs): `nodes` and `boundary` are the refined
/// mesh's, `steiner` its reported boundary points. Per tag the area equals the input's (within `COINCIDENT`
/// times the tag's length scale, the sqrt of its area); every boundary node is an input node at its own index or
/// within `COINCIDENT` of a reported Steiner point; each Steiner point is a node of a boundary triangle of its
/// tag and lies on an input triangle of that tag (within `COINCIDENT`). A boundary node inside the input's own
/// triangles but not a Steiner point, a tag the input lacks, or an area that moved, panics with the culprit.
///
/// oracle: closed-form (areas, distances from the nodes) and the spec's refines clause; it reads no
/// refinement code
pub fn boundary_refines(
    input: &SurfaceMesh,
    nodes: &[Point3],
    boundary: &Boundary,
    steiner: &[Steiner],
) {
    let tol = COINCIDENT.length().value();
    let near = |p: Point3, q: Point3| {
        let d = sub(p, q);
        dot(d, d).sqrt() <= tol
    };
    assert_eq!(
        boundary.keys().collect::<Vec<_>>(),
        input.boundary.keys().collect::<Vec<_>>(),
        "the refined boundary has other tags than the input"
    );
    for (i, s) in steiner.iter().enumerate() {
        let tris = &boundary[&s.tag];
        let is_node = tris.iter().flatten().any(|&v| near(nodes[v], s.at));
        assert!(
            is_node,
            "Steiner point {i} {:?} is no node of a boundary triangle of {}",
            s.at, s.tag
        );
        let on_input = input.boundary[&s.tag].iter().any(|t| {
            distance_to_triangle(
                s.at,
                input.nodes[t[0]],
                input.nodes[t[1]],
                input.nodes[t[2]],
            ) <= tol
        });
        assert!(
            on_input,
            "Steiner point {i} {:?} is not on an input triangle of {}",
            s.at, s.tag
        );
    }
    for (tag, tris) in boundary {
        for &v in tris.iter().flatten() {
            let input_node = v < input.nodes.len() && nodes[v] == input.nodes[v];
            assert!(
                input_node || steiner.iter().any(|s| near(nodes[v], s.at)),
                "{tag}: boundary node {v} {:?} is neither an input node nor a Steiner point",
                nodes[v]
            );
        }
        let (got, want) = (area(nodes, tris), area(&input.nodes, &input.boundary[tag]));
        assert!(
            (got - want).abs() <= tol * want.sqrt(),
            "{tag}: area {got} refined, {want} in the input"
        );
    }
}

/// The surface in `fixtures/repro/<name>.txt` (`fixtures/README.md`, `repro/`): `n` lines of three `f64` bit
/// patterns in hex, `t <tag> <a> <b> <c>` triangles, `s <genus> <tag>...` shells.
///
/// oracle: fixture fixtures/repro/cooke4-0.01.txt, cooke4-0.0105.txt, cooke4-0.011.txt (sha1 in `fixtures/README.md`)
pub fn read_dump(name: &str) -> SurfaceMesh {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/repro")
        .join(format!("{name}.txt"));
    read_dump_at(&path)
}

/// The surface in the file at `path`, in [`read_dump`]'s format, which `rumi-mesh-score dump` writes.
pub fn read_dump_at(path: &Path) -> SurfaceMesh {
    let name = path.display();
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut s = SurfaceMesh::default();
    for line in text.lines() {
        let w: Vec<&str> = line.split(' ').collect();
        let bits = |i: usize| {
            Length::new(f64::from_bits(
                u64::from_str_radix(w[i], 16).unwrap_or_else(|e| panic!("{name}: {line}: {e}")),
            ))
        };
        let index = |i: usize| -> usize { w[i].parse().unwrap() };
        match w[0] {
            "n" => s.nodes.push(Point3 {
                x: bits(1),
                y: bits(2),
                z: bits(3),
            }),
            "t" => {
                s.boundary
                    .entry(w[1].to_string())
                    .or_default()
                    .push([index(2), index(3), index(4)])
            }
            "s" => {
                s.genus.push(w[1].parse().unwrap());
                s.shells
                    .push(w[2..].iter().map(|t| t.to_string()).collect());
            }
            other => panic!("{name}: unknown line kind {other:?}"),
        }
    }
    s
}
