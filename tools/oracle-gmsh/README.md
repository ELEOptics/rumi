# oracle-gmsh

The pinned Gmsh that `rumi-mesh-gmsh` spawns as a subprocess (ADR-0005; protocol
`agent_docs/oracles/gmsh.md`). Gmsh is GPL: never linked, never read as source (ADR-0002).

## Setup (once per clone)

`scripts/setup.sh` does the first two lines below and checks the version (CR #1028). It takes Python 3.11 or later, because
`tools/corpus/fetch.py` does, and refuses an older one by its version. By hand, from the repo root:

```sh
python3 -m venv tools/oracle-gmsh/.venv
tools/oracle-gmsh/.venv/bin/pip install -r tools/oracle-gmsh/requirements.txt
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"   # for a plain cargo test or rumi; scripts/check.sh sets it itself
python3 -I -c "import gmsh; print(gmsh.__version__)"     # 4.15.2
```

`rumi-mesh-gmsh` runs `python3 -I mesh.py` (Gmsh's Python API) in each run directory, not the `gmsh` CLI.

The venv's `bin` must be first on `PATH`: then `python3` is the venv's and imports `gmsh`; any other
`python3` fails with `ModuleNotFoundError: gmsh` (`agent_docs/knowledge/11-quirks.md`). `.venv/` is git-ignored.

On Linux the wheel's `libgmsh.so` needs X11/GL libraries; `.github/workflows/ci.yml` lists the apt packages.

A test that needs Gmsh fails, never skips, when `python3` cannot import `gmsh`.

## Changing the pin
Edit `requirements.txt` and `GMSH_VERSION` in `crates/rumi-mesh-gmsh/src/lib.rs` together; the crate
refuses any other version. Surface ids may change between versions, so tests pick faces by plane.
