//! Plan #2351 O1: `hex_prism.step` meshed by `rumi_mesh_surf::mesh` with `sizing: Some(Sizing { max_edge: 5 mm,
//! min_angle: 20 degrees })` has every triangle's 3D radius-edge ratio at most 2.5, every boundary edge piece at most
//! `h`, every triangle's centroid within the chord (0.01 mm) of its face by `closest_point`, a watertight surface, at
//! most 1.25 times Gmsh's 230 surface nodes, and `recover` returns no Steiner point.
//!
//! Plan #2351 O2: as O1 for `triplet_barrel`, triplet lens 1 and Cooke Lens 1 at 1 mm (node bars 1.25 times 5688, 1443
//! and 836). Prints the debug wall time of the whole test.
//!
//! oracle: property spec E4-05 as amended (radius-edge = 1/(2 sin theta_min); 2.5 = 1/(2 sin 11.54 degrees) is the frozen exception's bar of spec E4-05's Test plan, not the 20 degree floor, which is 1.462; the
//! centroid within the chord of the surface); user the 1.25 times bar; fixture doc 14's Gmsh 4.15.2 surface node counts
//! (230, 5688, 1443, 836)

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use rumi_brep::query::closest_point;
use rumi_brep::{Brep, FaceId};
use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_COOKE};
use rumi_core::units::{Angle, Length, Point3};
use rumi_mesh::SurfaceMesh;
use rumi_mesh_surf::{Params, Sizing, mesh_with_report};
use rumi_mesh_tet::recover;
use rumi_validate::{BrepChecks, Validate};

/// The largest radius-edge ratio of a triangle: 1 / (2 sin 11.54 degrees) = 2.5, the frozen exception's bar (fixture
/// doc 14; spec E4-05's Test plan), not the 20 degree floor, which is 1 / (2 sin 20 degrees) = 1.462.
const MAX_RADIUS_EDGE: f64 = 2.5;

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// A triangle's circumradius over its shortest edge, in 3D: `R = abc / 4A`.
fn radius_edge(corners: [Point3; 3]) -> f64 {
    let [a, b, c] = corners.map(xyz);
    let (ab, bc, ca) = (norm(sub(b, a)), norm(sub(c, b)), norm(sub(a, c)));
    let area = 0.5 * norm(cross(sub(b, a), sub(c, a)));
    if area == 0.0 {
        return f64::INFINITY;
    }
    ab * bc * ca / (4.0 * area) / ab.min(bc).min(ca)
}

/// The solids of `fixtures/step/<stem>.step`, each meshed with sizing `h` and `min_angle` 20 degrees, with the
/// face of each tag. `surface::read` meshes unsized and is left alone.
fn read_sized(stem: &str, h: f64) -> Vec<(Brep, SurfaceMesh)> {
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
    let params = Params {
        sizing: Some(Sizing {
            max_edge: Length::new(h),
            min_angle: Angle::new(20f64.to_radians()),
        }),
        ..Params::default()
    };
    model
        .solids
        .into_iter()
        .enumerate()
        .map(|(k, s)| {
            let solid = s.brep.solid_ids().next().unwrap();
            let (m, split) = mesh_with_report(&s.brep, solid, &params)
                .unwrap_or_else(|e| panic!("{stem} solid {k}: {e}"));
            // A refused piece is no `Err`, so the `unwrap` above does not check it (spec E4-05, step 6, "Smallest piece").
            assert_eq!(
                split.refused, 0,
                "{stem} solid {k}: a boundary piece was refused as too short"
            );
            (s.brep, m)
        })
        .collect()
}

/// Checks one sized solid `name` against the bars of O1 and O2: `gmsh` is Gmsh's surface node count on it.
fn is_sized_and_recovers(name: &str, brep: &Brep, s: &SurfaceMesh, h: f64, gmsh: usize) {
    let chord = Params::default().chord.length().value();

    let report = s.validate();
    assert!(report.is_pass(), "{name}: {report}");

    // The face of each tag, as `mesh` names them: its `Face::tag`, or `brep:<index>`.
    let mut faces: BTreeMap<String, FaceId> = BTreeMap::new();
    for &shell in &brep.solid(brep.solid_ids().next().unwrap()).shells {
        for &f in &brep.shell(shell).faces {
            let key = brep
                .face(f)
                .tag
                .clone()
                .unwrap_or_else(|| format!("brep:{}", f.index()));
            faces.insert(key, f);
        }
    }

    // Edge pieces between two tags are the B-rep edges' pieces; each is at most `h`.
    let mut tags_of_edge: BTreeMap<[usize; 2], Vec<&str>> = BTreeMap::new();
    let (mut worst_re, mut worst_chord) = (0.0_f64, 0.0_f64);
    for (tag, tris) in &s.boundary {
        let face = *faces
            .get(tag)
            .unwrap_or_else(|| panic!("{name}: tag {tag} is no face"));
        for t in tris {
            let corners = t.map(|i| s.nodes[i]);
            let re = radius_edge(corners);
            worst_re = worst_re.max(re);
            assert!(
                re <= MAX_RADIUS_EDGE,
                "{name}: a {tag} triangle {t:?} has radius-edge {re}"
            );
            let [a, b, c] = corners.map(xyz);
            let centroid = Point3 {
                x: Length::new((a[0] + b[0] + c[0]) / 3.0),
                y: Length::new((a[1] + b[1] + c[1]) / 3.0),
                z: Length::new((a[2] + b[2] + c[2]) / 3.0),
            };
            let d = closest_point(brep, face, centroid)
                .unwrap_or_else(|e| panic!("{name}: {tag}: {e}"))
                .distance
                .value();
            worst_chord = worst_chord.max(d);
            assert!(
                d <= chord,
                "{name}: a {tag} triangle {t:?} has its centroid {d} mm off the face (chord {chord})"
            );
            for j in 0..3 {
                let (p, q) = (t[j], t[(j + 1) % 3]);
                let tags = tags_of_edge.entry([p.min(q), p.max(q)]).or_default();
                if !tags.contains(&tag.as_str()) {
                    tags.push(tag);
                }
            }
        }
    }
    let mut longest_piece = 0.0_f64;
    for (&[p, q], tags) in &tags_of_edge {
        if tags.len() > 1 {
            let len = norm(sub(xyz(s.nodes[p]), xyz(s.nodes[q])));
            longest_piece = longest_piece.max(len);
            assert!(
                len <= h,
                "{name}: the boundary piece {p}-{q} between {tags:?} is {len} mm, over h = {h}"
            );
        }
    }

    let bar = gmsh * 5 / 4;
    assert!(
        s.nodes.len() <= bar,
        "{name}: {} nodes, over 1.25 x {gmsh} = {bar}",
        s.nodes.len()
    );

    let r = recover(s, &[]).unwrap_or_else(|e| panic!("{name}: recover: {e}"));
    assert!(
        r.steiner.is_empty(),
        "{name}: recover added {} Steiner points",
        r.steiner.len()
    );
    println!(
        "{name}: nodes {} (bar {bar}), radius-edge {worst_re:.3}, centroid {worst_chord:.5} mm, longest piece {longest_piece:.4} mm, {} flips",
        s.nodes.len(),
        r.flips.len()
    );
}

// oracle: property spec E4-05 as amended (radius-edge bound, chord, `h`); fixture doc 14's Gmsh 4.15.2 surface nodes (230)
#[test]
fn hex_prism_surface_is_sized_and_recovers() {
    let solids = read_sized("hex_prism", 5.0);
    assert_eq!(solids.len(), 1, "hex_prism: solid count");
    for (brep, s) in &solids {
        is_sized_and_recovers("hex_prism", brep, s, 5.0, 230);
    }
}

// oracle: property as O1; fixture doc 14's Gmsh 4.15.2 surface nodes (5688, 1443, 836)
#[test]
#[ignore = "#2361: O2 (curved inputs at 1 mm) is M2's unskip"]
fn curved_inputs_are_sized_and_recover() {
    let start = Instant::now();
    // The triplet's solids in the model's order: barrel, lens 1, lens 2, lens 3; the Cooke's Lens 1 is solid 0.
    let triplet = read_sized("triplet", 1.0);
    for (k, name, gmsh) in [(0, "triplet_barrel", 5688), (1, "triplet_lens1", 1443)] {
        let (brep, s) = &triplet[k];
        is_sized_and_recovers(name, brep, s, 1.0, gmsh);
    }
    let cooke = read_sized("Cooke Triplet Barrel Demo", 1.0);
    let (brep, s) = &cooke[0];
    is_sized_and_recovers("cooke_lens1", brep, s, 1.0, 836);
    println!(
        "curved_inputs_are_sized_and_recover: {:.1} s",
        start.elapsed().as_secs_f64()
    );
}
