//! A face whose edge or vertex tolerance exceeds the chord meshes, and the gap is listed (ADR-0093); plan #2051 O2 refused
//! it, which the first two tests' names are from.
//!
//! oracle: fixture `fixtures/step/gap.py` (a 10 mm cube, one vertex moved 0.01 mm, the factor of ten from the
//! roadmap exit); property `rumi-validate` watertightness
//! oracle: fixture `fixtures/step/beyond.py`; property at the advised chord no gap is listed

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::tolerance::{DistTol, IMPORT_BOOLEAN};
use rumi_core::units::Length;
use rumi_mesh_surf::{Params, file_gaps, mesh};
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

    let listed = |params: &Params| file_gaps(brep, solid, params, &BTreeMap::new());
    assert!(listed(&chord(0.1)).is_empty());

    // Ten times below: a mesh that passes them too, and the list names the face, the entity and its tolerance.
    let m = mesh(brep, solid, &chord(0.001)).unwrap_or_else(|e| panic!("{e}"));
    let report = m.validate();
    assert!(report.is_pass(), "{report}");
    assert_eq!(report.ran(), Check::SURFACE);
    let gaps = listed(&chord(0.001));
    // What the refusal named before ADR-0093: the first of the largest, in the order the faces' loops meet them.
    let named = gaps.first().map(|g| (g.face.index(), g.at.to_string()));
    assert_eq!(named, Some((0, "edge 0".to_string())));
    assert!(gaps[0].size.value() > 0.001, "{gaps:?}");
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
    let listed = |mm: f64| file_gaps(brep, solid, &chord(mm), &BTreeMap::new());
    let gaps = listed(5e-4);
    assert!(!gaps.is_empty());
    let advised = gaps[0].advised_chord().length().value();
    for mm in [5e-4, advised] {
        let m = mesh(brep, solid, &chord(mm)).unwrap_or_else(|e| panic!("chord {mm}: {e}"));
        let report = m.validate();
        assert!(report.is_pass(), "chord {mm}: {report}");
    }
    assert!(listed(advised).is_empty(), "at {advised} mm");
}

#[test]
fn a_flipped_oriented_edge_is_refused_by_the_gap_gate() {
    // oracle: fixture AD's seeded table (plan #1994, #2000): `nist_ftc_11_asme1_rb` with `#81` turned `.T.` uses edge
    // `#80` the same way twice; `read` refuses it before any mesh (ADR-0045, Amendment 2026-11-15).
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/nist/nist_ftc_11_asme1_rb.stp");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    const OLD: &str = "#81=ORIENTED_EDGE('',*,*,#80,.F.);";
    assert_eq!(text.matches(OLD).count(), 1, "{OLD} must occur once");
    let flipped = text.replace(OLD, "#81=ORIENTED_EDGE('',*,*,#80,.T.);");
    let e = rumi_step::read(flipped.as_bytes(), IMPORT_BOOLEAN, BrepChecks)
        .err()
        .unwrap_or_else(|| panic!("the flipped copy must be refused"));
    assert!(
        matches!(&e, rumi_step::Error::LoopNotClosed { .. }),
        "{e:?}"
    );
}
