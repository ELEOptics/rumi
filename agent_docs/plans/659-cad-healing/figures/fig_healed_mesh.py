# The healed Cooke mesh: 3D cutaway, exact slice of the tets at y = 0, and lens-barrel shared triangles.
# Usage: python3 -I fig_healed_mesh.py <mesh run dir> <outline.json> <out.png>
import os, sys, json, numpy as np, matplotlib; matplotlib.use("Agg"); import matplotlib.pyplot as plt
from mpl_toolkits.mplot3d.art3d import Poly3DCollection
from matplotlib.collections import PolyCollection
from matplotlib.patches import Polygon
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from loadmesh import load
X,T,R=load(sys.argv[1]); outline=json.load(open(sys.argv[2])); out=sys.argv[3]
meshed=sorted(set(R)); dropped="Lens 2" not in meshed
C={"Barrel":"#a7afb8","Lens 1":"#4f8fd6","Lens 2":"#e07a3f","Lens 3":"#3fa66f"}
FACES=[(0,1,2),(0,1,3),(0,2,3),(1,2,3)]
# all faces with owning region
fk={}
for i,t in enumerate(T):
    for f in FACES:
        k=tuple(sorted(t[list(f)])); fk.setdefault(k,[]).append(i)
inter={}
for k,own in fk.items():
    if len(own)==2 and R[own[0]]!=R[own[1]]:
        pair=" ↔ ".join(sorted({R[own[0]],R[own[1]]}))
        inter.setdefault(pair,[]).append(k)
for p,v in inter.items(): print(p,len(v))
fig=plt.figure(figsize=(16,7.2))
# --- panel 1: 3D cutaway, keep tets with centroid y>0 (back half), camera from -y
ax=fig.add_subplot(1,3,1,projection="3d")
cen=X[T].mean(1); keep=cen[:,1]>0
cnt={}
for i in np.where(keep)[0]:
    for f in FACES:
        k=tuple(sorted(T[i][list(f)])); cnt.setdefault(k,[]).append(i)
polys=[];cols=[]
light=np.array([-0.4,-0.8,0.5]); light/=np.linalg.norm(light)
for k,own in cnt.items():
    if len(own)!=1: continue
    P=X[list(k)]; n=np.cross(P[1]-P[0],P[2]-P[0]); n/=np.linalg.norm(n)+1e-30
    s=0.55+0.45*abs(n@light)
    c=np.array(matplotlib.colors.to_rgb(C[R[own[0]]]))*s
    polys.append(P[:,[0,1,2]]); cols.append(np.clip(c,0,1))
pc=Poly3DCollection(polys,facecolors=cols,edgecolors=(0,0,0,0.15),linewidths=0.15); ax.add_collection3d(pc)
ax.set_xlim(-12,12); ax.set_ylim(-12,12); ax.set_zlim(-2,18); ax.set_box_aspect((24,24,20))
ax.view_init(elev=18,azim=-60); ax.set_axis_off()
ax.set_title("Healed mesh, cut in half (1 mm, Tet)\n"+" · ".join(meshed),fontsize=11)
# --- panel 2: exact slice of tets at y=0
ax2=fig.add_subplot(1,3,2)
def slice_tet(P):
    y=P[:,1]; pts=[]
    for a,b in [(0,1),(0,2),(0,3),(1,2),(1,3),(2,3)]:
        if (y[a]>0)!=(y[b]>0):
            t=y[a]/(y[a]-y[b]); pts.append(P[a]+t*(P[b]-P[a]))
    if len(pts)<3: return None
    pts=np.array(pts)[:,[0,2]]; c=pts.mean(0); ang=np.arctan2(pts[:,1]-c[1],pts[:,0]-c[0]); return pts[np.argsort(ang)]
sp=[];sc=[]
ymin=X[T][:,:,1].min(1); ymax=X[T][:,:,1].max(1)
for i in np.where((ymin<0)&(ymax>0))[0]:
    p=slice_tet(X[T[i]])
    if p is not None and p[:,0].max()>-0.5: sp.append(p); sc.append(C[R[i]])
ax2.add_collection(PolyCollection(sp,facecolors=sc,edgecolors=(0,0,0,0.35),linewidths=0.3))
if dropped:
  ax2.add_patch(Polygon(outline["Lens 2"][0],closed=True,fill=False,ec=C["Lens 2"],lw=1.6,ls="--"))
  ax2.annotate("Lens 2: in the STEP,\ndropped by heal.json\n(not meshed)",xy=(2.5,9.8),xytext=(1.0,6.3),color="#b5551c",fontsize=9.5,
             arrowprops=dict(arrowstyle="->",color="#b5551c"))
ax2.set_xlim(0,12.6); ax2.set_ylim(-2.4,18); ax2.set_aspect("equal"); ax2.set_xlabel("r (mm)"); ax2.set_ylabel("z (mm, optical axis)")
ax2.set_title("Section at y = 0 through the mesh\n(right half)",fontsize=11)
from matplotlib.patches import Patch
ax2.legend(handles=[Patch(fc=C[k],label=k) for k in meshed]+([Patch(fill=False,ec=C["Lens 2"],ls="--",label="Lens 2 (dropped)")] if dropped else []),loc="upper left",bbox_to_anchor=(0.0,0.835),fontsize=8.5)
# --- panel 3: interface triangles
ax3=fig.add_subplot(1,3,3,projection="3d")
IC={"Barrel ↔ Lens 1":"#1f5fae","Barrel ↔ Lens 2":"#b5551c","Barrel ↔ Lens 3":"#1c7a4a"}
for p,ks in inter.items():
    ax3.add_collection3d(Poly3DCollection([X[list(k)] for k in ks],facecolors=IC.get(p,"r"),edgecolors="k",linewidths=0.2,alpha=0.9))
ax3.set_xlim(-10,10); ax3.set_ylim(-10,10); ax3.set_zlim(-1,19); ax3.set_box_aspect((20,20,20)); ax3.view_init(elev=14,azim=-60); ax3.set_axis_off()
txt="\n".join(f"{p}: {len(v)} shared triangles" for p,v in sorted(inter.items()))
ax3.set_title("Bonded interfaces (triangles shared by\na lens tet and a barrel tet)\n"+txt,fontsize=10)
fig.suptitle(os.environ.get("FIG_TITLE","Plan #659 M1: the Cooke STEP as exported, healed with heal.json and meshed by `rumi mesh`"),fontsize=13,y=0.99)
fig.tight_layout(); fig.savefig(out,dpi=130); print("ok")
