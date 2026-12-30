# Usage: python3 -I exp_concave.py <cooke.step>
# E1: an exact biconcave lens with Lens 2's rim (r 5.0), edge heights and apexes, meshed alone and in the real barrel.
import gmsh, sys
step=sys.argv[1]
def sphereR(r,s): return (r*r+s*s)/(2*s)
RT=sphereR(5.0,10.89228-10.2433); RB=sphereR(5.0,9.2876-8.69643)
print(f"fitted sphere radii top {RT:.3f} bottom {RB:.3f} mm")
def lens(occ):
    cyl=occ.addCylinder(0,0,8.4,0,0,2.8,5.0)
    top=occ.addSphere(0,0,10.2433+RT,RT); bot=occ.addSphere(0,0,9.2876-RB,RB)
    out,_=occ.cut([(3,cyl)],[(3,top),(3,bot)]); return out[0][1]
def run(label,with_barrel,cut_barrel):
    gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0); occ=gmsh.model.occ
    gmsh.option.setNumber("Mesh.MeshSizeMax",1.0)
    if with_barrel:
        occ.importShapes(step); occ.synchronize()
        names={t:gmsh.model.getEntityName(3,t).split("/")[-1] for _,t in gmsh.model.getEntities(3)}
        barrel=[t for t,n in names.items() if n=="Barrel"][0]
        occ.remove([(3,t) for t in names if t!=barrel],recursive=True); occ.synchronize()
        occ.remove([(1,c) for _,c in gmsh.model.getEntities(1) if len(gmsh.model.getAdjacencies(1,c)[0])==0]); occ.synchronize()
    L=lens(occ); occ.synchronize()
    print(f"  {label}: lens volume {occ.getMass(3,L):.3f} mm3")
    if with_barrel:
        if cut_barrel:
            out,_=occ.cut([(3,barrel)],[(3,L)],removeObject=True,removeTool=False); occ.synchronize(); barrel=out[0][1]
        out,m=occ.fragment([(3,barrel)],[(3,L)]); occ.synchronize()
        vb=[t for d,t in m[0] if d==3]; vl=[t for d,t in m[1] if d==3]
        sb={s for v in vb for _,s in gmsh.model.getBoundary([(3,v)],oriented=False)}
        sl={s for v in vl for _,s in gmsh.model.getBoundary([(3,v)],oriented=False)}
        print(f"  {label}: barrel volumes {len(vb)}, lens volumes {len(vl)}, shared surfaces {len(sb&sl)}")
    try: gmsh.model.mesh.generate(3); print(f"  {label}: generate(3) OK, {len(gmsh.model.mesh.getElementsByType(4)[0])} tets")
    except Exception as e: print(f"  {label}: generate(3) FAIL: {e}")
    gmsh.finalize()
run("exact biconcave lens alone",False,False)
run("exact lens + real barrel, fragment only",True,False)
run("exact lens + real barrel, barrel cut by lens then fragment",True,True)
