# oracle-gmsh

The pinned Gmsh that `rumi-mesh-gmsh` spawns as a subprocess (ADR-0005; protocol
`agent_docs/oracles/gmsh.md`). Gmsh is GPL: never linked, never read as source (ADR-0002).

## Setup (once per clone)

From the repo root:

```sh
python3 -m venv tools/oracle-gmsh/.venv
tools/oracle-gmsh/.venv/bin/pip install -r tools/oracle-gmsh/requirements.txt
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"   # every shell that runs the tests
gmsh --version                                          # 4.15.2
```

The venv's `bin` must be on `PATH`, not just `gmsh` called by its path: the pip launcher starts with
`#!/usr/bin/env python` and fails with `ModuleNotFoundError: gmsh` otherwise
(`agent_docs/knowledge/11-quirks.md`). `.venv/` is git-ignored.

On Linux the wheel's `libgmsh.so` needs X11/GL libraries; `.github/workflows/ci.yml` lists the apt packages.

A test that needs Gmsh fails, never skips, when `gmsh` is missing.

## Changing the pin
Edit `requirements.txt` and `GMSH_VERSION` in `crates/rumi-mesh-gmsh/src/lib.rs` together; the crate
refuses any other version. Surface ids may change between versions, so tests pick faces by plane.
