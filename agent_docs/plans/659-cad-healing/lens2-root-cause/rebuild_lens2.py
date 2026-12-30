# E3: Lens 2 rebuilt from its two exported NURBS optical surfaces (untrimmed, read from the STEP) and an exact
# coaxial cylinder r 5.000 mm; the exported rim cylinder (r 4.999247, tilted 59 urad) is not used.
# Usage: python3 -I rebuild_lens2.py <cooke.step> (also imported by exp_full.py: build(occ, r))
import gmsh, sys, re, numpy as np
step=sys.argv[1]
txt=open(step).read(); data=txt[txt.index("DATA;"):]
ents={int(m.group(1)):" ".join(m.group(2).split()) for m in re.finditer(r"#(\d+)\s*=\s*(.*?);\s*(?=#\d+\s*=|ENDSEC)", data, re.S)}
def pt(i): return [1000*float(x) for x in re.search(r"\(\s*([-\d.E+]+)\s*,\s*([-\d.E+]+)\s*,\s*([-\d.E+]+)\s*\)\s*\)$",ents[i]).groups()]
def bspline(i):
    s=ents[i].replace(" ",""); body=s[s.index("(")+1:]
    m=re.match(r"'[^']*',(\d+),(\d+),\((.*?)\)\),\.(\w+)\.,\.(\w)\.,\.(\w)\.,\.(\w)\.,\(([^)]*)\),\(([^)]*)\),\(([^)]*)\),\(([^)]*)\),",body)
    du,dv=int(m.group(1)),int(m.group(2))
    rows=[[int(x) for x in re.findall(r"#(\d+)",r)] for r in m.group(3).split("),(")]
    nums=lambda g:[float(x) for x in g.split(",")]
    return du,dv,rows,[int(x) for x in nums(m.group(8))],[int(x) for x in nums(m.group(9))],nums(m.group(10)),nums(m.group(11))
def add_surface(occ,i):
    du,dv,rows,mu,mv,ku,kv=bspline(i)
    nu,nv=len(rows),len(rows[0]); tags={}
    for a in range(nu):
        for b in range(nv): tags[a,b]=occ.addPoint(*pt(rows[a][b]))
    ptags=[tags[a,b] for b in range(nv) for a in range(nu)]  # u fastest
    return occ.addBSplineSurface(ptags,nu,degreeU=du,degreeV=dv,knotsU=ku,knotsV=kv,multiplicitiesU=mu,multiplicitiesV=mv)
def build(occ, r=5.0):
    s1=add_surface(occ,237); s2=add_surface(occ,238)
    cyl=occ.addCylinder(0,0,7.9,0,0,4.0,r)
    out,_=occ.fragment([(3,cyl)],[(2,s1),(2,s2)]); occ.synchronize()
    vols=[t for d,t in out if d==3]
    zc={v:occ.getCenterOfMass(3,v)[2] for v in vols}
    mid=sorted(vols,key=lambda v:zc[v])[1]
    occ.remove([(3,v) for v in vols if v!=mid],recursive=True); occ.synchronize()
    occ.remove([(2,s) for _,s in gmsh.model.getEntities(2) if len(gmsh.model.getAdjacencies(2,s)[0])==0],recursive=True); occ.synchronize()
    return mid
if __name__=="__main__":
    gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0); occ=gmsh.model.occ
    v=build(occ); faces=[s for _,s in gmsh.model.getBoundary([(3,v)],oriented=False)]
    print(f"rebuilt Lens 2: volume {occ.getMass(3,v):.3f} mm3 (exported 125.982); faces",[(s,gmsh.model.getType(2,s),round(occ.getMass(2,s),4)) for s in faces])
    opt=sum(occ.getMass(2,s) for s in faces if gmsh.model.getType(2,s).startswith("BSpline"))
    print(f"optical area {opt:.4f} mm2 (exported 159.2085)")
    gmsh.option.setNumber("Mesh.MeshSizeMax",1.0)
    try: gmsh.model.mesh.generate(3); print("alone: generate(3) OK,",len(gmsh.model.mesh.getElementsByType(4)[0]),"tets")
    except Exception as e: print("alone: FAIL",e)
