//! Plan #2664 M1 (#2786): `nist_ctc_05_asme1_rd` read healed meshes at default `Params` with the surface checks.
//!
//! oracle: property the surface checks (spike #2776, cause 4: one outlier edge end blocked a vertex move)

use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_HEAL};
use rumi_mesh_surf::{Params, mesh};
use rumi_validate::{BrepChecks, Check, Validate};

#[test]
fn healed_ctc_05_meshes_with_the_surface_checks() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/nist/nist_ctc_05_asme1_rd.stp");
    let bytes = std::fs::read(path).unwrap();
    let healed = rumi_step::read_healed(&bytes, IMPORT_BOOLEAN, IMPORT_HEAL, BrepChecks)
        .unwrap_or_else(|e| panic!("{e}"));
    for (k, s) in healed.model.solids.iter().enumerate() {
        let solid = s.brep.solid_ids().next().unwrap();
        let m = mesh(&s.brep, solid, &Params::default()).unwrap_or_else(|e| panic!("{k}: {e}"));
        let report = m.validate();
        assert!(report.is_pass(), "{k}: {report}");
        assert_eq!(report.ran(), Check::SURFACE, "{k}");
    }
}
