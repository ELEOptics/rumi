# Load a rumi mesh.msh (tet4 or tet10) into numpy: nodes, tets (corner nodes), region per tet, region names.
import gmsh, json, numpy as np, os
def load(run):
    gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0); gmsh.open(os.path.join(run,"mesh.msh"))
    names={n["tag"]:n["name"].split("/")[-1] for n in json.load(open(os.path.join(run,"names.json"))) if n["dim"]==3}
    tags,coords,_=gmsh.model.mesh.getNodes(); X=np.zeros((int(tags.max())+1,3)); X[tags.astype(int)]=coords.reshape(-1,3)
    T=[];R=[]
    for _,v in gmsh.model.getEntities(3):
        types,_,conn=gmsh.model.mesh.getElements(3,v)
        for ty,c in zip(types,conn):
            npe=gmsh.model.mesh.getElementProperties(ty)[3]
            c=np.asarray(c,int).reshape(-1,npe)[:,:4]; T.append(c); R+= [names[v]]*len(c)
    gmsh.finalize()
    return X,np.vstack(T),np.array(R)
