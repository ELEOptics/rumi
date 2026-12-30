//! Plan #659 M1: the Cooke STEP (`fixtures/step/Cooke Triplet Barrel Demo.step`) with its sidecars
//! `.heal.json` and `.faces.json` meshes as Barrel, Lens 1 and Lens 3, each lens bonded to the barrel (O1),
//! and the four optical faces `opt:0`, `opt:1`, `opt:4`, `opt:5` (ADR-0023's numbering) keep the areas the
//! STEP gave them (O2). Lens 2 and the image plane are dropped by the heal map (ADR-0022).
//!
//! `OPTICAL` is read from the unhealed STEP with the pinned Gmsh (`fixtures/README.md`, Cooke row): A_CAD
//! from `occ.getMass`, the rim radius a and the rim and apex z from the face's boundary curves and
//! `getClosestPoint` on the axis, so the sag s = |rim z - apex z| and R = (a^2 + s^2) / (2 s).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::OnceLock;

use rumi_core::Length;
use rumi_core::tolerance::FACET_SAG;
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::mesh_step;
use rumi_validate::{Check, Validate};

/// (face tag, A_CAD mm^2, rim radius a mm, sag s mm).
const OPTICAL: [(&str, f64, f64, f64); 4] = [
    ("opt:0", 297.970369, 9.498, 2.1566),
    ("opt:1", 283.461435, 9.498, 0.0938),
    ("opt:4", 177.023019, 7.499, 0.3438),
    ("opt:5", 184.640350, 7.499, 1.5991),
];

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

/// Meshes the Cooke STEP at 1 mm once, into a fixed run directory removed first, shared by both tests.
/// `get_or_init` (not `LazyLock`): a panicking init leaves the cell empty, so without Gmsh each test
/// reports its own error.
fn cooke_mesh() -> &'static VolumeMesh {
    static MESH: OnceLock<VolumeMesh> = OnceLock::new();
    MESH.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rumi-cooke");
        let _ = std::fs::remove_dir_all(&root);
        let (_, mesh) = mesh_step(
            &fixture("Cooke Triplet Barrel Demo.step"),
            Length::new(1.0),
            &root,
        )
        .unwrap_or_else(|e| panic!("Cooke Triplet Barrel Demo.step: {e}"));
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
fn cooke_heals_lens1_and_lens3() {
    // oracle: fixture fixtures/step/Cooke Triplet Barrel Demo.heal.json (ADR-0022, ADR-0025): the STEP's solids are
    // `Barrel`, `Lens 1`, `Lens 2`, `Lens 3`, `Image Plane`; the map drops the last two and cuts the barrel
    // by each lens, so three solids remain. property `rumi-validate` checks: every check in `Check::ALL`
    // ran with no violation (conformity covers coincident nodes).
    let mesh = cooke_mesh();

    let regions: BTreeSet<&str> = mesh.regions.iter().map(String::as_str).collect();
    assert_eq!(
        regions,
        BTreeSet::from(["Barrel", "Lens 1", "Lens 3"]),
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

    let barrel = tet_faces(mesh, "Barrel");
    for lens in ["Lens 1", "Lens 3"] {
        let shared = tet_faces(mesh, lens).intersection(&barrel).count();
        println!("{lens}: {shared} triangles shared with the barrel");
        assert!(shared > 0, "{lens} shares no triangle with the barrel");
    }
}

#[test]
fn cooke_optical_faces_keep_their_areas() {
    // oracle: fixture the Cooke STEP's own face areas A_CAD, read before any heal (`OPTICAL`, `fixtures/README.md`).
    //
    // Bound, as `triplet_optical_faces_have_their_cap_areas` (`triplet.rs`): the meshed face A is flat
    // triangles with nodes on the surface, so A <= A_CAD; below it, facets sit inside the sphere by at most
    // `FACET_SAG` (area shortfall A_CAD * FACET_SAG / R) and the outer boundary is a polygon inscribed in the
    // aperture circle ((pi/6) * L^2 / sqrt(1 - (a/R)^2)). B is their sum and A_CAD - B <= A <= A_CAD, with R
    // the sphere through the rim and the apex (the face's mid-aperture point lies on it within `FACET_SAG`,
    // `fixtures/README.md`).
    let mesh = cooke_mesh();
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

    for (tag, a_cad, a, s) in OPTICAL {
        let r = (a * a + s * s) / (2.0 * s);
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

        let bound =
            a_cad * sag_tol / r + (pi / 6.0) * longest * longest / (1.0 - (a / r).powi(2)).sqrt();
        println!("{tag}: A = {area}, A_CAD = {a_cad}, B = {bound}");
        assert!(area <= a_cad, "{tag}: A {area} exceeds A_CAD {a_cad}");
        assert!(
            area >= a_cad - bound,
            "{tag}: A {area} below {a_cad} - {bound}"
        );
    }
}

#[test]
fn lens1_and_lens3_bond_without_a_cut() {
    // oracle: property the import boolean tolerance (#685, `12-cad-healing.md` "Lens 2 root cause"): the
    // lens/barrel bore overlaps are 1.6 and 1.2 um, under `IMPORT_BOOLEAN`, so `fragment` bonds each lens to
    // the barrel with no cut. The map drops Lens 2 and the image plane only; `.faces.json` is not copied.
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rumi-cooke-nocut");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let step = dir.join("cooke.step");
    std::fs::copy(fixture("Cooke Triplet Barrel Demo.step"), &step).unwrap();
    std::fs::write(
        dir.join("cooke.heal.json"),
        r#"{"drop": ["Lens 2", "Image Plane"]}"#,
    )
    .unwrap();
    let (_, mesh) = mesh_step(&step, Length::new(1.0), &dir.join("runs"))
        .unwrap_or_else(|e| panic!("Cooke without a cut: {e}"));

    let barrel = tet_faces(&mesh, "Barrel");
    for lens in ["Lens 1", "Lens 3"] {
        let shared = tet_faces(&mesh, lens).intersection(&barrel).count();
        assert!(shared > 0, "{lens} shares no triangle with the barrel");
    }
}

#[test]
fn cooke_without_heal_json_passes_every_check() {
    // oracle: property CR #686, review M1 round 5: the import boolean tolerance's `fragment` leaves seam
    // duplicate nodes (247 of 8495 with the cut off), so the merge must run on every run. The STEP is copied
    // with no sidecar at all: no `heal.json` (Lens 2 is not dropped), no `faces.json`.
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rumi-cooke-bare");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let step = dir.join("cooke.step");
    std::fs::copy(fixture("Cooke Triplet Barrel Demo.step"), &step).unwrap();
    let (_, mesh) = mesh_step(&step, Length::new(1.0), &dir.join("runs"))
        .unwrap_or_else(|e| panic!("Cooke without heal.json: {e}"));

    let report = mesh.validate();
    for check in Check::ALL {
        assert!(
            report.ran().contains(&check),
            "{check} did not run: {report}"
        );
    }
    assert!(report.violations().is_empty(), "violations: {report}");
}
