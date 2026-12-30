# render

Demo tool: turns a run's `result.vtk` (from `rumi-thermal` or `rumi-structural`) or a surface mesh VTK into a PNG with pyvista,
off-screen. Not in CI (headless GL on Ubuntu is its own problem). PNGs are never committed
(`.gitignore` here ignores `*.png` and `.venv/`).

## Setup (once)
```sh
python3 -m venv tools/render/.venv
tools/render/.venv/bin/pip install -r tools/render/requirements.txt
```

## Use
```sh
tools/render/.venv/bin/python tools/render/render.py <run dir>/result.vtk o1.png
tools/render/.venv/bin/python tools/render/render.py <run dir>/result.vtk o2.png --warp [--scale S]
tools/render/.venv/bin/python tools/render/render.py target/tmp/mms_thermal/bar_1.25mm.vtk err.png --field T_err_K --clip
tools/render/.venv/bin/python tools/render/render.py target/bar-surf.vtk --cell face bar-surf.png
```
The image shows the mesh edges and `T_K` (or the point field `--field` names, e.g. `T_err_K` from the MMS
tests; the bar's label is the name with its last `_` suffix as the unit) as a colour map with a labelled
colour bar. A 3-component field (`u_mm`, `u_err_mm`) is coloured by its magnitude, from 0. `--clip` cuts
away the x > centre half and hides the edges, to show the interior: an error field is zero on the fixed
boundary. A uniform field (its
range only round-off) is drawn over T +- 0.5 K. `--warp` needs `u_mm`: the mesh is warped by `u_mm` times
the scale factor printed on the image (default: largest |u| drawn as 5% of the bounding-box diagonal),
see-through, with the undeformed bounding box in black.

`--cell NAME` draws one flat colour per distinct value of that cell-data field (e.g. a surface mesh's `face`
tag), with edges. The point-data options (`--field`, `--warp`, `--clip`) do not apply. A file without the
field exits with `<vtk>: no NAME cell data`.

The O1 and O2 tests print their run directories (`cargo test -p rumi-thermal -p rumi-structural -- --nocapture`);
`cargo test -p rumi-fem --test mms_thermal -- --nocapture` prints its VTK paths.

## Test
`tools/render/.venv/bin/python -m unittest tools/render/test_render.py` (not in `check.sh`: needs the venv).

## Attach to a PR
```sh
gh pr edit <pr> --attach './o1.png#O1: T along the bar' --attach './o2.png#O2: free expansion, warped'
```
Without a body flag the PR body is kept and the images are appended to it.
