# The probe behind plan #3668

Scratch code, never merged. In a clone outside the tree, at 878f48ce: apply the diff, add the example, then
`cargo run --release -p rumi-mesh-surf --example be -- <file.step> <chord_mm, 0 for the default> <angle floor, degrees>`.

- `RUMI_FACE_LOG=1` prints each refinement pass.
- `RUMI_FIX=skip` removes the cause: an angle-only triangle takes no point when its circumcentre is outside its circle in the plane.
- `RUMI_MISS=1` reads the chord miss at the closest point instead of the `(u, v)` centroid. No result in the plan used it.

## The shapes: `shapes.py <output folder>`

With the Gmsh venv's `bin` on `PATH`. `lean`, `torus` and `ellipse` are the shapes of #3594 and #3595; `round` is the control.

```python
import gmsh, sys, os
out = sys.argv[1]
def lean(occ):
    disk = occ.addDisk(0, 0, 0, 2, 2)
    pts = [occ.addPoint(*p) for p in ((0, 0, 0), (0, 10, 10), (0, 10, 20))]
    occ.addPipe([(2, disk)], occ.addWire([occ.addBezier(pts)]))
def torus(occ):
    occ.dilate([(3, occ.addTorus(0, 0, 0, 10, 3))], 0, 0, 0, 1, 0.7, 1)
def ellipse(occ):
    occ.dilate([(3, occ.addCylinder(0, 0, 0, 0, 0, 10, 5))], 0, 0, 0, 1, 0.6, 1)
def round_(occ):
    occ.addCylinder(0, 0, 0, 0, 0, 10, 5)
for make in (lean, torus, ellipse, round_):
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    make(gmsh.model.occ)
    gmsh.model.occ.synchronize()
    rest = [e for d in (2, 1, 0) for e in gmsh.model.getEntities(d)]
    gmsh.model.occ.remove(rest, recursive=False)
    gmsh.model.occ.synchronize()
    gmsh.write(os.path.join(out, make.__name__.strip("_") + ".step"))
    gmsh.finalize()
```

## The holed cylinder: `hole.py <output folder>`

#3595's second shape, run as `shapes.py` is.

```python
import gmsh, sys, os
gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
part = [(3, occ.addCylinder(0, 0, 0, 0, 0, 10, 5))]
occ.dilate(part, 0, 0, 0, 1, 0.6, 1)
occ.cut(part, [(3, occ.addCylinder(0, 0, 5, 20, 0, 0, 1))])
occ.synchronize()
gmsh.write(os.path.join(sys.argv[1], "ellipse_hole.step"))
gmsh.finalize()
```

## `crates/rumi-mesh-surf/src/refine.rs`

```diff
diff --git a/crates/rumi-mesh-surf/src/refine.rs b/crates/rumi-mesh-surf/src/refine.rs
index 021b3e1d..bd878860 100644
--- a/crates/rumi-mesh-surf/src/refine.rs
+++ b/crates/rumi-mesh-surf/src/refine.rs
@@ -696,7 +696,12 @@ pub(crate) fn refine<P: Plane + ?Sized>(
             let chord_or_normal = match verdict.get(t) {
                 Some(&v) => v,
                 None => {
-                    let miss = plane.miss(brep, face, &uv, g)?;
+                    let mut miss = plane.miss(brep, face, &uv, g)?;
+                    if miss > chord && std::env::var("RUMI_MISS").is_ok() {
+                        let l = rumi_core::units::Length::new;
+                        let h = rumi_brep::query::closest_point(brep, face, Point3 { x: l(g[0]), y: l(g[1]), z: l(g[2]) });
+                        if let Ok(h) = h { let q = xyz(h.point); miss = (0..3).map(|k| (q[k] - g[k]).powi(2)).sum::<f64>().sqrt(); }
+                    }
                     let fixed = if offsets.is_empty() {
                         Vec::new()
                     } else {
@@ -779,6 +784,16 @@ pub(crate) fn refine<P: Plane + ?Sized>(
                 }
             }
         }
+        if std::env::var("RUMI_FACE_LOG").is_ok() {
+            let sample = bad_tris.first().map(|(t, c)| {
+                let uv = t.map(|i| plane.corner_uv(cdt, i));
+                let g = [0, 1, 2].map(|k| c.iter().map(|c| c[k]).sum::<f64>() / 3.0);
+                let miss = plane.miss(brep, face, &uv, g).unwrap();
+                let near = rumi_brep::query::closest_point(brep, face, Point3 { x: rumi_core::units::Length::new(g[0]), y: rumi_core::units::Length::new(g[1]), z: rumi_core::units::Length::new(g[2]) }).map(|h| format!("{h:?}"));
+                format!("uv {uv:?} xyz {c:?} uvmiss {miss:.5} near {near:?}")
+            });
+            eprintln!("FACE {} verts {} tris {} bad {} under {under} {}", face.index(), cdt.num_vertices(), tris.len(), bad.len(), sample.unwrap_or_default());
+        }
         if bad.is_empty() && under == 0 {
             return Ok(());
         }
@@ -853,6 +868,21 @@ pub(crate) fn refine<P: Plane + ?Sized>(
         }
         // The triangles bad by angle only that asked: the "no lower" end counts the others.
         let mut angle_asking = 0usize;
+        let fix = std::env::var("RUMI_FIX").unwrap_or_default();
+        let circle = |t: [usize; 3]| {
+            let q = t.map(|i| cdt.vertex(FixedVertexHandle::from_index(i)).position());
+            let (bx, by, cx, cy) = (q[1].x - q[0].x, q[1].y - q[0].y, q[2].x - q[0].x, q[2].y - q[0].y);
+            let d = 2.0 * (bx * cy - by * cx);
+            let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
+            let (x, y) = ((cy * b2 - by * c2) / d, (bx * c2 - cx * b2) / d);
+            ([q[0].x + x, q[0].y + y], x.hypot(y))
+        };
+        let missed = |a: &AngleBad| { let (c, r) = circle(a.t); (a.at[0] - c[0]).hypot(a.at[1] - c[1]) >= r };
+        if std::env::var("RUMI_FACE_LOG").is_ok() {
+            let n = angle_only.iter().filter(|a| missed(a)).count();
+            eprintln!("  OUT angle {} of {}; chord {} of {}", n, angle_only.len(), chord_cc.iter().filter(|(_, a)| missed(a)).count(), chord_cc.len());
+        }
+        if fix == "skip" { let m: Vec<bool> = angle_only.iter().map(missed).collect(); let mut i = 0; angle_only.retain(|_| { i += 1; !m[i - 1] }); }
         for a in &angle_only {
             let near = FixedVertexHandle::from_index(a.t[0]);
             let position = cdt.locate_with_hint(Point2::new(a.at[0], a.at[1]), near);
```

## `crates/rumi-mesh-surf/examples/be.rs`

```rust
use rumi_core::tolerance::{DistTol, IMPORT_BOOLEAN};
use rumi_core::units::{Angle, Length};
use rumi_mesh_surf::{Params, Sizing};
use rumi_validate::BrepChecks;
use std::collections::BTreeMap;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let chord: f64 = a[2].parse().unwrap();
    let ang: f64 = a[3].parse().unwrap();
    let m = rumi_step::read(&std::fs::read(&a[1]).unwrap(), IMPORT_BOOLEAN, BrepChecks).unwrap();
    for s in &m.solids {
        let mut p = Params { sizing: Some(Sizing { max_edge: Length::new(3.0), min_angle: Angle::new(ang.to_radians()) }), ..Params::default() };
        if chord > 0.0 { p.chord = DistTol::new(Length::new(chord)); }
        for id in s.brep.solid_ids() {
            let t = std::time::Instant::now();
            match rumi_mesh_surf::mesh(&s.brep, id, &p) {
                Ok(mesh) => {
                    let mut n: BTreeMap<String, usize> = BTreeMap::new();
                    for (t, v) in &mesh.boundary { n.insert(t.clone(), v.len()); }
                    println!("{} chord {chord} angle {ang}: tris {} nodes {} per face {n:?} {:.1}s", a[1], n.values().sum::<usize>(), mesh.nodes.len(), t.elapsed().as_secs_f64());
                }
                Err(e) => println!("{} chord {chord} angle {ang}: {e} {:.1}s", a[1], t.elapsed().as_secs_f64()),
            }
        }
    }
}
```

## The volume: `crates/rumi-mesh-inhouse/examples/be_vol.rs` (#3669)

Add `rumi-mesh-score = { path = "../rumi-mesh-score" }` under `[dev-dependencies]` in
`crates/rumi-mesh-inhouse/Cargo.toml`, then
`cargo run --release -p rumi-mesh-inhouse --example be_vol -- <file.step> <chord_mm, 0 for the default> <inhouse|surface|gmsh> <runs dir>`.
`inhouse` and `gmsh` mesh to tets at 3 mm and print tets, volume, smallest dihedral, the mesh checks and, per face of
the boundary, triangles, points, triangles under 20 degrees and the smallest angle. `surface` prints the per-face
lines for the surface stage alone. `RUMI_FIX=skip` applies to `inhouse` and `surface`.

```rust
use rumi_core::tolerance::{DistTol, IMPORT_BOOLEAN};
use rumi_core::units::{Length, Point3};
use rumi_mesh::VolumeMesh;
use rumi_mesh_inhouse::{Chords, Order, Spec};
use rumi_validate::BrepChecks;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn sub(a: Point3, b: Point3) -> [f64; 3] {
    [a.x.value() - b.x.value(), a.y.value() - b.y.value(), a.z.value() - b.z.value()]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn angle(n: &[Point3], t: [usize; 3]) -> f64 {
    (0..3)
        .map(|k| {
            let (u, v) = (sub(n[t[(k + 1) % 3]], n[t[k]]), sub(n[t[(k + 2) % 3]], n[t[k]]));
            let c = cross(u, v);
            dot(c, c).sqrt().atan2(dot(u, v)).to_degrees()
        })
        .fold(180.0, f64::min)
}
fn faces(what: &str, n: &[Point3], b: &BTreeMap<String, Vec<[usize; 3]>>) {
    let (mut tris, mut under, mut min) = (0, 0, 180.0f64);
    for (tag, v) in b {
        let points: BTreeSet<usize> = v.iter().flatten().copied().collect();
        let a: Vec<f64> = v.iter().map(|&t| angle(n, t)).collect();
        let u = a.iter().filter(|&&x| x < 20.0).count();
        let m = a.iter().copied().fold(180.0, f64::min);
        println!("{what} face {tag}: tris {} points {} under20 {u} min_angle {m:.2}", v.len(), points.len());
        tris += v.len();
        under += u;
        min = min.min(m);
    }
    println!("{what} total: tris {tris} nodes {} under20 {under} min_angle {min:.2}", n.len());
}
fn volume(m: &VolumeMesh) {
    let vol: f64 = m.tets.iter().map(|t| {
        let [a, b, c, d] = t.map(|i| m.nodes[i]);
        dot(sub(b, a), cross(sub(c, a), sub(d, a))) / 6.0
    }).sum();
    let (outcome, q) = rumi_mesh_score::judge(m);
    println!("volume: tets {} nodes {} volume {vol:.3} min_dihedral {:.3} deg outcome {}", q.tets, q.nodes, q.min_dihedral.value().to_degrees(), outcome.kind());
    let inspection = rumi_validate::inspect(m);
    let r = inspection.report();
    println!("checks ran: {}", r.ran().iter().map(|c| c.to_string()).collect::<Vec<_>>().join(", "));
    println!("checks violated: {}", r.violations().len());
    for v in r.violations().iter().take(10) { println!("  {v:?}"); }
    faces("boundary", &m.nodes, &m.boundary);
}
fn main() {
    // <step> <chord_mm, 0 for the default> <inhouse|surface|gmsh> <runs dir>
    let a: Vec<String> = std::env::args().collect();
    let (path, chord, mode, runs) = (Path::new(&a[1]), a[2].parse::<f64>().unwrap(), a[3].as_str(), Path::new(&a[4]));
    let size = Length::new(3.0);
    if mode == "gmsh" {
        match rumi_mesh_gmsh::mesh_step(path, size, runs) {
            Ok((_, m)) => volume(&m),
            Err(e) => println!("volume: {e}"),
        }
        return;
    }
    let model = rumi_step::read(&std::fs::read(path).unwrap(), IMPORT_BOOLEAN, BrepChecks).unwrap();
    let spec = Spec { max_edge: size, import_tolerance: IMPORT_BOOLEAN.length() };
    let chords = Chords { default: (chord > 0.0).then(|| DistTol::new(Length::new(chord))), ..Chords::default() };
    let t = std::time::Instant::now();
    if chord > 0.0 && mode == "surface" {
        // The surface stage alone at this chord, with `be`'s parameters.
        use rumi_mesh_surf::{Params, Sizing};
        let sizing = Sizing { max_edge: size, min_angle: rumi_core::units::Angle::new(20f64.to_radians()) };
        let p = Params { sizing: Some(sizing), chord: DistTol::new(Length::new(chord)), ..Params::default() };
        for s in &model.solids {
            for id in s.brep.solid_ids() {
                match rumi_mesh_surf::mesh(&s.brep, id, &p) {
                    Ok(m) => faces("surface", &m.nodes, &m.boundary),
                    Err(e) => println!("surface: {e}"),
                }
            }
        }
    } else if chord > 0.0 {
        match rumi_mesh_inhouse::mesh_step_chords(path, &spec, &[], Order::Linear, &chords, runs) {
            Ok((_, m)) => { println!("volume wall {:.1}s", t.elapsed().as_secs_f64()); volume(&m) }
            Err(e) => println!("volume: {e} wall {:.1}s", t.elapsed().as_secs_f64()),
        }
    } else {
        if mode == "surface" {
            match rumi_mesh_inhouse::solid_surfaces(&model, &spec) {
                Ok(s) => for s in &s { faces("surface", &s.nodes, &s.boundary) },
                Err(e) => println!("surface: {e}"),
            }
            println!("surface wall {:.1}s", t.elapsed().as_secs_f64());
            return;
        }
        match rumi_mesh_inhouse::mesh_solids(&model, &spec) {
            Ok(m) => { println!("volume wall {:.1}s", t.elapsed().as_secs_f64()); volume(&m) }
            Err(e) => println!("volume: {e} wall {:.1}s", t.elapsed().as_secs_f64()),
        }
    }
}
```

## How the record's runs were made

Each run: `ulimit -t 900; /usr/bin/time -l <command>`, with the Gmsh venv's `bin` on `PATH`, `RUMI_FIX` unset or `skip`,
three runs side by side. The commands:

- `rumi-mesh-score one step-at <shape.step> 3 reference <runs dir>` (outcome, tets, smallest dihedral, Gmsh's mesh);
- `be_vol <shape.step> 0 inhouse|gmsh|surface <runs dir>` (the rest of the columns);
- `RUMI_FACE_LOG=1 be <shape.step> 0 20` (each refinement pass);
- at a chord of 0.04 mm, both cylinders: `be_vol <shape.step> 0.04 inhouse|surface <runs dir>` and `be <shape.step> 0.04 20`.

`closed_pipe.step` is a copy of `fixtures/step/closed/pipe.step`.
