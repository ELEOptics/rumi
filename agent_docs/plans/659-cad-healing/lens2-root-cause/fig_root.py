# The root-cause figure. Its numbers are the printed output of stepdump.py, consistency.py and the exp_*.py runs
# (run.sh), typed in; re-run them and compare before re-rendering. Usage: python3 -I fig_root.py <out.png>
import sys, json, numpy as np, matplotlib; matplotlib.use("Agg"); import matplotlib.pyplot as plt
from matplotlib.patches import FancyBboxPatch
out=sys.argv[1]
fig=plt.figure(figsize=(16,10.5)); gs=fig.add_gridspec(2,2,height_ratios=[1,1.05],width_ratios=[1,1.25])
# A: edge-to-rim-face gaps vs the file's declared uncertainty
ax=fig.add_subplot(gs[0,0])
names=["Lens 1","Lens 3","Lens 2"]; gap=[0.285,0.226,1.253]; vtx=[0.0,0.0,0.659]
cols=["#4f8fd6","#3fa66f","#e07a3f"]
y=np.arange(3)
ax.barh(y+0.18,gap,0.34,color=cols,label="largest gap, edge curve to the rim face it bounds")
ax.barh(y-0.18,[max(v,1e-4) for v in vtx],0.34,color=cols,alpha=0.45,hatch="//",label="vertex off its own edge curve")
ax.axvline(0.01,color="k",ls="--",lw=1.2); ax.text(0.0108,1.62,"file's declared\nuncertainty\n1E-8 m = 0.01 µm",fontsize=8.5,va="top")
ax.set_xscale("log"); ax.set_xlim(1e-3,3); ax.set_yticks(y); ax.set_yticklabels(["Lens 1\nrim: B-spline","Lens 3\nrim: B-spline","Lens 2\nrim: CYLINDRICAL_SURFACE"])
for i,(g,v) in enumerate(zip(gap,vtx)):
    ax.text(g*1.08,i+0.18,f"{g:.3f} µm",va="center",fontsize=8.5)
    ax.text(max(v,1e-4)*1.15 if v else 1.2e-3,i-0.18,f"{v:.2f} µm" if v else "on curve (≤0.01 µm)",va="center",fontsize=8.5)
ax.set_xlabel("µm (log)"); ax.legend(fontsize=8,loc="lower right")
ax.set_title("A. In the STEP, only Lens 2's rim misses its own edges",fontsize=11,loc="left")
# B: radii number line at the Lens 2 rim (relative to 5 mm)
ax=fig.add_subplot(gs[0,1])
items=[(-0.839,"barrel bore cylinder r 4.999161 (exact +Z axis)","#7d858f"),
       (-0.753,"Lens 2 rim CYLINDRICAL_SURFACE r 4.999247,\naxis tilted 59 µrad and 0.07 µm off-centre","#b5551c"),
       (-0.667,"bottom vertex r 4.999333: on the cylinder, not on its edge","#b00020"),
       (-0.036,"top vertex r 4.999964: on its edge","#555"),
       (0.0,"nominal 5.000 (both designed line-to-line)","#000")]
ax.axvspan(-1.924,-0.008,ymin=0.05,ymax=0.95,color="#f6dfb4",alpha=0.6)
ax.text(-1.9,4.75,"edge curves of the optical faces wander\nr 4.998076 … 4.999992 (B-splines)",fontsize=8.5,va="top")
for i,(x,t,c) in enumerate(items):
    ax.plot([x],[i],"o",color=c,ms=8); ax.text(x+0.03,i+0.12,t,fontsize=8.5,color=c)
ax.set_xlim(-2.0,0.9); ax.set_ylim(-0.6,5.0); ax.set_yticks([]); ax.set_xlabel("r − 5 mm (µm), at the Lens 2 rim")
ax.text(-1.95,-0.45,"axial: lens top edge z 10.8922803, barrel seat plane z 10.8921326 (0.15 µm apart)",fontsize=8.5)
ax.set_title("B. Lens 2's rim, bore and edges as the STEP writes them",fontsize=11,loc="left")
# C: experiment ladder
ax=fig.add_subplot(gs[1,:]); ax.set_axis_off()
rows=[("Exact biconcave lens, Lens 2's apexes and edge heights, rim r 5.000, meshed alone","PASS","concavity does not stop the mesher (963 tets)"),
("Same exact lens + the real barrel, barrel cut by the lens, fragment","PASS","1 volume each, 3 shared surfaces: bonds like Lens 1 and 3"),
("Real Lens 2: exported NURBS optical faces + exact coaxial rim r 5.000, alone","PASS","978 tets; optical area +0.035% (trim edge moves ≤ 2 µm)"),
("Whole assembly, rebuilt rim r 5.000, barrel cut by all three lenses, fragment","fail","cut removes nothing: 0.84 µm overlap ring left shared"),
("Whole assembly, rebuilt rim at the bore's radius 4.999161 (line-to-line), fragment","fail","topology right (24 shared faces), but 0.07–0.15 µm seat-plane offset → PLC Error"),
("Same + Geometry.ToleranceBoolean 1e-4 mm (0.1 µm)","PASS","4 regions; shared triangles L1 328, L2 214, L3 353; 0 coincident nodes; optical areas within 0.0015 mm²"),
("Same + Geometry.ToleranceBoolean 1e-3 mm","PASS","also meshes, but Lens 1 and 3 drop to 2 shared surfaces each (more geometry merged)")]
cw=[0.50,0.07,0.43]; yy=0.93
for c,w,x in zip(["Experiment (Gmsh 4.15.2, STEP as exported)","","What it shows"],cw,[0,0.5,0.57]): ax.text(x+0.005,yy,c,fontsize=9.5,weight="bold",transform=ax.transAxes,va="center")
for r in rows:
    yy-=0.12; x=0
    for j,(c,w) in enumerate(zip(r,cw)):
        if j==1:
            ax.add_patch(FancyBboxPatch((x+0.004,yy-0.045),w-0.012,0.09,boxstyle="round,pad=0.002",fc="#bfe3c6" if c=="PASS" else "#f2c4c4",ec="none",transform=ax.transAxes))
            ax.text(x+w/2-0.003,yy,c,ha="center",va="center",fontsize=9,transform=ax.transAxes)
        else: ax.text(x+0.005,yy,c,fontsize=8.8,va="center",transform=ax.transAxes)
        x+=w
ax.set_title("C. Isolating the cause: concavity is not it; the exported rim is, and rebuilding it meshes all three lenses",fontsize=11,loc="left")
fig.suptitle("Lens 2 root cause: the STEP's rim cylinder disagrees with the lens's own edges by ~0.7 µm (70× the file's tolerance)",fontsize=13.5,y=0.995)
fig.tight_layout(); fig.savefig(out,dpi=130); print("ok")
