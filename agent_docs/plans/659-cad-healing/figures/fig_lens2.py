# Why Lens 2 does not mesh. Usage: python3 -I fig_lens2.py <cooke.step> <outline.json> <rim_vs_bore.json> <lens2 surface .msh> <out.png>
import sys,json,math,numpy as np,matplotlib; matplotlib.use("Agg"); import matplotlib.pyplot as plt
from matplotlib.patches import Polygon, FancyBboxPatch
import gmsh
step,outline,ring,msh,out=sys.argv[1:6]
d=json.load(open(outline)); rg=json.load(open(ring))
C={"Barrel":"#a7afb8","Lens 2":"#e07a3f"}
fig=plt.figure(figsize=(16,11.5))
gs=fig.add_gridspec(2,3,height_ratios=[1,0.95],width_ratios=[1,1,1.05])
# A: section of Lens 2 in the bore
ax=fig.add_subplot(gs[0,0])
for n in ("Barrel","Lens 2"):
    ax.add_patch(Polygon(d[n][0],closed=True,fc=C[n],ec="k",lw=0.7,alpha=0.85))
ax.set_xlim(0,7.5); ax.set_ylim(6.9,13); ax.set_aspect("equal"); ax.grid(alpha=.25)
ax.set_xlabel("r (mm)"); ax.set_ylabel("z (mm)")
ax.annotate("rim (face 10) lies ON the bore\n(face 19), r 5.000, z 8.70–10.89:\nno clearance, no overlap",xy=(5.0,9.6),xytext=(5.15,7.45),fontsize=8.5,arrowprops=dict(arrowstyle="->"),ha="left")
ax.annotate("seat plane z 10.892 meets the lens\nonly along its top edge circle\n(the optical face curves away)",xy=(5.0,10.892),xytext=(0.4,12.1),fontsize=8.5,arrowprops=dict(arrowstyle="->"))
ax.annotate("seam corner: the PLC Error site\n(panel B)",xy=(5.0,8.696),xytext=(0.4,7.6),fontsize=8.5,color="#b00020",arrowprops=dict(arrowstyle="->",color="#b00020"))
ax.plot([5.0],[8.696],"o",ms=9,mfc="none",mec="#b00020",mew=1.8)
ax.set_title("A. Lens 2 in the barrel, section y = 0 (as exported)",fontsize=11,loc="left")
# B: seam corner in micrometres
ax=fig.add_subplot(gs[0,1])
gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0); gmsh.model.occ.importShapes(step); gmsh.model.occ.synchronize()
def curve_pts(c,n=4000):
    lo,hi=gmsh.model.getParametrizationBounds(1,c); ts=np.linspace(lo[0],hi[0],n); x=np.array(gmsh.model.getValue(1,c,ts)).reshape(-1,3); return x
for c,col,lab in [(13,"#555","curve 13: bottom edge circle (faces 10|12)"),(12,"#d4a017","curve 12: 0.12 µm sliver edge (faces 10|12)")]:
    x=curve_pts(c); m=np.abs(x[:,1])<1.5e-3
    ax.plot(x[m,1]*1e3,(np.hypot(x[m,0],x[m,1])-5)*1e3,color=col,lw=3 if c==12 else 1.5,label=lab)
V={8:gmsh.model.getValue(0,8,[]),9:gmsh.model.getValue(0,9,[])}
s=gmsh.model.getValue(1,11,[gmsh.model.getParametrizationBounds(1,11)[1][0]])
gmsh.finalize()
for v,p in V.items():
    ax.plot(p[1]*1e3,(math.hypot(p[0],p[1])-5)*1e3,"s",color="k",ms=7)
    ax.annotate(f"vertex {v}",(p[1]*1e3,(math.hypot(p[0],p[1])-5)*1e3),xytext=(6 if v==9 else -52, -14),textcoords="offset points",fontsize=8.5)
# mesh spike from the surface mesh: nodes 3 -> 37 -> 2 (curve 12's two mesh segments)
gmsh.initialize(); gmsh.option.setNumber("General.Terminal",0); gmsh.open(msh)
def node(t): x=gmsh.model.mesh.getNode(t)[0]; return x[1]*1e3,(math.hypot(x[0],x[1])-5)*1e3
et,_,nt=gmsh.model.mesh.getElements(1,12); segs=np.array(nt[0]).reshape(-1,2)
for a,b in segs:
    pa,pb=node(a),node(b); ax.plot([pa[0],pb[0]],[pa[1],pb[1]],"-",color="#b00020",lw=2)
    ax.plot(*pa,"o",color="#b00020",ms=5); ax.plot(*pb,"o",color="#b00020",ms=5)
gmsh.finalize()
ax.plot([],[],"-o",color="#b00020",label="Gmsh's mesh of curve 12 (2 segments)")
ax.axhline(0,color="#888",ls=":",lw=1); ax.text(0.6,0.03,"r = 5.000 mm",fontsize=8,color="#666")
ax.annotate("seam curve 11 of the rim face leaves\nvertex 8 along z (out of the page),\nat r 4.99933: 0.67 µm inside\nthe edges it should meet",xy=(-0.12,-0.667),xytext=(-1.45,-0.45),fontsize=8.5,arrowprops=dict(arrowstyle="->"))
ax.set_xlim(-1.5,1.0); ax.set_ylim(-0.8,0.25)
ax.set_xlabel("tangential y (µm) at z 8.6964 mm"); ax.set_ylabel("r − 5 mm (µm)")
ax.legend(fontsize=8,loc="upper left")
ax.set_title("B. Why Lens 2 alone fails `generate(3)`: the seam corner, 10⁵× zoom",fontsize=11,loc="left")
# C: rim vs bore around the circle
ax=fig.add_subplot(gs[0,2])
th=np.arange(360)
for n,col in [("Lens 1","#4f8fd6"),("Lens 3","#3fa66f"),("Lens 2","#e07a3f")]:
    ax.plot(th,rg[n],color=col,lw=2 if n=="Lens 2" else 1.2,label=f"{n}: {min(rg[n]):+.2f} to {max(rg[n]):+.2f} µm")
ax.axhline(0,color="k",lw=0.8); ax.fill_between(th,0,1.8,color="#f3d6d6",alpha=.5,zorder=0); ax.fill_between(th,-1.4,0,color="#d6e6f3",alpha=.5,zorder=0)
ax.text(5,1.62,"overlap (rim inside barrel wall)",fontsize=8); ax.text(5,-1.3,"gap",fontsize=8)
ax.set_xlim(0,359); ax.set_ylim(-1.4,1.8); ax.set_xlabel("angle around the axis (deg)"); ax.set_ylabel("rim radius − bore radius (µm)")
ax.legend(fontsize=8,loc="upper right",bbox_to_anchor=(1,0.9))
ax.set_title("C. Rim against bore, sampled at 360 angles",fontsize=11,loc="left")
ax.text(0.02,0.02,"Lens 1 and 3 cross the bore by ~1 µm, so `cut` makes a real\nshared face. Lens 2 sits within 0.16 µm of it everywhere:\ncoincident, so `fragment` finds no face to share.",transform=ax.transAxes,fontsize=8,va="bottom",bbox=dict(fc="white",ec="#ccc"))
# D: what was tried
ax=fig.add_subplot(gs[1,0:2]); ax.set_axis_off()
rows=[("Tolerance 1e-8…0.2 × OCCFix* × OCCAutoFix (70 settings)","fail","fail","58 share no face; 12 share faces, none meshes"),
("healShapes, OCCSewFaces, 2D algorithms, sizes (#340)","fail","—","same PLC Error; SewFaces gives 0 tets"),
("occ.defeature of rim/seam faces (7 subsets)","fail","—","no-op: same faces, mass and area"),
("Ring cut trims rim to r 4.995 (−5 µm)","PASS","fail","optical area −0.08%; leaves a 5 µm gap → overlapping facets"),
("Ring cut to r 4.999 / ring short of the seam","fail","—","1D loop not closed / same PLC Error"),
("Glue solid ring across rim and bore","fail","fail","barrel splits into 3–4 volumes; seam-edge error"),
("Glue ring + rim trimmed to r 4.9","meshes","only via glue","no direct lens–barrel face; lens loses 0.1 mm of aperture"),
("OCCBooleanGlue 1 with the ring cut","fail","fail","the ring cut becomes a no-op")]
cols=["Method (12-cad-healing.md, #382–#385)","meshes","bonds","Note"]
cw=[0.43,0.10,0.12,0.35]; y=0.95; x0=0
for c,w in zip(cols,cw): ax.text(x0+0.005,y,c,fontsize=9,weight="bold",transform=ax.transAxes,va="center"); x0+=w
for r in rows:
    y-=0.105; x0=0
    for j,(c,w) in enumerate(zip(r,cw)):
        if j in (1,2):
            fc={"PASS":"#bfe3c6","meshes":"#e8f0c0","fail":"#f2c4c4","only via glue":"#f6dfb4"}.get(c,"#eee")
            ax.add_patch(FancyBboxPatch((x0+0.004,y-0.038),w-0.012,0.076,boxstyle="round,pad=0.002",fc=fc,ec="none",transform=ax.transAxes))
            ax.text(x0+w/2-0.004,y,c,ha="center",va="center",fontsize=8.5,transform=ax.transAxes)
        else: ax.text(x0+0.005,y,c,fontsize=8.3,va="center",transform=ax.transAxes)
        x0+=w
ax.set_title("D. Every heal tried on Lens 2 (Gmsh 4.15.2, the STEP as exported): the one that meshes it removes the contact",fontsize=11,loc="left")
# E: options
ax=fig.add_subplot(gs[1,2]); ax.set_axis_off()
opts=[("Keep Lens 2 dropped (today)","Lens 1, 3 and barrel mesh; Lens 2 and its\nload path are missing from any STOP run.","#eee"),
("Fix the CAD (Onshape re-export)","Seat Lens 2 on a planar annulus with radial\nclearance, as fixtures/step/triplet.py does\n(meshes there; untested on this STEP).\nNo rumi code: take Lens 2 off heal.json's drop list.","#dfeaf7"),
("Trim the rim 5 µm + tied contact","Rim meshes (−0.08% optical area, judged by\nthe optics); the 5 µm gap is bridged by a tie\n= MPCs, superseding ADR-0019 (solver work).","#f7e6d6")]
y=0.9
for t,b,fc in opts:
    ax.add_patch(FancyBboxPatch((0.02,y-0.24),0.96,0.25,boxstyle="round,pad=0.01",fc=fc,ec="#999",transform=ax.transAxes))
    ax.text(0.05,y-0.015,t,fontsize=10,weight="bold",va="top",transform=ax.transAxes)
    ax.text(0.05,y-0.075,b,fontsize=8.6,va="top",transform=ax.transAxes)
    y-=0.3
ax.set_title("E. Ways forward for Lens 2 (yours to pick)",fontsize=11,loc="left")
fig.suptitle("Why Lens 2 of the Cooke STEP does not mesh: two defects, both at the micrometre scale",fontsize=14,y=0.995)
fig.tight_layout(); fig.savefig(out,dpi=130); print("ok")
