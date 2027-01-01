//! `max_stalled_rounds` (spec E8-01, E4-08 step 1, E4-09): the most rounds in a row that bring the recovery of a surface no further.
//!
//! oracle: metamorphic a limit that is not reached gives the mesh of none; spec E8-01 for the name, the range and the default

use std::path::PathBuf;

use rumi_core::Error;
use rumi_core::units::Length;
use rumi_mesh_inhouse::{Chords, Order, Settings, mesh_parts_run_set};
use rumi_parts::{PartSpec, Ring, axis_frame};

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ring() -> PartSpec {
    PartSpec::Spacer(Ring {
        name: "a".into(),
        frame: axis_frame(),
        inner_radius: Length::new(9.0),
        outer_radius: Length::new(12.0),
        length: Length::new(2.5),
    })
}

fn limit(max_stalled_rounds: Option<u32>) -> Settings {
    Settings {
        max_stalled_rounds,
        ..Settings::default()
    }
}

/// Given a ring that needs no round; when it is meshed with the limit at its least, at its default and at its most; then the mesh is that of
/// none given, in a run of its own that records the limit, and the run without has none.
#[test]
fn a_limit_on_the_rounds_changes_the_run_and_not_the_mesh() {
    let root = scratch("stalled-rounds");
    let made = |settings: Settings| {
        let (h, chords) = (Length::new(1.5), Chords::default());
        let (run, mesh) =
            mesh_parts_run_set(&[ring()], h, Order::Linear, &chords, &settings, &root)
                .expect("meshes");
        let params = std::fs::read(run.dir.join("params.json")).unwrap();
        let params: serde_json::Value = serde_json::from_slice(&params).unwrap();
        (run.id, mesh, params)
    };
    let (id, mesh, params) = made(limit(None));
    assert!(params.get("max_stalled_rounds").is_none());
    for n in [1, rumi_mesh_tet::DEFAULT_STALLED_ROUNDS, u32::MAX] {
        let (own, same, params) = made(limit(Some(n)));
        assert_eq!(same, mesh, "{n}");
        assert_ne!(own, id, "{n}");
        assert_eq!(params["max_stalled_rounds"], n);
    }
}

/// Given the limit at 0; when a mesh is asked for; then it is `setting`, naming the limit, and the runs root is left empty.
#[test]
fn a_limit_of_no_round_is_refused_by_name() {
    let root = scratch("stalled-rounds-refused");
    let (h, chords) = (Length::new(1.5), Chords::default());
    match mesh_parts_run_set(&[ring()], h, Order::Linear, &chords, &limit(Some(0)), &root) {
        Err(Error::Failed {
            what: "setting",
            detail,
        }) => assert_eq!(detail, "max_stalled_rounds: 0 must be at least 1"),
        other => panic!("got {:?}", other.map(|r| r.0.id)),
    }
    assert!(std::fs::read_dir(&root).unwrap().next().is_none());
}
