"""Render fixtures/step/triplet.step: a meridional section (y = 0) and a 3D quarter cutaway.
Everything is drawn from the STEP itself via Gmsh's OCC kernel."""
import math
import sys

import gmsh
import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from mpl_toolkits.mplot3d.art3d import Poly3DCollection

STEP, OUT = sys.argv[1], sys.argv[2]
NAMES = ["barrel", "lens1", "lens2", "lens3"]
COLORS = {"barrel": "#8a8f98", "lens1": "#4f9de0", "lens2": "#57b894", "lens3": "#e08a4f"}


def load():
    gmsh.clear()
    vols = gmsh.model.occ.importShapes(STEP)
    gmsh.model.occ.synchronize()
    vols = sorted(t for d, t in vols if d == 3)
    assert len(vols) == 4, vols
    return dict(zip(NAMES, vols))


def tris_of(dimtags):
    """Triangles (n, 3, 3) of the given surfaces' 2D mesh."""
    out = []
    for _, s in dimtags:
        tags, coords, _ = gmsh.model.mesh.getNodes(2, s, includeBoundary=True)
        idx = {t: i for i, t in enumerate(tags)}
        xyz = coords.reshape(-1, 3)
        types, _, nodes = gmsh.model.mesh.getElements(2, s)
        for ty, nd in zip(types, nodes):
            if ty != 2:
                continue
            out.append(xyz[[idx[n] for n in nd]].reshape(-1, 3, 3))
    return np.concatenate(out) if out else np.zeros((0, 3, 3))


gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
gmsh.option.setNumber("Mesh.MeshSizeMax", 0.8)
gmsh.option.setNumber("Mesh.MeshSizeFromCurvature", 24)
occ = gmsh.model.occ

# --- meridional section: intersect each solid with the y = 0 half-plane x in [-20, 20] -----------------
by_name = load()
section = {}
for name, v in by_name.items():
    rect = occ.addRectangle(-20, -5, 0, 40, 30)
    occ.rotate([(2, rect)], 0, 0, 0, 1, 0, 0, math.pi / 2)  # into the xz plane
    out, _ = occ.intersect([(3, v)], [(2, rect)])
    section[name] = [e for e in out if e[0] == 2]
occ.synchronize()
gmsh.model.mesh.generate(2)
sec_tris = {n: tris_of(s) for n, s in section.items()}

# --- half cutaway: remove the y < 0 half -----------------------------------------------
by_name = load()
cut = {}
for name, v in by_name.items():
    box = occ.addBox(-20, -20, -5, 40, 20, 30)
    out, _ = occ.cut([(3, v)], [(3, box)])
    cut[name] = out
occ.synchronize()
gmsh.model.mesh.generate(2)
cut_tris = {}
for name, vs in cut.items():
    surfs = gmsh.model.getBoundary(vs, combined=True, oriented=False)
    cut_tris[name] = tris_of(surfs)
gmsh.finalize()

# --- figure -------------------------------------------------------------------------------------------
fig = plt.figure(figsize=(15, 7.5), dpi=130)
fig.suptitle(y=1.02, t="fixtures/step/triplet.step — barrel + lens1..lens3 (plan #422, ADR-0022)", fontsize=13)

ax = fig.add_subplot(1, 2, 1)
for name, t in sec_tris.items():
    for tri in t:
        ax.fill(tri[:, 0], tri[:, 2], color=COLORS[name], lw=0)
ax.axvline(0, color="k", lw=0.6, ls="-.")
ax.text(0.3, 19.9, "optical axis +Z", fontsize=8)
ax.set_aspect("equal")
ax.set_xlabel("x (mm)")
ax.set_ylabel("z (mm)")
ax.set_title("Meridional section (y = 0)")
ax.grid(alpha=0.25)
handles = [plt.Rectangle((0, 0), 1, 1, color=COLORS[n]) for n in NAMES]
ax.legend(handles, NAMES, loc="upper right", fontsize=9)

ax3 = fig.add_subplot(1, 2, 2, projection="3d")
light = np.array([0.3, -0.8, 0.6])
light /= np.linalg.norm(light)
allt, allc = [], []
for name, t in cut_tris.items():
    n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
    ln = np.linalg.norm(n, axis=1, keepdims=True)
    keep = ln[:, 0] > 1e-9
    t, n = t[keep], n[keep] / ln[keep]
    shade = 0.4 + 0.6 * np.abs(n @ light)
    base = np.array(matplotlib.colors.to_rgb(COLORS[name]))
    allt.append(t)
    allc.append(np.clip(base[None, :] * shade[:, None], 0, 1))
ax3.add_collection3d(Poly3DCollection(np.concatenate(allt), facecolors=np.concatenate(allc), edgecolors="none"))
ax3.set_xlim(-15, 15)
ax3.set_ylim(-15, 15)
ax3.set_zlim(-2, 20)
ax3.set_box_aspect((30, 30, 22))
ax3.view_init(elev=18, azim=-75)
ax3.set_xlabel("x (mm)")
ax3.set_ylabel("y (mm)")
ax3.set_zlabel("z (mm)")
ax3.set_title("Half cutaway (y < 0 removed)")
fig.tight_layout()
fig.savefig(OUT, bbox_inches="tight")
print("wrote", OUT)
