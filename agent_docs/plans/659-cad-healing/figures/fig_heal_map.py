# The Cooke STEP section annotated with its heal map, and the ADR-0025 pipeline. Usage: python3 -I fig_heal_map.py <outline.json> <out.png>
import sys,json,matplotlib; matplotlib.use("Agg"); import matplotlib.pyplot as plt
from matplotlib.patches import Polygon, FancyBboxPatch, FancyArrowPatch
d=json.load(open(sys.argv[1])); out=sys.argv[2]
C={"Barrel":"#a7afb8","Lens 1":"#4f8fd6","Lens 2":"#e07a3f","Lens 3":"#3fa66f"}
fig=plt.figure(figsize=(15,7.6)); gs=fig.add_gridspec(1,2,width_ratios=[1,1.25])
ax=fig.add_subplot(gs[0])
for n in ["Barrel","Lens 1","Lens 3","Lens 2"]:
    for L in d[n]:
        ax.add_patch(Polygon(L,closed=True,fc=C[n],ec="k",lw=0.7,alpha=0.85,hatch="////" if n=="Lens 2" else None))
        M=[-p[0] for p in L]
        ax.add_patch(Polygon([(-p[0],p[1]) for p in L],closed=True,fc=C[n],ec="k",lw=0.7,alpha=0.85,hatch="////" if n=="Lens 2" else None))
kw=dict(fontsize=9.5,bbox=dict(fc="white",ec="#999",boxstyle="round,pad=0.3"))
ax.annotate("cut Barrel by Lens 1\nrim r 9.500 vs bore 9.498:\ncrosses the wall by up to 1.6 µm",xy=(9.5,2.6),xytext=(13.2,0.2),arrowprops=dict(arrowstyle="->"),**kw)
ax.annotate("drop Lens 2\nrim coincident with the bore;\nkept dropped in this plan (#695, #696):\nat 1 µm, under mesh.py's tag-order fragment,\nit meshes only with the Image Plane kept",xy=(4.0,9.9),xytext=(13.2,8.4),arrowprops=dict(arrowstyle="->",color="#b5551c"),color="#b5551c",fontsize=9.5,bbox=dict(fc="white",ec="#b5551c",boxstyle="round,pad=0.3"))
ax.annotate("cut Barrel by Lens 3\nrim r 7.500 vs bore 7.499:\ncrosses the wall by up to 1.2 µm",xy=(7.5,15.9),xytext=(13.2,15.4),arrowprops=dict(arrowstyle="->"),**kw)
ax.text(13.2,19.6,"drop Image Plane\n(a reference disc at z 60, off this plot)",**kw)
ax.set_xlim(-12.6,24); ax.set_ylim(-2.5,21.5); ax.set_aspect("equal"); ax.set_xlabel("x (mm)"); ax.set_ylabel("z (mm, optical axis)")
ax.set_title("A. The Cooke STEP as Onshape exported it (section y = 0)\nand what Cooke Triplet Barrel Demo.heal.json does to each solid",fontsize=11,loc="left")
for s in ("top","right"): ax.spines[s].set_visible(False)
# B: flow
ax=fig.add_subplot(gs[1]); ax.set_axis_off(); ax.set_xlim(0,10); ax.set_ylim(0,10)
steps=[("STEP + <stem>.heal.json (+ faces.json)","hashed run inputs (rumi-jobs); heal.json optional; boolean tol 1 µm, free curves removed every run (v7)","#eef"),
("1. drop","remove named solids (+ free sketch curves); clear their names","#fbe3d6"),
("2. cut","object minus tool, tool kept (removeTool=False); result keeps the object's name","#dfeaf7"),
("3. fragment","as before heal: shared faces between touching solids","#eee"),
("4. locate faces.json points → opt:0 opt:1 opt:4 opt:5","face identity after the boolean (ADR-0022's ask)","#eee"),
("5. generate(3), then removeDuplicateNodes","merges the coincident seam nodes (CR #669, #686); on every run, with or without heal.json","#e3f2e3"),
("mesh.msh: Barrel · Lens 1 · Lens 3","rumi-validate: no violation · 244 / 196 shared triangles","#d6efd6")]
y=9.6
for i,(t,b,fc) in enumerate(steps):
    ax.add_patch(FancyBboxPatch((0.3,y-1.05),9.4,1.0,boxstyle="round,pad=0.05",fc=fc,ec="#888"))
    ax.text(0.55,y-0.33,t,fontsize=10.5,weight="bold"); ax.text(0.55,y-0.8,b,fontsize=9)
    if i<len(steps)-1: ax.add_patch(FancyArrowPatch((5,y-1.07),(5,y-1.32),arrowstyle="-|>",mutation_scale=12,color="#555"))
    y-=1.33
ax.set_title("B. ADR-0025 (proposed): one explicit heal map per STEP, applied in mesh.py before fragment\n(the tolerance is a MeshSpec field and applies on every run; the map is the per-file override)\nreaches `rumi mesh` and the MCP mesh tool with no API change",fontsize=11,loc="left")
fig.tight_layout(); fig.savefig(out,dpi=130); print("ok")
