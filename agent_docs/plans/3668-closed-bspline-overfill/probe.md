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
