# Per lens: each rim edge curve against the face it bounds (largest and mean gap), and each vertex. Tags are
# importShapes' on the Cooke STEP with Gmsh 4.15.2. Usage: python3 -I consistency.py <cooke.step>
import gmsh, sys, math, numpy as np
gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0)
gmsh.model.occ.importShapes(sys.argv[1]); gmsh.model.occ.synchronize()
def r(p): return math.hypot(p[0],p[1])
for vol in (1,4,2):
    print("==",gmsh.model.getEntityName(3,vol))
    faces=[s for _,s in gmsh.model.getBoundary([(3,vol)],oriented=False)]
    for f in faces:
        cs=[c for _,c in gmsh.model.getBoundary([(2,f)],oriented=False)]
        print(" face",f,gmsh.model.getType(2,f),"curves",cs)
        for c in cs:
            lo,hi=gmsh.model.getParametrizationBounds(1,c); ts=np.linspace(lo[0],hi[0],400)
            x=np.array(gmsh.model.getValue(1,c,ts)).reshape(-1,3)
            # distance from curve points to face f (how far the edge is from the face it bounds)
            cp=np.array(gmsh.model.getClosestPoint(2,f,x.ravel())[0]).reshape(-1,3)
            d=np.linalg.norm(cp-x,axis=1)
            rr=np.hypot(x[:,0],x[:,1])
            print(f"   curve {c} len {gmsh.model.occ.getMass(1,c):.6g} r {rr.min():.6f}..{rr.max():.6f}  edge-to-face gap max {d.max()*1e3:.3f} um mean {d.mean()*1e3:.3f} um")
    for _,p in gmsh.model.getBoundary([(3,vol)],recursive=True):
        if _==0:
            x=gmsh.model.getValue(0,p,[]); print(f"  vertex {p} r {r(x):.6f} y {x[1]*1e3:+.3f}um z {x[2]:.6f} curves {list(map(int,gmsh.model.getAdjacencies(0,p)[0]))}")
