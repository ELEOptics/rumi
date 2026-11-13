# Plan #1994: import redesign spike, scratch sources

Scratch sources for the spike of ADR-0042 (plan `agent_docs/plans/1994-import-redesign-spike.md`, roadmap row AD).
No production code lives here and nothing here is built by the workspace: the `.rs`, `.patch`, `.cmd` and `.py` files
are outside `SRC_RE` (`scripts/workflow.env`) and run only in a scratch copy.

## Run

    agent_docs/plans/1994-import-redesign-spike/run.sh <name> [args...]

`run.sh` exports the pinned `BASE` sha (written in `run.sh`, not `HEAD`) with `git archive` into
`$TMPDIR/rumi-ad-scratch`, copies this folder's `*.rs` into the scratch `crates/rumi-step/src/`, applies the patches
`<name>.deps` lists in order (else `<name>.patch`), and runs `<name>.cmd` in the scratch root with an absolute
`RUMI_CORPUS` (default `fixtures/fetched/nist`), this repo's Gmsh venv on `PATH`, and a persistent
`CARGO_TARGET_DIR=$TMPDIR/rumi-ad-target`. It prints the date, machine, `BASE`, Gmsh version and the command first, so
a pasted table carries them. The first run compiles in `--release` (several minutes); later runs reuse the target dir.

| Name | Prints | Item |
| -- | -- | -- |
| `baseline` (built in) | the unpatched scoreboard: `committed_tier_scores` only | #1995 |
| `q1` | question 1's table | #1996 |
| `q2` | question 2's loops, areas and case-rule tables | #1997 to #1999 |
| `seeded` | the 2 x 3 seeded-defect table | #2000 |
| `census <dir>` | the census and loop table per originating system | #2001 |

`baseline` and `q1` exist so far; the others arrive with their items.

`q1` has two switches:

- `run.sh q1 <file>` (a relative path is fine, taken from where you run it) reads that one bare file through `read_healed` and prints its row, with no record.
- `RUMI_Q1_COOKE_ONLY=1 run.sh q1` runs the Cooke only: seconds instead of about 9 minutes for the whole tier.

`q2` has three switches:

- `run.sh q2 <file>` (a relative path is fine, taken from where you run it) probes that one bare file; its records are
  read from beside it. With none it runs `RUMI_CORPUS` (the 33 files) and the Cooke.
- `RUMI_Q2_FACES=notable|all` adds faces to the loop listing: `notable` the faces with a turn, a pole or a vertex
  loop; `all` every analytic face. The failed faces and every Cooke face always print.
- `RUMI_Q2_AREAS=faces` lists every face of an all-analytic solid with its area, `flipped` when its signed integral
  came out negative, and the reason a face is omitted.

`RUMI_Q2_DUMP=<face id>` prints that face's unwrapped `(u, v)` samples, and `RUMI_Q2_DUMP=levels` the three quadrature
levels of every face that touches a pole (both for debugging).

The area table pairs a solid with a `.mass.json` entry by face count, then by the closest area (`=` when an unused
entry had the solid's face count, `?` when none did). The reader column is `read`, else `read_healed` (as the
scoreboard), with its area from `rumi_brep::mass`; `refused(<variant>)` when neither reads the file. The whole tier
takes about two minutes after the first build.

## The fetched tier

`fixtures/fetched/nist/` is gitignored. It is a copy of MacMini1's tier (the 33 `.stp` and their `.oracle.json` and
`.mass.json` records, re-records included), so the records are the ones row AA's scoreboard read; it does not call
Onshape and does not re-run `record_oracle`:

    rsync -a mini1:~/code/ELEOptics/rumi/fixtures/fetched/nist/ fixtures/fetched/nist/

Check each `.stp`'s sha256 against `fixtures/corpus.toml` (`[[nist.files]]`, matched by file name). A mismatch stops
the spike. `fixtures/fetched/thorlabs/` (the user's exports, O5) is also gitignored; only counts and the user's labels
are ever published.

## Why a pinned export

`Quadric` and `coords` are `pub(crate)` and `widening_of` lives in `tests/corpus.rs`, so a probe compiles inside a copy
of `rumi-step`. A `git worktree` would register a tree in the repo the director reads; workers never commit, so `HEAD`
moves under the patches. `BASE` does not move: a re-run at the recorded head prints the same tables.

## Is the newest scoreboard still standing

`git diff --stat 9098f88 <BASE> -- <reader paths>` (the reader: `crates/rumi-step`, `rumi-nurbs`, `rumi-brep`,
`rumi-mesh-gmsh`, `rumi-core`, `fixtures`, `tools`) against row AA's final scoreboard head: two `topology.rs` tests
(an assertion message and a length check) and the new `PLANAR_SNAP` constant in `tolerance.rs`; no reader code.
