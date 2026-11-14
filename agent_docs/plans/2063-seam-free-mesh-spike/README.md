# Plan #2063: seam-free mesh spike, scratch sources

Scratch sources for the spike of ADR-0042's question 3 (plan `agent_docs/plans/2063-seam-free-mesh-spike.md`, roadmap
row AF). No production code lives here and nothing here is built by the workspace: the `.rs`, `.patch` and `.cmd`
files are outside `SRC_RE` (`scripts/workflow.env`) and run only in a scratch copy.

## Run

    agent_docs/plans/2063-seam-free-mesh-spike/run.sh <name> [args...]

`run.sh` exports the pinned `BASE` sha (written in `run.sh`, not `HEAD`) with `git archive` into
`$TMPDIR/rumi-af-scratch`, copies this folder's `*.rs` into the scratch `crates/rumi-mesh-surf/tests/`, applies the
patches `<name>.deps` lists in order (else `<name>.patch`), and runs `<name>.cmd` in the scratch root with this repo's
Gmsh venv on `PATH` and a persistent `CARGO_TARGET_DIR=$TMPDIR/rumi-af-target`. It prints the date, machine, `BASE`,
Gmsh version and the command first, so a pasted table carries them. The first run compiles in `--release` (several
minutes); later runs reuse the target dir. It is AD's harness (`agent_docs/plans/1994-import-redesign-spike/run.sh`)
re-pinned, with the `*.rs` destination and the scratch names changed for a `rumi-mesh-surf` probe.

| Name | Prints | Item |
| -- | -- | -- |
| `baseline` (built in) | `3 count tests: ok` (`analytic_fixtures_match_the_oracle`, `cooke_matches_the_oracle`, `boss_matches_the_oracle`), the tables of `mass_properties_match_the_oracle` (`triplet`'s rows) and `every_fixture_meshes_watertight_within_chord`, then `boss: solid 0 (boss): mesh-surf face: face 1: insert: TooSmall`. It exits 1 if a count test fails or `boss.step` meshes | #2065 |
| `counts <file>...` (`counts.cmd`, `counts.deps`: `seam.patch`) | per solid, in both columns (`today` is `rumi_step::read`, `seam-free` the patched `read_seam_free`): read ok or its error (the probe runs `BrepChecks` itself, since `build()` checks only in debug builds), faces, edges, split edges, full-turn faces and closed directions, OCCT's faces and edges less degenerate, `holds` or `breaks`; then per face its index, surface kind and box in both columns and `same face`. `<file>` is a stem of `fixtures/step` (`sphere`, `boss`) or `cooke` | #2066 |

The coordinate behind the `TooSmall` refusal is #2067's to print, where the scratch `face.rs` is patched.

`seam.patch` (rumi-step `topology.rs`, rumi-validate `brep/trims.rs`): `read_seam_free` beside `read` (a thread-local switch
on the calling thread, so the probe's one test function flips it safely), `take_probe` (per solid: split edges, and per
face its kind and closed directions), `without_seams` (a file's seam trims left out, each bound split into loops that
close at their first vertex, loop 0 the outer), `whole_sphere` without its meridian (two edgeless pole loops),
`periodic_surface` passing the whole-turn refusal with `u0` at the first rim vertex's angle, `periodic_trims`' closure gap
taken modulo a period, and `loop_closure` accepting a gap of one period at exactly one junction of a loop whose total
travel in that direction is one period. `plan_split` is untouched.
