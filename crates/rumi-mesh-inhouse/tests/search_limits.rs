//! The limits a caller can set on three searches of the in-house mesher that a fault could keep going without end (spec E8-01, E4-09; the
//! user's "any parameter should be able to be set by the user", 2026-12-26): one that is not reached changes nothing but the run id.
//!
//! oracle: metamorphic a limit that is not reached gives the mesh of none; spec E8-01 for the names, the ranges and the defaults

use std::path::PathBuf;

use rumi_core::Error;
use rumi_core::units::{Length, Point3};
use rumi_mesh_inhouse::{Chords, Order, Settings, mesh_parts_run_set};
use rumi_parts::{PartSpec, Ring, axis_frame};

/// A setting's name and the settings with it alone at a value.
type Named = (&'static str, fn(u32) -> Settings);

const LIMITS: [Named; 3] = [
    ("max_find_steps_per_tet", |n| Settings {
        max_find_steps_per_tet: Some(n),
        ..Settings::default()
    }),
    ("max_place_steps_per_tet", |n| Settings {
        max_place_steps_per_tet: Some(n),
        ..Settings::default()
    }),
    ("max_put_backs", |n| Settings {
        max_put_backs: Some(n),
        ..Settings::default()
    }),
];

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Two rings that bond over part of their ends.
fn pair() -> [PartSpec; 2] {
    let mm = Length::new;
    let ring = |name: &str, z: f64, [inner, outer, length]: [f64; 3]| {
        PartSpec::Spacer(Ring {
            name: name.into(),
            frame: rumi_parts::Frame {
                origin: Point3 {
                    x: mm(0.0),
                    y: mm(0.0),
                    z: mm(z),
                },
                ..axis_frame()
            },
            inner_radius: mm(inner),
            outer_radius: mm(outer),
            length: mm(length),
        })
    };
    [
        ring("a", 0.0, [9.0, 12.0, 2.5]),
        ring("b", 2.5, [8.0, 13.0, 2.0]),
    ]
}

/// Given one ring and two bonded ones; when they are meshed with each limit at its default, at the least and at the most it can be; then the
/// mesh is that of none given, bit for bit, in a run of its own that records the limit, and the run without has none of the three.
#[test]
fn a_limit_on_a_search_changes_the_run_and_not_the_mesh() {
    let root = scratch("search-limits");
    let two = pair();
    let made = |parts: &[PartSpec], settings: Settings| {
        let (h, chords) = (Length::new(1.5), Chords::default());
        let (run, mesh) =
            mesh_parts_run_set(parts, h, Order::Linear, &chords, &settings, &root).expect("meshes");
        let params = std::fs::read(run.dir.join("params.json")).unwrap();
        let params: serde_json::Value = serde_json::from_slice(&params).unwrap();
        (run.id, mesh, params)
    };
    for parts in [&two[..1], &two[..]] {
        let (id, mesh, params) = made(parts, Settings::default());
        for (name, with) in LIMITS {
            assert!(params.get(name).is_none(), "{name}");
            let default = if name == "max_put_backs" { 10_000 } else { 10 };
            for n in [1, default, u32::MAX] {
                let (own, same, params) = made(parts, with(n));
                assert_eq!(same, mesh, "{name} {n}");
                assert_ne!(own, id, "{name} {n}");
                assert_eq!(params[name], n);
            }
        }
    }
}

/// Given one of the three at 0; when a mesh is asked for; then it is `setting`, naming the limit, and the runs root is left empty.
#[test]
fn a_limit_of_no_step_is_refused_by_name() {
    let root = scratch("search-limits-refused");
    for (name, with) in LIMITS {
        let (h, chords) = (Length::new(1.5), Chords::default());
        match mesh_parts_run_set(&pair(), h, Order::Linear, &chords, &with(0), &root) {
            Err(Error::Failed {
                what: "setting",
                detail,
            }) => assert_eq!(detail, format!("{name}: 0 must be at least 1")),
            other => panic!("{name}: got {:?}", other.map(|r| r.0.id)),
        }
        assert!(std::fs::read_dir(&root).unwrap().next().is_none(), "{name}");
    }
}
