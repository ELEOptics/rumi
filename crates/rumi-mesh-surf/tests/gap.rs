//! Plan #2051 O2: a face whose edge or vertex tolerance exceeds the chord is refused, and meshes under a wider one.
//!
//! oracle: fixture `fixtures/step/gap.py` (a 10 mm cube, one vertex moved 0.01 mm, the factor of ten from the
//! roadmap exit); property `rumi-validate` watertightness

use std::path::PathBuf;

use rumi_core::Error;
use rumi_core::tolerance::{DistTol, IMPORT_BOOLEAN};
use rumi_core::units::Length;
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::{BrepChecks, Check, Validate};

#[test]
#[ignore = "#2055: mesh has no chord gate yet; the chord-gate item (#2056) unskips this"]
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
