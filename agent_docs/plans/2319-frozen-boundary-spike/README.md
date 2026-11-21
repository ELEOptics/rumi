# Plan #2319: frozen-boundary spike, scratch sources

Scratch sources for the spike of plan `agent_docs/plans/2319-frozen-boundary-spike.md` (roadmap row Frozen-boundary-spike).
No production code lives here and nothing here is built by the workspace: the `.rs`, `.patch`, `.cmd` and `.py` files
are outside `SRC_RE` (`scripts/workflow.env`) and run only in a scratch copy.

## Run

    agent_docs/plans/2319-frozen-boundary-spike/run.sh <name> [args...]

`run.sh` is plan #2063's (`agent_docs/plans/2063-seam-free-mesh-spike/run.sh`) re-pinned: it exports the pinned `BASE`
sha (written in `run.sh`, not `HEAD`) with `git archive` into `$TMPDIR/rumi-fb-scratch`, copies this folder's `*.rs` into
the scratch `crates/rumi-mesh-tet/tests/`, applies the patches `<name>.deps` lists in order (else `<name>.patch`), and
runs `<name>.cmd` in the scratch root with this repo's Gmsh venv on `PATH` and a persistent
`CARGO_TARGET_DIR=$TMPDIR/rumi-fb-target`. It prints the date, machine, `BASE`, Gmsh version and the command first. It has
no built-in `baseline`.

| Name | Prints | Item |
| -- | -- | -- |
| `gmsh` (`gmsh.cmd`) | per input (`hex`, `barrel`, `lens1`, `cooke1`), meshed alone by `surf.py`: `<input>: size S, nodes N, tets T, surface triangles F (generate(2): same)`; writes `$TMPDIR/rumi-fb-gmsh/<input>.msh` (MSH 4.1 ASCII). Counts at `BASE`, Gmsh 4.15.2: 280, 8672, 1963, 1332 nodes (the last three are spec E4-08's Facts) | #2320 |
| `surfaces` (`surfaces.cmd`, `surfaces.deps`: `frozen.patch`, which changes no decision of `recover`) | per input, `<input> / gmsh:` (Gmsh's surface from `$TMPDIR/rumi-fb-gmsh/<input>.msh` through `read_msh`, triangles oriented outward by `orient3d` against their one tet, nodes compacted) and `<input> / rumi-mesh-surf:` (the hex prism: `refinement.rs`'s 20 triangles): nodes, triangles, smallest angle, edge range, `recover` flips and Steiner points, differing triangles, moved nodes, smallest angle after, input-derived exception nodes; Gmsh's row also solid nodes, cap, minimum dihedral. Needs `run.sh gmsh` first. About 105 s in release | #2321 |
| `frozen` (`frozen.cmd`, `frozen.deps`, `frozen.patch`) | `git apply --numstat` of the patch (added lines only, none deleted), the `rumi-mesh-tet` targets `--lib`, `acceptance`, `recovery`, `refinement` in the patched copy, then per input named (`hex`, `barrel`, `lens1`, `cooke1`; one process each, `FB_INPUT`) O2's record: Gmsh's surface through `recover` and `refine_frozen`, under a watcher thread that records the node count at 450 s and 900 s of the call and at 900 s prints the record (`killed`, `slow` or `hung`) and exits; also written to `$TMPDIR/rumi-fb-out/<input>-frozen.txt`. Needs `run.sh gmsh` first. `frozen.patch` adds `refine_frozen`, `Frozen`, `NODES` and `PATCH_AREAS` beside `refine` (a `frozen` field on the one `Driver`; the seven rules as added branches) | #2322 |
| `summary` (`summary.cmd`, no patch, no build) | the four v2 records from `$TMPDIR/rumi-fb-out/<input>-frozen.txt` (written by `frozen`), M1's v1 (size on) records of the hex prism and lens 1 as M1 printed them (literal in `summary.cmd`, since a v2 run overwrites the files), then `frozen v2: N of 4 meet go: go`, `no-go` or `mixed` (all, none, between). Rule v2 (`frozen.patch`): no size bound in the frozen driver; each record also gives the exception by driver (input-derived, refused, coincident), the interior points inserted and the interior edge length over `max_edge` and over the longest boundary edge (max, median, p95); `frozen` also writes each `Ok` result as `$TMPDIR/rumi-fb-out/<input>-frozen.vtk` with cell data `exception` | #2323 |
| `split` (`split.cmd`, `split.deps`: `frozen.patch`, whose added branches leave the merged `refine` unchanged) | per input named (one process each, `FB_INPUT`) the merged `refine` (its own size rule, `max_edge` as in `frozen`) on Gmsh's surface through `recover`, under the same watcher as `frozen` (node count at 450 s and 900 s; at 900 s it prints the record and exits): end state (`Ok` or the error's name), wall time, nodes beside Gmsh's and the cap, each tag's patch area over its input's (tags off by more than 1e-6 by name, the rest as `others`; at a kill or an error the last published, once a second), on `Ok` also the Steiner points, the exception share, `validate`, `constrained_delaunay`, the minimum dihedral and the minimum dihedral outside the exception, and `meets go` or what it fails (go, plan #2319 as of 2026-11-21: ended `Ok`, exception at most 5%, `validate` passes with every `Check::ALL` run, every tet outside the exception has all dihedrals at least 15°; `constrained_delaunay` recorded, not required; the record prints the minimum dihedral outside the exception); also written to `$TMPDIR/rumi-fb-out/<input>-split.txt`. A record only: it never decides go. Needs `run.sh gmsh` first | #2324 |

`surf.py <input> <out.msh>` (run from the repo root with the Gmsh venv on `PATH`; `run.sh` does both). The saved mesh
comes from a model that runs `generate(3)` only, as spec E4-08's `count.py` did: running `generate(2)` first on the same
model changes the volume mesh (lens 1: 1959 nodes, not 1963). The `generate(2)` triangle count comes from a separate model.
