//! Plan #2051 O2: a face whose edge or vertex tolerance exceeds the chord is refused, and meshes under a wider one.
//!
//! oracle: fixture `fixtures/step/gap.py` (a 10 mm cube, one vertex moved 0.01 mm, the factor of ten from the
//! roadmap exit); property `rumi-validate` watertightness
//! oracle: fixture `fixtures/step/beyond.py`; property the advised chord passes the gate

use std::path::PathBuf;

use rumi_core::Error;
use rumi_core::tolerance::{DistTol, IMPORT_BOOLEAN};
use rumi_core::units::Length;
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::{BrepChecks, Check, Validate};

#[test]
fn a_face_over_the_chord_is_refused_and_meshes_under_a_wider_one() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let bytes = std::fs::read(dir.join("gap.step")).unwrap();
    let model =
        rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
    let brep = &model.solids[0].brep;
    let solid = brep.solid_ids().next().unwrap();
    let chord = |mm: f64| Params {
        chord: DistTol::new(Length::new(mm)),
        ..Params::default()
    };

    // Ten times above the gap: a mesh that passes the surface checks.
    let m = mesh(brep, solid, &chord(0.1)).unwrap_or_else(|e| panic!("{e}"));
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    assert_eq!(report.ran(), Check::SURFACE);

    // Ten times below: refused, naming the face, the entity, its tolerance and the chord it needs.
    match mesh(brep, solid, &chord(0.001)) {
        Err(Error::Failed { what, detail }) => {
            assert_eq!(what, "mesh-surf gap", "{detail}");
            assert!(detail.contains("face "), "{detail}");
            assert!(
                detail.contains("edge ") || detail.contains("vertex "),
                "{detail}"
            );
            assert!(detail.contains("read_healed"), "{detail}");
        }
        other => panic!("wanted mesh-surf gap, got {other:?}"),
    }
}

#[test]
fn meshing_at_the_advised_chord_passes_the_gap_gate() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step");
    let bytes = std::fs::read(dir.join("beyond.step")).unwrap();
    let model =
        rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
    let brep = &model.solids[0].brep;
    let solid = brep.solid_ids().next().unwrap();
    let chord = |mm: f64| Params {
        chord: DistTol::new(Length::new(mm)),
        ..Params::default()
    };
    let Err(Error::Failed { what, detail }) = mesh(brep, solid, &chord(5e-4)) else {
        panic!("wanted mesh-surf gap");
    };
    assert_eq!(what, "mesh-surf gap", "{detail}");
    let advised: f64 = detail
        .split("at least ")
        .nth(1)
        .and_then(|s| s.split(" mm").next())
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("no advised chord in {detail}"));
    if let Err(Error::Failed { what, detail }) = mesh(brep, solid, &chord(advised)) {
        assert_ne!(what, "mesh-surf gap", "{detail}");
    }
}

#[test]
#[ignore = "#2059: the reader refuses the flipped loop (LoopNotClosed) instead of widening its edge"]
fn a_flipped_oriented_edge_is_refused_by_the_gap_gate() {
    // oracle: fixture AD's seeded table (plan #1994, #2000): `nist_ftc_11_asme1_rb` with `#81` turned `.T.`.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/nist/nist_ftc_11_asme1_rb.stp");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    const OLD: &str = "#81=ORIENTED_EDGE('',*,*,#80,.F.);";
    assert_eq!(text.matches(OLD).count(), 1, "{OLD} must occur once");
    let flipped = text.replace(OLD, "#81=ORIENTED_EDGE('',*,*,#80,.T.);");
    let model = rumi_step::read(flipped.as_bytes(), IMPORT_BOOLEAN, BrepChecks)
        .unwrap_or_else(|e| panic!("{e}"));
    let brep = &model.solids[0].brep;
    let solid = brep.solid_ids().next().unwrap();
    match mesh(brep, solid, &Params::default()) {
        Err(Error::Failed { what, detail }) => assert_eq!(what, "mesh-surf gap", "{detail}"),
        other => panic!("wanted mesh-surf gap, got {other:?}"),
    }
}
