# Rim radius minus bore radius (µm) at 360 angles for each Cooke lens, by getClosestPoint on the rim face and the
# barrel bore face at one height. Face tags are importShapes' on the Cooke STEP (Gmsh 4.15.2): Lens 1 rim 1 / bore 23,
# Lens 2 rim 10 / bore 19, Lens 3 rim 4 / bore 13. Usage: python3 -I rim_vs_bore.py <cooke.step> <out.json>
import gmsh,sys,math,json
gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0)
gmsh.model.occ.importShapes(sys.argv[1]); gmsh.model.occ.synchronize()
def r_at(s,z,a):
    p=gmsh.model.getClosestPoint(2,s,[20*math.cos(a),20*math.sin(a),z])[0]; return math.hypot(p[0],p[1])
out={}
for name,rim,bore,z in [("Lens 1",1,23,2.65),("Lens 2",10,19,9.8),("Lens 3",4,13,15.87)]:
    A=[2*math.pi*i/360 for i in range(360)]
    d=[(r_at(rim,z,a)-r_at(bore,z,a))*1000 for a in A]
    out[name]=d
    print(name,"rim-bore um: min %.2f max %.2f mean %.2f"%(min(d),max(d),sum(d)/len(d)))
json.dump(out,open(sys.argv[2],"w"))
