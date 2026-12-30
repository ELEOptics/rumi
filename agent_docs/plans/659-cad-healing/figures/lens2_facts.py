# Lens 2 of the Cooke STEP: its seam and edge curves, their end vertices, the rim face radius, then Lens 2 meshed
# alone at 1 mm (2D written to <out.msh>, then generate(3), which fails with the PLC Error).
# Tags are importShapes' on the Cooke STEP (Gmsh 4.15.2). Usage: python3 -I lens2_facts.py <cooke.step> <out.msh>
import gmsh, sys, math
step, out = sys.argv[1], sys.argv[2]
gmsh.initialize(); gmsh.option.setNumber("General.Terminal", 0)
gmsh.model.occ.importShapes(step); gmsh.model.occ.synchronize()
for c in (10, 11, 12, 13):
    up, _ = gmsh.model.getAdjacencies(1, c)
    lo, hi = gmsh.model.getParametrizationBounds(1, c)
    a = gmsh.model.getValue(1, c, [lo[0]]); b = gmsh.model.getValue(1, c, [hi[0]])
    print(f"curve {c} {gmsh.model.getType(1, c)} length {gmsh.model.occ.getMass(1, c):.6g} mm faces {list(map(int, up))}"
          f" ends r {math.hypot(a[0], a[1]):.6f} z {a[2]:.5f} -> r {math.hypot(b[0], b[1]):.6f} z {b[2]:.5f}")
for p in (7, 8, 9):
    x = gmsh.model.getValue(0, p, [])
    print(f"vertex {p} r {math.hypot(x[0], x[1]):.6f} y {x[1] * 1e3:+.3f} um z {x[2]:.6f} curves {list(map(int, gmsh.model.getAdjacencies(0, p)[0]))}")
for s, z in ((10, 9.8), (19, 9.8)):
    q = gmsh.model.getClosestPoint(2, s, [20 * math.cos(0.3), 20 * math.sin(0.3), z])[0]
    print(f"face {s} r {math.hypot(q[0], q[1]):.7f} at z {z}, angle 0.3 rad")
gmsh.finalize()
gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0)
gmsh.model.occ.importShapes(sys.argv[1]); gmsh.model.occ.synchronize()
keep=[t for _,t in gmsh.model.getEntities(3) if gmsh.model.getEntityName(3,t).endswith("Lens 2")]
gmsh.model.occ.remove([(3,t) for _,t in gmsh.model.getEntities(3) if t not in keep],recursive=True); gmsh.model.occ.synchronize()
gmsh.model.occ.remove([(1,c) for _,c in gmsh.model.getEntities(1) if len(gmsh.model.getAdjacencies(1,c)[0])==0]); gmsh.model.occ.synchronize()
gmsh.option.setNumber("Mesh.MeshSizeMax",1.0)
gmsh.model.mesh.generate(2); gmsh.write(sys.argv[2])
gmsh.logger.start()
try: gmsh.model.mesh.generate(3); print("3D OK")
except Exception as e: print("3D FAIL:",e)
for m in gmsh.logger.get():
    if any(k in m for k in ("egment","acet","Error","Warning","curve","surface")): print(m)
gmsh.open(out)
for c in (11, 12, 13):
    _, _, nt = gmsh.model.mesh.getElements(1, c)
    print(f"curve {c} mesh segments {len(nt[0]) // 2}")
