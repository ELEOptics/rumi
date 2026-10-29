//! Plan #1077 O4: each part's rumi mesh matches Onshape's tessellation of the same part.
//!
//! oracle: fixture `fixtures/step/<stem>.tess.json`, Onshape `tessellatedfaces` at the golden chord and angle,
//! recorded by `tools/oracle-onshape/tess.py` (E3-11). Per part, by STEP product name, because Onshape's face
//! ids do not map to `rumi-brep` faces. File shape: `{"parts": [{"name": str, "vertices": [[x, y, z]; mm],
//! "triangles": [[i, j, k]]}]}`, plus the document and microversion ids for provenance.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE, MASS_OCCT_BSPLINE_REL, MESH_OCCT_REL};
use rumi_core::units::Point3;
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::BrepChecks;
use serde::Deserialize;

type V = [f64; 3];

#[derive(Debug, Deserialize)]
struct Golden {
    parts: Vec<Part>,
}

#[derive(Debug, Deserialize)]
struct Part {
    name: String,
    vertices: Vec<V>,
    triangles: Vec<[usize; 3]>,
}

/// One triangle soup: positions and index triples.
struct Soup {
    vertices: Vec<V>,
    triangles: Vec<[usize; 3]>,
}

impl Soup {
    fn corners(&self, t: [usize; 3]) -> [V; 3] {
        t.map(|i| self.vertices[i])
    }

    fn area(&self) -> f64 {
        self.triangles
            .iter()
            .map(|&t| {
                let [a, b, c] = self.corners(t);
                let n = cross(sub(b, a), sub(c, a));
                0.5 * dot(n, n).sqrt()
            })
            .sum()
    }

    /// Largest distance from a vertex of `self` to the triangles of `other`.
    fn max_distance_to(&self, other: &Soup) -> f64 {
        let tris: Vec<[V; 3]> = other.triangles.iter().map(|&t| other.corners(t)).collect();
        self.vertices
            .iter()
            .map(|&p| {
                let mut best = f64::INFINITY;
                for tri in &tris {
                    // A triangle whose bounding box is farther than the best so far cannot improve it.
                    if (0..3).any(|k| {
                        let lo = tri.iter().map(|v| v[k]).fold(f64::INFINITY, f64::min);
                        let hi = tri.iter().map(|v| v[k]).fold(f64::NEG_INFINITY, f64::max);
                        p[k] < lo - best || p[k] > hi + best
                    }) {
                        continue;
                    }
                    best = best.min(point_triangle(p, *tri));
                }
                best
            })
            .fold(0.0, f64::max)
    }
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Distance from `p` to triangle `[a, b, c]` by the Voronoi-region walk (Ericson, Real-Time Collision
/// Detection 5.1.5, a textbook algorithm).
fn point_triangle(p: V, [a, b, c]: [V; 3]) -> f64 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let at = |q: V| dot(sub(p, q), sub(p, q)).sqrt();
    if d1 <= 0.0 && d2 <= 0.0 {
        return at(a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return at(b);
    }
    let vc = d1 * d4 - d3 * d2;
    let on = |q: V, t: V| at([q[0] + t[0], q[1] + t[1], q[2] + t[2]]);
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return on(a, ab.map(|x| x * v));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return at(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return on(a, ac.map(|x| x * w));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return on(b, sub(c, b).map(|x| x * w));
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    on(
        a,
        [
            ab[0] * v + ac[0] * w,
            ab[1] * v + ac[1] * w,
            ab[2] * v + ac[2] * w,
        ],
    )
}

const STEMS: [&str; 7] = [
    "bar",
    "two_slab",
    "cutters",
    "overlap3",
    "sphere",
    "triplet",
    "Cooke Triplet Barrel Demo",
];

/// A fixture with a B-spline face or a fitted pcurve (ADR-0029, ADR-0030).
fn has_bspline(stem: &str) -> bool {
    stem == "triplet" || stem.starts_with("Cooke")
}

fn xyz(p: Point3) -> V {
    [p.x.value(), p.y.value(), p.z.value()]
}

/// Plan #1077 O4: per part, the symmetric vertex-to-triangle distance between rumi's mesh and Onshape's facets is
/// within twice the chord, and the areas agree within O3's bound (B-spline solids at `MASS_OCCT_BSPLINE_REL`).
///
/// oracle: fixture Onshape `tessellatedfaces`, `fixtures/step/<stem>.tess.json`
#[test]
fn meshes_match_onshape_tessellation() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let params = Params::default();
    let bound = 2.0 * params.chord.length().value();
    for stem in STEMS {
        let path = dir.join(format!("{stem}.tess.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let golden: Golden = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let import = if stem.starts_with("Cooke") {
            IMPORT_COOKE
        } else {
            IMPORT_BOOLEAN
        };
        let bytes = std::fs::read(dir.join(format!("{stem}.step"))).unwrap();
        let model =
            rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let rel = if has_bspline(stem) {
            MESH_OCCT_REL
                .ratio()
                .value()
                .max(MASS_OCCT_BSPLINE_REL.ratio().value())
        } else {
            MESH_OCCT_REL.ratio().value()
        };

        // The rumi mesh of each product: its solids' triangles in one soup.
        let mut ours: BTreeMap<&str, Soup> = BTreeMap::new();
        for (k, s) in model.solids.iter().enumerate() {
            let solid = s.brep.solid_ids().next().unwrap();
            let m = mesh(&s.brep, solid, &params).unwrap_or_else(|e| panic!("{stem} {k}: {e}"));
            let soup = ours.entry(s.product.as_str()).or_insert(Soup {
                vertices: Vec::new(),
                triangles: Vec::new(),
            });
            let base = soup.vertices.len();
            soup.vertices.extend(m.nodes.iter().map(|&p| xyz(p)));
            for t in m.boundary.values().flatten() {
                soup.triangles.push(t.map(|i| i + base));
            }
        }
        assert_eq!(ours.len(), golden.parts.len(), "{stem}: part count");
        for part in golden.parts {
            let name = part.name.clone();
            let theirs = Soup {
                vertices: part.vertices,
                triangles: part.triangles,
            };
            let mine = ours
                .get(name.as_str())
                .unwrap_or_else(|| panic!("{stem}: Onshape part {name:?} is no STEP product"));
            let to_theirs = mine.max_distance_to(&theirs);
            let to_mine = theirs.max_distance_to(mine);
            let (a_mine, a_theirs) = (mine.area(), theirs.area());
            // The table of the demo, one row per part (printed under `--nocapture`); output only.
            println!(
                "{stem} / {name}: distance rumi->Onshape {to_theirs:.3e} Onshape->rumi {to_mine:.3e} mm (bound {bound}); area rumi {a_mine:.6} Onshape {a_theirs:.6}"
            );
            assert!(
                to_theirs <= bound,
                "{stem} {name}: rumi->Onshape {to_theirs} mm"
            );
            assert!(
                to_mine <= bound,
                "{stem} {name}: Onshape->rumi {to_mine} mm"
            );
            assert!(
                (a_mine - a_theirs).abs() <= rel * a_theirs,
                "{stem} {name}: area {a_mine} vs Onshape {a_theirs}"
            );
        }
    }
}

/// Plan #1208 O6: the Cooke read healed matches Onshape's tessellation as O4 requires, unchanged.
///
/// oracle: fixture Onshape `tessellatedfaces`, `fixtures/step/Cooke Triplet Barrel Demo.tess.json`
#[test]
#[ignore = "#1216: unskipped there; read_healed refuses the Cooke at IMPORT_BOOLEAN (an edge needs 1.247e-3 mm, ceiling 1e-3 mm), see #1215"]
fn healed_cooke_matches_onshape_tessellation() {
    let stem = "Cooke Triplet Barrel Demo";
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let params = Params::default();
    let bound = 2.0 * params.chord.length().value();
    let path = dir.join(format!("{stem}.tess.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let golden: Golden = serde_json::from_str(&text).unwrap();
    let bytes = std::fs::read(dir.join(format!("{stem}.step"))).unwrap();
    let healed = rumi_step::read_healed(
        &bytes,
        IMPORT_BOOLEAN,
        rumi_core::tolerance::IMPORT_HEAL,
        BrepChecks,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let rel = MESH_OCCT_REL
        .ratio()
        .value()
        .max(MASS_OCCT_BSPLINE_REL.ratio().value());
    let mut ours: BTreeMap<&str, Soup> = BTreeMap::new();
    for (k, s) in healed.model.solids.iter().enumerate() {
        let solid = s.brep.solid_ids().next().unwrap();
        let m = mesh(&s.brep, solid, &params).unwrap_or_else(|e| panic!("{k}: {e}"));
        let soup = ours.entry(s.product.as_str()).or_insert(Soup {
            vertices: Vec::new(),
            triangles: Vec::new(),
        });
        let base = soup.vertices.len();
        soup.vertices.extend(m.nodes.iter().map(|&p| xyz(p)));
        for t in m.boundary.values().flatten() {
            soup.triangles.push(t.map(|i| i + base));
        }
    }
    assert_eq!(ours.len(), golden.parts.len(), "part count");
    for part in golden.parts {
        let name = part.name.clone();
        let theirs = Soup {
            vertices: part.vertices,
            triangles: part.triangles,
        };
        let mine = ours
            .get(name.as_str())
            .unwrap_or_else(|| panic!("Onshape part {name:?} is no STEP product"));
        let (to_theirs, to_mine) = (mine.max_distance_to(&theirs), theirs.max_distance_to(mine));
        let (a_mine, a_theirs) = (mine.area(), theirs.area());
        assert!(to_theirs <= bound, "{name}: rumi->Onshape {to_theirs} mm");
        assert!(to_mine <= bound, "{name}: Onshape->rumi {to_mine} mm");
        assert!(
            (a_mine - a_theirs).abs() <= rel * a_theirs,
            "{name}: area {a_mine} vs Onshape {a_theirs}"
        );
    }
}
