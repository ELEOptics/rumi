//! Spec E4-13 (row AW): one triplet lens solved on the hex mesh lands within R9's band of its Tet10 value.
//!
//! oracle: metamorphic R9's band (roadmap R9): on each face the hex run at `h / 2` differs from the Tet10 value
//! extrapolated from `h` and `h / 2` (Richardson, order 2) by at most the band: twice the larger of the hex run's own
//! change under the halving and the Tet10 run's own change under its last halving (ADR-0086, the user 2026-12-19,
//! "Widen by a stated rule": the Tet10 run's change is only an estimate of the reference's own error, so it takes the
//! factor too; until then the larger of twice the hex change and the Tet10 change, R17's rule, the user 2026-12-08: a
//! run that barely changes otherwise gets a band below the reference's own error; applied to R9 by the user
//! 2026-12-10, "Your R17 rule (Recommended)"). The Tet10 runs are `rumi_mesh_inhouse::mesh_parts` then `promote` on the same `CappedDisc`; both are
//! solved with `rumi_fem` (`run_static` refuses hexes until row AX). `solve_conduction` solves a Tet10 mesh as Tet4
//! on its corners (ADR-0024), so the thermal reference is in effect Tet4; the elastic one is Tet10.

mod tolerances;

use std::collections::{BTreeMap, BTreeSet};

use rumi_core::units::{Length, Point3};
use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Ratio, Stress, Temperature};
use rumi_fem::{ElasticMaterial, Loads, solve_conduction, solve_elastic};
use rumi_mesh::{Axis, VolumeMesh};
use rumi_mesh_inhouse::axi::{Sizes, mesh_capped_disc};
use rumi_parts::{CapFace, CappedDisc, Frame, PartSpec, Profile, axis_frame};
use rumi_validate::BrepChecks;
use tolerances::axi::BAND_FACTOR;

fn mm(v: f64) -> Length {
    Length::new(v)
}

/// The triplet's second lens (`fixtures/step/triplet.py`, `LENSES[1]`): rim 6.526 mm, vertices at 8.202 and
/// 11.507 mm, front a sphere of radius 25 mm to 5.5 mm (then the seat), back a sphere of radius -25 mm to the rim.
fn lens() -> CappedDisc {
    let (rim, zb, zt, rb, ab, rt) = (6.526, 8.202, 11.507, 25.0, 5.5, 25.0);
    CappedDisc {
        name: "lens".into(),
        frame: Frame {
            origin: Point3 {
                x: mm(0.0),
                y: mm(0.0),
                z: mm(zb),
            },
            ..axis_frame()
        },
        radius: mm(rim),
        thickness: mm(zt - zb),
        front: CapFace {
            profile: Profile::Sphere { radius: mm(rb) },
            cap_radius: Some(mm(ab)),
        },
        back: CapFace {
            profile: Profile::Sphere { radius: mm(-rt) },
            cap_radius: None,
        },
        front_tag: Some("opt:2".into()),
        back_tag: Some("opt:3".into()),
    }
}

const FRONT: &str = "opt:2";
const BACK: &str = "opt:3";
const SEAT: &str = "lens:seat0";
const RIM: &str = "lens:rim";

fn tags(mesh: &VolumeMesh) -> BTreeSet<String> {
    mesh.boundary
        .keys()
        .chain(mesh.boundary_quads.keys())
        .cloned()
        .collect()
}

/// Every node of `tag`'s faces: corners and, on a Tet10 mesh, the Tri6 mid-edge nodes (a face held by its corners
/// alone is not held).
fn nodes_of(mesh: &VolumeMesh, tag: &str) -> BTreeSet<usize> {
    let t = mesh
        .boundary
        .get(tag)
        .into_iter()
        .flatten()
        .flat_map(|f| f.to_vec());
    let q = mesh
        .boundary_quads
        .get(tag)
        .into_iter()
        .flatten()
        .flat_map(|f| f.to_vec());
    let mids = mesh
        .boundary_mids
        .get(tag)
        .into_iter()
        .flatten()
        .flat_map(|f| f.to_vec());
    t.chain(q).chain(mids).collect()
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn tri_area(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let (u, v) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
}

/// The area-weighted mean of the nodal field `f` over `tag`: a Tri6 by its mid-edge values (the exact mean of a
/// quadratic on a flat triangle), a Tri3 by its corners, a quad by its four corners' mean times its area (exact for a bilinear field on a
/// parallelogram).
fn mean(mesh: &VolumeMesh, tag: &str, f: &dyn Fn(usize) -> f64) -> f64 {
    let at = |i: usize| xyz(mesh.nodes[i]);
    let (mut sum, mut area) = (0.0, 0.0);
    let mids = mesh.boundary_mids.get(tag);
    for (k, t) in mesh.boundary.get(tag).into_iter().flatten().enumerate() {
        let a = tri_area(at(t[0]), at(t[1]), at(t[2]));
        let ends = mids.map_or(*t, |m| m[k]);
        sum += a * ends.iter().map(|&n| f(n)).sum::<f64>() / 3.0;
        area += a;
    }
    for q in mesh.boundary_quads.get(tag).into_iter().flatten() {
        let a = tri_area(at(q[0]), at(q[1]), at(q[2])) + tri_area(at(q[0]), at(q[2]), at(q[3]));
        sum += a * q.iter().map(|&n| f(n)).sum::<f64>() / 4.0;
        area += a;
    }
    sum / area
}

/// The scalars of one run: the mean temperature on the two caps (the rim held at 310 K, a uniform source of
/// 1 MW/m^3, every other face insulated), then the mean `u_z` on both from that field (aluminium-like,
/// stress-free at 310 K, the rim held in `z`, the node of the seat's outer circle with the largest `x` held in `x`
/// and `y` and the one with the smallest `x` in `y`: statically determinate, so no reaction from them). The held rim meets the
/// free seat at 90 degrees and the free back cap at about 105, where the field goes as about `r^0.86`; the free seat
/// meets the free front cap at about 193 degrees (`r^0.93`). A cap mean so converges at about order 1.7: Richardson at
/// order 2 misplaces the Tet value by about a quarter of its change, which the band (no narrower than that change)
/// covers. A cap
/// held next to the free seat (the first problem) is far worse: `r^0.47` at that 193-degree corner.
fn scalars(mesh: &VolumeMesh) -> [f64; 4] {
    let cells = mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len();
    let fixed: BTreeMap<usize, Temperature> = nodes_of(mesh, RIM)
        .into_iter()
        .map(|n| (n, Temperature::new(310.0)))
        .collect();
    let k = vec![Conductivity::new(1.0); cells];
    let source = vec![HeatGeneration::new(1e6); mesh.nodes.len()];
    let heat = solve_conduction(mesh, &k, &source, &fixed).expect("conduction");
    let t = |n: usize| heat.temperature[n].value();

    // The seat's outer circle: the seat's and the rim's shared nodes.
    let edge: Vec<usize> = nodes_of(mesh, SEAT)
        .intersection(&nodes_of(mesh, RIM))
        .copied()
        .collect();
    let x = |n: usize| mesh.nodes[n].x.value();
    let east = *edge
        .iter()
        .max_by(|a, b| x(**a).total_cmp(&x(**b)))
        .expect("an edge node");
    let west = *edge
        .iter()
        .min_by(|a, b| x(**a).total_cmp(&x(**b)))
        .expect("an edge node");
    let zero = Length::new(0.0);
    let mut held: Vec<(usize, Axis, Length)> = nodes_of(mesh, RIM)
        .into_iter()
        .map(|n| (n, Axis::Z, zero))
        .collect();
    held.extend([
        (east, Axis::X, zero),
        (east, Axis::Y, zero),
        (west, Axis::Y, zero),
    ]);
    let material = vec![
        ElasticMaterial {
            e: Stress::new(70e9),
            nu: Ratio::new(0.33),
            alpha: Cte::new(23e-6)
        };
        cells
    ];
    let body = vec![[BodyForce::new(0.0); 3]; mesh.nodes.len()];
    let loads = Loads {
        temperature: &heat.temperature,
        t_ref: Temperature::new(310.0),
        body_force: &body,
    };
    let u = solve_elastic(mesh, &material, &loads, &held).expect("elastic");
    let uz = |n: usize| u[n][2].value();
    [
        mean(mesh, FRONT, &t),
        mean(mesh, BACK, &t),
        mean(mesh, FRONT, &uz),
        mean(mesh, BACK, &uz),
    ]
}

/// Given the lens meshed as hexes at 1 and 0.5 mm and as Tet10 at 1 and 0.5 mm; when each is solved; then the
/// hex mesh's tags are the Tet10 mesh's, and each scalar of the finer hex run is within R9's band of the Tet10
/// value extrapolated from its two runs: twice the larger of the hex run's change and the Tet10 run's change.
#[test]
fn one_lens_is_within_r9s_band_of_tet10() {
    let disc = lens();
    let part = PartSpec::CappedDisc(disc.clone())
        .build(BrepChecks)
        .expect("the lens");
    let hex = |h: f64| {
        mesh_capped_disc(
            &disc,
            &Sizes {
                max_edge: mm(h),
                sectors: None,
            },
        )
        .expect("hex mesh")
    };
    let tet10 = |h: f64| {
        let tet4 =
            rumi_mesh_inhouse::mesh_parts(std::slice::from_ref(&part), mm(h)).expect("tet4 mesh");
        rumi_mesh_inhouse::promote(&tet4, std::slice::from_ref(&part)).expect("tet10 mesh")
    };
    let (hex1, hex2, tet1, tet2) = (hex(1.0), hex(0.5), tet10(1.0), tet10(0.5));
    assert_eq!(
        tags(&hex1),
        tags(&tet1),
        "the hex mesh's tags are mesh_parts'"
    );
    let (h1, h2, t1, t2) = (
        scalars(&hex1),
        scalars(&hex2),
        scalars(&tet1),
        scalars(&tet2),
    );
    let names = ["T front", "T back", "u_z front", "u_z back"];
    for i in 0..4 {
        let tet = t2[i] + (t2[i] - t1[i]) / 3.0;
        let band = BAND_FACTOR * (h2[i] - h1[i]).abs().max((t2[i] - t1[i]).abs());
        let off = (h2[i] - tet).abs();
        println!(
            "{}: hex {} -> {}, tet10 {} -> {} (extrapolated {tet}), off {off}, band {band}",
            names[i], h1[i], h2[i], t1[i], t2[i]
        );
        assert!(
            off <= band,
            "{}: the hex run {} is {off} from the Tet10 value {tet}, past the band {band}",
            names[i],
            h2[i]
        );
    }
}
