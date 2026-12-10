//! Roadmap row `own-meshers` (R17), backlog E4-10, ADR-0064: the in-house Tet10 mesh of a part from parameters.
//!
//! oracle: property `rumi-validate` checkers, ADR-0024's node order, mid-edge nodes on their closed-form surface
//! oracle: closed-form volume of a capped disc (two sphere caps and a cylinder)

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::path::PathBuf;

use rumi_core::Error;
use rumi_core::units::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{Order, mesh_parts, mesh_parts_run, open_mesh, promote};
use rumi_parts::{CapFace, CappedDisc, Part, PartSpec, Profile, Ring, axis_frame};
use rumi_validate::{BrepChecks, Check, Validate};

mod tolerances;
use tolerances::{MID_EQUIDISTANT_MM, ON_SURFACE_MM, VOLUME_SUM_REL};

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

/// The capped disc of these tests, in mm: radius 2, 1 thick on the axis, both faces convex spheres of radius 5
/// out to the rim. Small, so that the size asked for (0.5 mm and under), not the chord (0.01 mm: edges of
/// `sqrt(8 R s)` = 0.63 mm on a radius of 5) or the angle (0.3 rad: 1.5 mm), sets the edges on its spheres.
const RADIUS: f64 = 2.0;
const THICKNESS: f64 = 1.0;
const SPHERE_RADIUS: f64 = 5.0;

fn capped() -> Part {
    PartSpec::CappedDisc(CappedDisc {
        name: "capped".into(),
        frame: axis_frame(),
        radius: mm(RADIUS),
        thickness: mm(THICKNESS),
        front: CapFace {
            profile: Profile::Sphere {
                radius: mm(SPHERE_RADIUS),
            },
            cap_radius: None,
        },
        back: CapFace {
            profile: Profile::Sphere {
                radius: mm(-SPHERE_RADIUS),
            },
            cap_radius: None,
        },
        front_tag: Some("opt:1".into()),
        back_tag: Some("opt:2".into()),
    })
    .build(BrepChecks)
    .expect("the capped disc builds")
}

/// The capped disc's volume in closed form, mm^3: a cylinder of the rim's length and two sphere caps of height `s`
/// (the sag at the rim), each `pi s^2 (3 R - s) / 3`.
fn capped_volume() -> f64 {
    let (a, r) = (RADIUS, SPHERE_RADIUS);
    let s = r - (r * r - a * a).sqrt();
    PI * a * a * (THICKNESS - 2.0 * s) + 2.0 * PI * s * s * (3.0 * r - s) / 3.0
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

/// The summed volume of the mesh's tets by their corners, in mm^3.
fn corner_volume(m: &VolumeMesh) -> f64 {
    m.tets
        .iter()
        .map(|t| {
            let [a, b, c, d] = t.map(|i| xyz(m.nodes[i]));
            let e = |p: [f64; 3]| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
            let (u, v, w) = (e(b), e(c), e(d));
            (u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
                + u[2] * (v[0] * w[1] - v[1] * w[0]))
                / 6.0
        })
        .sum()
}

/// Given the capped disc meshed in-house at 0.5 mm; when promoted to Tet10; then every mesh checker passes, the
/// corner nodes and tets are the Tet4 mesh's, each edge has one mid-edge node shared by every tet and boundary
/// triangle of that edge in VTK order, every mid-edge node is equidistant from its edge's two corners (`MID_EQUIDISTANT_MM`), and every
/// mid-edge node of a cap face lies on its sphere and of the rim on its cylinder, within `ON_SURFACE_MM`.
/// oracle: property `rumi-validate` checkers and ADR-0024's order; closed form `|p - c| = R` of a sphere and
/// `x^2 + y^2 = a^2` of a cylinder about `z`
#[test]
fn a_promoted_capped_disc_has_its_mid_edge_nodes_on_its_faces() {
    let part = capped();
    let linear = mesh_parts(std::slice::from_ref(&part), mm(0.5)).expect("the capped disc meshes");
    let m = promote(&linear, std::slice::from_ref(&part)).expect("the capped disc promotes");

    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    for check in Check::ALL {
        assert!(report.ran().contains(&check), "{check} did not run");
    }
    assert!(m.nodes[..linear.nodes.len()] == linear.nodes[..]);
    assert_eq!(m.tets, linear.tets);
    assert_eq!(m.boundary, linear.boundary);
    assert_eq!(m.tet_mids.len(), m.tets.len());

    // One mid-edge node per edge, in VTK order: edges 0-1, 1-2, 2-0, 0-3, 1-3, 2-3 of a tet, 0-1, 1-2, 2-0 of a
    // triangle (ADR-0024).
    let key = |a: usize, b: usize| (a.min(b), a.max(b));
    let mut mid_of: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (t, mids) in m.tets.iter().zip(&m.tet_mids) {
        for (k, [a, b]) in [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]]
            .into_iter()
            .enumerate()
        {
            assert!(mids[k] >= linear.nodes.len(), "a mid-edge node is a corner");
            let id = *mid_of.entry(key(t[a], t[b])).or_insert(mids[k]);
            assert_eq!(
                id,
                mids[k],
                "edge {:?} has two mid-edge nodes",
                (t[a], t[b])
            );
        }
    }
    assert_eq!(
        mid_of.values().collect::<BTreeSet<_>>().len(),
        mid_of.len(),
        "two edges share a mid-edge node"
    );
    assert_eq!(m.nodes.len(), linear.nodes.len() + mid_of.len());
    for (tag, tris) in &m.boundary {
        for (t, mids) in tris.iter().zip(&m.boundary_mids[tag]) {
            for (k, [a, b]) in [[0, 1], [1, 2], [2, 0]].into_iter().enumerate() {
                assert_eq!(mids[k], mid_of[&key(t[a], t[b])], "{tag}");
            }
        }
    }

    // A mid-edge node is as far from one corner of its edge as from the other: the midpoint is, and so is the
    // nearest point of a circle, a cylinder or a sphere to the midpoint of one of its chords.
    let far = |a: usize, b: usize| {
        let (p, q) = (xyz(m.nodes[a]), xyz(m.nodes[b]));
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
    };
    for (&(a, b), &id) in &mid_of {
        assert!(
            (far(a, id) - far(b, id)).abs() <= MID_EQUIDISTANT_MM,
            "mid-edge node {id} is {} mm from node {a} and {} mm from node {b}",
            far(a, id),
            far(b, id)
        );
    }

    // The front sphere's centre is at z = R, the back's at z = thickness - R; the rim is about z.
    let sphere = |centre_z: f64| {
        move |p: [f64; 3]| {
            ((p[0] * p[0] + p[1] * p[1] + (p[2] - centre_z).powi(2)).sqrt() - SPHERE_RADIUS).abs()
        }
    };
    let rim = |p: [f64; 3]| ((p[0] * p[0] + p[1] * p[1]).sqrt() - RADIUS).abs();
    let mut worst = 0.0_f64;
    let mut count = 0;
    let mut check = |tag: &str, off: &dyn Fn([f64; 3]) -> f64| {
        for id in m.boundary_mids[tag].iter().flatten() {
            let d = off(xyz(m.nodes[*id]));
            worst = worst.max(d);
            count += 1;
            assert!(
                d <= ON_SURFACE_MM,
                "{tag}: mid-edge node {id} is {d} mm off"
            );
        }
    };
    check("opt:1", &sphere(SPHERE_RADIUS));
    check("opt:2", &sphere(THICKNESS - SPHERE_RADIUS));
    check("capped:rim", &rim);
    println!(
        "capped disc 0.5 mm: {} corner nodes, {} mid-edge nodes, {count} on curved faces, worst {worst:e} mm off",
        linear.nodes.len(),
        mid_of.len()
    );
}

/// Given the capped disc meshed at 0.5 mm and at 0.25 mm, each as Tet4 and promoted; when the enclosed volume is
/// compared with the closed form; then the Tet10 volume is nearer at both sizes, and the halving shrinks the
/// Tet10 error by a larger factor than the Tet4 error (flat facets are second order in the edge, quadratic
/// facets fourth). A Tet4 mesh's enclosed volume is the sum of its tets'.
/// oracle: closed-form volume of two sphere caps and a cylinder
#[test]
fn a_promoted_capped_disc_nears_its_volume_faster_than_tet4() {
    let part = capped();
    let exact = capped_volume();
    let mut errors = Vec::new();
    for h in [0.5, 0.25] {
        let linear =
            mesh_parts(std::slice::from_ref(&part), mm(h)).expect("the capped disc meshes");
        let quadratic =
            promote(&linear, std::slice::from_ref(&part)).expect("the capped disc promotes");
        let v4 = enclosed_volume(&linear, false);
        assert!(
            (v4 - corner_volume(&linear)).abs() <= VOLUME_SUM_REL * exact,
            "the boundary integral of a Tet4 mesh is not the sum of its tets: {v4} vs {}",
            corner_volume(&linear)
        );
        let v10 = enclosed_volume(&quadratic, true);
        let (e4, e10) = ((v4 - exact).abs() / exact, (v10 - exact).abs() / exact);
        println!(
            "capped disc {h} mm: {} tets, closed form {exact:.9} mm^3, Tet4 {v4:.9} (relative error {e4:.3e}), Tet10 {v10:.9} ({e10:.3e})",
            linear.tets.len()
        );
        assert!(
            e10 < e4,
            "{h} mm: Tet10 {e10:e} is not nearer than Tet4 {e4:e}"
        );
        errors.push((e4, e10));
    }
    let (gain4, gain10) = (errors[0].0 / errors[1].0, errors[0].1 / errors[1].1);
    println!("one halving divides the Tet4 error by {gain4:.2} and the Tet10 error by {gain10:.2}");
    assert!(
        gain10 > gain4,
        "one halving divides the Tet10 error by {gain10}, the Tet4 error by {gain4}"
    );
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Given a spacer's parameters at 1 mm; when `mesh_parts_run` runs it as Tet4 and as Tet10; then the two are
/// different runs, the Tet10 mesh has mid-edge nodes and reads back from its run as it was written, and the
/// Tet4 run's `tags.json` has no `tet_mids` key (a Tet4 run's files are what they were before Tet10).
/// oracle: metamorphic write then read is the identity; spec E4-18 (run files)
#[test]
fn a_quadratic_run_reads_back_with_its_mid_edge_nodes() {
    let spec = PartSpec::Spacer(Ring {
        name: "spacer".into(),
        frame: axis_frame(),
        inner_radius: mm(9.0),
        outer_radius: mm(12.0),
        length: mm(2.5),
    });
    let root = scratch("a_quadratic_run_reads_back_with_its_mid_edge_nodes");
    let (linear_run, linear) =
        mesh_parts_run(std::slice::from_ref(&spec), mm(1.0), Order::Linear, &root).expect("Tet4");
    let (run, mesh) = mesh_parts_run(
        std::slice::from_ref(&spec),
        mm(1.0),
        Order::Quadratic,
        &root,
    )
    .expect("Tet10");
    assert_ne!(run.id, linear_run.id);
    assert!(linear.tet_mids.is_empty() && linear.boundary_mids.is_empty());
    assert_eq!(mesh.tet_mids.len(), mesh.tets.len());
    assert_eq!(mesh.tets, linear.tets);
    assert!(mesh.validate().is_pass(), "{}", mesh.validate());
    assert!(open_mesh(&run.dir).expect("the Tet10 run opens") == mesh);
    let tags = |dir: &std::path::Path| std::fs::read_to_string(dir.join("tags.json")).unwrap();
    assert!(tags(&run.dir).contains("\"tet_mids\""));
    assert!(tags(&run.dir).contains("\"boundary_mids\""));
    assert!(
        !tags(&linear_run.dir).contains("mids"),
        "a Tet4 run names mid-edge nodes"
    );
}

/// Given a ring (inner radius 2 mm) and one thin tet on its bore: three corners on the bore, the fourth 0.05 mm
/// behind the chord of an edge that spans 70 degrees, so the edge's mid node, put on the bore 0.36 mm from the
/// chord, passes through the tet; when promoted; then `Failed` `tet10` naming `det J`, not a straightened
/// element.
/// oracle: spec E4-18 and ADR-0064 (an element a curved mid-edge node inverts is refused)
#[test]
fn a_tet_its_curved_edge_folds_is_refused() {
    let part = PartSpec::Spacer(Ring {
        name: "ring".into(),
        frame: axis_frame(),
        inner_radius: mm(2.0),
        outer_radius: mm(4.0),
        length: mm(1.0),
    })
    .build(BrepChecks)
    .expect("the ring builds");
    let on_bore = |deg: f64, r: f64, z: f64| {
        let a = deg.to_radians();
        Point3 {
            x: mm(r * a.cos()),
            y: mm(r * a.sin()),
            z: mm(z),
        }
    };
    let chord = 2.0 * 35.0_f64.to_radians().cos();
    let mesh = VolumeMesh {
        nodes: vec![
            on_bore(100.0, 2.0, 0.3),
            on_bore(170.0, 2.0, 0.3),
            on_bore(135.0, 2.0, 0.7),
            on_bore(135.0, chord + 0.05, 0.4),
        ],
        tets: vec![[0, 1, 2, 3]],
        regions: vec!["ring".into()],
        boundary: [("ring:inner".to_string(), vec![[0, 1, 2]])].into(),
        ..Default::default()
    };
    match promote(&mesh, std::slice::from_ref(&part)) {
        Err(Error::Failed {
            what: "tet10",
            detail,
        }) => assert!(detail.contains("det J"), "{detail}"),
        other => panic!("expected tet10, got {:?}", other.map(|m| m.nodes.len())),
    }
}

/// Given a spacer and a retainer (two rings, the retainer on the spacer's end); when `mesh_parts_run` runs them
/// as Tet10; then a run whose mesh passes every mesh check with ten nodes a tet, every mid-edge node of a boundary
/// triangle is on the closed form of its face within `ON_SURFACE_MM` (bores r = 9, outsides r = 12, free ends
/// z = 0 and 5 mm; the ends that meet are bonded, so no boundary triangle carries their tags), and `promote` given
/// the Tet4 mesh of both parts makes the same mesh: a Tet10 of more than one part is offered (ADR-0070).
/// oracle: closed forms `x^2 + y^2 = r^2` of a cylinder about `z` and `z = c` of a plane; property `rumi-validate`
/// checkers; spec E4-18 and ADR-0064, ADR-0070
#[test]
fn a_quadratic_mesh_of_two_parts_is_tet10() {
    let root =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a_quadratic_mesh_of_two_parts_is_tet10");
    let _ = std::fs::remove_dir_all(&root);
    let ring = |name: &str, z: f64| Ring {
        name: name.into(),
        frame: rumi_parts::Frame {
            origin: Point3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(z),
            },
            ..axis_frame()
        },
        inner_radius: mm(9.0),
        outer_radius: mm(12.0),
        length: mm(2.5),
    };
    let specs = [
        PartSpec::Spacer(ring("spacer", 0.0)),
        PartSpec::Retainer(ring("retainer", 2.5)),
    ];
    let (run, m) =
        mesh_parts_run(&specs, mm(1.0), Order::Quadratic, &root).expect("Tet10 of two parts");
    assert!(run.dir.join("mesh.vtk").exists());
    let report = m.validate();
    assert!(
        report.is_pass() && Check::ALL.iter().all(|c| report.ran().contains(c)),
        "{report}"
    );
    assert_eq!(m.tet_mids.len(), m.tets.len());
    let off = |tag: &str, q: [f64; 3]| {
        let r = (q[0] * q[0] + q[1] * q[1]).sqrt();
        match tag {
            "spacer:inner" | "retainer:inner" => (r - 9.0).abs(),
            "spacer:outer" | "retainer:outer" => (r - 12.0).abs(),
            "spacer:end0" => q[2].abs(),
            "retainer:end1" => (q[2] - 5.0).abs(),
            other => panic!("unexpected boundary face {other}"),
        }
    };
    let mut worst = 0.0_f64;
    for (tag, mids) in &m.boundary_mids {
        for &id in mids.iter().flatten() {
            worst = worst.max(off(tag, xyz(m.nodes[id])));
        }
    }
    println!(
        "spacer and retainer Tet10 1 mm: {} nodes, {} tets, worst boundary mid-edge node {worst:e} mm off its face",
        m.nodes.len(),
        m.tets.len()
    );
    assert!(worst <= ON_SURFACE_MM, "{worst} mm");
    let parts: Vec<Part> = specs
        .iter()
        .map(|s| s.build(BrepChecks).expect("each ring builds"))
        .collect();
    let linear = mesh_parts(&parts, mm(1.0)).expect("the Tet4 mesh");
    let promoted = promote(&linear, &parts).expect("promote takes both parts");
    assert!(promoted == m, "promote and the run differ");
}
