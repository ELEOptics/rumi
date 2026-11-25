# Plan #2351 item #2445: plots the unrolled brep:13 (and Gmsh's) near the 12.6 degree tet, from 'run.sh <BASE> unroll barrel'.
import os
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.collections import PolyCollection
import numpy as np
T=os.environ["TMPDIR"]
fig,axs=plt.subplots(2,1,figsize=(16,6),sharex=True)
mark={4918,4916}
for ax,name in zip(axs,["rumi-brep13","gmsh-14"]):
    d=np.loadtxt(f"{T}/rumi-fb-out/unroll-{name}.txt")
    polys=[];cols=[]
    for r in d:
        polys.append([(r[0],r[1]),(r[2],r[3]),(r[4],r[5])])
        ids=set(int(v) for v in r[6:9])
        cols.append("gold" if (name.startswith("rumi") and ids&mark) else "none")
    ax.add_collection(PolyCollection(polys,facecolors=cols,edgecolors="k",linewidths=0.4,alpha=0.7))
    # tet position: wall nodes at s=r*atan2(y,x), r=11.72
    s=[11.72*np.arctan2(-5.505,-10.341), 11.72*np.arctan2(-4.543,-10.798)]
    ax.set_xlim(-6-35, -6+35) ; 
    c=np.mean(s); ax.set_xlim(c-8,c+8) if False else None
    ax.set_ylim(-2,1.1); ax.set_title(name)
x=[11.72*np.arctan2(-5.505,-10.341), 11.72*np.arctan2(-4.543,-10.798)]
print(x)
for ax in axs: ax.set_xlim(min(x)-6,max(x)+6); ax.set_aspect("equal")
plt.savefig(f"{T}/rumi-fb-out/unroll13.png",dpi=110,bbox_inches="tight")
