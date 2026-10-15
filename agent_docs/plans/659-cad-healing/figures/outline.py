# r-z section outlines (plane y = 0, x >= 0) of each solid in a STEP, as polylines. Usage: python3 -I outline.py <step> <out.json>
import gmsh, sys, json
step, out = sys.argv[1], sys.argv[2]
gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0)
occ = gmsh.model.occ
occ.importShapes(step); occ.synchronize()
vols = {gmsh.model.getEntityName(3,t).split("/")[-1]:t for _,t in gmsh.model.getEntities(3)}
def sample(c, n=400):
    lo,hi = gmsh.model.getParametrizationBounds(1,c)
    ts=[lo[0]+(hi[0]-lo[0])*i/n for i in range(n+1)]
    xyz=gmsh.model.getValue(1,c,ts)
    return [(xyz[3*i],xyz[3*i+2]) for i in range(n+1)]
data={}
for n,t in vols.items():
    if n=="Image Plane": continue
    plane = occ.addRectangle(0,-5,0,20,70); occ.rotate([(2,plane)],0,0,0,1,0,0,3.141592653589793/2)
    outd,_ = occ.intersect([(3,t)],[(2,plane)],removeObject=False,removeTool=True); occ.synchronize()
    faces=[s for d,s in outd if d==2]
    loops=[]
    for f in faces:
        curves=[c for _,c in gmsh.model.getBoundary([(2,f)],oriented=False)]
        segs=[sample(c) for c in curves]
        # chain segments into one loop by nearest endpoints
        loop=segs.pop(0)
        while segs:
            end=loop[-1]; best=None
            for i,s in enumerate(segs):
                for rev in (False,True):
                    p=s[-1] if rev else s[0]
                    d=(p[0]-end[0])**2+(p[1]-end[1])**2
                    if best is None or d<best[0]: best=(d,i,rev)
            s=segs.pop(best[1]); loop+= (s[::-1] if best[2] else s)
        loops.append(loop)
    data[n]=loops; print(n,len(faces),"faces")
json.dump(data,open(out,"w"))
