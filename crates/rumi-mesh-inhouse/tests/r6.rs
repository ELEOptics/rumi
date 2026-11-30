//! Plan #2470 acceptance tests of the in-house volume mesher, run in the gate.
//!
//! oracle: user R6 as written, kept on #2471 (2026-11-26); property `rumi-validate` checkers

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::OnceLock;

use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_core::units::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{Spec, mesh_solids};
use rumi_mesh_surf::{Params, Sizing, mesh};
use rumi_step::StepModel;
use rumi_validate::{BrepChecks, Check, Validate};

/// R6's bar: the smallest dihedral of every tet, in degrees, must be above this.
const R6_MIN_DIHEDRAL_DEG: f64 = 15.0;
/// The smallest triangle angle the surface mesh aims for, in degrees (spec E4-09).
const SURFACE_MIN_ANGLE_DEG: f64 = 20.0;

fn read(stem: &str, import: rumi_core::tolerance::DistTol) -> StepModel {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(format!("{stem}.step"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    rumi_step::read(&bytes, import, BrepChecks).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

/// A triangle as its corners' coordinate bits, rotated to start at the smallest corner.
fn key(m_nodes: &[rumi_core::units::Point3], t: &[usize; 3]) -> [[u64; 3]; 3] {
    let c = t.map(|i| {
        let p = m_nodes[i];
        [
            p.x.value().to_bits(),
            p.y.value().to_bits(),
            p.z.value().to_bits(),
        ]
    });
    let k = (0..3).min_by_key(|&k| c[k]).unwrap();
    [c[k], c[(k + 1) % 3], c[(k + 2) % 3]]
}

/// Checks `m` against R6 and against the surface mesh of solid 0 of `model` at the same size.
fn meets_r6(model: &StepModel, m: &VolumeMesh, max_edge: Length) {
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }
    let min = report
        .min_dihedral()
        .expect("a dihedral range")
        .radians()
        .to_degrees();
    assert!(min > R6_MIN_DIHEDRAL_DEG, "minimum dihedral {min} degrees");

    let brep = &model.solids[0].brep;
    let solid = brep.solid_ids().next().unwrap();
    let params = Params {
        sizing: Some(Sizing {
            max_edge,
            min_angle: rumi_core::units::Angle::new(SURFACE_MIN_ANGLE_DEG.to_radians()),
        }),
        ..Params::default()
    };
    let surface = mesh(brep, solid, &params).expect("the surface mesh");
    let keys = |nodes: &[rumi_core::units::Point3],
                b: &std::collections::BTreeMap<String, Vec<[usize; 3]>>| {
        let mut v: Vec<_> = b.values().flatten().map(|t| key(nodes, t)).collect();
        v.sort();
        v
    };
    assert_eq!(
        keys(&m.nodes, &m.boundary),
        keys(&surface.nodes, &surface.boundary),
        "the volume mesh's boundary is the surface mesh's triangles"
    );
}

/// Given the hex prism (5 mm) and Cooke Lens 1 (1 mm, `IMPORT_COOKE`); when each is meshed in-house alone;
/// then every tet's minimum dihedral is above 15 degrees, every `Check::ALL` passes, and the volume mesh's
/// boundary is the surface mesh's triangles unchanged.
/// oracle: user R6 as written, kept on #2471 (2026-11-26); property `rumi-validate`
#[test]
fn single_solids_meet_r6() {
    let cases = [
        ("hex_prism", IMPORT_BOOLEAN, 5.0),
        ("Cooke Triplet Barrel Demo", IMPORT_COOKE, 1.0),
    ];
    for (stem, import, h) in cases {
        let mut model = read(stem, import);
        // Each solid alone: keep the one named product (the hex prism's only solid, the Cooke's Lens 1).
        let want = if stem.starts_with("Cooke") {
            "Lens 1"
        } else {
            stem
        };
        model.solids.retain(|s| s.product == want);
        assert_eq!(model.solids.len(), 1, "{stem}: product {want}");
        let max_edge = Length::new(h);
        let spec = Spec {
            max_edge,
            import_tolerance: import.length(),
        };
        let t0 = std::time::Instant::now();
        let m = mesh_solids(&model, &spec).unwrap_or_else(|e| panic!("{stem}: {e}"));
        println!("{stem}: mesh_solids wall time {:?}", t0.elapsed());
        meets_r6(&model, &m, max_edge);
    }
}

/// The sorted corner nodes of a tet's four faces.
fn tet_faces(t: &[usize; 4]) -> [[usize; 3]; 4] {
    [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]].map(|f| {
        let mut n = f.map(|k| t[k]);
        n.sort_unstable();
        n
    })
}

/// Each tet face (sorted node ids) with the region of every tet that has it, one entry per tet, sorted.
fn face_regions(m: &VolumeMesh) -> BTreeMap<[usize; 3], Vec<&str>> {
    let mut out: BTreeMap<[usize; 3], Vec<&str>> = BTreeMap::new();
    for (t, r) in m.tets.iter().zip(&m.regions) {
        for f in tet_faces(t) {
            out.entry(f).or_default().push(r.as_str());
        }
    }
    out.values_mut().for_each(|v| v.sort_unstable());
    out
}

/// The sorted node ids of every tagged boundary triangle.
fn boundary_faces(m: &VolumeMesh) -> BTreeSet<[usize; 3]> {
    m.boundary
        .values()
        .flatten()
        .map(|t| {
            let mut n = *t;
            n.sort_unstable();
            n
        })
        .collect()
}

/// Every `Check::ALL` ran and passed, and the smallest dihedral of the whole mesh is above R6's bar.
fn passes_every_check(m: &VolumeMesh) {
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }
    let min = report
        .min_dihedral()
        .expect("a dihedral range")
        .radians()
        .to_degrees();
    assert!(min > R6_MIN_DIHEDRAL_DEG, "minimum dihedral {min} degrees");
}

/// Given `two_slab.step` (metal under glass, touching on z = 30 mm) at 5 mm; when meshed in-house; then one mesh
/// with regions `metal` and `glass`, the z = 30 face is interior (no boundary triangle on it), its triangles
/// are faces of one tet of each region over the same node ids, and every `Check::ALL` passes.
/// oracle: property shared triangle sets equal; `rumi-validate` `Conformity`
#[test]
#[ignore = "#2483: unskipped by #2486 once mesh_solids meshes more than one solid"]
fn two_slabs_share_their_face() {
    let model = read("two_slab", IMPORT_BOOLEAN);
    let spec = Spec {
        max_edge: Length::new(5.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let m = mesh_solids(&model, &spec).expect("the two-slab mesh");
    let regions: BTreeSet<&str> = m.regions.iter().map(String::as_str).collect();
    assert_eq!(regions, BTreeSet::from(["metal", "glass"]));

    // The interface plane as read (metal's top, 30 mm per `two_slab.py`; the read value is a few ulps off, CR
    // #2529); the nodes the mesh holds on it are those within `COINCIDENT`, and the overlay put them on one
    // exact value.
    let plane = model
        .solids
        .iter()
        .find(|s| s.product == "metal")
        .map(|s| {
            let id = s.brep.solid_ids().next().unwrap();
            let surf = mesh(&s.brep, id, &Params::default()).expect("metal's surface");
            surf.nodes
                .iter()
                .map(|p| p.z.value())
                .fold(f64::MIN, f64::max)
        })
        .expect("a metal solid");
    let near = |z: f64| (z - plane).abs() <= COINCIDENT.length().value();
    let on_plane: BTreeSet<usize> = (0..m.nodes.len())
        .filter(|&i| near(m.nodes[i].z.value()))
        .collect();
    assert!(!on_plane.is_empty(), "no node on the interface plane");
    let bits: BTreeSet<u64> = on_plane
        .iter()
        .map(|&i| m.nodes[i].z.value().to_bits())
        .collect();
    assert_eq!(bits.len(), 1, "the interface nodes do not share one z");
    let on_interface = |f: &[usize; 3]| f.iter().all(|i| on_plane.contains(i));

    let boundary = boundary_faces(&m);
    assert!(
        !boundary.iter().any(on_interface),
        "a boundary triangle lies on the interface"
    );
    let shared: Vec<_> = face_regions(&m)
        .into_iter()
        .filter(|(f, _)| on_interface(f))
        .collect();
    assert!(!shared.is_empty(), "no triangle on the interface");
    for (f, r) in &shared {
        assert_eq!(
            r,
            &["glass", "metal"],
            "face {f:?} is not in exactly one tet of each region"
        );
    }
    // Each region's interface triangle set is the same set.
    let of = |region: &str| -> BTreeSet<[usize; 3]> {
        m.tets
            .iter()
            .zip(&m.regions)
            .filter(|(_, r)| *r == region)
            .flat_map(|(t, _)| tet_faces(t))
            .filter(|f| on_interface(f))
            .collect()
    };
    assert_eq!(of("metal"), of("glass"));
    passes_every_check(&m);
}

/// The in-house mesh of the triplet (1 mm), built once and shared by O4 and O5.
fn triplet_mesh() -> &'static VolumeMesh {
    static MESH: OnceLock<VolumeMesh> = OnceLock::new();
    MESH.get_or_init(|| {
        let model = read("triplet", IMPORT_BOOLEAN);
        let spec = Spec {
            max_edge: Length::new(1.0),
            import_tolerance: IMPORT_BOOLEAN.length(),
        };
        mesh_solids(&model, &spec).expect("the triplet mesh")
    })
}

/// Given `triplet.step` (1 mm); when meshed in-house; then one mesh with regions `barrel`, `lens1`, `lens2`,
/// `lens3`, each lens bonded to the barrel on its annulus (shared triangles, none on the boundary), every tet
/// above 15 degrees over the whole mesh, every `Check::ALL` passes, and every exposed triangle carries a
/// `brep:<k>:<i>` tag whose solid `k` is the region of the tet behind it.
/// oracle: user R6 as written, kept on #2471 (2026-11-26); property `rumi-validate`; fixture ADR-0022 (bonded on the annuli)
#[test]
#[ignore = "#2483: unskipped by #2486 once mesh_solids meshes more than one solid"]
fn triplet_assembly_meets_r6() {
    let model = read("triplet", IMPORT_BOOLEAN);
    let m = triplet_mesh();
    let regions: BTreeSet<&str> = m.regions.iter().map(String::as_str).collect();
    assert_eq!(
        regions,
        BTreeSet::from(["barrel", "lens1", "lens2", "lens3"])
    );
    passes_every_check(m);

    let boundary = boundary_faces(m);
    let by_face = face_regions(m);
    for lens in ["lens1", "lens2", "lens3"] {
        let bonded: Vec<_> = by_face
            .iter()
            .filter(|(_, r)| r.contains(&lens) && r.contains(&"barrel"))
            .map(|(f, _)| f)
            .collect();
        assert!(!bonded.is_empty(), "{lens} shares no triangle with barrel");
        for f in bonded {
            assert!(
                !boundary.contains(f),
                "{lens}: bonded triangle {f:?} is on the boundary"
            );
        }
    }

    // (a) The exposed triangles (faces of exactly one tet) are exactly the tagged boundary triangles, each once.
    let exposed: BTreeSet<[usize; 3]> = by_face
        .iter()
        .filter(|(_, r)| r.len() == 1)
        .map(|(f, _)| *f)
        .collect();
    assert_eq!(
        exposed, boundary,
        "exposed triangles are not the tagged ones"
    );
    assert_eq!(
        m.boundary.values().map(Vec::len).sum::<usize>(),
        boundary.len(),
        "a triangle is tagged twice"
    );

    // (b) The tags are the right faces, against each solid meshed alone (as `mesh_solids` meshes it).
    // The bonded triangles of a solid: the interior faces its tets share with another region.
    let tol = 2.0 * COINCIDENT.length().value(); // both partners move by up to COINCIDENT
    let corners = |t: &[usize; 3]| t.map(|i| m.nodes[i]);
    for (k, solid) in model.solids.iter().enumerate() {
        let solo = solo_surface(solid);
        let bonded: Vec<[Point3; 3]> = by_face
            .iter()
            .filter(|(_, r)| r.len() == 2 && r[0] != r[1] && r.contains(&solid.product.as_str()))
            .map(|(f, _)| corners(f))
            .collect();
        let lies_on = |p: Point3, tris: &[[Point3; 3]]| {
            tris.iter().any(|t| distance_to_triangle(p, t) <= tol)
        };
        let mut solo_faces = 0;
        for (solo_tag, tris) in &solo.boundary {
            solo_faces += 1;
            let tag = format!("brep:{k}:{}", solo_tag.strip_prefix("brep:").unwrap());
            let own: Vec<[Point3; 3]> = tris.iter().map(|t| t.map(|i| solo.nodes[i])).collect();
            // A solo triangle whose centre is on no bonded triangle is exposed, so its face is tagged.
            let exposed_solo = own
                .iter()
                .filter(|t| !lies_on(centroid(t), &bonded))
                .count();
            match m.boundary.get(&tag) {
                None => assert_eq!(exposed_solo, 0, "{tag}: exposed but untagged"),
                Some(got) => {
                    // Every exposed triangle of the tag lies on this solo face.
                    for t in got {
                        let c = centroid(&corners(t));
                        assert!(lies_on(c, &own), "{tag}: triangle {t:?} is not on the face");
                    }
                    // An untouched face keeps its triangles: same count.
                    if bonded.iter().all(|b| {
                        !own.iter()
                            .any(|o| distance_to_triangle(centroid(b), o) <= tol)
                    }) {
                        assert_eq!(got.len(), tris.len(), "{tag}: triangle count changed");
                    }
                }
            }
        }
        // No tag names a face the solid does not have.
        let prefix = format!("brep:{k}:");
        let tags = m.boundary.keys().filter(|t| t.starts_with(&prefix)).count();
        assert!(
            tags <= solo_faces,
            "solid {k}: {tags} tags for {solo_faces} faces"
        );
        assert!(tags > 0, "solid {k} has no exposed face");
    }
    let all_tags: BTreeSet<usize> = m
        .boundary
        .keys()
        .map(|t| {
            t.strip_prefix("brep:")
                .and_then(|r| r.split_once(':'))
                .unwrap_or_else(|| panic!("tag {t}"))
                .0
                .parse()
                .unwrap()
        })
        .collect();
    assert!(all_tags.iter().all(|&k| k < model.solids.len()));
}

/// Solid `solid` meshed alone, the way `mesh_solids` meshes each solid (h = 1 mm, 20 degrees).
fn solo_surface(solid: &rumi_step::StepSolid) -> rumi_mesh::SurfaceMesh {
    let id = solid.brep.solid_ids().next().unwrap();
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(1.0),
            min_angle: rumi_core::units::Angle::new(SURFACE_MIN_ANGLE_DEG.to_radians()),
        }),
        ..Params::default()
    };
    mesh(&solid.brep, id, &params).expect("the solo surface mesh")
}

fn centroid(t: &[Point3; 3]) -> Point3 {
    let c = |f: fn(&Point3) -> f64| t.iter().map(f).sum::<f64>() / 3.0;
    Point3 {
        x: Length::new(c(|p| p.x.value())),
        y: Length::new(c(|p| p.y.value())),
        z: Length::new(c(|p| p.z.value())),
    }
}

/// The distance in mm from `p` to triangle `t` (Ericson, Real-Time Collision Detection, 5.1.5).
fn distance_to_triangle(p: Point3, t: &[Point3; 3]) -> f64 {
    let v = |q: &Point3| [q.x.value(), q.y.value(), q.z.value()];
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let at = |a: [f64; 3], d: [f64; 3], s: f64| [a[0] + s * d[0], a[1] + s * d[1], a[2] + s * d[2]];
    let (a, b, c, p) = (v(&t[0]), v(&t[1]), v(&t[2]), v(&p));
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let closest = if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = sub(p, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        let cp = sub(p, c);
        let (d5, d6) = (dot(ab, cp), dot(ac, cp));
        let (vc, vb, va) = (d1 * d4 - d3 * d2, d5 * d2 - d1 * d6, d3 * d6 - d5 * d4);
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            at(a, ab, d1 / (d1 - d3))
        } else if d6 >= 0.0 && d5 <= d6 {
            c
        } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            at(a, ac, d2 / (d2 - d6))
        } else if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
            let bc = sub(c, b);
            at(b, bc, (d4 - d3) / ((d4 - d3) + (d5 - d6)))
        } else {
            let den = 1.0 / (va + vb + vc);
            at(at(a, ab, vb * den), ac, vc * den)
        }
    };
    let d = sub(p, closest);
    dot(d, d).sqrt()
}
