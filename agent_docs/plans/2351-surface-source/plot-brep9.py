# Plan #2351 item #2445: plots the unrolled brep:9 (and Gmsh's cylinder) from 'run.sh <BASE> unroll barrel'; needs matplotlib (system python3).
import sys, os
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.collections import PolyCollection
import numpy as np
T=os.environ["TMPDIR"]
mark={5661,5578,5622,5610,5664,5671,5608,5667,5663,5657,6082,5934,6081}
fig,axs=plt.subplots(2,1,figsize=(16,7),sharex=True)
for ax,(name,xlim) in zip(axs,[("rumi-brep9",None),("gmsh-10",None)]):
    d=np.loadtxt(f"{T}/rumi-fb-out/unroll-{name}.txt")
    polys=[];cols=[]
    for r in d:
        p=[(r[0],r[1]),(r[2],r[3]),(r[4],r[5])]
        polys.append(p)
        L=min(np.hypot(p[i][0]-p[(i+1)%3][0],p[i][1]-p[(i+1)%3][1]) for i in range(3))
        cols.append("tab:red" if L<0.4 else "none")
    ax.add_collection(PolyCollection(polys,facecolors=cols,edgecolors="k",linewidths=0.3,alpha=0.6))
    ax.set_xlim(d[:,[0,2,4]].min(),d[:,[0,2,4]].max()); ax.set_ylim(5.9,8.9); ax.set_title(f"{name}: red = triangle with an edge under 0.4 mm"); ax.set_aspect("equal")
plt.savefig(f"{T}/rumi-fb-out/unroll9.png",dpi=110,bbox_inches="tight")
# zoomed
fig,ax=plt.subplots(figsize=(14,5))
d=np.loadtxt(f"{T}/rumi-fb-out/unroll-rumi-brep9.txt")
x0=None
for r in d:
    ids=set(int(v) for v in r[6:9])
    if ids&mark: x0=r[0];break
polys=[];cols=[]
for r in d:
    p=[(r[0],r[1]),(r[2],r[3]),(r[4],r[5])]
    if abs(r[0]-x0)>4: continue
    ids=set(int(v) for v in r[6:9])
    polys.append(p); cols.append("gold" if ids&mark else "none")
ax.add_collection(PolyCollection(polys,facecolors=cols,edgecolors="k",linewidths=0.6,alpha=0.7))
ax.set_xlim(x0-4,x0+4);ax.set_ylim(5.9,8.9);ax.set_aspect("equal");ax.set_title("rumi brep:9 near a refused tet (gold = a refused tet's node)")
plt.savefig(f"{T}/rumi-fb-out/unroll9-zoom.png",dpi=110,bbox_inches="tight")
