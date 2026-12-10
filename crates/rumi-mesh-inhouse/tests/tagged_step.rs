//! Roadmap row `step-faces` (spec E3-09 v2): a STEP's faces given by value carry their tags into the in-house mesh,
//! Tet4 and, by `promote_solids`, Tet10.
//!
//! oracle: metamorphic a mesh with faces named is the mesh without them, the matched faces' `brep:<k>:<i>` tags
//! renamed (the names do not move a node); a run with no face named is `mesh_step`'s run
//! oracle: closed-form the triplet's sphere caps `A = 2 pi R h` (`fixtures/step/triplet.py`) and lens 1's volume (two
//! caps and a cylinder)

mod tolerances;

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use rumi_brep::Brep;
use rumi_core::Error;
use rumi_core::tolerance::{IMPORT_BOOLEAN, MESH_CHORD};
use rumi_core::units::{Length, Point3, Vector3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::faces::{FaceQuery, GivenSurface, match_faces};
use rumi_mesh_inhouse::{
    Spec, mesh_solids, mesh_solids_with_faces, mesh_step, mesh_step_with_faces, promote_solids,
};
use rumi_step::StepModel;
use rumi_validate::{BrepChecks, Check, Validate};
use tolerances::AREA_CHORD_FACTOR;

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: mm(x),
        y: mm(y),
        z: mm(z),
    }
}

fn xyz(q: Point3) -> [f64; 3] {
    [q.x.value(), q.y.value(), q.z.value()]
}

fn plane(tag: &str, z: f64) -> FaceQuery {
    FaceQuery {
        tag: tag.into(),
        surface: Some(GivenSurface::Plane {
            point: p(0.0, 0.0, z),
            normal: Vector3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(1.0),
            },
        }),
        at: None,
        solid: None,
    }
}

fn fixture(stem: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{stem}.step"))
}

fn read(path: &Path) -> StepModel {
    let bytes = std::fs::read(path).expect("the fixture");
    rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).expect("the fixture reads")
}

/// A scratch directory holding a copy of the fixture `stem` without its face map, which the in-house mesher refuses.
fn copy_without_sidecar(stem: &str, dir: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(dir);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("scratch");
    let to = root.join(format!("{stem}.step"));
    std::fs::copy(fixture(stem), &to).expect("copy");
    to
}

fn spec(h: f64) -> Spec {
    Spec {
        max_edge: mm(h),
        import_tolerance: IMPORT_BOOLEAN.length(),
    }
}

/// Given `two_slab.step` (metal under glass) at 5 mm; when the glass top (z = 50) and the metal bottom (z = 0) are
/// named by their planes; then the mesh is the unnamed mesh with exactly those two faces' `brep:<k>:<i>` tags
/// renamed (same nodes, tets, regions and triangles); every check passes; a run with no face named has
/// `mesh_step`'s id and is reused, a run with them is another run holding `surfaces.json`, whose id does not depend
/// on the order the faces are given in; and a bad query is refused before the STEP is read.
#[test]
fn named_slab_faces_are_the_unnamed_mesh_renamed() {
    let step = copy_without_sidecar("two_slab", "tagged_step_slab");
    let runs = step.parent().unwrap().join("runs");
    let model = read(&step);
    let queries = [plane("glass:top", 50.0), plane("metal:bottom", 0.0)];
    let solids: Vec<(&Brep, &str)> = model
        .solids
        .iter()
        .map(|s| (&s.brep, s.product.as_str()))
        .collect();
    let matched = match_faces(&solids, &queries).expect("matched");
    let rename: BTreeMap<String, String> = matched
        .iter()
        .map(|m| {
            (
                format!("brep:{}:{}", m.solid, m.face.index()),
                m.tag.clone(),
            )
        })
        .collect();

    let plain = mesh_solids(&model, &spec(5.0)).expect("the unnamed mesh");
    let named = mesh_solids_with_faces(&model, &spec(5.0), &queries).expect("the named mesh");
    let report = named.validate();
    assert!(report.is_pass(), "{report}");
    for c in Check::ALL {
        assert!(report.ran().contains(&c), "{c} did not run");
    }
    assert_eq!(named.nodes, plain.nodes);
    assert_eq!(named.tets, plain.tets);
    assert_eq!(named.regions, plain.regions);
    let renamed: BTreeMap<String, Vec<[usize; 3]>> = plain
        .boundary
        .iter()
        .map(|(t, tris)| (rename.get(t).cloned().unwrap_or(t.clone()), tris.clone()))
        .collect();
    assert_eq!(named.boundary, renamed);
    for tag in ["glass:top", "metal:bottom"] {
        println!("two_slab {tag}: {} triangles", named.boundary[tag].len());
    }

    let (r0, _) = mesh_step(&step, &spec(5.0), &runs).expect("mesh_step");
    let (r1, _) = mesh_step_with_faces(&step, &spec(5.0), &[], &runs).expect("no faces");
    assert_eq!(r1.id, r0.id, "no face named: mesh_step's run");
    assert!(r1.hit);
    let (r2, m2) = mesh_step_with_faces(&step, &spec(5.0), &queries, &runs).expect("faces");
    assert_ne!(r2.id, r0.id);
    assert!(r2.dir.join("surfaces.json").is_file());
    assert!(!r0.dir.join("surfaces.json").exists());
    assert_eq!(m2.boundary, named.boundary);
    let swapped = [queries[1].clone(), queries[0].clone()];
    let (r3, _) = mesh_step_with_faces(&step, &spec(5.0), &swapped, &runs).expect("swapped");
    assert_eq!(
        r3.id, r2.id,
        "the order of the faces is not part of the run"
    );
    assert!(r3.hit);

    let bad = [plane("brep:0", 0.0)];
    let missing = Path::new("/nonexistent/rumi-step-faces/missing.step");
    match mesh_step_with_faces(missing, &spec(5.0), &bad, &runs) {
        Err(Error::Failed { what: "faces", .. }) => {}
        other => panic!("expected the query refused before the file, got {other:?}"),
    }
}

/// `(rim, z_bottom_apex, z_top_apex, R_bottom, a_bottom, R_top)` per lens, mm (`fixtures/step/triplet.py`, `LENSES`).
const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
    (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
    (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
    (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
];

fn sag(r: f64, a: f64) -> f64 {
    r - (r * r - a * a).sqrt()
}

/// The six optical faces of the triplet by their spheres, with each cap's closed-form area, rim length and radius.
fn triplet_queries() -> Vec<(FaceQuery, [f64; 3])> {
    let mut out = Vec::new();
    for (k, &(rim, zb, zt, rb, ab, rt)) in LENSES.iter().enumerate() {
        for (i, (centre, r, a)) in [(zb + rb, rb, ab), (zt - rt, rt, rim)]
            .into_iter()
            .enumerate()
        {
            out.push((
                FaceQuery {
                    tag: format!("opt:{}", 2 * k + i),
                    surface: Some(GivenSurface::Sphere {
                        centre: p(0.0, 0.0, centre),
                        radius: mm(r),
                    }),
                    at: None,
                    solid: None,
                },
                [2.0 * PI * r * sag(r, a), 2.0 * PI * a, r],
            ));
        }
    }
    out
}

fn tri_area(m: &VolumeMesh, tag: &str) -> f64 {
    m.boundary[tag]
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| xyz(m.nodes[i]));
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let x = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            0.5 * (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt()
        })
        .sum()
}

/// Given `triplet.step` (a barrel and three lenses, bonded on the seat annuli) at 1 mm; when its six optical faces
/// are named by their spheres; then the mesh passes every check, its boundary tags are `opt:0` to `opt:5` and the
/// `brep:<k>:<i>` tags of the other exposed faces, and each `opt:` tag's triangle area is its cap's closed form
/// within the chord bound `AREA_CHORD_FACTOR * MESH_CHORD * (P + A / R)`.
#[test]
fn triplet_optical_faces_reach_the_mesh() {
    let model = read(&fixture("triplet"));
    let queries: Vec<FaceQuery> = triplet_queries().into_iter().map(|(q, _)| q).collect();
    let m = mesh_solids_with_faces(&model, &spec(1.0), &queries).expect("the triplet mesh");
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for tag in m.boundary.keys() {
        assert!(
            tag.starts_with("opt:") || tag.starts_with("brep:"),
            "unexpected tag {tag}"
        );
    }
    for (q, [area, rim, radius]) in triplet_queries() {
        let got = tri_area(&m, &q.tag);
        let bound = AREA_CHORD_FACTOR * MESH_CHORD.length().value() * (rim + area / radius);
        println!(
            "triplet in-house 1 mm {}: {} triangles, area {got:.6} mm^2, closed form {area:.6}, diff {:.3e} (bound {bound:.3e})",
            q.tag,
            m.boundary[&q.tag].len(),
            (got - area).abs()
        );
        assert!(
            (got - area).abs() <= bound,
            "{}: {got} against {area}",
            q.tag
        );
    }
}

/// The volume a mesh's boundary encloses, in mm^3: `1 / 3` of the integral of `x . n` over its triangles
/// (divergence theorem), each a 6-node quadratic triangle when `quadratic` (its mid-edge nodes from
/// `boundary_mids`) and flat otherwise. The integrand is a polynomial of degree 4 in the triangle's
/// coordinates, which Dunavant's 6-point rule integrates exactly (Dunavant 1985, degree 4).
fn enclosed_volume(m: &VolumeMesh, quadratic: bool) -> f64 {
    const A1: f64 = 0.445_948_490_915_965;
    const W1: f64 = 0.223_381_589_678_011;
    const A2: f64 = 0.091_576_213_509_771;
    const W2: f64 = 0.109_951_743_655_322;
    let rule = [
        (A1, A1, W1),
        (A1, 1.0 - 2.0 * A1, W1),
        (1.0 - 2.0 * A1, A1, W1),
        (A2, A2, W2),
        (A2, 1.0 - 2.0 * A2, W2),
        (1.0 - 2.0 * A2, A2, W2),
    ];
    let mut volume = 0.0;
    for (tag, tris) in &m.boundary {
        for (k, t) in tris.iter().enumerate() {
            let c = t.map(|i| xyz(m.nodes[i]));
            let mid = |a: usize, b: usize| [0, 1, 2].map(|i| (c[a][i] + c[b][i]) / 2.0);
            let e = if quadratic {
                m.boundary_mids[tag][k].map(|i| xyz(m.nodes[i]))
            } else {
                [mid(0, 1), mid(1, 2), mid(2, 0)]
            };
            let x = [c[0], c[1], c[2], e[0], e[1], e[2]];
            for (u, v, w) in rule {
                let l = [1.0 - u - v, u, v];
                // N and dN/dL of the six nodes: corners L (2 L - 1), mid-edge nodes 4 L_a L_b.
                let n = [
                    l[0] * (2.0 * l[0] - 1.0),
                    l[1] * (2.0 * l[1] - 1.0),
                    l[2] * (2.0 * l[2] - 1.0),
                    4.0 * l[0] * l[1],
                    4.0 * l[1] * l[2],
                    4.0 * l[2] * l[0],
                ];
                let d = [
                    [4.0 * l[0] - 1.0, 0.0, 0.0],
                    [0.0, 4.0 * l[1] - 1.0, 0.0],
                    [0.0, 0.0, 4.0 * l[2] - 1.0],
                    [4.0 * l[1], 4.0 * l[0], 0.0],
                    [0.0, 4.0 * l[2], 4.0 * l[1]],
                    [4.0 * l[2], 0.0, 4.0 * l[0]],
                ];
                let (mut p, mut pu, mut pv) = ([0.0; 3], [0.0; 3], [0.0; 3]);
                for i in 0..6 {
                    for a in 0..3 {
                        p[a] += n[i] * x[i][a];
                        pu[a] += (d[i][1] - d[i][0]) * x[i][a];
                        pv[a] += (d[i][2] - d[i][0]) * x[i][a];
                    }
                }
                let normal = [
                    pu[1] * pv[2] - pu[2] * pv[1],
                    pu[2] * pv[0] - pu[0] * pv[2],
                    pu[0] * pv[1] - pu[1] * pv[0],
                ];
                volume += w / 2.0 * (p[0] * normal[0] + p[1] * normal[1] + p[2] * normal[2]) / 3.0;
            }
        }
    }
    volume
}

/// Given lens 1 of `triplet.step` alone, its two optical faces named by their spheres, meshed at 1 mm; when the Tet4
/// mesh is promoted by `promote_solids`; then the Tet10 mesh passes every check, keeps the Tet4 boundary tags, and
/// encloses a volume nearer the closed form (two sphere caps and a cylinder) than the Tet4 mesh.
#[test]
fn a_tagged_step_lens_promotes_to_tet10() {
    let mut model = read(&fixture("triplet"));
    model.solids.retain(|s| s.product == "lens1");
    assert_eq!(model.solids.len(), 1);
    let queries: Vec<FaceQuery> = triplet_queries()
        .into_iter()
        .take(2)
        .map(|(q, _)| q)
        .collect();
    let tet4 = mesh_solids_with_faces(&model, &spec(1.0), &queries).expect("Tet4");
    let tet10 = promote_solids(&tet4, &model, &queries).unwrap_or_else(|e| panic!("{e}"));
    let report = tet10.validate();
    assert!(report.is_pass(), "{report}");
    assert_eq!(
        tet10.boundary.keys().collect::<Vec<_>>(),
        tet4.boundary.keys().collect::<Vec<_>>()
    );
    let (rim, zb, zt, rb, ab, rt) = LENSES[0];
    let (hb, ht) = (sag(rb, ab), sag(rt, rim));
    let seat = zb + hb;
    let edge = zt - ht;
    let exact = PI * rim * rim * (edge - seat)
        + PI * hb * hb * (3.0 * rb - hb) / 3.0
        + PI * ht * ht * (3.0 * rt - ht) / 3.0;
    let (v4, v10) = (enclosed_volume(&tet4, false), enclosed_volume(&tet10, true));
    println!(
        "triplet lens1 at 1 mm: exact {exact:.6} mm^3, Tet4 {v4:.6} (error {:.3e}), Tet10 {v10:.6} (error {:.3e})",
        (v4 - exact).abs() / exact,
        (v10 - exact).abs() / exact
    );
    assert!((v10 - exact).abs() < (v4 - exact).abs());
}

/// The models and sizes, in mm, the lens-on-barrel test meshes: by default lens 1 on the lower section of its
/// barrel (`fixtures/lens_seat/lens_seat.step`, the same seat, hole and bore) at 1.5 mm; with `RUMI_STEP_SIZES` set
/// (comma-separated, as `rumi-mcp`'s `r17_step.rs`), lens 1 on the whole barrel of `triplet.step` at 1.5 mm and each
/// size it adds. The whole barrel at 1.5 mm was about 9.6 minutes of a debug gate (review of 2026-12-09) and 1 mm
/// about 22 (review round 3 of the Tet10 lift); the user chose, on 2026-12-09, the smaller default with the whole
/// barrel opt-in.
fn lens_on_barrel_runs() -> Vec<(PathBuf, f64)> {
    let seat =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lens_seat/lens_seat.step");
    match std::env::var("RUMI_STEP_SIZES") {
        Err(_) => vec![(seat, 1.5)],
        Ok(more) => std::iter::once(1.5)
            .chain(more.split(',').map(|s| {
                s.trim()
                    .parse::<f64>()
                    .expect("RUMI_STEP_SIZES: mm, comma-separated")
            }))
            .map(|h| (fixture("triplet"), h))
            .collect(),
    }
}

/// Given lens 1 and the barrel (two solids bonded where the lens's seat lies on the barrel's shoulder), lens 1's
/// optical faces named by their spheres, each of `lens_on_barrel_runs` (by default `lens_seat.step`, the lower
/// section of the barrel, at 1.5 mm; with `RUMI_STEP_SIZES`, `triplet.step`'s whole barrel); when `promote_solids`
/// promotes the
/// Tet4 mesh; then the Tet10 mesh passes every check, every mid-edge node of `opt:0` and `opt:1` is on its sphere,
/// every other boundary mid-edge node (tags `brep:<k>:<i>`) on its own face's closed-form surface (the barrel's
/// cylinders and planes, the lens's rim cylinder and seat plane: the one every corner node of the tag's triangles is
/// on), and every edge whose triangles are of both solids
/// has its mid-edge node off the straight midpoint, on one of the two circles where they meet (the barrel's hole
/// and the lens's rim, in the shoulder's plane), all within `ON_SURFACE_MM`: the rule across parts on a STEP's tags
/// (ADR-0064, ADR-0070).
/// oracle: closed forms `|x - c| = R` of a sphere, `x^2 + y^2 = r^2` of a cylinder about `z`, `z = c` of a plane and
/// a circle `(r, z)` about the axis (`fixtures/step/triplet.py`, `fixtures/lens_seat/lens_seat.py`); property
/// `rumi-validate` checkers
#[test]
fn a_tagged_step_lens_on_its_barrel_promotes_with_its_bonded_edges_on_their_circles() {
    for (path, h) in lens_on_barrel_runs() {
        lens_on_barrel_at(&path, h);
    }
}

fn lens_on_barrel_at(path: &Path, h: f64) {
    use std::collections::BTreeSet;
    use tolerances::ON_SURFACE_MM;
    let mut model = read(path);
    model
        .solids
        .retain(|s| s.product == "lens1" || s.product == "barrel");
    assert_eq!(model.solids.len(), 2);
    let lens = model
        .solids
        .iter()
        .position(|s| s.product == "lens1")
        .expect("lens 1");
    let queries: Vec<FaceQuery> = triplet_queries()
        .into_iter()
        .take(2)
        .map(|(q, _)| q)
        .collect();
    let tet4 = mesh_solids_with_faces(&model, &spec(h), &queries).expect("Tet4");
    let m = promote_solids(&tet4, &model, &queries).unwrap_or_else(|e| panic!("{h} mm: {e}"));
    let report = m.validate();
    assert!(
        report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c)),
        "{report}"
    );

    // `triplet.py`'s barrel (`OUTER` 14.5, `BARREL_Z`, `CEIL1`, `CEIL2`, `CLEARANCE`) and lens 1; `lens_seat.py`'s
    // section of it ends at `CEIL1`.
    let (outer, z0, z1, ceil1, ceil2, clearance) = (14.5, -1.914, 19.5, 6.0, 12.5, 0.5);
    let (rim, zb, zt, rb, ab, rt) = LENSES[0];
    let seat0 = zb + sag(rb, ab);
    let hole0 = (ab + rim) / 2.0;
    let mut radii = vec![outer, rim];
    let mut heights = vec![z0, z1, ceil1, ceil2];
    for &(r, b, _, cb, a, _) in &LENSES {
        radii.extend([(a + r) / 2.0, r + clearance]);
        heights.push(b + sag(cb, a));
    }
    let sphere = |x: [f64; 3], cz: f64, r: f64| {
        ((x[0] * x[0] + x[1] * x[1] + (x[2] - cz).powi(2)).sqrt() - r).abs()
    };
    // Each `brep:` tag's own closed-form surface: the one cylinder or plane every corner node of its triangles is on
    // (exactly one is), so a mid-edge node is held to its own face's surface, not to whichever is nearest.
    let off: Vec<Box<dyn Fn([f64; 3]) -> f64>> = radii
        .iter()
        .map(|&r| {
            Box::new(move |x: [f64; 3]| (x[0].hypot(x[1]) - r).abs())
                as Box<dyn Fn([f64; 3]) -> f64>
        })
        .chain(heights.iter().map(|&z| {
            Box::new(move |x: [f64; 3]| (x[2] - z).abs()) as Box<dyn Fn([f64; 3]) -> f64>
        }))
        .collect();
    let own: BTreeMap<&str, usize> = m
        .boundary
        .iter()
        .filter(|(tag, _)| !tag.starts_with("opt:"))
        .map(|(tag, tris)| {
            let fits: Vec<usize> = (0..off.len())
                .filter(|&s| {
                    tris.iter()
                        .flatten()
                        .all(|&n| off[s](xyz(m.nodes[n])) <= ON_SURFACE_MM)
                })
                .collect();
            assert_eq!(
                fits.len(),
                1,
                "{h} mm: {tag}'s corner nodes fit surfaces {fits:?}"
            );
            (tag.as_str(), fits[0])
        })
        .collect();
    let mut worst = 0.0_f64;
    for (tag, mids) in &m.boundary_mids {
        for &id in mids.iter().flatten() {
            let x = xyz(m.nodes[id]);
            let d = match tag.as_str() {
                "opt:0" => sphere(x, zb + rb, rb),
                "opt:1" => sphere(x, zt - rt, rt),
                t => off[own[t]](x),
            };
            worst = worst.max(d);
            assert!(
                d <= ON_SURFACE_MM,
                "{tag}: mid-edge node {id} is {d} mm off"
            );
        }
    }

    // The solid a tag is of: `opt:` names lens 1's faces, `brep:<k>:<i>` solid `k`'s.
    let owner = |tag: &str| {
        if tag.starts_with("opt:") {
            lens
        } else {
            tag.split(':')
                .nth(1)
                .and_then(|k| k.parse().ok())
                .expect("a brep:<k>:<i> tag")
        }
    };
    let mut edges: BTreeMap<(usize, usize), (BTreeSet<usize>, usize)> = BTreeMap::new();
    for (tag, tris) in &m.boundary {
        for (t, mids) in tris.iter().zip(&m.boundary_mids[tag]) {
            for (k, [a, b]) in [[0, 1], [1, 2], [2, 0]].into_iter().enumerate() {
                let e = edges.entry((t[a].min(t[b]), t[a].max(t[b]))).or_default();
                e.0.insert(owner(tag));
                e.1 = mids[k];
            }
        }
    }
    let circles = [(hole0, seat0), (rim, seat0)];
    let (mut across, mut worst_circle) = (0, 0.0_f64);
    for (&(a, b), (owners, mid)) in &edges {
        if owners.len() < 2 {
            continue;
        }
        across += 1;
        let (pa, pb, x) = (xyz(m.nodes[a]), xyz(m.nodes[b]), xyz(m.nodes[*mid]));
        assert_ne!(
            x,
            [0, 1, 2].map(|i| (pa[i] + pb[i]) / 2.0),
            "edge {a}-{b} kept its midpoint"
        );
        let d = circles
            .iter()
            .map(|&(r, z)| (x[0].hypot(x[1]) - r).hypot(x[2] - z))
            .fold(f64::INFINITY, f64::min);
        worst_circle = worst_circle.max(d);
        assert!(
            d <= ON_SURFACE_MM,
            "edge {a}-{b}: mid-edge node {mid} is {d} mm off both circles"
        );
    }
    println!(
        "{} lens1 on the barrel Tet10 {h} mm: {} nodes, {} tets, worst boundary mid-edge node {worst:e} mm off \
         its face, {across} edges across the solids, worst {worst_circle:e} mm off its circle",
        path.file_name()
            .map_or_else(Default::default, |n| n.to_string_lossy()),
        m.nodes.len(),
        m.tets.len()
    );
    assert!(across > 0, "no edge is of both solids");
}

/// Given `two_slab.step` (two solids) meshed at 5 mm with the glass top named; when `promote_solids` promotes it;
/// then a Tet10 mesh that passes every mesh check, its corner nodes and tets the Tet4 mesh's, each mid-edge node at
/// its edge's midpoint within `COINCIDENT` (every face of the two slabs is planar): a Tet10 of more than one solid is
/// made, as of more than one part (ADR-0070).
/// oracle: closed-form the midpoint of a straight edge; property `rumi-validate` checkers
#[test]
fn a_tet10_of_two_solids_is_tet10() {
    let model = read(&fixture("two_slab"));
    let queries = [plane("glass:top", 50.0)];
    let tet4 = mesh_solids_with_faces(&model, &spec(5.0), &queries).expect("Tet4");
    let m = promote_solids(&tet4, &model, &queries).expect("Tet10 of two solids");
    let report = m.validate();
    assert!(
        report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c)),
        "{report}"
    );
    assert_eq!(m.tets, tet4.tets);
    assert!(m.nodes[..tet4.nodes.len()] == tet4.nodes[..]);
    assert_eq!(m.tet_mids.len(), m.tets.len());
    let mut worst = 0.0_f64;
    for (t, mids) in m.tets.iter().zip(&m.tet_mids) {
        for ((i, j), id) in [(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)]
            .iter()
            .zip(mids)
        {
            let (a, b, q) = (xyz(m.nodes[t[*i]]), xyz(m.nodes[t[*j]]), xyz(m.nodes[*id]));
            let d = (0..3)
                .map(|k| ((a[k] + b[k]) / 2.0 - q[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            worst = worst.max(d);
        }
    }
    assert!(
        worst <= rumi_core::tolerance::COINCIDENT.length().value(),
        "{worst} mm"
    );
}

/// Given `two_slab.step`, whose slabs touch over the whole of the metal's top and the glass's bottom (z = 30 mm);
/// when the metal's top is named by its plane and `solid`; then it matches one face, but meshing refuses it as
/// `face match`: the face is bonded over its whole area, so no boundary triangle would carry its tag.
#[test]
fn a_wholly_bonded_face_cannot_carry_a_tag() {
    let model = read(&fixture("two_slab"));
    let mut top = plane("metal:top", 30.0);
    top.solid = Some("metal".into());
    match mesh_solids_with_faces(&model, &spec(5.0), &[top]) {
        Err(Error::Failed {
            what: "face match",
            detail,
        }) => assert!(detail.contains("bonded"), "{detail}"),
        other => panic!("expected face match, got {other:?}"),
    }
}

/// `triplet.step`'s text with every millimetre length unit declared as the inch instead (25.4 mm, as
/// `rumi-step`'s own inch fixtures declare it), so every length in the file is read as inches.
fn triplet_in_inches() -> String {
    let text = std::fs::read_to_string(fixture("triplet")).expect("the fixture");
    let mut n = 0;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let Some(id) =
                line.strip_suffix(" = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );")
            else {
                return line.to_string();
            };
            n += 1;
            let b = 90_000 + 10 * n;
            format!(
                "{id} = ( CONVERSION_BASED_UNIT('INCH',#{m}) LENGTH_UNIT() NAMED_UNIT(#{e}) );\n\
                 #{m} = LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#{u});\n\
                 #{e} = DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);\n\
                 #{u} = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );",
                m = b + 1,
                e = b + 2,
                u = b + 3
            )
        })
        .collect();
    assert!(n > 0, "no millimetre length unit in the fixture");
    lines.join("\n") + "\n"
}

/// Given `triplet.step` declared in inches (every length read as inches, so 25.4 times larger in mm); when the
/// barrel's outer cylinder is given in mm at 14.5 x 25.4 mm and its end plane at z = -1.914 x 25.4 mm; then they
/// name the faces the millimetre file names at 14.5 mm and -1.914 mm (`rumi-step` converts to mm before matching),
/// and the millimetre values name nothing in the inch file.
#[test]
fn a_step_in_inches_matches_in_mm() {
    let inch = rumi_step::read(triplet_in_inches().as_bytes(), IMPORT_BOOLEAN, BrepChecks)
        .unwrap_or_else(|e| panic!("the inch triplet: {e}"));
    let mm_model = read(&fixture("triplet"));
    let queries = |scale: f64| {
        [
            FaceQuery {
                tag: "barrel:outer".into(),
                surface: Some(GivenSurface::Cylinder {
                    axis_point: p(0.0, 0.0, 0.0),
                    axis: Vector3 {
                        x: mm(0.0),
                        y: mm(0.0),
                        z: mm(1.0),
                    },
                    radius: mm(14.5 * scale),
                }),
                at: None,
                solid: None,
            },
            plane("barrel:end0", -1.914 * scale),
        ]
    };
    fn by_name(model: &StepModel) -> Vec<(&Brep, &str)> {
        model
            .solids
            .iter()
            .map(|s| (&s.brep, s.product.as_str()))
            .collect()
    }
    let (a, b) = (by_name(&mm_model), by_name(&inch));
    let in_mm = match_faces(&a, &queries(1.0)).unwrap_or_else(|e| panic!("mm: {e}"));
    let in_inch = match_faces(&b, &queries(25.4)).unwrap_or_else(|e| panic!("inch: {e}"));
    assert_eq!(in_mm, in_inch);
    match match_faces(&b, &queries(1.0)) {
        Err(Error::Failed {
            what: "face match", ..
        }) => {}
        other => panic!("expected no match for the mm values in the inch file, got {other:?}"),
    }
}
