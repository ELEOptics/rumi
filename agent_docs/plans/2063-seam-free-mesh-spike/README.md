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
| `q3 <file>...` (`q3.cmd`, `q3.deps`: `seam.patch`, `cut.patch`) | per solid and column (`today`, `seam-free`): `Check::SURFACE`, nodes, triangles, mesh area and volume against `.mass.json` with the difference over the per-solid bound (`MESH_OCCT_REL * max(1, |reference|)`, `MASS_OCCT_BSPLINE_REL` where the file has B-splines); per full-turn face: area seam-free against its closed form (`no closed form` for a boss torus matching neither) and against today's mesher, difference over the per-face bound (`MESH_OCCT_REL * max(1, |reference|)`, no B-spline widening), nodes and triangles in both columns. A refusal is printed whole, with the `(u, v)` spade refused (`TooSmall at uv (...)`) | #2067 |
| `mass <file>...` (`mass.cmd`, `mass.deps`: `seam.patch`, `mass.patch`) | per solid of each file: area, volume and each centroid coordinate seam-free (`rumi`), today's and the nearest `.mass.json` volume's (OCCT); then per column the residual as `rumi-step`'s `fixtures.rs` computes it (the largest of area, volume and centroid, each `|got - want| / max(1, |want|)`) against the bound that file has today (`MASS_OCCT_REL`; `MASS_OCCT_BSPLINE_REL` for `boss` and `cooke`, as `has_bspline` routes them), `within` or `OVER`; a failure prints its message. The nearest volume is chosen by today's result, not one to one | #2069 |

`cut.patch` (rumi-mesh-surf `face.rs`, `edges.rs`, `refine.rs`, `lib.rs`): `triangulate` collects each loop's points first and
inserts them after (`Pt`, `put`); a loop whose end is a whole period from its start in a closed direction is held
back (`Turn`), and with exactly two such loops `cut` joins them: a straight `(u, v)` segment from the first loop's first
point to the nearest point (3D) of the second, the second loop rotated to start there and shifted to the strip, the
segment's interior points from `edges.rs`'s bisection (`EdgeCache::sample_curve`, `accepts` now takes the tangent as a
closure; the segment's tangent is a unit central difference of the lifted points), each a fresh `add_node` shared by the
segment's two copies, one ring of loop, loop end one period on, right copy, second loop, its end, left copy.
`mesh` gives an edgeless pole trim's vertex a node; `refine` and `put` name the `(u, v)` of a spade refusal.

`seam.patch` (rumi-step `topology.rs`, rumi-validate `brep/trims.rs`): `read_seam_free` beside `read` (a thread-local switch
on the calling thread, so the probe's one test function flips it safely), `take_probe` (per solid: split edges, and per
face its kind and closed directions), `without_seams` (a file's seam trims left out, each bound split into loops that
close at their first vertex, loop 0 the outer), `whole_sphere` without its meridian (two edgeless pole loops),
`periodic_surface` passing the whole-turn refusal with `u0` at the first rim vertex's angle, `periodic_trims`' closure gap
taken modulo a period, and `loop_closure` accepting a gap of one period at exactly one junction of a loop whose total
travel in that direction is one period. `plan_split` is untouched.

`mass.patch` (rumi-brep `mass.rs`): `face_sums` finds each loop's first and last `(u, v)` point (`FaceIntegrator::ends`); a
loop whose two are over half a period apart in a closed direction closes by a whole period. Exactly two such loops are
joined by the cut: a straight `(u, v)` segment from the first's end to the second's start (the second moved by whole
periods to be nearest) and one from the second's end back to the first's start, each integrated as `trim` integrates a
pcurve (`FaceIntegrator::along`, shared with `trim`; `segment` builds the line). One such loop, or more than two, fails
the face; so do two that do not turn opposite ways (`(ea - sa)[k]` and `(eb - sb)[k]` of opposite signs on one closed `k` that both loops travel more than half a period in). `FaceIntegrator::trim` is otherwise unchanged.
