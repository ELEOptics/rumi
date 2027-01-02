# E4: the whole Cooke assembly: Lens 1, Lens 3 as exported, Lens 2 rebuilt (rebuild_lens2.py) or, with KEEP_L2=1, as
# exported; barrel cut by all
# three lenses, one fragment, generate(3) at 1 mm, then removeDuplicateNodes (mesh.py's heal path).
# Usage: [TOLB=<Geometry.ToleranceBoolean mm>] [GTOL=<Geometry.Tolerance mm>] [FIX=<OCCFix...,...>] [KEEP_L2=1] python3 -I exp_full.py <cooke.step> <rim r mm> [<out dir> | --nomesh]
# With <out dir>: writes mesh.msh and names.json there (the layout fig_healed_mesh.py reads).
import gmsh, sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from rebuild_lens2 import build
step=sys.argv[1]; r=float(sys.argv[2]) if len(sys.argv)>2 else 5.0
gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0); occ=gmsh.model.occ
if os.environ.get("TOLB"): gmsh.option.setNumber("Geometry.ToleranceBoolean",float(os.environ["TOLB"]))
if os.environ.get("GTOL"): gmsh.option.setNumber("Geometry.Tolerance",float(os.environ["GTOL"]))
for o in os.environ.get("FIX","").split(","):
    if o: gmsh.option.setNumber("Geometry."+o,1)
occ.importShapes(step); occ.synchronize()
names={t:gmsh.model.getEntityName(3,t).split("/")[-1] for _,t in gmsh.model.getEntities(3)}
vid={n:t for t,n in names.items()}
KEEP=os.environ.get("KEEP_L2")=="1"
occ.remove(([] if KEEP else [(3,vid["Lens 2"])])+[(3,vid["Image Plane"])],recursive=True); occ.synchronize()
occ.remove([(1,c) for _,c in gmsh.model.getEntities(1) if len(gmsh.model.getAdjacencies(1,c)[0])==0]); occ.synchronize()
L2=vid["Lens 2"] if KEEP else build(occ,r)
lenses={"Lens 1":vid["Lens 1"],"Lens 2":L2,"Lens 3":vid["Lens 3"]}
b=vid["Barrel"]
for n,t in lenses.items():
    out,_=occ.cut([(3,b)],[(3,t)],removeObject=True,removeTool=False); occ.synchronize(); b=[x for d,x in out if d==3]
    print(f"cut by {n}: barrel volumes {len(b)}"); b=b[0]
objs=[(3,b)]+[(3,t) for t in lenses.values()]
out,m=occ.fragment(objs[:1],objs[1:]); occ.synchronize()
groups={"Barrel":[t for d,t in m[0] if d==3]}
for (n,_),mm in zip(lenses.items(),m[1:]): groups[n]=[t for d,t in mm if d==3]
bnd={k:{s for v in vs for _,s in gmsh.model.getBoundary([(3,v)],oriented=False)} for k,vs in groups.items()}
for n in lenses: print(f"{n}: volumes {len(groups[n])}, shared surfaces with barrel {len(bnd[n]&bnd['Barrel'])}")
print("barrel volumes", len(groups["Barrel"]))
for k,vs in groups.items():
    for v in vs: print("  ",k,v,"mass %.6g"%occ.getMass(3,v),"bbox",[round(x,4) for x in gmsh.model.getBoundingBox(3,v)])
if "--nomesh" in sys.argv: sys.exit()
gmsh.option.setNumber("Mesh.MeshSizeMax",1.0)
try:
    gmsh.model.mesh.generate(3); gmsh.model.mesh.removeDuplicateNodes()
    print("generate(3) OK:",len(gmsh.model.mesh.getElementsByType(4)[0]),"tets,",len(gmsh.model.mesh.getNodes()[0]),"nodes")
    if len(sys.argv)>3:
        os.makedirs(sys.argv[3],exist_ok=True); gmsh.write(os.path.join(sys.argv[3],"mesh.msh"))
        import json; json.dump([{"dim":3,"tag":v,"name":"Shapes/"+k} for k,vs in groups.items() for v in vs],open(os.path.join(sys.argv[3],"names.json"),"w"))
except Exception as e: print("generate(3) FAIL:",e); sys.exit()
# --- checks on the mesh (run only when generate succeeded)
import numpy as np
ref={"Lens 1":581.432,"Lens 2":159.2085,"Lens 3":361.663}
for n in lenses:
    a=sum(occ.getMass(2,s) for v in groups[n] for _,s in gmsh.model.getBoundary([(3,v)],oriented=False) if gmsh.model.getType(2,s).startswith("BSpline"))
    print(f"{n}: CAD optical area {a:.4f} mm2 (as exported {ref[n]})")
tags,coords,_=gmsh.model.mesh.getNodes(); X=coords.reshape(-1,3)
q=np.round(X/1e-6).astype(np.int64); u=np.unique(q,axis=0); print("nodes",len(X),"coincident (1e-6 mm grid)",len(X)-len(u))
face_owner={}
for k,vs in groups.items():
    for v in vs:
        et,etags,en=gmsh.model.mesh.getElements(3,v)
        if not len(et): print(f"  {k} volume {v}: NO elements"); continue
        T=np.asarray(en[0],int).reshape(-1,4); qual=gmsh.model.mesh.getElementQualities(etags[0],"minSICN")
        print(f"  {k} volume {v}: {len(T)} tets, min SICN {qual.min():.3f}, worst 1% {np.percentile(qual,1):.3f}")
        for t in T:
            for f in ((0,1,2),(0,1,3),(0,2,3),(1,2,3)):
                face_owner.setdefault(tuple(sorted(t[list(f)])),set()).add(k)
pairs={}
for f,o in face_owner.items():
    if len(o)==2: pairs[" / ".join(sorted(o))]=pairs.get(" / ".join(sorted(o)),0)+1
print("shared triangles:",pairs)
for k,vs in groups.items():
    for v in vs:
        et,etags,en=gmsh.model.mesh.getElements(3,v)
        q=gmsh.model.mesh.getElementQualities(etags[0],"minSICN"); jac=gmsh.model.mesh.getElementQualities(etags[0],"minDetJac")
        print(f"  {k}: tets with minSICN<0.01: {(q<0.01).sum()}, minDetJac<=0: {(jac<=0).sum()}, min minDetJac {jac.min():.3g}")
