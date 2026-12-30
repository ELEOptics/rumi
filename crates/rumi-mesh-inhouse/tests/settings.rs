//! The caller's settings of the in-house mesher (`Settings`; the user's "any parameter should be able to be set by the user" and
//! "Approve all groups", 2026-12-26): one left out keeps the run it had, one given is recorded in the run and reaches the
//! mesh, and one out of its range is refused by its name before anything is meshed.
//!
//! oracle: property spec E2-04 (a run of the same inputs is the same run), `rumi-validate`'s checkers; metamorphic a smaller angle, a
//! slower growth or a coarser wall changes the count of triangles or nodes one way

use std::path::{Path, PathBuf};

use rumi_core::Error;
use rumi_core::tolerance::{AngTol, IMPORT_BOOLEAN};
use rumi_core::units::{Length, Point3, Ratio};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{
    Chords, Degrees, Order, Settings, Spec, ThinWallSetting, ThinWalls, mesh_parts_run_chords,
    mesh_parts_run_set, mesh_step_chords, mesh_step_set, run_warnings,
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

/// A ring whose bore, 0.3 mm in radius, is small enough for the surface angle to bind.
fn small() -> PartSpec {
    ring("small", 0.0, [0.3, 1.5, 2.0])
}

/// Two rings that bond over part of their ends, so the overlay is made anew.
fn pair() -> [PartSpec; 2] {
    [
        ring("a", 0.0, [9.0, 12.0, 2.5]),
        ring("b", 2.5, [8.0, 13.0, 2.0]),
    ]
}

/// `parts` at 1 mm with `settings`, checked, and the run's `params.json`.
fn meshed(
    parts: &[PartSpec],
    settings: &Settings,
    root: &Path,
) -> (VolumeMesh, serde_json::Value, String) {
    let (run, mesh) = mesh_parts_run_set(
        parts,
        mm(1.0),
        Order::Linear,
        &Chords::default(),
        settings,
        root,
    )
    .expect("meshes");
    let report = mesh.validate();
    assert!(report.is_pass(), "{report}");
    let params = std::fs::read(run.dir.join("params.json")).unwrap();
    (
        mesh,
        serde_json::from_slice(&params).unwrap(),
        run.id.as_str().to_string(),
    )
}

fn triangles(m: &VolumeMesh) -> usize {
    m.boundary.values().map(Vec::len).sum()
}

/// The smallest angle of a boundary triangle, in degrees.
fn smallest_angle(m: &VolumeMesh) -> f64 {
    let at = |i: usize| [m.nodes[i].x, m.nodes[i].y, m.nodes[i].z].map(Length::value);
    let sub = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
    let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| a[k] * b[k]).sum::<f64>();
    let mut least = f64::INFINITY;
    for t in m.boundary.values().flatten() {
        for k in 0..3 {
            let [o, a, b] = [0, 1, 2].map(|j| at(t[(k + j) % 3]));
            let (u, v) = (sub(a, o), sub(b, o));
            least = least.min((dot(u, v) / (dot(u, u) * dot(v, v)).sqrt()).acos());
        }
    }
    least.to_degrees()
}

/// Given two small bonded rings; when they are meshed at 1 mm asking for 30 degrees, which the triangles between their close
/// outlines cannot reach; then the run warns of it, made and reused, with the angle asked for, the worst one reached, how many triangles are
/// under it, and the face and place of the worst. Asked for the default, 20, or for an angle every triangle reaches, it has no
/// such note.
/// oracle: closed-form each outer and bonded triangle's angles from its corners, computed here
#[test]
fn an_angle_not_reached_is_warned_of() {
    let root = scratch("settings-angle-not-reached");
    let rings = [
        ring("a", 0.0, [1.0, 2.0, 1.0]),
        ring("b", 1.0, [0.8, 2.2, 1.0]),
    ];
    let made = |deg: Option<f64>| {
        let settings = Settings {
            min_angle: deg.map(Degrees::new),
            ..Settings::default()
        };
        let chords = Chords::default();
        mesh_parts_run_set(&rings, mm(1.0), Order::Linear, &chords, &settings, &root)
            .expect("meshes")
    };
    let (run, mesh) = made(Some(30.0));
    let texts = run_warnings(&run.dir).expect("the notes");
    let text = (texts.iter().find(|t| t.contains("min_angle_deg")))
        .unwrap_or_else(|| panic!("no warning: {texts:?}"));
    let mut whole = mesh.clone();
    whole.boundary.insert("bond".to_string(), shared(&mesh));
    let worst = smallest_angle(&whole);
    assert!(worst < 29.9, "the fixture reaches the angle: {worst}");
    assert!(text.contains("the 30 degrees asked for"), "{text}");
    assert!(
        text.contains("a smaller min_angle_deg"),
        "what to do: {text}"
    );
    assert!(
        text.contains(&format!("{:.2} degrees", (worst * 100.0).floor() / 100.0)),
        "{worst}: {text}"
    );
    let angles = |m: &VolumeMesh| -> Vec<(String, f64)> {
        let one = |t: &[usize; 3]| {
            let mut only = m.clone();
            only.boundary = [("t".to_string(), vec![*t])].into();
            smallest_angle(&only)
        };
        (m.boundary.iter())
            .flat_map(|(tag, ts)| ts.iter().map(move |t| (tag.clone(), t)))
            .chain(shared(m).iter().map(|t| ("between a and b".to_string(), t)))
            .map(|(tag, t)| (tag, one(t)))
            .collect()
    };
    let all = angles(&mesh);
    let under = all.iter().filter(|(_, a)| *a < 29.995).count();
    assert!(
        text.contains(&format!("{under} of {} ", all.len())),
        "{under}: {text}"
    );
    assert!(
        (all.iter().filter(|(_, a)| *a < worst + 1e-9)).any(|(tag, _)| text.contains(tag.as_str())),
        "{text}"
    );
    let (again, _) = made(Some(30.0));
    assert!(again.hit);
    assert_eq!(run_warnings(&again.dir).expect("the notes"), texts);

    for deg in [None, Some(20.0), Some(5.0)] {
        let (run, _) = made(deg);
        assert_eq!(
            run_warnings(&run.dir).expect("no notes"),
            [""; 0],
            "{deg:?}"
        );
        assert!(!run.dir.join("mesh_notes.json").exists(), "{deg:?}");
    }
}

/// Given two equal rings, whose bonded face alone has triangles under 28 degrees; when they are meshed asking for 28; then the run warns
/// with that face's worst angle, and names the two parts between which it lies.
/// oracle: closed-form the angles of the triangles between tets of different regions, computed here
#[test]
fn a_bonded_face_under_the_angle_is_warned_of() {
    let root = scratch("settings-angle-bonded");
    let size = [3.01, 5.66, 3.86];
    let rings = [ring("a", 0.0, size), ring("b", size[2], size)];
    let settings = Settings {
        min_angle: Some(Degrees::new(28.0)),
        ..Settings::default()
    };
    let chords = Chords::default();
    let (run, mesh) = mesh_parts_run_set(&rings, mm(1.0), Order::Linear, &chords, &settings, &root)
        .expect("meshes");
    let mut only = mesh.clone();
    only.boundary = [("bond".to_string(), shared(&mesh))].into();
    let (bond, outside) = (smallest_angle(&only), smallest_angle(&mesh));
    assert!(bond < 28.0 && outside >= 27.995, "{bond} {outside}");
    let texts = run_warnings(&run.dir).expect("the notes");
    let text = (texts.iter().find(|t| t.contains("min_angle_deg")))
        .unwrap_or_else(|| panic!("no warning: {texts:?}"));
    let worst = format!("{:.2} degrees", (bond * 100.0).floor() / 100.0);
    assert!(text.contains(&worst), "{worst}: {text}");
    assert!(text.contains("between a and b"), "{text}");
}

/// The triangles between two tets of different regions, each once.
fn shared(m: &VolumeMesh) -> Vec<[usize; 3]> {
    let mut seen: std::collections::BTreeMap<[usize; 3], &str> = Default::default();
    let mut out = Vec::new();
    for (t, region) in m.tets.iter().zip(&m.regions) {
        for skip in 0..4 {
            let mut f = [1, 2, 3].map(|k| t[(skip + k) % 4]);
            f.sort_unstable();
            match seen.insert(f, region) {
                Some(other) if other != region => out.push(f),
                _ => {}
            }
        }
    }
    out
}

/// Given a small disc; when it is meshed with a surface angle so small that its rim would have more pieces than a face may have points;
/// then it is refused, and the error names the setting given and its value. With nothing given the same disc meshes.
/// oracle: closed-form a full circle turns by 2 pi, so 5e-5 rad asks for 125,664 pieces, over the limit of 100,000
#[test]
fn a_failure_names_the_settings_given() {
    let root = scratch("settings-named-in-failure");
    let disc = [ring("a", 0.0, [1.0, 2.0, 1.0])];
    let made = |settings: Settings| {
        let chords = Chords::default();
        mesh_parts_run_set(&disc, mm(1.0), Order::Linear, &chords, &settings, &root)
    };
    let settings = Settings {
        surface_angle: Some(AngTol::new(5e-5).unwrap()),
        growth: Some(Ratio::new(0.4)),
        ..Settings::default()
    };
    match made(settings) {
        Err(Error::Failed { detail, .. }) => {
            assert!(detail.contains("over 100000"), "{detail}");
            assert!(
                detail.contains("surface_angle_rad 0.00005, growth 0.4"),
                "{detail}"
            );
        }
        other => panic!("expected a refusal, got {:?}", other.map(|r| r.0.id)),
    }
    assert!(made(Settings::default()).is_ok());
}

/// Given a STEP of one solid, so with nothing bonded, some of whose triangles stay far under 30 degrees; when it is meshed asking for
/// 30; then the mesh is made, not refused, and the run warns with the worst angle.
/// oracle: closed-form each boundary triangle's angles from its corners, computed here
#[test]
fn an_unbonded_face_under_the_angle_is_warned_of() {
    let root = scratch("settings-angle-unbonded");
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/band.step");
    let spec = Spec {
        max_edge: mm(3.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let settings = Settings {
        min_angle: Some(Degrees::new(30.0)),
        ..Settings::default()
    };
    let chords = Chords::default();
    let (run, mesh) =
        mesh_step_set(&step, &spec, &[], Order::Linear, &chords, &settings, &root).expect("meshes");
    let worst = smallest_angle(&mesh);
    assert_eq!(mesh.regions.len(), mesh.tets.len());
    assert!(mesh.regions.iter().all(|r| *r == mesh.regions[0]));
    assert!(worst < 20.0, "the fixture reaches the angle: {worst}");
    let texts = run_warnings(&run.dir).expect("the notes");
    let worst = format!("{:.2} degrees", (worst * 100.0).floor() / 100.0);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("min_angle_deg") && t.contains(&worst)),
        "{worst}: {texts:?}"
    );
}

/// Given parts and a STEP; when they are meshed with no setting given; then the run is the one `mesh_parts_run_chords` and
/// `mesh_step_chords` make, reused, and its `params.json` has the fields it always had and no other.
/// oracle: property spec E2-04
#[test]
fn a_setting_left_out_keeps_the_run() {
    let root = scratch("settings-left-out");
    let (none, chords) = (Settings::default(), Chords::default());
    let (run, _) =
        mesh_parts_run_chords(&pair(), mm(2.0), Order::Linear, &chords, &root).expect("meshes");
    let (again, _) =
        mesh_parts_run_set(&pair(), mm(2.0), Order::Linear, &chords, &none, &root).expect("meshes");
    assert!(again.hit);
    assert_eq!(again.id.as_str(), run.id.as_str());
    let params: serde_json::Value =
        serde_json::from_slice(&std::fs::read(run.dir.join("params.json")).unwrap()).unwrap();
    assert_eq!(
        params,
        serde_json::json!({"max_edge_mm": 2.0, "min_angle_deg": 20.0, "order": "linear"})
    );

    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let spec = Spec {
        max_edge: mm(5.0),
        import_tolerance: IMPORT_BOOLEAN.length(),
    };
    let (run, _) =
        mesh_step_chords(&step, &spec, &[], Order::Linear, &chords, &root).expect("meshes");
    let (again, _) =
        mesh_step_set(&step, &spec, &[], Order::Linear, &chords, &none, &root).expect("meshes");
    assert!(again.hit);
    assert_eq!(again.id.as_str(), run.id.as_str());
    let params: serde_json::Value =
        serde_json::from_slice(&std::fs::read(again.dir.join("params.json")).unwrap()).unwrap();
    assert_eq!(
        params,
        serde_json::json!({
            "max_edge_mm": 5.0,
            "import_tolerance_mm": IMPORT_BOOLEAN.length().value(),
            "min_angle_deg": 20.0,
        })
    );
}

/// Given the pair; when every setting is given at its default; then the run records them and the mesh is the default's, node
/// for node; and `min_angle_deg` alone at 20 is the default's own run, whose `params.json` always held it.
/// oracle: property the defaults as `Settings` documents them
#[test]
fn a_default_given_is_the_same_mesh() {
    let root = scratch("settings-default-given");
    let (mesh, _, id) = meshed(&pair(), &Settings::default(), &root);
    let twenty = Settings {
        min_angle: Some(Degrees::new(20.0)),
        ..Settings::default()
    };
    assert_eq!(meshed(&pair(), &twenty, &root).2, id);
    let given = Settings {
        surface_angle: Some(AngTol::new(0.3).unwrap()),
        growth: Some(Ratio::new(0.35)),
        thin_walls: ThinWallSetting::On(ThinWalls {
            size_per_thickness: Ratio::new(3.0),
            thinnest_per_size: Ratio::new(1.0 / 30.0),
        }),
        ..twenty
    };
    let (same, params, other) = meshed(&pair(), &given, &root);
    assert_ne!(other, id);
    assert_eq!(same, mesh);
    assert_eq!(params["surface_angle_rad"], 0.3);
    assert_eq!(params["growth"], 0.35);
    assert_eq!(params["thin_walls"]["size_per_thickness"], 3.0);
    assert_eq!(params["thin_walls"]["thinnest_per_size"], 1.0 / 30.0);
}

/// Given the bonded pair; when its surface triangles are to have no angle under 15 or 28 degrees; then the first run holds
/// the number given, not one through radians and back, and in the second no triangle is under 28 degrees, the overlaid ones included.
/// oracle: closed-form the angles of the boundary's triangles
#[test]
fn a_smallest_angle_reaches_the_surface_and_the_overlay() {
    let root = scratch("settings-min-angle");
    let at = |v: f64| Settings {
        min_angle: Some(Degrees::new(v)),
        ..Settings::default()
    };
    let (_, params, _) = meshed(&pair(), &at(15.0), &root);
    assert_eq!(params["min_angle_deg"], 15.0);
    let (mesh, _, _) = meshed(&pair(), &at(28.0), &root);
    let least = smallest_angle(&mesh);
    assert!(least >= 28.0, "{least} degrees");
    // At 30 degrees the overlay can't give every triangle that; it keeps those over its own 20.
    let (mesh, _, _) = meshed(&pair(), &at(30.0), &root);
    let least = smallest_angle(&mesh);
    assert!((20.0..30.0).contains(&least), "{least} degrees");
}

/// Given the ring with a bore of 0.3 mm in radius; when the surface may turn 0.2, 0.3, 0.45 and 1.5 rad across a triangle; then the
/// surface has fewer triangles at each up to 0.45 and no more at 1.5, and every mesh passes the checks, the turns above
/// `FEATURE_ANGLE` included.
/// oracle: metamorphic a larger angle asks for no more triangles
#[test]
fn a_surface_angle_reaches_the_small_bore() {
    let root = scratch("settings-surface-angle");
    let counts = [0.2, 0.3, 0.45, 1.5].map(|v| {
        let at = Settings {
            surface_angle: Some(AngTol::new(v).unwrap()),
            ..Settings::default()
        };
        let (mesh, params, _) = meshed(&[small()], &at, &root);
        assert_eq!(params["surface_angle_rad"], v);
        triangles(&mesh)
    });
    assert!(
        counts[0] > counts[1] && counts[1] > counts[2] && counts[2] >= counts[3],
        "{counts:?}"
    );
}

/// Given the ring with a small bore; when its elements may grow at 0.2 and at 1; then the first has more nodes than the
/// default and the second fewer, on the same surface; and at 0.02 the refusal at the node cap names `growth`.
/// oracle: metamorphic a slower growth asks for no larger element anywhere
#[test]
fn a_growth_reaches_the_inside() {
    let root = scratch("settings-growth");
    let at = |v: f64| Settings {
        growth: Some(Ratio::new(v)),
        ..Settings::default()
    };
    let (default, _, _) = meshed(&[small()], &Settings::default(), &root);
    let (slow, params, _) = meshed(&[small()], &at(0.2), &root);
    assert_eq!(params["growth"], 0.2);
    let (fast, _, _) = meshed(&[small()], &at(1.0), &root);
    let nodes = [&slow, &default, &fast].map(|m| m.nodes.len());
    assert!(nodes[0] > nodes[1] && nodes[1] > nodes[2], "{nodes:?}");
    assert_eq!(triangles(&slow), triangles(&default));

    let refused = mesh_parts_run_set(
        &[small()],
        mm(1.0),
        Order::Linear,
        &Chords::default(),
        &at(0.02),
        &root,
    )
    .expect_err("more nodes than the cap")
    .to_string();
    assert!(
        refused.contains("node cap") && refused.contains("growth is 0.02"),
        "{refused}"
    );
}

/// Given a ring with a wall of 0.2 mm at 1 mm; when its thin wall is not to be treated, or only walls of 0.25 mm and more are;
/// then the two have the same surface, with fewer triangles than the default's.
/// oracle: closed-form 3 x 0.2 mm is under 1 mm, and 0.2 mm is under 0.25 x 1 mm
#[test]
fn thin_walls_can_be_left_at_the_size() {
    let root = scratch("settings-thin-walls");
    let thin = || [ring("thin", 0.0, [4.8, 5.0, 2.0])];
    let at = |thin_walls: ThinWallSetting| Settings {
        thin_walls,
        ..Settings::default()
    };
    let (default, _, _) = meshed(&thin(), &Settings::default(), &root);
    let (off, params, _) = meshed(&thin(), &at(ThinWallSetting::Off), &root);
    assert_eq!(params["thin_walls"], false);
    let thicker = ThinWalls {
        thinnest_per_size: Ratio::new(0.25),
        ..ThinWalls::default()
    };
    let (skipped, _, _) = meshed(&thin(), &at(ThinWallSetting::On(thicker)), &root);
    assert!(
        triangles(&off) < triangles(&default),
        "{} against {}",
        triangles(&off),
        triangles(&default)
    );
    assert_eq!(off, skipped);
}

/// Given a setting out of its range; when a mesh is asked for; then it is `setting`, naming the setting, and the runs root is
/// left empty.
/// oracle: property each range as `Settings` states it
#[test]
fn a_setting_out_of_range_is_refused_by_name() {
    let root = scratch("settings-refused");
    let none = Settings::default();
    let min = |v: f64| Settings {
        min_angle: Some(Degrees::new(v)),
        ..none
    };
    let growth = |v: f64| Settings {
        growth: Some(Ratio::new(v)),
        ..none
    };
    let thin = |k: f64, m: f64| Settings {
        thin_walls: ThinWallSetting::On(ThinWalls {
            size_per_thickness: Ratio::new(k),
            thinnest_per_size: Ratio::new(m),
        }),
        ..none
    };
    let turned = Settings {
        surface_angle: Some(AngTol::new(1.6).unwrap()),
        ..none
    };
    for (settings, name) in [
        (min(0.0), "min_angle_deg"),
        (min(30.1), "min_angle_deg"),
        (min(f64::NAN), "min_angle_deg"),
        (turned, "surface_angle_rad"),
        (growth(0.0), "growth"),
        (growth(f64::INFINITY), "growth"),
        (thin(0.0, 0.0), "thin_walls.size_per_thickness"),
        (thin(3.0, 0.4), "thin_walls.thinnest_per_size"),
        // The default, 1/30, is over the most a wall this coarse may have, 1/40.
        (
            Settings {
                thin_walls: ThinWallSetting::On(ThinWalls {
                    size_per_thickness: Ratio::new(40.0),
                    ..ThinWalls::default()
                }),
                ..Settings::default()
            },
            "thin_walls.thinnest_per_size: 0.03333333333333333 must be from 0 to 1 / size_per_thickness (0.025)",
        ),
    ] {
        let chords = Chords::default();
        let refused =
            mesh_parts_run_set(&pair(), mm(1.0), Order::Linear, &chords, &settings, &root);
        match refused {
            Err(Error::Failed {
                what: "setting",
                detail,
            }) => assert!(detail.starts_with(name), "{detail}"),
            other => panic!("{name}: expected a refusal, got {other:?}"),
        }
        assert!(std::fs::read_dir(&root).unwrap().next().is_none(), "{name}");
    }
}
