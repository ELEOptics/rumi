//! Spec E4-13 (row AW): `mesh_capped_disc` meshes a capped disc's half-section as structured quads and revolves
//! them into Hex8 with Wedge6 on the axis, on the part's tags.
//!
//! oracle: closed-form the triplet's three lenses (`fixtures/step/triplet.py`, `LENSES`) as capped discs: every
//! boundary node on its sphere, plane or cylinder; the volume and each tag's area against the solid's closed forms
//! (spherical caps, annuli, a cylinder) within the chord bound (`tests/tolerances.rs`); a flat disc's cell counts.

mod tolerances;

use std::collections::BTreeSet;
use std::f64::consts::PI;

use rumi_core::units::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::axi::{Error, Sizes, mesh_capped_disc};
use rumi_parts::{CapFace, CappedDisc, Frame, Profile, axis_frame};
use rumi_validate::validate_cells;
use tolerances::axi::{CHORD_FACTOR, ON_SURFACE_MM, VOLUME_SUM_REL};

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn at_z(z: f64) -> Frame {
    Frame {
        origin: Point3 {
            x: mm(0.0),
            y: mm(0.0),
            z: mm(z),
        },
        ..axis_frame()
    }
}

fn sizes(h: f64) -> Sizes {
    Sizes {
        max_edge: mm(h),
        sectors: None,
    }
}

/// One cap of a lens in its own frame: vertex height `v`, signed radius `r` (`None` flat), reaching `c`.
#[derive(Clone, Copy)]
struct Cap {
    v: f64,
    r: Option<f64>,
    c: f64,
}

impl Cap {
    /// The cap's height at radius `x <= c`.
    fn z(self, x: f64) -> f64 {
        match self.r {
            None => self.v,
            Some(r) => self.v + r - r.signum() * (r * r - x * x).sqrt(),
        }
    }
    /// The cap's area to `c`: `2 pi |R| s` with `s` its sag, or `pi c^2` flat.
    fn area(self) -> f64 {
        match self.r {
            None => PI * self.c * self.c,
            Some(r) => 2.0 * PI * r.abs() * (r.abs() - (r * r - self.c * self.c).sqrt()),
        }
    }
    /// `int_0^c 2 pi x z(x) dx`, the volume under the cap down to `z = 0` over its disc of radius `c`.
    fn moment(self) -> f64 {
        match self.r {
            None => PI * self.c * self.c * self.v,
            Some(r) => {
                PI * self.c * self.c * (self.v + r)
                    - r.signum() * 2.0 * PI / 3.0
                        * (r.abs().powi(3) - (r * r - self.c * self.c).powf(1.5))
            }
        }
    }
}

/// A lens as the capped disc and the closed forms of its faces.
struct Lens {
    disc: CappedDisc,
    rim: f64,
    front: Cap,
    back: Cap,
}

impl Lens {
    /// `triplet.py`'s lens `(rim, zb, zt, rb, ab, rt)`: front a sphere of radius `rb` to `ab` (then a seat), back a
    /// sphere of radius `-rt` to the rim; in its own frame, from `z = 0`.
    fn triplet(k: usize, (rim, zb, zt, rb, ab, rt): (f64, f64, f64, f64, f64, f64)) -> Self {
        let t = zt - zb;
        let disc = CappedDisc {
            name: format!("lens{k}"),
            frame: at_z(zb),
            radius: mm(rim),
            thickness: mm(t),
            front: CapFace {
                profile: Profile::Sphere { radius: mm(rb) },
                cap_radius: Some(mm(ab)),
            },
            back: CapFace {
                profile: Profile::Sphere { radius: mm(-rt) },
                cap_radius: None,
            },
            front_tag: Some(format!("opt:{}", 2 * k)),
            back_tag: Some(format!("opt:{}", 2 * k + 1)),
        };
        Lens {
            disc,
            rim,
            front: Cap {
                v: 0.0,
                r: Some(rb),
                c: ab,
            },
            back: Cap {
                v: t,
                r: Some(-rt),
                c: rim,
            },
        }
    }

    fn origin_z(&self) -> f64 {
        self.disc.frame.origin.z.value()
    }

    /// The closed-form volume: under the back cap less under the front boundary (cap, then seat).
    fn volume(&self) -> f64 {
        let seat = self.front.z(self.front.c);
        self.back.moment()
            - self.front.moment()
            - PI * (self.rim * self.rim - self.front.c * self.front.c) * seat
    }
}

const LENSES: [(f64, f64, f64, f64, f64, f64); 3] = [
    (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
    (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
    (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
];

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

/// Every boundary face of `tag` as triangles (a quad split on its 0-2 diagonal), corner positions.
fn triangles(mesh: &VolumeMesh, tag: &str) -> Vec<[[f64; 3]; 3]> {
    let at = |i: usize| xyz(mesh.nodes[i]);
    let tris = mesh
        .boundary
        .get(tag)
        .into_iter()
        .flatten()
        .map(|t| [at(t[0]), at(t[1]), at(t[2])]);
    let quads = mesh
        .boundary_quads
        .get(tag)
        .into_iter()
        .flatten()
        .flat_map(|q| {
            [
                [at(q[0]), at(q[1]), at(q[2])],
                [at(q[0]), at(q[2]), at(q[3])],
            ]
        });
    tris.chain(quads).collect()
}

fn area(mesh: &VolumeMesh, tag: &str) -> f64 {
    triangles(mesh, tag)
        .iter()
        .map(|[a, b, c]| norm(cross(sub(*b, *a), sub(*c, *a))) / 2.0)
        .sum()
}

/// The volume the tagged boundary encloses (divergence theorem over the outward triangles): positive only when
/// every face is wound outward.
fn enclosed(mesh: &VolumeMesh) -> f64 {
    let tags: BTreeSet<&String> = mesh
        .boundary
        .keys()
        .chain(mesh.boundary_quads.keys())
        .collect();
    tags.iter()
        .flat_map(|t| triangles(mesh, t))
        .map(|[a, b, c]| {
            let n = cross(b, c);
            (a[0] * n[0] + a[1] * n[1] + a[2] * n[2]) / 6.0
        })
        .sum()
}

/// The longest edge or quad diagonal of `tag`'s faces, in mm.
fn longest(mesh: &VolumeMesh, tag: &str) -> f64 {
    let at = |i: usize| xyz(mesh.nodes[i]);
    let d = |a: usize, b: usize| norm(sub(at(a), at(b)));
    let tris = mesh
        .boundary
        .get(tag)
        .into_iter()
        .flatten()
        .map(|t| d(t[0], t[1]).max(d(t[1], t[2])).max(d(t[2], t[0])));
    let quads = mesh
        .boundary_quads
        .get(tag)
        .into_iter()
        .flatten()
        .map(|q| d(q[0], q[2]).max(d(q[1], q[3])));
    tris.chain(quads).fold(0.0, f64::max)
}

/// The nodes of `tag`'s faces.
fn tag_nodes(mesh: &VolumeMesh, tag: &str) -> BTreeSet<usize> {
    let tris = mesh
        .boundary
        .get(tag)
        .into_iter()
        .flatten()
        .flat_map(|t| t.to_vec());
    let quads = mesh
        .boundary_quads
        .get(tag)
        .into_iter()
        .flatten()
        .flat_map(|q| q.to_vec());
    tris.chain(quads).collect()
}

/// Given a flat disc of radius 2 mm and thickness 1 mm at `h` = 1 mm; when it is meshed; then it has the default
/// 16 sectors, encloses exactly the inscribed 16-gon prism, one ring of 16 wedges on the axis and one of 16 hexes, every cell passes the checkers, the tags are
/// `<name>:front`, `<name>:back` and `<name>:rim`, and each tag's nodes are on its plane or cylinder.
#[test]
fn a_flat_disc_is_one_ring_of_wedges_and_one_of_hexes() {
    let disc = CappedDisc {
        name: "flat".into(),
        frame: axis_frame(),
        radius: mm(2.0),
        thickness: mm(1.0),
        front: CapFace {
            profile: Profile::Flat,
            cap_radius: None,
        },
        back: CapFace {
            profile: Profile::Flat,
            cap_radius: None,
        },
        front_tag: None,
        back_tag: None,
    };
    let mesh = mesh_capped_disc(&disc, &sizes(1.0)).expect("flat disc");
    assert_eq!(
        (mesh.wedges.len(), mesh.hexes.len(), mesh.tets.len()),
        (16, 16, 0)
    );
    assert_eq!(mesh.regions, vec!["flat".to_string(); 32]);
    let report = validate_cells(&mesh);
    assert!(report.is_pass(), "{report}");
    let tags: BTreeSet<String> = mesh
        .boundary
        .keys()
        .chain(mesh.boundary_quads.keys())
        .cloned()
        .collect();
    assert_eq!(
        tags,
        BTreeSet::from(["flat:front", "flat:back", "flat:rim"].map(String::from))
    );
    for (tag, on) in [
        (
            "flat:front",
            Box::new(|p: [f64; 3]| p[2].abs()) as Box<dyn Fn([f64; 3]) -> f64>,
        ),
        ("flat:back", Box::new(|p: [f64; 3]| (p[2] - 1.0).abs())),
        (
            "flat:rim",
            Box::new(|p: [f64; 3]| ((p[0] * p[0] + p[1] * p[1]).sqrt() - 2.0).abs()),
        ),
    ] {
        for n in tag_nodes(&mesh, tag) {
            assert!(
                on(xyz(mesh.nodes[n])) <= ON_SURFACE_MM,
                "{tag}: node {n} at {:?}",
                mesh.nodes[n]
            );
        }
    }
    // The 16-gon prism inscribed in the disc: 16 triangles of two radii and angle 2 pi / 16, times the thickness.
    // Positive only when the skin is wound outward.
    let prism = 16.0 / 2.0 * 2.0 * 2.0 * (2.0 * PI / 16.0).sin() * 1.0;
    let got = enclosed(&mesh);
    assert!(
        (got - prism).abs() <= VOLUME_SUM_REL * prism,
        "enclosed {got}, the prism {prism}"
    );
}

/// Given a size that is not positive and finite, or a sector count under 8 or not a multiple of 4; when meshed;
/// then `InvalidInput`, and an invalid disc is the part's own error.
#[test]
fn bad_sizes_and_parts_are_refused() {
    let lens = Lens::triplet(0, LENSES[0]);
    for bad in [
        Sizes {
            max_edge: mm(0.0),
            sectors: None,
        },
        Sizes {
            max_edge: mm(f64::NAN),
            sectors: None,
        },
        Sizes {
            max_edge: mm(1.0),
            sectors: Some(4),
        },
        Sizes {
            max_edge: mm(1.0),
            sectors: Some(10),
        },
    ] {
        assert!(
            matches!(
                mesh_capped_disc(&lens.disc, &bad),
                Err(Error::InvalidInput(_))
            ),
            "{bad:?}"
        );
    }
    let mut thin = lens.disc.clone();
    thin.thickness = mm(-1.0);
    assert!(matches!(
        mesh_capped_disc(&thin, &sizes(1.0)),
        Err(Error::Part(_))
    ));
}

/// Given each triplet lens at 1 mm and 0.5 mm; when meshed; then the cells pass the checkers, the tags are the
/// lens's (two caps, the front seat, the rim), every boundary node is on its closed form, and the volume and each
/// tag's area are within the chord bound of the closed forms.
#[test]
fn triplet_lenses_match_their_closed_forms() {
    for (k, l) in LENSES.into_iter().enumerate() {
        let lens = Lens::triplet(k, l);
        let (z0, rim, front, back) = (lens.origin_z(), lens.rim, lens.front, lens.back);
        let seat_z = front.z(front.c);
        let (ft, bt) = (format!("opt:{}", 2 * k), format!("opt:{}", 2 * k + 1));
        let (seat, rim_tag) = (format!("lens{k}:seat0"), format!("lens{k}:rim"));
        for h in [1.0, 0.5] {
            let mesh = mesh_capped_disc(&lens.disc, &sizes(h))
                .unwrap_or_else(|e| panic!("lens {k} at {h}: {e}"));
            let report = validate_cells(&mesh);
            assert!(report.is_pass(), "lens {k} at {h}: {report}");
            let tags: BTreeSet<String> = mesh
                .boundary
                .keys()
                .chain(mesh.boundary_quads.keys())
                .cloned()
                .collect();
            assert_eq!(
                tags,
                BTreeSet::from([ft.clone(), bt.clone(), seat.clone(), rim_tag.clone()]),
                "lens {k}"
            );

            let r_of = |p: [f64; 3]| (p[0] * p[0] + p[1] * p[1]).sqrt();
            let off = |tag: &str, p: [f64; 3]| -> f64 {
                let (r, z) = (r_of(p), p[2] - z0);
                if tag == ft {
                    (z - front.z(r)).abs()
                } else if tag == bt {
                    (z - back.z(r)).abs()
                } else if tag == seat {
                    (z - seat_z).abs()
                } else {
                    (r - rim).abs()
                }
            };
            for tag in [&ft, &bt, &seat, &rim_tag] {
                for n in tag_nodes(&mesh, tag) {
                    let p = xyz(mesh.nodes[n]);
                    assert!(
                        off(tag, p) <= ON_SURFACE_MM,
                        "lens {k} at {h}: {tag} node {n} at {p:?}"
                    );
                }
            }

            // (tag, closed-form area, boundary length, smallest radius of curvature of the face or its edges,
            // curved?)
            let rim_h = back.z(rim) - seat_z;
            let faces = [
                (
                    ft.clone(),
                    front.area(),
                    2.0 * PI * front.c,
                    front.r.unwrap().abs().min(front.c),
                    true,
                ),
                (
                    bt.clone(),
                    back.area(),
                    2.0 * PI * rim,
                    back.r.unwrap().abs().min(rim),
                    true,
                ),
                (
                    seat.clone(),
                    PI * (rim * rim - front.c * front.c),
                    2.0 * PI * (rim + front.c),
                    front.c,
                    false,
                ),
                (
                    rim_tag.clone(),
                    2.0 * PI * rim * rim_h,
                    4.0 * PI * rim,
                    rim,
                    true,
                ),
            ];
            let mut volume_bound = 0.0;
            for (tag, exact, perimeter, rho, curved) in &faces {
                let d = longest(&mesh, tag);
                let s = d * d / (8.0 * rho);
                let tilt = if *curved { exact / rho } else { 0.0 };
                let bound = CHORD_FACTOR * s * (perimeter + tilt);
                let got = area(&mesh, tag);
                assert!(
                    (got - exact).abs() <= bound,
                    "lens {k} at {h}: {tag} area {got} against {exact}, bound {bound}"
                );
                if *curved {
                    volume_bound += CHORD_FACTOR * s * exact;
                }
            }
            let (got, exact) = (enclosed(&mesh), lens.volume());
            assert!(
                (got - exact).abs() <= volume_bound,
                "lens {k} at {h}: volume {got} against {exact}, bound {volume_bound}"
            );
        }
    }
}
