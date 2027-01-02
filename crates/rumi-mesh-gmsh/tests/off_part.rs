//! ADR-0101: a mesh Gmsh made that lies far off the round faces of its part is warned of in its run, with the distance, the
//! place and an element size that follows the part; one that follows its part is not.
//!
//! oracle: closed-form the rims of `nist_ftc_11` are tori about +z of minor radius 1.5 mm and major radii 30 and 17.5 mm
//! (`TOROIDAL_SURFACE` #168 and #180 of the file), so a point (x, y, z) lies |hypot(hypot(x, y) - major, z) - 1.5| off one

use std::f64::consts::SQRT_2;
use std::path::{Path, PathBuf};
use std::process::Command;

use rumi_core::tolerance::{IMPORT_BOOLEAN, IMPORT_HEAL};
use rumi_core::{Length, Point3};
use rumi_jobs::Run;
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::{
    ElementOrder, Error, GmshSettings, MeshSpec, mesh_step_set, mesh_step_spec, open_mesh,
    read_run, run_warnings,
};

fn fresh(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rumi-off-part-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn step(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step")
        .join(name)
}

fn spec(size: f64) -> MeshSpec {
    MeshSpec {
        size: Length::new(size),
        order: ElementOrder::Linear,
        boolean_tolerance: IMPORT_BOOLEAN.length(),
    }
}

fn linear(step: &Path, size: f64, root: &Path) -> (Run, VolumeMesh) {
    mesh_step_spec(step, &spec(size), root).unwrap()
}

/// The STEP file that Gmsh writes into `root` after the lines of Python `make`, in which `occ` makes the part.
fn made_by_gmsh(root: &Path, make: &str) -> PathBuf {
    let part = root.join("part.step");
    let code = format!(
        "import gmsh, sys\ngmsh.initialize()\nocc = gmsh.model.occ\n{make}\nocc.synchronize()\ngmsh.write(sys.argv[1])"
    );
    let out = (Command::new("python3").args(["-I", "-c", &code]).arg(&part))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    part
}

/// What `text` has after `start`, up to `end`.
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let found = (text.split_once(start)).and_then(|(_, rest)| rest.split_once(end));
    found
        .unwrap_or_else(|| panic!("{text:?} lacks {start:?} .. {end:?}"))
        .0
}

/// Given a ring whose rims are half-rounds of 1.5 mm radius, meshed at 3.2 mm, so that one element spans a rim; when the run
/// is made and reused; then it warns of the rim's face, its distance off, its radius and a place that lies that far off; and meshed at
/// the size the text names, it warns of nothing.
#[test]
fn a_rim_cut_off_by_its_elements_is_told_with_a_size_that_follows_it() {
    let (root, part) = (fresh("rim"), step("nist/nist_ftc_11_asme1_rb.stp"));
    let (made, mesh) = linear(&part, 3.2, &root);
    let texts = run_warnings(&made.dir).unwrap();
    let [text] = &texts[..] else {
        panic!("one text: {texts:?}");
    };

    let tag = between(text, "The worst is \"", "\"");
    let corners = |t: &[usize; 3]| t.map(|n| mesh.nodes[n]).map(|p| [p.x, p.y, p.z]);
    let off = |p: [f64; 3]| {
        let from_axis = p[0].hypot(p[1]);
        let major = if from_axis > 24.0 { 30.0 } else { 17.5 };
        ((from_axis - major).hypot(p[2]) - 1.5).abs()
    };
    // The largest distance at the middles of the edges and of the triangles.
    let farthest = (mesh.boundary[tag].iter().map(corners))
        .flat_map(|c| {
            let mix = |w: [f64; 3]| -> [f64; 3] {
                std::array::from_fn(|k| (0..3).map(|i| w[i] * c[i][k].value()).sum())
            };
            let third = 1.0 / 3.0;
            [
                [0.5, 0.5, 0.0],
                [0.0, 0.5, 0.5],
                [0.5, 0.0, 0.5],
                [third; 3],
            ]
            .map(mix)
        })
        .map(off)
        .fold(0.0, f64::max);
    let told = between(
        text,
        &format!("\"{tag}\", "),
        " mm off at a radius of 1.5 mm",
    );
    assert_eq!(told, format!("{farthest:.1}"), "{text}");
    let place: Vec<f64> = between(text, "near (", ") mm")
        .split(", ")
        .map(|x| x.parse().unwrap())
        .collect();
    let there = off([place[0], place[1], place[2]]);
    assert_eq!(format!("{there:.1}"), told, "{text}");

    let (again, _) = linear(&part, 3.2, &root);
    assert!(again.hit);
    assert_eq!(run_warnings(&again.dir).unwrap(), texts);

    let size = between(text, "an element size of ", " mm or less");
    let (followed, _) = linear(&part, size.parse().unwrap(), &root);
    assert_eq!(run_warnings(&followed.dir).unwrap(), [""; 0], "at {size}");
}

/// Given the same ring at the same 3.2 mm; when it is meshed again with the `elements_per_turn` that the warning names; then nothing is
/// warned of, and it takes fewer elements than the size the warning names, which holds for the whole part.
/// oracle: property a circle of twelve elements lies 1 - cos(15 degrees) = 0.034 of its radius off at most
#[test]
fn the_elements_per_turn_that_the_warning_names_follow_the_rim() {
    let (root, part) = (fresh("turn"), step("nist/nist_ftc_11_asme1_rb.stp"));
    let (made, _) = linear(&part, 3.2, &root);
    let texts = run_warnings(&made.dir).unwrap();
    let named = between(&texts[0], "elements_per_turn ", " ");
    let settings = GmshSettings {
        elements_per_turn: Some(named.parse().unwrap()),
        ..GmshSettings::default()
    };
    let (turned, mesh) = mesh_step_set(&part, &spec(3.2), &settings, &root).unwrap();
    assert_eq!(run_warnings(&turned.dir).unwrap(), [""; 0], "at {named}");
    let size = between(&texts[0], "an element size of ", " mm or less");
    let (_, fine) = linear(&part, size.parse().unwrap(), &root);
    let (turned, fine) = (mesh.tets.len(), fine.tets.len());
    println!("{turned} elements, {fine} at {size} mm");
    assert!(turned < fine, "{turned} elements, {fine} at {size} mm");
}

/// Given a cone meshed at 2.9 mm; when its run is made; then nothing is warned of: the few elements that meet at the tip each turn
/// through much of a circle at every size, so the cone is judged by the radius of its base.
/// oracle: property the reference measurement of ADR-0101 (Gmsh's own closest points) has this mesh 0.361 mm off at most, 0.375
/// of the cone's radius there and 0.065 of the largest
#[test]
fn the_tip_of_a_cone_is_not_told() {
    let (run, _) = linear(&step("apex.step"), 2.9, &fresh("tip"));
    assert_eq!(run_warnings(&run.dir).unwrap(), [""; 0]);
}

/// Given `bar.step` with one of its planes written as a line swept along a vector, a surface `rumi-step` does not read; when it is
/// meshed; then the mesh is made, and its run says that it was not compared with the part, and why.
/// oracle: property the swept line is the plane it replaces, so Gmsh gives the bar's 10 000 mm^3
#[test]
fn a_part_rumi_cannot_read_is_meshed_and_not_compared() {
    let root = fresh("unread");
    let bar = std::fs::read_to_string(step("bar.step")).unwrap();
    let plane = "#32 = PLANE('',#33);";
    assert!(bar.contains(plane));
    let swept = "#32 = SURFACE_OF_LINEAR_EXTRUSION('',#27,#9002);\n\
                 #9001 = DIRECTION('',(0.,-1.,0.));\n#9002 = VECTOR('',#9001,1.);";
    let part = root.join("swept.step");
    std::fs::write(&part, bar.replace(plane, swept)).unwrap();
    let (run, mesh) = linear(&part, 10.0, &root);
    assert!(!mesh.tets.is_empty());
    let texts = run_warnings(&run.dir).unwrap();
    let [text] = &texts[..] else {
        panic!("one text: {texts:?}");
    };
    for part in ["was not compared", "SURFACE_OF_LINEAR_EXTRUSION"] {
        assert!(text.contains(part), "{text:?} lacks {part:?}");
    }

    let (run, _) = linear(&step("bar.step"), 10.0, &root);
    assert_eq!(run_warnings(&run.dir).unwrap(), [""; 0]);
}

/// Given a round part whose side is lofted through three circles, so that its file has an edge where the side meets itself and
/// `rumi-step` makes a solid of it that a debug build's checks refuse; when it is meshed; then it is compared all the same.
/// oracle: property the comparison reads surfaces and no edges; and at 2 mm the 31 mm round the narrowest circle take 16 elements, far
/// over the seven of ADR-0101, so there is nothing to warn of
#[test]
fn a_part_whose_edges_fail_a_check_is_compared() {
    let root = fresh("loft");
    let part = made_by_gmsh(
        &root,
        "rings = [occ.addCurveLoop([occ.addCircle(0, 0, z, r)]) for z, r in ((0, 10), (10, 7), (20, 5))]\n\
         occ.addThruSections(rings, makeSolid=True)",
    );
    let (run, _) = linear(&part, 2.0, &root);
    assert_eq!(run_warnings(&run.dir).unwrap(), [""; 0]);
}

/// Given a barrel with three lenses bonded in it, four solids; when it is meshed at 3.9 mm; then every face is compared with the solid
/// it belongs to, and nothing is warned of.
/// oracle: property the reference measurement of ADR-0101 has this mesh 0.065 of a radius off at most
#[test]
fn every_solid_of_a_part_is_compared() {
    let (run, mesh) = linear(&step("triplet.step"), 3.9, &fresh("solids"));
    let regions: std::collections::BTreeSet<&String> = mesh.regions.iter().collect();
    assert_eq!(regions.len(), 4);
    assert_eq!(run_warnings(&run.dir).unwrap(), [""; 0]);
}

/// Given a run whose file of warnings is damaged; when they are asked for; then that is an error that names the file, and not a run
/// with nothing to warn of.
#[test]
fn a_damaged_file_of_warnings_is_an_error() {
    let root = fresh("damaged");
    std::fs::write(root.join("mesh_notes.json"), "{").unwrap();
    let e = run_warnings(&root).expect_err("not a file of warnings");
    assert!(matches!(e, Error::Io(_)), "{e:?}");
    assert!(e.to_string().contains("mesh_notes.json"), "{e}");
}

/// Given a plate with a round groove that runs out in its top at both ends, meshed so coarsely that every node of the groove lies on
/// its rim, and so in the plate's top, and the groove is gone; when the run is made; then the groove is told, and not taken for a
/// part of the flat face it was cut into.
/// oracle: closed-form the groove is the outside of a torus of minor radius 1.5 mm and major radius 100 mm, whose axis runs along y
/// through (0, 0, 100.1): so it is 1.4 mm deep, and a point lies |hypot(hypot(x, z - 100.1) - 100, y) - 1.5| off it
#[test]
fn a_groove_the_mesh_has_lost_is_told() {
    let root = fresh("groove");
    let part = made_by_gmsh(
        &root,
        "plate = occ.addBox(-30, -10, -10, 60, 20, 10)\n\
         tube = occ.addCircle(0, 0, 200.1, 1.5, -1, 0, 6.283185307179586, [1, 0, 0], [0, 0, -1])\n\
         tube = occ.addPlaneSurface([occ.addCurveLoop([tube])])\n\
         ring = occ.revolve([(2, tube)], 0, 0, 100.1, 0, 1, 0, 6.283185307179586)\n\
         occ.cut([(3, plate)], [e for e in ring if e[0] == 3])\n\
         occ.synchronize()\n\
         occ.convertToNURBS(occ.getEntities(3))",
    );
    let (run, mesh) = linear(&part, 8.0, &root);
    let texts = run_warnings(&run.dir).unwrap();
    let [text] = &texts[..] else {
        panic!("one text: {texts:?}");
    };
    let tag = between(text, "The worst is \"", "\"");
    let depth = |n: &usize| mesh.nodes[*n].z.value().abs();
    let deepest = mesh.boundary[tag].iter().flatten().map(depth);
    assert!(deepest.fold(0.0, f64::max) <= IMPORT_HEAL.length().value());

    let told = between(
        text,
        &format!("\"{tag}\", "),
        " mm off at a radius of 1.5 mm",
    );
    let place = between(text, "near (", ") mm").split(", ");
    let place: Vec<f64> = place.map(|x| x.parse().unwrap()).collect();
    let from_axis = place[0].hypot(place[2] - 100.1);
    let off = ((from_axis - 100.0).hypot(place[1]) - 1.5).abs();
    assert_eq!(format!("{off:.1}"), told, "{text}");
}

/// How far the face `tag` of the Tet10 `mesh` lies off the holes of `cut_hole.step`, at the most, mm: at the middle of each triangle, at each
/// mid-edge node, and at the two points of the edge at 1/sqrt(2) of the way from there to its ends.
fn off_the_hole(mesh: &VolumeMesh, tag: &str) -> f64 {
    let (near, far) = ((1.0 + SQRT_2) / 4.0, (1.0 - SQRT_2) / 4.0);
    let (corner, mid) = (-1.0 / 9.0, 4.0 / 9.0);
    // The weights of the corners and of the mid-edge nodes, which are on the edges 0-1, 1-2 and 2-0.
    let mut weights = vec![[corner, corner, corner, mid, mid, mid]];
    for k in 0..3 {
        for (a, m, b) in [(0.0, 1.0, 0.0), (near, 0.5, far), (far, 0.5, near)] {
            let mut w = [0.0; 6];
            (w[k], w[(k + 1) % 3], w[3 + k]) = (a, b, m);
            weights.push(w);
        }
    }
    (mesh.boundary[tag].iter().zip(&mesh.boundary_mids[tag]))
        .map(|(&[a, b, c], &[d, e, f])| [a, b, c, d, e, f].map(|n| mesh.nodes[n]))
        .flat_map(|nodes| {
            weights.iter().map(move |w| {
                let sum = |c: fn(&Point3) -> Length| -> f64 {
                    (nodes.iter().zip(w)).map(|(p, w)| w * c(p).value()).sum()
                };
                [sum(|p| p.x), sum(|p| p.y), sum(|p| p.z)]
            })
        })
        .map(|[x, y, z]| {
            let across = if x < 20.0 { y } else { x - 40.0 };
            (across.hypot(z - 5.0) - 2.0).abs()
        })
        .fold(0.0, f64::max)
}

/// Given two cylinders, each with a hole of 2 mm radius (`cut_hole.step`), at 5 mm in quadratic, whose folded elements rumi repairs by moving nodes off the holes;
/// when it is meshed; then the run keeps the text of the repair and after it one that says how far off a hole the repaired mesh lies,
/// which is farther than the mesh Gmsh wrote; and a reused run says both, with the same repaired mesh.
/// oracle: closed-form the holes are the cylinders of radius 2 mm about the line along x through (0, 0, 5) and the one along y through (40, 0, 5)
#[test]
fn a_repaired_mesh_is_compared_as_the_run_keeps_it() {
    let (root, part) = (fresh("repaired"), step("cut_hole.step"));
    let spec = MeshSpec {
        order: ElementOrder::Quadratic,
        ..spec(5.0)
    };
    let (made, mesh) = mesh_step_spec(&part, &spec, &root).unwrap();
    let texts = run_warnings(&made.dir).unwrap();
    let [repair, off] = &texts[..] else {
        panic!("two texts: {texts:?}");
    };
    assert!(repair.contains("came out of Gmsh folded"), "{repair}");
    let tag = between(off, "The worst is \"", "\"");
    let told = between(
        off,
        &format!("\"{tag}\", "),
        " mm off at a radius of 2.0 mm",
    );
    let kept = off_the_hole(&mesh, tag);
    let digits = told.split_once('.').expect("decimals").1.len();
    assert_eq!(told, format!("{kept:.digits$}"), "{off}");

    // What Gmsh wrote, without the repair that the run's file asks for.
    let before = root.join("before");
    std::fs::create_dir_all(&before).unwrap();
    for file in ["mesh.msh", "names.json"] {
        std::fs::copy(made.dir.join(file), before.join(file)).unwrap();
    }
    let was = off_the_hole(&read_run(&before).unwrap(), tag);
    assert!(was < kept, "{was} mm before, {kept} after");

    let (again, same) = mesh_step_spec(&part, &spec, &root).unwrap();
    assert!(again.hit && same == mesh && open_mesh(&again.dir).unwrap() == mesh);
    assert_eq!(run_warnings(&again.dir).unwrap(), texts);
}

/// Given a block whose top is one freeform face folded into three fins, 1 mm apart and 10 mm high, meshed at 0.7 mm; when the run is made; then
/// it warns that the mesh lies far off that face, and not that it could not be compared.
/// oracle: property Gmsh made the mesh's nodes on that face, so it lies on a face of the STEP file
#[test]
fn a_face_folded_into_fins_is_compared() {
    let root = fresh("fins");
    let part = made_by_gmsh(
        &root,
        r#"
fold = [(k / 2, 10 * (i if k % 2 == 0 else 7 - i) / 7) for k in range(6) for i in range(8)]
points = [occ.addPoint(x, 0, z) for x, z in fold]
left, right = occ.addPoint(0, 0, -3), occ.addPoint(2.5, 0, -3)
top = occ.addBSpline(points)
sides = [occ.addLine(points[-1], right), occ.addLine(right, left), occ.addLine(left, points[0])]
section = occ.addPlaneSurface([occ.addCurveLoop([top] + sides)])
solid = [e for e in occ.extrude([(2, section)], 0, 5, 0) if e[0] == 3]
occ.remove([(0, p) for p in points])
occ.synchronize()
occ.convertToNURBS(solid)
"#,
    );
    let (made, _) = linear(&part, 0.7, &root);
    let texts = run_warnings(&made.dir).unwrap();
    let [text] = &texts[..] else {
        panic!("one text: {texts:?}");
    };
    assert!(text.contains("far off the part on 1 of its"), "{text}");
}
