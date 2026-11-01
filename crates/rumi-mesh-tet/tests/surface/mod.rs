//! Reads a named STEP fixture and meshes each solid's surface, as `rumi-mesh-surf`'s `tests/fixtures.rs` does.
//! A helper of this crate's own: it names fixtures rather than globbing `fixtures/step/*.step`, which reaches
//! `gap.step`, a file `rumi_step::read` refuses.
//!
//! oracle: fixture fixtures/step/*.step as named by each caller (the bar: `fixtures/step/bar.geo`, a 10 x 10 x 100 mm box)

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use rumi_brep::query::closest_point;
use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_core::units::{Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_surf::{Params, mesh};
use rumi_mesh_tet::{Flip, Steiner};
use rumi_predicates::{Orientation, orient3d};
use rumi_step::StepModel;
use rumi_validate::BrepChecks;

/// The model read from `fixtures/step/<stem>.step` and the `SurfaceMesh` of each of its solids, in order.
/// The Cooke alone reads at `IMPORT_COOKE` (its export lies up to 1.253 um off its faces, #1152).
pub fn read(stem: &str) -> (StepModel, Vec<SurfaceMesh>) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{stem}.step"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let import = if stem.starts_with("Cooke") {
        IMPORT_COOKE
    } else {
        IMPORT_BOOLEAN
    };
    let model =
        rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"));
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

/// The triangles of each tag as sets of sorted node triples.
pub fn tag_sets(
    boundary: &BTreeMap<String, Vec<[usize; 3]>>,
) -> BTreeMap<&str, BTreeSet<[usize; 3]>> {
    boundary
        .iter()
        .map(|(tag, tris)| {
            let set = tris
                .iter()
                .map(|t| {
                    let mut t = *t;
                    t.sort_unstable();
                    t
                })
                .collect();
            (tag.as_str(), set)
        })
        .collect()
}

/// A surface's triangles per tag.
pub type Boundary = BTreeMap<String, Vec<[usize; 3]>>;

/// The input surface after `flips` applied in report order, checking each as it goes: its old edge is an edge
/// of exactly two triangles of the current surface, both of the flip's tag; its new edge is the quad's other
/// diagonal and not yet an edge; the quad's far node is on the outer side of the triangle it leaves
/// (`orient3d` positive, so the new diagonal is the hull's) and both new triangles keep the outward winding.
/// Returns the boundary and the flip count per tag.
///
/// oracle: property, ADR-0034 and spec E4-07 step 1: the flip is checked against the predicates, not read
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

/// `boundary` (the input after the flips) refined by `steiner` replayed in report order, checking each point as it goes: it is
/// the chord midpoint (within `COINCIDENT`) of exactly one edge of the refined surface, the edge's triangles
/// all carry unprotected tags (none starts with `opt:`), and the reported tag is one of them. The edge's two
/// triangles are each replaced under their own tag by the two halves, orientation kept. The Steiner point
/// `i` is node `surface.nodes.len() + i`. Returns the refined boundary.
///
/// oracle: closed-form split of a triangle at its edge midpoint; the policy of plan #1310 (chord midpoint,
/// no point on a protected tag)
pub fn refine(
    surface: &SurfaceMesh,
    boundary: BTreeMap<String, Vec<[usize; 3]>>,
    steiner: &[Steiner],
) -> BTreeMap<String, Vec<[usize; 3]>> {
    let mut nodes = surface.nodes.clone();
    let mut boundary = boundary;
    let dist = |a: Point3, b: Point3| {
        let (dx, dy, dz) = (
            a.x.value() - b.x.value(),
            a.y.value() - b.y.value(),
            a.z.value() - b.z.value(),
        );
        (dx * dx + dy * dy + dz * dz).sqrt()
    };
    for (i, s) in steiner.iter().enumerate() {
        let n = nodes.len();
        let mut edges = BTreeSet::new();
        for t in boundary.values().flatten() {
            for j in 0..3 {
                let (a, b) = (t[j], t[(j + 1) % 3]);
                edges.insert((a.min(b), a.max(b)));
            }
        }
        let hits: Vec<(usize, usize)> = edges
            .into_iter()
            .filter(|&(a, b)| {
                let mid = Point3 {
                    x: Length::new(0.5 * (nodes[a].x.value() + nodes[b].x.value())),
                    y: Length::new(0.5 * (nodes[a].y.value() + nodes[b].y.value())),
                    z: Length::new(0.5 * (nodes[a].z.value() + nodes[b].z.value())),
                };
                dist(mid, s.at) <= COINCIDENT.length().value()
            })
            .collect();
        assert_eq!(
            hits.len(),
            1,
            "Steiner point {i} {:?}: edges at its position {hits:?}",
            s.at
        );
        let (a, b) = hits[0];
        let mut tags_seen = BTreeSet::new();
        for (tag, tris) in &mut boundary {
            let mut next = Vec::with_capacity(tris.len() + 1);
            for &t in tris.iter() {
                let rot = (0..3).find(|&j| {
                    let (p, q) = (t[j], t[(j + 1) % 3]);
                    (p, q) == (a, b) || (p, q) == (b, a)
                });
                if let Some(j) = rot {
                    let (p, q, c) = (t[j], t[(j + 1) % 3], t[(j + 2) % 3]);
                    next.push([p, n, c]);
                    next.push([n, q, c]);
                    tags_seen.insert(tag.clone());
                } else {
                    next.push(t);
                }
            }
            *tris = next;
        }
        assert!(
            !tags_seen.iter().any(|t| t.starts_with("opt:")),
            "Steiner point {i} splits an edge on a protected tag: {tags_seen:?}"
        );
        assert!(
            tags_seen.contains(&s.tag),
            "Steiner point {i} reports tag {} but its edge is on {tags_seen:?}",
            s.tag
        );
        nodes.push(s.at);
    }
    boundary
}
