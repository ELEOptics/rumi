"""Render a rumi result.vtk to a PNG: mesh edges and the T_K colour map, optionally warped by u_mm.

Demo tool, not in CI. Usage: render.py RESULT_VTK OUT_PNG [--warp] [--scale S]
"""

import argparse

import numpy as np
import pyvista as pv


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("vtk", help="a rumi result.vtk")
    ap.add_argument("png", help="output PNG path")
    ap.add_argument("--warp", action="store_true", help="warp the mesh by u_mm")
    ap.add_argument(
        "--scale",
        type=float,
        help="warp scale factor (default: max |u| drawn as 5%% of the bounding-box diagonal)",
    )
    args = ap.parse_args()

    mesh = pv.read(args.vtk)
    if "T_K" not in mesh.point_data:
        raise SystemExit(f"{args.vtk}: no T_K point data")
    title = "T [K]"
    undeformed = mesh.outline()
    t = mesh.point_data["T_K"]
    clim = [t.min(), t.max()]
    # A uniform field has only solver round-off as its range; show it as uniform, +-0.5 K.
    if clim[1] - clim[0] < 1e-6 * max(abs(clim[1]), 1.0):
        clim = [clim[0] - 0.5, clim[1] + 0.5]
    if args.warp:
        if "u_mm" not in mesh.point_data:
            raise SystemExit(f"{args.vtk}: --warp needs u_mm point data")
        scale = args.scale
        if scale is None:
            umax = np.linalg.norm(mesh.point_data["u_mm"], axis=1).max()
            scale = 0.05 * mesh.length / umax if umax > 0 else 1.0
        mesh = mesh.warp_by_vector("u_mm", factor=scale)
        title = f"warped by u_mm x {scale:.3g} (black box: undeformed bounds)"

    p = pv.Plotter(off_screen=True, window_size=(1600, 1000))
    p.add_mesh(
        mesh,
        scalars="T_K",
        cmap="coolwarm",
        clim=clim,
        # See-through when warped, so the undeformed bounds inside stay visible.
        opacity=0.6 if args.warp else 1.0,
        show_edges=True,
        scalar_bar_args={"title": "T [K]", "vertical": True, "fmt": "%.1f"},
    )
    if args.warp:
        p.add_mesh(undeformed, color="black", line_width=3)
    p.add_text(title, font_size=14)
    p.show_axes()
    p.camera_position = "iso"
    p.screenshot(args.png)
    print(args.png)


if __name__ == "__main__":
    main()
