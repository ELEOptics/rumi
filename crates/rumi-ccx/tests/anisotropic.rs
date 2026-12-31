//! Roadmap row `materials-2` (R14, ADR-0065): the anisotropic cards of the CalculiX deck (`*ELASTIC,
//! TYPE=ORTHO` and `TYPE=ANISO`, `*EXPANSION, TYPE=ORTHO`, `*ORIENTATION`, `*CONDUCTIVITY, TYPE=ORTHO`),
//! first on one element against a hand calculation, then rumi against CalculiX on one mesh.
//!
//! oracle: closed-form one linear tetrahedron with corners at the origin and at L along each axis, held on
//! one coordinate plane (three corners fixed) and heated by ΔT, its fourth corner, at L along the axis
//! a, free. The strain is uniform, `ε_ij = (U_i δ_ja + U_j δ_ia)/(2L)` for that corner's displacement U,
//! and the corner's nodal force is `(V/L) σ_ia`, so `σ_ia = 0`: with `σ_ij = c_ijkl (ε_kl − ε_th,kl)`,
//! `Σ_k c_iaka U_k = L Σ_kl c_iakl ε_th,kl`, three equations for U. `c` is the stiffness tensor in the
//! part's axes, `c_pqrs = R_pi R_qj R_rk R_sl c⁰_ijkl` with R's columns the material axes (the
//! transformation law of a fourth-order tensor; Ting, *Anisotropic Elasticity*, §2.5), and c⁰ the
//! inverse of the orthotropic compliance of the nine engineering constants with the shear moduli on
//! `c⁰_ijij` (Jones, *Mechanics of Composite Materials*, §2.2–2.4). Nothing here is rumi's code: the
//! test has its own tensor arithmetic.
//! oracle: reference CalculiX 2.23 (ADR-0016), a subprocess exchanging files
//! (`agent_docs/oracles/calculix.md`); both codes integrate every term here exactly, so they differ by
//! round-off and `.dat` print precision (`rumi_core::tolerance::XCHECK_T`, `XCHECK_U_REL`, both set
//! before this file's first run).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_ccx::{
    Axis, ConductivityTensor, ElasticMaterial, EngineeringConstants, Expansion, FacePlane,
    GeneralMaterial, MaterialFrame, StaticCase, ThermalCase, run_static_general,
    run_thermal_general,
};
use rumi_core::tolerance::{XCHECK_T, XCHECK_U_REL};
use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{StaticInput, StaticOptions};
use rumi_thermal::{ExportDetail, SteadyLoads};
use serde_json::Value;

type M3 = [[f64; 3]; 3];
type T4 = [[[[f64; 3]; 3]; 3]; 3];

/// The orthotropic solid: moduli in Pa along its material axes 1, 2, 3, Poisson's ratios ν₁₂, ν₁₃, ν₂₃,
/// shear moduli G₁₂, G₂₃, G₃₁ in Pa, and its expansion in 1/K. Every one differs, so a constant read
/// in another's place moves the answer.
const E: [f64; 3] = [130e9, 10e9, 8e9];
const NU12: f64 = 0.28;
const NU13: f64 = 0.30;
const NU23: f64 = 0.40;
const G12: f64 = 5e9;
const G23: f64 = 3.5e9;
const G31: f64 = 4.5e9;
const ALPHA: [f64; 3] = [-0.5e-6, 28e-6, 35e-6];
/// The expansion of the solid given as 21 constants in the part's axes, 1/K: isotropic, so it is the
/// same in every frame and `*EXPANSION, TYPE=ORTHO` holds it.
const ALPHA_ISO: f64 = 20e-6;

const T_REF: f64 = 300.0;
const T_HOT: f64 = 320.0;
/// The one element's edge along each axis, mm.
const L: f64 = 10.0;

/// The Voigt pairs in rumi's order: xx, yy, zz, xy, yz, zx.
const PAIRS: [(usize, usize); 6] = [(0, 0), (1, 1), (2, 2), (0, 1), (1, 2), (2, 0)];

fn mul(a: &M3, b: &M3) -> M3 {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

/// The rotation by `angle` about the coordinate axis `axis` (0, 1, 2), right-handed.
fn rotation(axis: usize, angle: f64) -> M3 {
    let (s, c) = angle.sin_cos();
    let (j, k) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut r = [[0.0; 3]; 3];
    r[axis][axis] = 1.0;
    r[j][j] = c;
    r[k][k] = c;
    r[k][j] = s;
    r[j][k] = -s;
    r
}

/// The frame whose axes are the columns of `r`.
fn frame(r: &M3) -> MaterialFrame {
    let column = |j: usize| std::array::from_fn(|i| Ratio::new(r[i][j]));
    MaterialFrame {
        x: column(0),
        y: column(1),
        z: column(2),
    }
}

/// The inverse of a 3 × 3 matrix by its adjugate.
fn inverse(m: &M3) -> M3 {
    let cof = |i: usize, j: usize| {
        let (a, b) = ((i + 1) % 3, (i + 2) % 3);
        let (c, d) = ((j + 1) % 3, (j + 2) % 3);
        m[a][c] * m[b][d] - m[a][d] * m[b][c]
    };
    let det: f64 = (0..3).map(|j| m[0][j] * cof(0, j)).sum();
    std::array::from_fn(|i| std::array::from_fn(|j| cof(j, i) / det))
}

/// c⁰ of the header: the stiffness tensor in the material's axes, from the nine engineering constants.
fn material_tensor() -> T4 {
    let s = [
        [1.0 / E[0], -NU12 / E[0], -NU13 / E[0]],
        [-NU12 / E[0], 1.0 / E[1], -NU23 / E[1]],
        [-NU13 / E[0], -NU23 / E[1], 1.0 / E[2]],
    ];
    let normal = inverse(&s);
    let g = |i: usize, j: usize| match (i.min(j), i.max(j)) {
        (0, 1) => G12,
        (1, 2) => G23,
        _ => G31,
    };
    let mut c = [[[[0.0; 3]; 3]; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            c[i][i][j][j] = normal[i][j];
            if i != j {
                c[i][j][i][j] = g(i, j);
                c[i][j][j][i] = g(i, j);
            }
        }
    }
    c
}

/// `c_pqrs = R_pi R_qj R_rk R_sl c⁰_ijkl`.
fn turned(c0: &T4, r: &M3) -> T4 {
    let mut c = [[[[0.0; 3]; 3]; 3]; 3];
    for (p, q, rr, s) in indices() {
        let mut sum = 0.0;
        for (i, j, k, l) in indices() {
            sum += r[p][i] * r[q][j] * r[rr][k] * r[s][l] * c0[i][j][k][l];
        }
        c[p][q][rr][s] = sum;
    }
    c
}

fn indices() -> impl Iterator<Item = (usize, usize, usize, usize)> {
    (0..81).map(|n| (n / 27, n / 9 % 3, n / 3 % 3, n % 3))
}

/// `R diag(a) Rᵀ`.
fn turned_diagonal(a: [f64; 3], r: &M3) -> M3 {
    std::array::from_fn(|p| std::array::from_fn(|q| (0..3).map(|i| r[p][i] * r[q][i] * a[i]).sum()))
}

/// A stiffness tensor as rumi's 6 × 6 (`σ = C ε` with engineering shear): `C[I][J] = c_ijkl`.
fn voigt(c: &T4) -> [[Stress; 6]; 6] {
    std::array::from_fn(|a| {
        std::array::from_fn(|b| Stress::new(c[PAIRS[a].0][PAIRS[a].1][PAIRS[b].0][PAIRS[b].1]))
    })
}

/// The header's closed form: the displacement, in mm, of the free corner at L along the axis `a`, for
/// the stiffness tensor `c` and the thermal strain `eps_th`, both in the part's axes.
fn free_corner(c: &T4, eps_th: &M3, a: usize) -> [f64; 3] {
    let k: M3 = std::array::from_fn(|i| std::array::from_fn(|j| c[i][a][j][a]));
    let inv = inverse(&k);
    let rhs: [f64; 3] = std::array::from_fn(|i| {
        (0..9)
            .map(|n| c[i][a][n / 3][n % 3] * eps_th[n / 3][n % 3])
            .sum()
    });
    std::array::from_fn(|i| L * (0..3).map(|j| inv[i][j] * rhs[j]).sum::<f64>())
}

/// The orthotropic solid in the frame whose axes are the columns of `r`: nine constants and three
/// expansions in its own axes.
fn orthotropic(r: &M3) -> GeneralMaterial {
    GeneralMaterial {
        stiffness: EngineeringConstants {
            e: E.map(Stress::new),
            nu12: Ratio::new(NU12),
            nu13: Ratio::new(NU13),
            nu23: Ratio::new(NU23),
            g12: Stress::new(G12),
            g23: Stress::new(G23),
            g31: Stress::new(G31),
        }
        .stiffness()
        .expect("physical constants"),
        expansion: Expansion::principal(ALPHA.map(Cte::new)),
        frame: frame(r),
    }
}

/// The same stiffness turned by `r` and given as 21 constants in the part's axes, with the isotropic
/// expansion.
fn anisotropic(r: &M3) -> GeneralMaterial {
    GeneralMaterial {
        stiffness: voigt(&turned(&material_tensor(), r)),
        expansion: Expansion::isotropic(Cte::new(ALPHA_ISO)),
        frame: MaterialFrame::PART,
    }
}

fn pt(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// The header's element: corner 0 at the origin, corner 1 + a at L along the axis a; each coordinate
/// plane's face has its own tag.
fn one_tet() -> VolumeMesh {
    VolumeMesh {
        nodes: vec![
            pt(0.0, 0.0, 0.0),
            pt(L, 0.0, 0.0),
            pt(0.0, L, 0.0),
            pt(0.0, 0.0, L),
        ],
        tets: vec![[0, 1, 2, 3]],
        hexes: Vec::new(),
        wedges: Vec::new(),
        pyramids: Vec::new(),
        regions: vec!["block".to_string()],
        boundary: BTreeMap::from([
            ("x0".to_string(), vec![[0, 3, 2]]),
            ("y0".to_string(), vec![[0, 1, 3]]),
            ("z0".to_string(), vec![[0, 2, 1]]),
            ("far".to_string(), vec![[1, 2, 3]]),
        ]),
        boundary_quads: BTreeMap::new(),
        tet_mids: Vec::new(),
        boundary_mids: BTreeMap::new(),
    }
}

fn plane(axis: Axis, at: f64) -> FacePlane {
    FacePlane {
        axis,
        at: Length::new(at),
    }
}

/// A face held in all three components.
fn clamp(face: FacePlane) -> Vec<(FacePlane, Axis)> {
    [Axis::X, Axis::Y, Axis::Z].map(|c| (face, c)).to_vec()
}

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("runs root");
    root
}

/// The frames of the hand case: the part's own, the two cyclic orders of its axes (a transposed frame
/// swaps them), a turn of 45 degrees about each axis (each reads one shear modulus), and a compound turn
/// that leaves no entry of the stiffness zero.
fn frames() -> Vec<(&'static str, M3)> {
    let quarter = std::f64::consts::FRAC_PI_4;
    let identity = rotation(0, 0.0);
    let cyclic = [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    vec![
        ("the part's axes", identity),
        ("material axes 1, 2, 3 along y, z, x", cyclic),
        ("material axes 1, 2, 3 along z, x, y", mul(&cyclic, &cyclic)),
        ("45 degrees about x", rotation(0, quarter)),
        ("45 degrees about y", rotation(1, quarter)),
        ("45 degrees about z", rotation(2, quarter)),
        (
            "30 degrees about z, then 40 about x, then 25 about y",
            mul(
                &rotation(1, 25_f64.to_radians()),
                &mul(
                    &rotation(0, 40_f64.to_radians()),
                    &rotation(2, 30_f64.to_radians()),
                ),
            ),
        ),
    ]
}

fn show(v: &[f64; 3]) -> String {
    format!("({:.6e}, {:.6e}, {:.6e})", v[0], v[1], v[2])
}

/// ‖a − b‖₂ / ‖b‖₂ of two vectors.
fn rel(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    let diff: f64 = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum();
    let norm: f64 = b.iter().map(|b| b * b).sum();
    (diff / norm).sqrt()
}

/// One element by hand, before any comparison with rumi: CalculiX, given the deck `rumi-ccx` writes,
/// moves the free corner as the header's closed form says, for the nine constants in each frame
/// (`TYPE=ORTHO` with `*ORIENTATION` and `*EXPANSION, TYPE=ORTHO`) and for the same stiffness turned and
/// given as 21 constants in the part's axes (`TYPE=ANISO`), held on each of the three coordinate planes
/// (together they read every one of the 21 constants). This is the check of the constant order, the
/// shear convention and the frame that `inp.rs` derives from the manual.
#[test]
fn one_element_moves_as_the_hand_calculation_says() {
    let runs_root = fresh("anisotropic_one_element");
    let mesh = one_tet();
    let hot = vec![Temperature::new(T_HOT); mesh.nodes.len()];
    let dt = T_HOT - T_REF;
    let c0 = material_tensor();
    let tol = XCHECK_U_REL.ratio().value();
    let mut worst = [0.0_f64; 2];
    for (what, r) in frames() {
        let c = turned(&c0, &r);
        let cases = [
            (
                "ORTHO",
                orthotropic(&r),
                turned_diagonal(ALPHA.map(|a| a * dt), &r),
            ),
            (
                "ANISO",
                anisotropic(&r),
                turned_diagonal([ALPHA_ISO * dt; 3], &r),
            ),
        ];
        for (n, (kind, material, eps_th)) in cases.into_iter().enumerate() {
            let general = BTreeMap::from([("block".to_string(), material)]);
            for (a, axis) in [Axis::X, Axis::Y, Axis::Z].into_iter().enumerate() {
                let case = StaticCase {
                    t_ref: Temperature::new(T_REF),
                    materials: BTreeMap::new(),
                    body_force: [BodyForce::default(); 3],
                    rollers: clamp(plane(axis, 0.0)),
                    mounts: vec![],
                };
                let out = run_static_general(&mesh, &case, &general, &hot, &runs_root)
                    .expect("ccx static run");
                let deck =
                    std::fs::read_to_string(runs_root.join(out.run.as_str()).join("job.inp"))
                        .expect("job.inp");
                // The part's own frame needs no orientation; the stiffness that is orthotropic in its
                // frame goes out as nine constants, the turned one as 21 unless the turn left it
                // orthotropic in the part's axes (a cyclic order of the axes does).
                assert_eq!(
                    deck.contains("*ORIENTATION"),
                    kind == "ORTHO" && what != "the part's axes",
                    "{what}, {kind}"
                );
                assert!(
                    kind == "ANISO" || deck.contains("*ELASTIC, TYPE=ORTHO"),
                    "{what}"
                );
                let want = free_corner(&c, &eps_th, a);
                let got = out.u[1 + a].map(Length::value);
                for (node, u) in out.u.iter().enumerate() {
                    assert!(
                        node == 1 + a || u.iter().all(|c| c.value() == 0.0),
                        "{what}, {kind}: the held corner {node} moved"
                    );
                }
                let off = rel(&got, &want);
                worst[n] = worst[n].max(off);
                println!(
                    "{what}, {kind}, free corner along {axis:?}: CalculiX {} mm, by hand {} \
                     mm, off by {off:.2e}",
                    show(&got),
                    show(&want)
                );
                assert!(
                    off <= tol,
                    "{what}, {kind}, free corner along {axis:?}: {got:?} against {want:?} mm, off by {off} \
                     > {tol}"
                );
            }
        }
    }
    println!(
        "one element against the hand calculation: worst relative error {:.2e} (ORTHO with *ORIENTATION), \
         {:.2e} (ANISO), tolerance {tol:e}",
        worst[0], worst[1]
    );
    // The compound turn is written as 21 constants.
    let general = BTreeMap::from([("block".to_string(), anisotropic(&frames()[6].1))]);
    let model = rumi_ccx::inp::Model {
        t_ref: Temperature::new(T_REF),
        general,
        ..Default::default()
    };
    let deck = rumi_ccx::inp::write_model(&mesh, &model).expect("deck");
    assert!(deck.contains("*ELASTIC, TYPE=ANISO"), "{deck}");
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The mesh a rumi run read: its one upstream mesh run, opened.
fn mesh_of(run: &rumi_jobs::RunId, runs_root: &Path) -> VolumeMesh {
    let manifest = read_json(&runs_root.join(run.as_str()).join("manifest.json"));
    let up = manifest["upstream"].as_array().expect("upstream");
    assert_eq!(up.len(), 1, "one upstream mesh run: {up:?}");
    let dir = runs_root.join(up[0].as_str().expect("upstream id"));
    rumi_mesh_gmsh::open_mesh(&dir).expect("open the mesh run")
}

/// A run's nodal values by node id: `key` of each entry of `nodal.json`.
fn nodal<const N: usize>(
    run: &rumi_jobs::RunId,
    runs_root: &Path,
    n: usize,
    key: &str,
) -> Vec<[f64; N]> {
    let nodal = read_json(&runs_root.join(run.as_str()).join("nodal.json"));
    let mut values = vec![None; n];
    for node in nodal.as_array().expect("nodal.json is an array") {
        let id = node["id"].as_u64().expect("id") as usize;
        let v = &node[key];
        values[id] = Some(std::array::from_fn(|i| {
            if N == 1 { v } else { &v[i] }
                .as_f64()
                .unwrap_or_else(|| panic!("{key} of node {id}"))
        }));
    }
    values
        .into_iter()
        .map(|v| v.expect("every node has a value"))
        .collect()
}

fn two_slab() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step")
}

fn spec(order: ElementOrder) -> MeshSpec {
    MeshSpec {
        size: Length::new(5.0),
        order,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    }
}

/// The compound turn of [`frames`].
fn compound() -> M3 {
    frames().pop().expect("frames").1
}

/// rumi against CalculiX on one mesh: the two-part column of `two_slab.step` (metal 10 × 10 × 30 mm under
/// glass 10 × 10 × 20 mm), its base held in all three components, heated from the stress-free 293.15 K
/// to 300 K at the base and 340 K at the top (rumi's thermal run, its nodal temperatures given to both).
/// The metal is the orthotropic solid in the compound frame (`TYPE=ORTHO` with `*ORIENTATION`), then the
/// same stiffness as 21 constants in the part's axes (`TYPE=ANISO`); the glass is isotropic. Tet4 and
/// Tet10.
#[test]
fn orthotropic_part_in_a_turned_frame_agrees_with_calculix() {
    let runs_root = fresh("anisotropic_cross_check");
    let t_ref = Temperature::new(293.15);
    let ends = [
        (plane(Axis::Z, 0.0), Temperature::new(300.0)),
        (plane(Axis::Z, 50.0), Temperature::new(340.0)),
    ];
    let k: BTreeMap<String, Conductivity> = ["metal", "glass"]
        .map(|region| (region.to_string(), Conductivity::new(1.0)))
        .into();
    let glass = BTreeMap::from([(
        "glass".to_string(),
        ElasticMaterial {
            e: Stress::new(80e9),
            nu: Ratio::new(0.2),
            alpha: Cte::new(7e-6),
        },
    )]);
    let rollers = clamp(plane(Axis::Z, 0.0));
    let tol = XCHECK_U_REL.ratio().value();
    for order in [ElementOrder::Linear, ElementOrder::Quadratic] {
        let thermal = rumi_thermal::run_steady_meshed(
            &two_slab(),
            &spec(order),
            &ends,
            &[],
            &k,
            HeatGeneration::default(),
            &runs_root,
        )
        .expect("rumi thermal run");
        let mesh = mesh_of(&thermal, &runs_root);
        let n = mesh.nodes.len();
        let t: Vec<Temperature> = nodal::<1>(&thermal, &runs_root, n, "T_K")
            .into_iter()
            .map(|[t]| Temperature::new(t))
            .collect();
        for (kind, metal) in [
            ("ORTHO", orthotropic(&compound())),
            ("ANISO", anisotropic(&compound())),
        ] {
            let general = BTreeMap::from([("metal".to_string(), metal)]);
            let input = StaticInput {
                t_ref,
                materials: &glass,
                body_force: [BodyForce::default(); 3],
                rollers: &rollers,
                mounts: &[],
                nodal_stress: false,
            };
            let structural = rumi_structural::run_static(
                &thermal,
                &input,
                &rumi_structural::StaticOptions {
                    general: Some(&general),
                    ..StaticOptions::default()
                },
                &runs_root,
            )
            .expect("rumi structural run");
            let u_rumi = nodal::<3>(&structural, &runs_root, n, "u_mm");
            let case = StaticCase {
                t_ref,
                materials: glass.clone(),
                body_force: [BodyForce::default(); 3],
                rollers: rollers.clone(),
                mounts: vec![],
            };
            let ccx =
                run_static_general(&mesh, &case, &general, &t, &runs_root).expect("ccx static run");
            let deck = std::fs::read_to_string(runs_root.join(ccx.run.as_str()).join("job.inp"))
                .expect("job.inp");
            assert!(deck.contains(&format!("*ELASTIC, TYPE={kind}")), "{kind}");
            assert_eq!(deck.contains("*ORIENTATION"), kind == "ORTHO");
            let (mut diff, mut norm, mut largest) = (0.0, 0.0, 0.0_f64);
            for (a, b) in u_rumi.iter().zip(&ccx.u) {
                for i in 0..3 {
                    diff += (a[i] - b[i].value()).powi(2);
                    norm += b[i].value().powi(2);
                    largest = largest.max(b[i].value().abs());
                }
            }
            let du = (diff / norm).sqrt();
            println!(
                "{order:?}, metal as {kind}: {n} nodes, largest |u| {largest:.4e} mm, relative L2 |du| \
                 {du:.3e} (tolerance {tol:e})"
            );
            assert!(du <= tol, "{order:?}, {kind}: relative L2 du {du} > {tol}");
        }
    }
}

/// rumi against CalculiX on one Tet4 mesh of the same column, its ends held at 300 K and 340 K and its
/// sides insulated: the metal conducts with principal values 40, 15 and 4 W/(m·K) in the compound frame
/// (`*CONDUCTIVITY, TYPE=ORTHO` with `*ORIENTATION`), so `K_zx` and `K_zy` are not zero and the field
/// is three-dimensional; the glass is isotropic.
#[test]
fn conductivity_tensor_in_a_turned_frame_agrees_with_calculix() {
    let runs_root = fresh("anisotropic_conduction");
    let fixed = [
        (plane(Axis::Z, 0.0), Temperature::new(300.0)),
        (plane(Axis::Z, 50.0), Temperature::new(340.0)),
    ];
    let glass = BTreeMap::from([("glass".to_string(), Conductivity::new(1.0))]);
    let tensors = BTreeMap::from([(
        "metal".to_string(),
        ConductivityTensor::principal([40.0, 15.0, 4.0].map(Conductivity::new), frame(&compound())),
    )]);
    let loads = SteadyLoads {
        fixed: &fixed,
        fixed_faces: &[],
        convection: &[],
        flux: &[],
        power: &[],
        k: &glass,
        q: HeatGeneration::default(),
        source: None,
    };
    let thermal = rumi_thermal::run_steady_meshed_general(
        &two_slab(),
        &spec(ElementOrder::Linear),
        &loads,
        ExportDetail::Faces,
        &tensors,
        &runs_root,
    )
    .expect("rumi thermal run");
    let mesh = mesh_of(&thermal, &runs_root);
    let n = mesh.nodes.len();
    let t_rumi = nodal::<1>(&thermal, &runs_root, n, "T_K");
    let case = ThermalCase {
        fixed: fixed.to_vec(),
        convection: Vec::new(),
        k: glass.clone(),
    };
    let ccx = run_thermal_general(&mesh, &case, &tensors, &runs_root).expect("ccx thermal run");
    let deck =
        std::fs::read_to_string(runs_root.join(ccx.run.as_str()).join("job.inp")).expect("job.inp");
    assert!(deck.contains("*CONDUCTIVITY, TYPE=ORTHO") && deck.contains("*ORIENTATION"));
    // How far the field is from the one-dimensional one an isotropic metal of any conductivity would
    // give (T a function of z alone): the spread of T over the nodes of the interface z = 30 mm.
    let on_plane = rumi_core::tolerance::COINCIDENT.length().value();
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for (p, [t]) in mesh.nodes.iter().zip(&t_rumi) {
        if (p.z.value() - 30.0).abs() <= on_plane {
            low = low.min(*t);
            high = high.max(*t);
        }
    }
    let dt = t_rumi
        .iter()
        .zip(&ccx.temperature)
        .map(|([a], b)| (a - b.value()).abs())
        .fold(0.0, f64::max);
    let tol = XCHECK_T.kelvin().value();
    println!(
        "conduction, metal as ORTHO in the compound frame: {n} Tet4 nodes, T across the interface z = 30 mm \
         spans {:.3} K, max |dT| {dt:.3e} K (tolerance {tol:e})",
        high - low
    );
    assert!(
        high - low > 100.0 * tol,
        "the turned tensor made no three-dimensional field: {low} K to {high} K"
    );
    assert!(dt <= tol, "max |dT| {dt} K > {tol} K");
}
