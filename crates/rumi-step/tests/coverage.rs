//! Plan #1366 O1 and O2: the filleted boss reads and matches OCCT and its closed form, and a whole torus is refused.
//!
//! oracle: reference OCCT `step_import` (`fixtures/step/boss.oracle.json`, `boss.mass.json`, ADR-0004);
//! closed-form Pappus, V = 2000 + 760 pi / 3 - pi^2 mm^3 for the boss (a 20 x 20 x 5 plate, a boss R 5 x 10, the base
//! and top rims filleted at 1 mm)

use std::path::PathBuf;

use rumi_core::tolerance::{IMPORT_BOOLEAN, MASS_OCCT_BSPLINE_REL, ORACLE_BBOX, ORACLE_BBOX_TESS};
use rumi_validate::{BrepChecks, Validate};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Record {
    free_curves: usize,
    volumes: Vec<Volume>,
}

#[derive(Debug, Deserialize)]
struct Volume {
    faces: usize,
    edges: usize,
    degenerate_edges: usize,
    bbox: Bbox,
    #[serde(default)]
    tessellation_bbox: Option<Bbox>,
}

#[derive(Debug, Deserialize)]
struct Bbox {
    min: [f64; 3],
    max: [f64; 3],
}

#[derive(Debug, Deserialize)]
struct MassRecord {
    volumes: Vec<MassVolume>,
}

#[derive(Debug, Deserialize)]
struct MassVolume {
    area: f64,
    volume: f64,
    centroid: [f64; 3],
}

fn xyz(p: rumi_core::units::Point3) -> [f64; 3] {
    [p.x.value(), p.y.value(), p.z.value()]
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step")
}

fn json<T: for<'de> Deserialize<'de>>(name: &str) -> T {
    let path = fixtures().join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Reads `fixtures/step/<stem>.step` and checks it against `<stem>.oracle.json` and `<stem>.mass.json`: validate,
/// counts, both box tiers, and area, volume and centroid at `MASS_OCCT_BSPLINE_REL`. Returns rumi's volume.
fn matches_oracle(stem: &str) -> f64 {
    let bytes = std::fs::read(fixtures().join(format!("{stem}.step"))).unwrap();
    let model =
        rumi_step::read(&bytes, IMPORT_BOOLEAN, BrepChecks).unwrap_or_else(|e| panic!("{e}"));
    for s in &model.solids {
        let report = s.brep.validate();
        assert!(report.is_pass(), "{stem}: {report}");
    }
    let r: Record = json(&format!("{stem}.oracle.json"));
    let summary = model.summary().unwrap();
    assert_eq!(summary.free_curves, r.free_curves, "{stem}");
    assert_eq!(r.free_curves, 0, "{stem}");
    assert_eq!(summary.solids.len(), 1, "{stem}");
    assert_eq!(r.volumes.len(), 1, "{stem}");
    let (s, v) = (&summary.solids[0], &r.volumes[0]);
    assert_eq!(s.faces, v.faces, "{stem}");
    assert_eq!(s.edges, v.edges - v.degenerate_edges, "{stem}");
    let (tess, loose) = (
        ORACLE_BBOX_TESS.length().value(),
        ORACLE_BBOX.length().value(),
    );
    let (lo, hi) = (xyz(s.bbox.0), xyz(s.bbox.1));
    let t = v.tessellation_bbox.as_ref().unwrap_or(&v.bbox);
    for a in 0..3 {
        assert!(
            (lo[a] - t.min[a]).abs() <= tess && (hi[a] - t.max[a]).abs() <= tess,
            "{stem}: box {lo:?} {hi:?} vs tessellation {t:?}"
        );
        assert!(
            lo[a] >= v.bbox.min[a] - loose && hi[a] <= v.bbox.max[a] + loose,
            "{stem}: box {lo:?} {hi:?} outside {:?}",
            v.bbox
        );
    }

    let m = rumi_brep::mass::properties(
        &model.solids[0].brep,
        model.solids[0].brep.solid_ids().next().unwrap(),
    )
    .expect("mass properties");
    let got = MassVolume {
        area: m.area.value(),
        volume: m.volume.value(),
        centroid: [
            m.centroid.x.value(),
            m.centroid.y.value(),
            m.centroid.z.value(),
        ],
    };
    let occt = &json::<MassRecord>(&format!("{stem}.mass.json")).volumes[0];
    println!(
        "{stem}\n  area     rumi {:.9} OCCT {:.9}\n  volume   rumi {:.9} OCCT {:.9}\n  centroid rumi {:?} OCCT {:?}",
        got.area, occt.area, got.volume, occt.volume, got.centroid, occt.centroid
    );
    let rel = MASS_OCCT_BSPLINE_REL.ratio().value();
    let near = |g: f64, w: f64| (g - w).abs() <= rel * w.abs().max(1.0);
    assert!(
        near(got.area, occt.area),
        "area {} vs {}",
        got.area,
        occt.area
    );
    assert!(
        near(got.volume, occt.volume),
        "volume {} vs {}",
        got.volume,
        occt.volume
    );
    for a in 0..3 {
        assert!(
            near(got.centroid[a], occt.centroid[a]),
            "centroid {:?} vs {:?}",
            got.centroid,
            occt.centroid
        );
    }
    got.volume
}

/// Plan #1366 O1: the boss (two `TOROIDAL_SURFACE`s, the concave (6, 1) and the convex (4, 1)) reads, passes
/// `validate()`, matches the oracle's counts and both box tiers (spec E3-06 "Bounding box"), and its area, volume and
/// centroid match OCCT; the volume also matches the Pappus closed form. The solid's planar faces bounded by circles
/// have fitted pcurves, so the mass tier is `MASS_OCCT_BSPLINE_REL` (ADR-0029).
#[test]
fn boss_matches_the_oracle() {
    let volume = matches_oracle("boss");
    let pi = std::f64::consts::PI;
    let closed = 2000.0 + 760.0 * pi / 3.0 - pi * pi;
    let rel = MASS_OCCT_BSPLINE_REL.ratio().value();
    println!("boss closed form {closed:.9}");
    assert!(
        (volume - closed).abs() <= rel * closed.abs().max(1.0),
        "volume {volume} vs closed form {closed}"
    );
}

/// Plan #1366 O3: a rational B-spline surface and curve (complex instances) read and match OCCT, counts and both box
/// tiers included.
///
/// oracle: reference OCCT `step_import` (`fixtures/step/rational.oracle.json`, `rational.mass.json`, ADR-0004)
#[test]
#[ignore = "#1378: rational complex instances are not read yet"]
fn rational_matches_the_oracle() {
    matches_oracle("rational");
}

/// Gmsh 4.15.2 (OCCT 7.8.1), `gmsh.model.occ.addTorus(0, 0, 0, 10, 2)` then `gmsh.write("t.step")`: one face closed
/// in `u` and in `v`, its loop two `SEAM_CURVE`s each used twice. `FILE_NAME` is pinned (the timestamp).
const WHOLE_TORUS: &str = "ISO-10303-21;
HEADER;
FILE_NAME('Open CASCADE Shape Model','2026-01-01T00:00:00',('Author'),(
    'Open CASCADE'),'Open CASCADE STEP processor 7.8','Open CASCADE 7.8'
  ,'Unknown');
FILE_DESCRIPTION(('Open CASCADE Model'),'2;1');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
#1 = APPLICATION_PROTOCOL_DEFINITION('international standard',
  'automotive_design',2000,#2);
#2 = APPLICATION_CONTEXT(
  'core data for automotive mechanical design processes');
#3 = SHAPE_DEFINITION_REPRESENTATION(#4,#10);
#4 = PRODUCT_DEFINITION_SHAPE('','',#5);
#5 = PRODUCT_DEFINITION('design','',#6,#9);
#6 = PRODUCT_DEFINITION_FORMATION('','',#7);
#7 = PRODUCT('Open CASCADE STEP translator 7.8 1',
  'Open CASCADE STEP translator 7.8 1','',(#8));
#8 = PRODUCT_CONTEXT('',#2,'mechanical');
#9 = PRODUCT_DEFINITION_CONTEXT('part definition',#2,'design');
#10 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#11,#15),#73);
#11 = AXIS2_PLACEMENT_3D('',#12,#13,#14);
#12 = CARTESIAN_POINT('',(0.,0.,0.));
#13 = DIRECTION('',(0.,0.,1.));
#14 = DIRECTION('',(1.,0.,-0.));
#15 = MANIFOLD_SOLID_BREP('',#16);
#16 = CLOSED_SHELL('',(#17));
#17 = ADVANCED_FACE('',(#18),#31,.T.);
#18 = FACE_BOUND('',#19,.T.);
#19 = EDGE_LOOP('',(#20,#49,#71,#72));
#20 = ORIENTED_EDGE('',*,*,#21,.F.);
#21 = EDGE_CURVE('',#22,#22,#24,.T.);
#22 = VERTEX_POINT('',#23);
#23 = CARTESIAN_POINT('',(12.,-2.939152317954E-15,-4.898587196589E-16));
#24 = SEAM_CURVE('',#25,(#30,#42),.PCURVE_S1.);
#25 = CIRCLE('',#26,12.);
#26 = AXIS2_PLACEMENT_3D('',#27,#28,#29);
#27 = CARTESIAN_POINT('',(0.,0.,-4.898587196589E-16));
#28 = DIRECTION('',(0.,0.,1.));
#29 = DIRECTION('',(1.,0.,-0.));
#30 = PCURVE('',#31,#36);
#31 = TOROIDAL_SURFACE('',#32,10.,2.);
#32 = AXIS2_PLACEMENT_3D('',#33,#34,#35);
#33 = CARTESIAN_POINT('',(0.,0.,0.));
#34 = DIRECTION('',(0.,0.,1.));
#35 = DIRECTION('',(1.,0.,-0.));
#36 = DEFINITIONAL_REPRESENTATION('',(#37),#41);
#37 = LINE('',#38,#39);
#38 = CARTESIAN_POINT('',(0.,6.28318530718));
#39 = VECTOR('',#40,1.);
#40 = DIRECTION('',(1.,0.));
#41 = ( GEOMETRIC_REPRESENTATION_CONTEXT(2) 
PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('2D SPACE',''
  ) );
#42 = PCURVE('',#31,#43);
#43 = DEFINITIONAL_REPRESENTATION('',(#44),#48);
#44 = LINE('',#45,#46);
#45 = CARTESIAN_POINT('',(0.,0.));
#46 = VECTOR('',#47,1.);
#47 = DIRECTION('',(1.,0.));
#48 = ( GEOMETRIC_REPRESENTATION_CONTEXT(2) 
PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('2D SPACE',''
  ) );
#49 = ORIENTED_EDGE('',*,*,#50,.F.);
#50 = EDGE_CURVE('',#22,#22,#51,.T.);
#51 = SEAM_CURVE('',#52,(#57,#64),.PCURVE_S1.);
#52 = CIRCLE('',#53,2.);
#53 = AXIS2_PLACEMENT_3D('',#54,#55,#56);
#54 = CARTESIAN_POINT('',(10.,-2.449293598295E-15,0.));
#55 = DIRECTION('',(-2.449293598295E-16,-1.,0.));
#56 = DIRECTION('',(1.,-2.449293598295E-16,0.));
#57 = PCURVE('',#31,#58);
#58 = DEFINITIONAL_REPRESENTATION('',(#59),#63);
#59 = LINE('',#60,#61);
#60 = CARTESIAN_POINT('',(6.28318530718,-0.));
#61 = VECTOR('',#62,1.);
#62 = DIRECTION('',(0.,1.));
#63 = ( GEOMETRIC_REPRESENTATION_CONTEXT(2) 
PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('2D SPACE',''
  ) );
#64 = PCURVE('',#31,#65);
#65 = DEFINITIONAL_REPRESENTATION('',(#66),#70);
#66 = LINE('',#67,#68);
#67 = CARTESIAN_POINT('',(0.,-0.));
#68 = VECTOR('',#69,1.);
#69 = DIRECTION('',(0.,1.));
#70 = ( GEOMETRIC_REPRESENTATION_CONTEXT(2) 
PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('2D SPACE',''
  ) );
#71 = ORIENTED_EDGE('',*,*,#21,.T.);
#72 = ORIENTED_EDGE('',*,*,#50,.T.);
#73 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) 
GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#77)) GLOBAL_UNIT_ASSIGNED_CONTEXT(
(#74,#75,#76)) REPRESENTATION_CONTEXT('Context #1',
  '3D Context with UNIT and UNCERTAINTY') );
#74 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );
#75 = ( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) );
#76 = ( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() );
#77 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#74,
  'distance_accuracy_value','confusion accuracy');
#78 = PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#7));
ENDSEC;
END-ISO-10303-21;
";

/// Plan #1366 O2: a whole torus (a face closed in `u` and `v`) is refused with the surface's id (`#31`), never read.
/// The fillet torus (closed in `u` only) reads; a torus closed in `v` too still has no seam to synthesise.
///
/// oracle: spec E3-06 as amended (the coverage table's torus row names the refused forms)
#[test]
fn whole_torus_is_unsupported() {
    match rumi_step::read(WHOLE_TORUS.as_bytes(), IMPORT_BOOLEAN, BrepChecks) {
        Err(rumi_step::Error::Unsupported { entity, id }) => {
            assert_eq!(entity, "TOROIDAL_SURFACE");
            assert_eq!(id, 31);
        }
        other => panic!("wanted Unsupported TOROIDAL_SURFACE #31, got {other:?}"),
    }
}
