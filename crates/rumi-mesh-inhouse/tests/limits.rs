//! The limits a caller can set on the in-house mesher, `max_nodes` and `max_face_points` (the user's "any parameter should be able to
//! be set by the user" and "Approve all groups", 2026-12-26): a limit that is not reached changes nothing, one that is reached stops
//! the mesh and is named, and it covers all bonded parts together.
//!
//! oracle: property a mesh is under the limit it was given; metamorphic a limit that is not reached gives the mesh of none

use std::path::{Path, PathBuf};

use rumi_core::Error;
use rumi_core::tolerance::AngTol;
use rumi_core::units::{Length, Point3, Ratio};
use rumi_jobs::Run;
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{
    Chords, Order, Settings, ThinWallSetting, ThinWalls, mesh_parts_run_set, run_warnings,
};
use rumi_parts::{PartSpec, Ring, axis_frame};
use rumi_validate::Validate;

fn mm(v: f64) -> Length {
    Length::new(v)
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ring(name: &str, z: f64, [inner, outer, length]: [f64; 3]) -> PartSpec {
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
}

/// Two rings that bond over part of their ends, so the overlay is made anew.
fn pair() -> [PartSpec; 2] {
    [
        ring("a", 0.0, [9.0, 12.0, 2.5]),
        ring("b", 2.5, [8.0, 13.0, 2.0]),
    ]
}

/// `parts` at `h` mm with `settings`.
fn made(
    parts: &[PartSpec],
    h: f64,
    settings: Settings,
    root: &Path,
) -> Result<(Run, VolumeMesh), Error> {
    let chords = Chords::default();
    mesh_parts_run_set(parts, mm(h), Order::Linear, &chords, &settings, root)
}

fn nodes(n: usize) -> Settings {
    Settings {
        max_nodes: Some(u32::try_from(n).unwrap()),
        ..Settings::default()
    }
}

fn points(n: u32) -> Settings {
    Settings {
        max_face_points: Some(n),
        ..Settings::default()
    }
}

/// The text of a refusal.
fn refusal(made: Result<(Run, VolumeMesh), Error>) -> String {
    match made {
        Err(Error::Failed { detail, .. }) => detail,
        other => panic!("expected a refusal, got {:?}", other.map(|r| r.0.id)),
    }
}

/// Given one ring and two bonded ones; when they are meshed with a `max_nodes` far over what they need; then the mesh is that of no
/// limit, bit for bit, in a run of its own that records the limit. Under any smaller limit the mesh keeps to it or is refused by the
/// setting's name and number, and under the surface's own count it is refused.
/// oracle: property the count of the mesh's nodes against the limit
#[test]
fn the_most_nodes_stop_a_mesh() {
    let root = scratch("limits-nodes");
    let two = pair();
    for parts in [&two[..1], &two[..]] {
        let (run, free) = made(parts, 1.0, Settings::default(), &root).expect("meshes");
        let count = free.nodes.len();
        let (loose, same) = made(parts, 1.0, nodes(10 * count), &root).expect("meshes");
        assert_eq!(same, free);
        assert_ne!(loose.id, run.id);
        let params = std::fs::read(loose.dir.join("params.json")).unwrap();
        let params: serde_json::Value = serde_json::from_slice(&params).unwrap();
        assert_eq!(params["max_nodes"], 10 * count);

        let (mut kept, mut refused) = (0, 0);
        for tenth in [2, 5, 8, 9, 10, 11] {
            let most = count * tenth / 10;
            match made(parts, 1.0, nodes(most), &root) {
                Ok((_, mesh)) => {
                    assert!(mesh.nodes.len() <= most, "{} > {most}", mesh.nodes.len());
                    assert!(mesh.validate().is_pass());
                    kept += 1;
                }
                refusal_ => {
                    let detail = refusal(refusal_);
                    assert!(detail.starts_with("max_nodes: "), "{detail}");
                    assert!(detail.contains(&format!(" {most} ")), "{most}: {detail}");
                    refused += 1;
                }
            }
        }
        assert!(kept > 0 && refused > 1, "{kept} kept, {refused} refused");
        let least = refusal(made(parts, 1.0, nodes(4), &root));
        assert!(least.starts_with("max_nodes: "), "{least}");
    }
}

/// Given a ring whose mesh ends with fewer nodes than it had on the way; when `max_nodes` is the number it ends with; then it is refused in
/// words that hold, that making it takes more, without the walls that `thin_walls: false` leaves alone as a cause; and with a few more it is
/// the mesh of no limit.
/// oracle: property the same mesh with no limit; the improvement pass merges nodes away (spec E4-09, `improve`)
#[test]
fn a_limit_at_the_nodes_a_mesh_ends_with_says_that_making_it_takes_more() {
    let root = scratch("limits-peak");
    let one = [ring("a", 0.0, [9.0, 12.0, 2.5])];
    let off = |max_nodes| Settings {
        thin_walls: ThinWallSetting::Off,
        max_nodes,
        ..Settings::default()
    };
    let (_, free) = made(&one, 1.0, off(None), &root).expect("meshes");
    let count = u32::try_from(free.nodes.len()).unwrap();
    let detail = refusal(made(&one, 1.0, off(Some(count)), &root));
    assert!(
        detail.starts_with(&format!(
            "max_nodes: making the mesh takes more than the {count} nodes allowed"
        )),
        "{detail}"
    );
    assert!(!detail.contains("thin_walls"), "{detail}");
    let (_, same) = made(&one, 1.0, off(Some(count + 10)), &root).expect("meshes");
    assert_eq!(same, free);
}

/// Given two bonded rings; when `max_nodes` is over what each of them has and under what they have together; then they are refused.
/// oracle: property each ring alone meshes under the same limit
#[test]
fn the_most_nodes_are_of_all_parts_together() {
    let root = scratch("limits-together");
    let two = pair();
    let alone = |k: usize, s| made(&two[k..=k], 1.0, s, &root).expect("meshes").1;
    let most = [0, 1]
        .map(|k| alone(k, Settings::default()).nodes.len())
        .into_iter()
        .max()
        .unwrap()
        * 11
        / 10;
    for k in [0, 1] {
        assert!(alone(k, nodes(most)).nodes.len() <= most);
    }
    let detail = refusal(made(&two, 1.0, nodes(most), &root));
    assert!(detail.starts_with("max_nodes: "), "{detail}");
}

/// Given a ring so flat that the improvement pass adds nodes; when `max_nodes` is lowered until it stops that
/// pass; then each mesh is made within its limit, and the run warns that the pass stopped at `max_nodes`.
/// oracle: property spec E4-09, step 5: insertion while the node count is under `max_nodes`
#[test]
fn the_improvement_pass_stops_at_the_most_nodes_with_a_warning() {
    let root = scratch("limits-improve");
    let flat = [ring("flat", 0.0, [9.0, 12.0, 0.3])];
    let (_, free) = made(&flat, 3.0, Settings::default(), &root).expect("meshes");
    let stopped = (1..free.nodes.len()).find_map(|less| {
        let most = free.nodes.len() - less;
        let (run, mesh) = made(&flat, 3.0, nodes(most), &root).expect("meshes");
        assert!(mesh.nodes.len() <= most);
        let texts = run_warnings(&run.dir).expect("the notes");
        (texts.into_iter())
            .find(|t| t.contains("stopped adding nodes"))
            .map(|text| (most, text))
    });
    let (most, text) = stopped.expect("a limit stops the pass");
    assert!(text.contains(&format!("max_nodes, {most},")), "{text}");
}

/// Given a ring to be meshed with elements as small as its wall is thick, so with more nodes than at the mesh size; when `max_nodes` lies
/// between the two; then the mesh is that of the mesh size alone, and the run says that `max_nodes` was the reason.
/// oracle: metamorphic the mesh with `thin_walls` off (the user's "Yes, try without it", 2026-12-23)
#[test]
fn a_thin_wall_over_the_most_nodes_is_meshed_at_the_size() {
    let root = scratch("limits-thin");
    let thin = [ring("thin", 0.0, [20.0, 24.0, 1.0])];
    let as_thick = ThinWallSetting::On(ThinWalls {
        size_per_thickness: Ratio::new(1.0),
        ..ThinWalls::default()
    });
    let at = |thin_walls, max_nodes| Settings {
        thin_walls,
        max_nodes,
        ..Settings::default()
    };
    let (_, fine) = made(&thin, 4.0, at(as_thick, None), &root).expect("meshes");
    let (_, plain) = made(&thin, 4.0, at(ThinWallSetting::Off, None), &root).expect("meshes");
    let (some, many) = (plain.nodes.len(), fine.nodes.len());
    assert!(many > 2 * some, "{some} and {many} nodes");
    let between = Some(u32::try_from(some * 3 / 2).unwrap());
    let (run, mesh) = made(&thin, 4.0, at(as_thick, between), &root).expect("meshes");
    assert_eq!(mesh, plain);
    let texts = run_warnings(&run.dir).expect("the notes");
    assert!(texts.iter().any(|t| t.contains("max_nodes: ")), "{texts:?}");
}

/// Given one ring and two bonded ones; when they are meshed with a higher `max_face_points`; then the mesh is that of none, in a run of
/// its own; and with 1 they are refused by its name and number.
/// oracle: metamorphic the mesh without the setting; property a face of a ring at this size takes many points
#[test]
fn the_most_points_of_a_face_stop_a_mesh() {
    let root = scratch("limits-points");
    let two = pair();
    for parts in [&two[..1], &two[..]] {
        let (run, free) = made(parts, 1.0, Settings::default(), &root).expect("meshes");
        let (more, same) = made(parts, 1.0, points(200_000), &root).expect("meshes");
        assert_eq!(same, free);
        assert_ne!(more.id, run.id);
        let params = std::fs::read(more.dir.join("params.json")).unwrap();
        let params: serde_json::Value = serde_json::from_slice(&params).unwrap();
        assert_eq!(params["max_face_points"], 200_000);
        let detail = refusal(made(parts, 1.0, points(1), &root));
        assert!(detail.contains("max_face_points is 1"), "{detail}");
    }
}

/// Given two wide rings that bond over part of their ends, so finely meshed that the bonded faces take more than the default 10,000 points;
/// when no setting is given; then the refusal names the one that can be raised, and a value that doesn't lower the other limits.
/// oracle: closed-form a triangle of side h has an area of 0.43 h^2 and a mesh twice as many triangles as points, so the 10,996 mm^2
/// that the two ends cover together take about 12,700 points at 1 mm
#[test]
fn a_bonded_face_over_the_default_points_names_the_setting() {
    let wide = [
        ring("a", 0.0, [10.0, 54.0, 2.0]),
        ring("b", 2.0, [12.0, 60.0, 2.0]),
    ];
    let detail = refusal(made(
        &wide,
        1.0,
        Settings::default(),
        &scratch("limits-bonded"),
    ));
    assert!(
        detail.contains(
            "the point budget of 10000 ran out; a max_face_points of 100000 or more may avoid it"
        ),
        "{detail}"
    );
}

/// Given a ring to be meshed with a surface angle that cuts each of its circles into over 600,000 pieces; when `max_face_points` is
/// 150,000; then an edge is refused by that limit, not by the default's, and the error names the setting; when it is 5, the edge is refused by
/// the default's, and the error says which numbers would raise it.
/// oracle: closed-form a full circle turns by 2 pi, so 1e-5 rad asks for 628,319 pieces
#[test]
fn a_higher_limit_is_an_edge_s_too() {
    let root = scratch("limits-edge");
    let one = [ring("a", 0.0, [1.0, 2.0, 1.0])];
    let settings = Settings {
        surface_angle: Some(AngTol::new(1e-5).unwrap()),
        ..points(150_000)
    };
    let detail = refusal(made(&one, 1.0, settings, &root));
    assert!(
        detail.contains("over 150000 pieces; max_face_points is 150000"),
        "{detail}"
    );
    let few = Settings {
        surface_angle: settings.surface_angle,
        ..points(5)
    };
    let detail = refusal(made(&one, 1.0, few, &root));
    assert!(
        detail
            .contains("over 100000 pieces; max_face_points is 5, and only one over 100000 raises"),
        "{detail}"
    );
}

/// Given a limit out of its range; when a mesh is asked for; then it is `setting`, naming the limit, and the runs root is left empty.
/// oracle: closed-form a tet has 4 nodes; a face that may have no point can't be meshed to a size
#[test]
fn a_limit_out_of_range_is_refused_by_name() {
    let root = scratch("limits-refused");
    for (settings, name) in [
        (nodes(0), "max_nodes: 0 must be at least 4"),
        (nodes(3), "max_nodes: 3 must be at least 4"),
        (points(0), "max_face_points: 0 must be at least 1"),
    ] {
        match made(&pair(), 1.0, settings, &root) {
            Err(Error::Failed {
                what: "setting",
                detail,
            }) => assert_eq!(detail, name),
            other => panic!("{name}: got {:?}", other.map(|r| r.0.id)),
        }
        assert!(std::fs::read_dir(&root).unwrap().next().is_none(), "{name}");
    }
}
