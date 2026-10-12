//! Plan #422 M1: the scripted triplet (`fixtures/step/triplet.step`, `triplet.faces.json`) meshes as one
//! conformal, valid mesh with each lens bonded to the barrel (O1), and each optical face `opt:0` ...
//! `opt:5` (phos-core's interface indices, ADR-0023) is meshed at its spherical cap's area (O2).
//!
//! The constants below are `fixtures/step/triplet.py`'s radii of curvature R and apertures a (mm), the
//! faces in order along +Z: lens 1 holds `opt:0` and `opt:1`, lens 2 `opt:2` and `opt:3`, lens 3
//! `opt:4` and `opt:5`. The seat-side (-z) face has a < the lens rim; the other face's a is the rim.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::OnceLock;

use rumi_core::Length;
use rumi_core::tolerance::{FACET_SAG, PROBE};
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::mesh_step;
use rumi_validate::{Check, Validate};

/// `triplet.py`: (face tag, R, a), mm.
const OPTICAL: [(&str, f64, f64); 6] = [
    ("opt:0", 60.0, 11.0),
    ("opt:1", 40.0, 12.43),
    ("opt:2", 25.0, 5.5),
    ("opt:3", 25.0, 6.526),
    ("opt:4", 50.0, 8.5),
    ("opt:5", 50.0, 9.81),
];

/// `triplet.py` `LENSES`: (region, z_bottom_apex), mm. The lens's seat plane is at
/// `seats.append(zb + sag(rb, ab))`, i.e. z = zb + R - sqrt(R^2 - a^2), with R and a those of the
/// lens's seat-side face, `OPTICAL[2 * k]` for lens k.
const SEATS: [(&str, f64); 3] = [("lens1", -0.091), ("lens2", 8.202), ("lens3", 14.789)];

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

/// Meshes `triplet.step` at 1 mm once, into a fixed run directory removed first, shared by both tests.
/// `get_or_init` (not `LazyLock`): a panicking init leaves the cell empty, so without Gmsh each test
/// reports its own `triplet.step: ...` error.
fn triplet_mesh() -> &'static VolumeMesh {
    static MESH: OnceLock<VolumeMesh> = OnceLock::new();
    MESH.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rumi-triplet");
        let _ = std::fs::remove_dir_all(&root);
        let (_, mesh) = mesh_step(&fixture("triplet.step"), Length::new(1.0), &root)
            .unwrap_or_else(|e| panic!("triplet.step: {e}"));
        mesh
    })
}

fn xyz(mesh: &VolumeMesh, n: usize) -> [f64; 3] {
    let p = &mesh.nodes[n];
    [p.x.value(), p.y.value(), p.z.value()]
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn tri_area(mesh: &VolumeMesh, t: [usize; 3]) -> f64 {
    let (a, b, c) = (xyz(mesh, t[0]), xyz(mesh, t[1]), xyz(mesh, t[2]));
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
}

/// The four faces of every tet of `region`, each as its sorted node triple.
fn tet_faces(mesh: &VolumeMesh, region: &str) -> BTreeSet<[usize; 3]> {
    let mut faces = BTreeSet::new();
    for (tet, r) in mesh.tets.iter().zip(&mesh.regions) {
        if r != region {
            continue;
        }
        for skip in 0..4 {
            let mut f: Vec<usize> = (0..4).filter(|&i| i != skip).map(|i| tet[i]).collect();
            f.sort_unstable();
            faces.insert([f[0], f[1], f[2]]);
        }
    }
    faces
}

#[test]
fn triplet_meshes_bonded_and_valid() {
    // oracle: fixture fixtures/step/triplet.py (ADR-0022): four solids named `barrel`, `lens1`, `lens2`,
    // `lens3`, each lens touching the barrel's seat. property `rumi-validate` checks (plan #422 R4):
    // every check in `Check::ALL` ran with no violation (conformity covers coincident nodes).
    let mesh = triplet_mesh();

    let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
    assert_eq!(
        regions,
        BTreeSet::from(["barrel", "lens1", "lens2", "lens3"]),
        "regions"
    );

    let report = mesh.validate();
    for check in Check::ALL {
        assert!(
            report.ran().contains(&check),
            "{check} did not run: {report}"
        );
    }
    assert!(report.violations().is_empty(), "violations: {report}");

    let barrel = tet_faces(mesh, "barrel");
    for lens in ["lens1", "lens2", "lens3"] {
        let shared = tet_faces(mesh, lens).intersection(&barrel).count();
        println!("{lens}: {shared} triangles shared with the barrel");
        assert!(shared > 0, "{lens} shares no triangle with the barrel");
    }

    // The bond is the seat annulus alone (ADR-0022: the rim never touches the bore): every node of a
    // triangle a lens shares with the barrel lies on that lens's seat plane, within `PROBE`.
    let probe = PROBE.length().value();
    for (k, (lens, zb)) in SEATS.into_iter().enumerate() {
        let (_, r, a) = OPTICAL[2 * k];
        let seat = zb + r - (r * r - a * a).sqrt();
        for face in tet_faces(mesh, lens).intersection(&barrel) {
            for &n in face {
                let z = xyz(mesh, n)[2];
                assert!(
                    (z - seat).abs() <= probe,
                    "{lens}: bonded node {n} at z = {z} is off the seat plane z = {seat}"
                );
            }
        }
    }
}

#[test]
fn triplet_optical_faces_have_their_cap_areas() {
    // oracle: closed-form 2*pi*R*s, the area of a spherical cap of radius R and sag s = R - sqrt(R^2 - a^2)
    // for aperture a (`OPTICAL`, from triplet.py).
    //
    // Bound. The meshed face A is a set of flat triangles whose nodes lie on the sphere, so each facet is
    // inscribed in the cap and A never exceeds it: A <= 2*pi*R*s (one-sided, exact for a convex surface).
    // Below it, two things are missing.
    //  1. Facets sit inside the sphere by at most their sag, which `FACET_SAG` bounds (precondition
    //     L^2/(8R) <= FACET_SAG for the longest meshed edge L). Area scales with radius, so the shortfall is
    //     at most 2*pi*R*s * FACET_SAG/R.
    //  2. The faces' outer boundary is a polygon inscribed in the aperture circle, not the circle. Each
    //     chord c = L cuts a circular segment off the aperture disc, whose area is about c^3/(12 a_r)
    //     for the disc's radius a_r; summed over the polygon's n = 2*pi*a_r/c chords the missing area on
    //     the flat disc is about pi*c^2/6 (n * c^3/(12 a_r) = pi*c^2/6), independent of a. Lifted onto the
    //     sphere the area element grows by 1/cos(theta) at the rim, cos(theta) = sqrt(1 - (a/R)^2), so the
    //     missing area is at most (pi/6)*L^2 / sqrt(1 - (a/R)^2).
    // B is the sum of both: 2*pi*R*s*FACET_SAG/R + (pi/6)*L^2/sqrt(1 - (a/R)^2), and
    // 2*pi*R*s - B <= A <= 2*pi*R*s.
    let mesh = triplet_mesh();
    let pi = std::f64::consts::PI;
    let sag_tol = FACET_SAG.length().value();

    let meshed: BTreeSet<&str> = mesh
        .boundary
        .keys()
        .map(String::as_str)
        .filter(|k| k.starts_with("opt:"))
        .collect();
    let expected: BTreeSet<&str> = OPTICAL.iter().map(|o| o.0).collect();
    assert_eq!(meshed, expected, "the opt:-prefixed boundary tags");

    for (tag, r, a) in OPTICAL {
        let tris = mesh
            .boundary
            .get(tag)
            .unwrap_or_else(|| panic!("{tag}: no such face tag"));
        let area: f64 = tris.iter().map(|&t| tri_area(mesh, t)).sum();
        let longest = tris
            .iter()
            .flat_map(|t| {
                let p = [xyz(mesh, t[0]), xyz(mesh, t[1]), xyz(mesh, t[2])];
                [dist(p[0], p[1]), dist(p[1], p[2]), dist(p[2], p[0])]
            })
            .fold(0.0, f64::max);

        let facet_sag = longest * longest / (8.0 * r);
        assert!(
            facet_sag <= sag_tol,
            "{tag}: longest edge {longest} mm gives facet sag {facet_sag} mm > FACET_SAG {sag_tol} mm"
        );

        let sag = r - (r * r - a * a).sqrt();
        let cap = 2.0 * pi * r * sag;
        let bound =
            cap * sag_tol / r + (pi / 6.0) * longest * longest / (1.0 - (a / r).powi(2)).sqrt();
        println!("{tag}: A = {area}, 2*pi*R*s = {cap}, B = {bound}");
        assert!(area <= cap, "{tag}: A {area} exceeds the cap {cap}");
        assert!(area >= cap - bound, "{tag}: A {area} below {cap} - {bound}");
    }
}
