//! Plan #3052 probe (spike, scratch only): CalculiX's own hex-to-tet `*TIE` against the all-Tet10 bar (O4, `run.sh hextet`).
//!
//! A record, not a gate: `hextet_table` prints O4's table and asserts nothing about the numbers.
//! oracle: `reference` CalculiX 2.23 (the all-`C3D10` bar at 5, 2.5 and 1.25 mm, Richardson-extrapolated); `metamorphic`
//! R9's halving band, as the plan reads it: the finer hex-tet value differs from the extrapolated all-Tet10 value by at most
//! twice the hex-tet run's own change between s = 5 and 2.5 mm. No prototype code runs here: the decks are written with
//! `rumi_ccx::inp` and `ccx` (first on `PATH`, set by `hextet.cmd`) is called directly, because `run_deck` cannot change the
//! element type to `C3D8I`.
//!
//! The case: bar 10 x 10 x 100 mm; z < 50 a structured hex brick (cells of size s), z > 50 a Gmsh Tet10 block at s, the tet side
//! the `*TIE` slave. Structural: z = 0 clamped, uniform lateral body force (the plan's (c)), judged on the mean `u_x` of the z = 100
//! face. Thermal: 400 K at z = 0, `*FILM` 10 W/(m^2 K) to 300 K on the four sides of z >= 50 (triangle faces only), judged on the mean
//! temperature of the z = 100 face. A face mean is the area-weighted mean of each end triangle's mean (exact for a Tet10 field: the
//! mean of its three mid-edge values), so the judged value does not depend on how many nodes the mesh puts on the face.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use rumi_ccx::{dat, inp};
use rumi_core::tolerance::{COINCIDENT, IMPORT_BOOLEAN};
use rumi_core::{BodyForce, Conductivity, Cte, Length, Point3, Ratio, Stress, Temperature};
use rumi_fem::ElasticMaterial;
use rumi_mesh::{Axis, VolumeMesh};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};

const E_PA: f64 = 200e9;
const NU: f64 = 0.3;
const K_W: f64 = 50.0;
const T_REF_K: f64 = 293.15;
/// (c) the uniform lateral body force, N/m^3.
const BODY_X: f64 = 1e6;
const T_HOT_K: f64 = 400.0;
const T_AMBIENT_K: f64 = 300.0;
const FILM_H: f64 = 10.0;
const Z_TIE: f64 = 50.0;
const Z_END: f64 = 100.0;
const SIDE: f64 = 10.0;

type Tri = ([usize; 3], [usize; 3]);

fn steel() -> ElasticMaterial {
    ElasticMaterial {
        e: Stress::new(E_PA),
        nu: Ratio::new(NU),
        alpha: Cte::new(0.0),
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < COINCIDENT.length().value()
}

fn xyz(mesh: &VolumeMesh, n: usize) -> [f64; 3] {
    let p = mesh.nodes[n];
    [p.x.value(), p.y.value(), p.z.value()]
}

/// A mesh with its judged end face, film faces and clamped nodes, as the deck writers need them.
struct Case {
    mesh: VolumeMesh,
    /// The end face z = 100: corners and mid-edge nodes of each boundary triangle.
    end: Vec<Tri>,
    /// 1-based tet number and face number 1..4 of each film face.
    film: Vec<(usize, usize)>,
    /// Nodes at z = 0 that belong to an element.
    base: Vec<usize>,
    /// `*SURFACE` and `*TIE` cards, empty for the all-Tet10 bar.
    tie: String,
}

fn used(mesh: &VolumeMesh) -> BTreeSet<usize> {
    let mut u: BTreeSet<usize> = mesh.tets.iter().flatten().copied().collect();
    u.extend(mesh.tet_mids.iter().flatten());
    u.extend(mesh.hexes.iter().flatten());
    u
}

fn mesh_step(step: &Path, size: f64, root: &Path) -> VolumeMesh {
    let spec = MeshSpec {
        size: Length::new(size),
        order: ElementOrder::Quadratic,
        boolean_tolerance: IMPORT_BOOLEAN.length(),
    };
    mesh_step_spec(step, &spec, root).expect("mesh the STEP").1
}

/// The boundary triangles of a Tet10 mesh lying in the plane `z`.
fn plane_tris(mesh: &VolumeMesh, z: f64) -> Vec<Tri> {
    let mut out = Vec::new();
    for (tag, tris) in &mesh.boundary {
        let mids = mesh
            .boundary_mids
            .get(tag)
            .expect("a Tet10 mesh carries mids for every tag");
        for (t, m) in tris.iter().zip(mids) {
            if t.iter().all(|&n| near(xyz(mesh, n)[2], z)) {
                out.push((*t, *m));
            }
        }
    }
    out
}

/// Tet face numbers 1..4 as `rumi_ccx::inp` writes them (F1 = 1-2-3, F2 = 1-4-2, F3 = 2-4-3, F4 = 3-4-1).
const TET_FACES: [[usize; 3]; 4] = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]];

fn tet_faces(mesh: &VolumeMesh) -> BTreeMap<[usize; 3], (usize, usize)> {
    let mut faces = BTreeMap::new();
    for (t, tet) in mesh.tets.iter().enumerate() {
        for (f, c) in TET_FACES.iter().enumerate() {
            let mut key = c.map(|i| tet[i]);
            key.sort_unstable();
            faces.entry(key).or_insert((t + 1, f + 1));
        }
    }
    faces
}

/// The faces of the four sides (x or y = 0 or 10) whose corners all have z >= `zmin`.
fn side_film(mesh: &VolumeMesh, zmin: f64) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (t, tet) in mesh.tets.iter().enumerate() {
        for (f, c) in TET_FACES.iter().enumerate() {
            let p = c.map(|i| xyz(mesh, tet[i]));
            let on_side =
                (0..2).any(|a| [0.0, SIDE].iter().any(|&v| p.iter().all(|q| near(q[a], v))));
            if on_side && p.iter().all(|q| q[2] >= zmin - COINCIDENT.length().value()) {
                out.push((t + 1, f + 1));
            }
        }
    }
    out
}

fn tri_area(mesh: &VolumeMesh, t: &[usize; 3]) -> f64 {
    let [a, b, c] = t.map(|n| xyz(mesh, n));
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
    0.5 * (u[0] * v[1] - u[1] * v[0]).abs()
}

/// The area-weighted mean over the end face of `field` (one value per node): each triangle's mean is the mean of its mids.
fn end_mean(c: &Case, field: &[f64]) -> f64 {
    let (mut s, mut a) = (0.0, 0.0);
    for (t, m) in &c.end {
        let area = tri_area(&c.mesh, t);
        s += area * m.iter().map(|&n| field[n]).sum::<f64>() / 3.0;
        a += area;
    }
    s / a
}

/// The all-Tet10 bar: one conformal mesh of the two boxes.
fn all_tet(steps: &Path, size: f64, root: &Path) -> Case {
    let mut mesh = mesh_step(&steps.join("bar.step"), size, root);
    let end = plane_tris(&mesh, Z_END);
    mesh.regions = vec!["A".to_string(); mesh.tets.len()];
    mesh.boundary.clear();
    mesh.boundary_mids.clear();
    mesh.boundary_quads.clear();
    let film = side_film(&mesh, Z_TIE);
    let base = used(&mesh)
        .into_iter()
        .filter(|&n| near(xyz(&mesh, n)[2], 0.0))
        .collect();
    Case {
        mesh,
        end,
        film,
        base,
        tie: String::new(),
    }
}

/// The hex brick (z 0..50, cells of size `size`, nodes after the tet block's) joined to the Tet10 block (z 50..100) by `*TIE`,
/// the tet side slave.
fn hex_tet(steps: &Path, size: f64, root: &Path) -> Case {
    let mut mesh = mesh_step(&steps.join("block_b.step"), size, root);
    let end = plane_tris(&mesh, Z_END);
    let slave = plane_tris(&mesh, Z_TIE);
    let faces = tet_faces(&mesh);
    let mut slave_lines = String::new();
    for (t, _) in &slave {
        let mut key = *t;
        key.sort_unstable();
        let (tet, f) = faces[&key];
        writeln!(slave_lines, "{tet}, S{f}").unwrap();
    }
    mesh.boundary.clear();
    mesh.boundary_mids.clear();
    mesh.boundary_quads.clear();
    let film = side_film(&mesh, Z_TIE);
    let (nt, n0) = (mesh.tets.len(), mesh.nodes.len());
    let (nx, nz) = (
        (SIDE / size).round() as usize,
        (50.0 / size).round() as usize,
    );
    let node = |i: usize, j: usize, k: usize| n0 + (k * (nx + 1) + j) * (nx + 1) + i;
    for k in 0..=nz {
        for j in 0..=nx {
            for i in 0..=nx {
                mesh.nodes.push(Point3 {
                    x: Length::new(i as f64 * size),
                    y: Length::new(j as f64 * size),
                    z: Length::new(k as f64 * size),
                });
            }
        }
    }
    let mut master_lines = String::new();
    for k in 0..nz {
        for j in 0..nx {
            for i in 0..nx {
                mesh.hexes.push([
                    node(i, j, k),
                    node(i + 1, j, k),
                    node(i + 1, j + 1, k),
                    node(i, j + 1, k),
                    node(i, j, k + 1),
                    node(i + 1, j, k + 1),
                    node(i + 1, j + 1, k + 1),
                    node(i, j + 1, k + 1),
                ]);
                if k == nz - 1 {
                    // VTK_HEXAHEDRON's top face (nodes 5-8) is S2 of C3D8 and C3D8I (cards/tie_c8_c10.inp, probed).
                    writeln!(master_lines, "{}, S2", nt + mesh.hexes.len()).unwrap();
                }
            }
        }
    }
    mesh.regions = vec!["A".to_string(); nt + mesh.hexes.len()];
    let base = (0..=nx)
        .flat_map(|j| (0..=nx).map(move |i| (i, j)))
        .map(|(i, j)| node(i, j, 0))
        .collect();
    let tie = format!(
        "*SURFACE, NAME=SSLAVE, TYPE=ELEMENT\n{slave_lines}*SURFACE, NAME=SMASTER, TYPE=ELEMENT\n{master_lines}*TIE, NAME=TIE1\nSSLAVE, SMASTER\n"
    );
    Case {
        mesh,
        end,
        film,
        base,
        tie,
    }
}

/// Runs `job` on the pinned `ccx` (first on `PATH`) in the new directory `dir`; returns the parsed `job.dat`.
fn run_ccx(job: &str, dir: &Path, nodes: usize) -> dat::Tables {
    std::fs::create_dir_all(dir).expect("run dir");
    std::fs::write(dir.join("job.inp"), job).expect("write job.inp");
    let out = Command::new("ccx")
        .args(["-i", "job"])
        .current_dir(dir)
        .output()
        .expect("ccx on PATH");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && !stdout.lines().any(|l| l.contains("*ERROR")),
        "ccx failed in {}:\n{}",
        dir.display(),
        stdout.lines().rev().take(15).collect::<Vec<_>>().join("\n")
    );
    let text = std::fs::read_to_string(dir.join("job.dat")).expect("job.dat");
    dat::read(&text, nodes).expect("parse job.dat")
}

/// `C3D8` or `C3D8I` structural run: the mean `u_x` (mm) of the end face.
fn structural(c: &Case, element: &str, dir: &Path) -> f64 {
    let n = c.mesh.nodes.len();
    let zero = Length::new(0.0);
    let model = inp::Model {
        t_ref: Temperature::new(T_REF_K),
        materials: BTreeMap::from([("A".to_string(), steel())]),
        constraints: c
            .base
            .iter()
            .flat_map(|&b| [Axis::X, Axis::Y, Axis::Z].map(|a| (b, a, zero)))
            .collect(),
        ..Default::default()
    };
    let temperature = vec![Temperature::new(T_REF_K); n];
    let step = inp::Step::Static {
        body_force: [BODY_X, 0.0, 0.0].map(BodyForce::new),
        temperature: &temperature,
    };
    let mut job = inp::write_model(&c.mesh, &model).expect("model");
    job.push_str(&c.tie);
    job.push_str(&inp::write_step(&c.mesh, &step).expect("step"));
    let job = job.replace("TYPE=C3D8,", &format!("TYPE={element},"));
    let u = run_ccx(&job, dir, n).u.expect("U block");
    let ux: Vec<f64> = u.iter().map(|u| u[0].value()).collect();
    end_mean(c, &ux)
}

/// Thermal run (`DC3D8` and `DC3D10`): the mean temperature (K) of the end face.
fn thermal(c: &Case, dir: &Path) -> f64 {
    let n = c.mesh.nodes.len();
    let model = inp::Model {
        t_ref: Temperature::new(T_AMBIENT_K),
        k: BTreeMap::from([("A".to_string(), Conductivity::new(K_W))]),
        fixed: c
            .base
            .iter()
            .map(|&b| (b, Temperature::new(T_HOT_K)))
            .collect(),
        ..Default::default()
    };
    let mut step = inp::write_step(&c.mesh, &inp::Step::Thermal { convection: &[] }).expect("step");
    let lines: String = c
        .film
        .iter()
        .map(|(t, f)| format!("{t}, F{f}, {T_AMBIENT_K:e}, {FILM_H:e}\n"))
        .collect();
    step = step.replace("*FILM\n", &format!("*FILM\n{lines}"));
    let mut job = inp::write_model(&c.mesh, &model).expect("model");
    job.push_str(&c.tie);
    job.push_str(&step);
    let job = job.replace("TYPE=C3D", "TYPE=DC3D");
    let t = run_ccx(&job, dir, n).temperature.expect("NT block");
    let t: Vec<f64> = t.iter().map(|t| t.value()).collect();
    end_mean(c, &t)
}

/// The observed order over three sizes (each half the last) and the extrapolated value, or the reason there is none.
fn richardson(v: [f64; 3]) -> (f64, f64, bool) {
    let ratio = (v[0] - v[1]) / (v[1] - v[2]);
    let p = ratio.log2();
    let ok = p.is_finite() && (1.0..=4.0).contains(&p);
    let extrapolated = v[2] + (v[2] - v[1]) / (2f64.powf(p) - 1.0);
    (p, extrapolated, ok)
}

struct Field {
    name: &'static str,
    unit: &'static str,
    /// All-Tet10 values at 5, 2.5, 1.25 mm.
    tet: [f64; 3],
    /// (label, hex-tet values at 5 and 2.5 mm); the first is judged.
    hextet: Vec<(&'static str, [f64; 2])>,
}

fn report(f: &Field) {
    let (p, r, ok) = richardson(f.tet);
    println!("== {} (mean over the z = 100 face, {}) ==", f.name, f.unit);
    println!(
        "  all-Tet10  s = 5: {:.9e}   2.5: {:.9e}   1.25: {:.9e}",
        f.tet[0], f.tet[1], f.tet[2]
    );
    println!("  observed order {p:.3}, Richardson value {r:.9e}");
    if !ok {
        println!(
            "  STOP: the all-Tet10 observed order {p:.3} is outside [1, 4]: a non-asymptotic band, named in the record ({})",
            f.name
        );
    }
    for (i, (label, v)) in f.hextet.iter().enumerate() {
        let change = (v[1] - v[0]).abs();
        let band = 2.0 * change;
        let miss = (v[1] - r).abs();
        println!(
            "  hex-tet {label:<5} s = 5: {:.9e}   2.5: {:.9e}   change {change:.3e}   band (2 x change) {band:.3e}   |s=2.5 - Richardson| {miss:.3e}   {}{}",
            v[0],
            v[1],
            if miss <= band { "inside" } else { "outside" },
            if i == 0 { "   (judged)" } else { "   (beside)" }
        );
    }
    println!();
}

#[test]
fn hextet_table() {
    let steps =
        PathBuf::from(std::env::var("HEXTET_STEPS").expect("HEXTET_STEPS: run.sh hextet sets it"));
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hextet_table");
    let _ = std::fs::remove_dir_all(&root);
    println!(
        "O4: CalculiX's own hex-to-tet *TIE (tet side slave) against the all-Tet10 bar, 10 x 10 x 100 mm, tie at z = 50\n"
    );
    let sizes = [5.0, 2.5];
    let fine = [5.0, 2.5, 1.25];
    let mut tet = ([0.0; 3], [0.0; 3]);
    for (i, &s) in fine.iter().enumerate() {
        let c = all_tet(&steps, s, &root.join(format!("tet_{s}/mesh")));
        println!(
            "all-Tet10 s = {s}: {} nodes, {} tets",
            c.mesh.nodes.len(),
            c.mesh.tets.len()
        );
        tet.0[i] = structural(&c, "C3D8", &root.join(format!("tet_{s}/struct")));
        tet.1[i] = thermal(&c, &root.join(format!("tet_{s}/thermal")));
    }
    let (mut c8, mut c8i, mut th) = ([0.0; 2], [0.0; 2], [0.0; 2]);
    for (i, &s) in sizes.iter().enumerate() {
        let c = hex_tet(&steps, s, &root.join(format!("ht_{s}/mesh")));
        println!(
            "hex-tet s = {s}: {} nodes, {} tets, {} hexes",
            c.mesh.nodes.len(),
            c.mesh.tets.len(),
            c.mesh.hexes.len()
        );
        c8[i] = structural(&c, "C3D8", &root.join(format!("ht_{s}/c3d8")));
        c8i[i] = structural(&c, "C3D8I", &root.join(format!("ht_{s}/c3d8i")));
        th[i] = thermal(&c, &root.join(format!("ht_{s}/thermal")));
    }
    println!();
    report(&Field {
        name: "structural (c) bending, u_x",
        unit: "mm",
        tet: tet.0,
        hextet: vec![("C3D8", c8), ("C3D8I", c8i)],
    });
    report(&Field {
        name: "thermal, temperature",
        unit: "K",
        tet: tet.1,
        hextet: vec![("DC3D8", th)],
    });
}
