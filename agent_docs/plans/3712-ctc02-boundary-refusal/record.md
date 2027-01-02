# Record: NIST ctc_02 ap203 at size 0.035 and the last check (#3713, #3714, #3694)

![Two thin quads, before and after recovery's diagonals](point.png)

## Finding

- **Mesh or check: the check is wrong.** Recovery's boundary is the same surface as the split surface, over the whole
  part (table under "The whole differing set"). The check's refusal is false.
- **What trips it:** two thin quads of `brep:368`, B and C, in two neighbouring surface triangles, each reported with
  the other diagonal. At the refused point one diagonal goes and one is added, so its triangle count does not change,
  the check looks for no wall swap there, and the undo fails. Either change alone passes.
- **Which issue:** #3303's second case (two changed diagonals that leave a point's count unchanged), here made by
  recovery and not by wall swaps, in the setting of #3248's second item (one-triangle patches split on two edges).
  #3248's own example for that item passes today (`probe_3248_second_example`).
- **Step:** surface recovery (`recover_split`). The check already refuses `Recovered::patches`. It gives the same
  refusal after the wall swaps, which change three other quads (`brep:9`, `brep:16`, `brep:368`, none at these points).
- **Inside recovery:** step 6.3 reports the triangulation the store already holds; the patch's own step 6.2 did not
  change it. Which earlier operation (point insertion, segment recovery, step 5's flips, another patch's 6.2) made that
  diagonal: not measured.
- The refused point is 0.41 mm from (244.15, 71.33, -167.47) mm. Node 406, a corner of C's triangle, is one of the two
  surface nodes 0.000086 mm apart there (#3693).
- **That tiny edge sets the refusal off** (the second comment on #3694; not run by this plan): on `main` with one
  surface node on the edge instead of two (a prototype for #3693, nothing else changed), the part meshes at 0.035
  (2,068,421 nodes, smallest angle 1.5 degrees, `under-bar`). The check stays wrong: it would still refuse the
  twelve nodes below. How the two nodes lead recovery to the other diagonals: not measured.

## The smallest input (#3714)

Test `probe_two_quads_on_the_other_diagonal` in `probe.patch`: twelve nodes with the dump's coordinates (six surface
nodes, six added points), four surface triangles (three of `brep:368`, one of `brep:23`), sixteen reported
triangles (thirteen of `brep:368`, three of `brep:23`). Only two diagonals differ from the edge splits' (node numbers of the test): 7-11 for 6-10 (B) and 8-10 for 7-9 (C).

| Boundary given to `check_boundary` | Answer |
| -- | -- |
| The edge splits' | passes |
| With B's and C's other diagonals | `boundary: the volume mesh's boundary triangles are not the surface mesh's split at recover's points` |
| The same, with the trial below | passes |

- With B's diagonal alone, or C's alone, it passes (the same test asserts both, before the assertion that fails).
- Nodes: 0 (244.1519052166051, 71.3301666957412, -167.46752343980654), 1 (244.1307549706447, 71.19599224449951,
  -168.07318724012484), 2 (244.14089788818777, 71.33852427736186, -167.79168972113638), 3 (244.14626813670336,
  71.32068668240689, -167.62995416954195), 4 (244.143611246698, 71.33642028860311, -167.71007129367368),
  5 (244.14776043182485, 71.20153866997458, -167.58621454656276); added: 6 to 11, in the test.
- It reproduces at the check only, **not through `recover`**. A search of random small solids (icosahedra, octahedra,
  twisted prisms) gave no refusal (the search is not in the repository; how many solids needed added points: not
  logged). A cut-out of the part is not a closed solid, so `recover` cannot run on it.
- Rounding it to tidy numbers was tried and dropped: rounded versions that fail did so only by an exact-arithmetic
  accident (moving one coordinate by a rounding-sized step changed the answer; the step: not logged), so the test keeps
  the dump's numbers.

## The whole differing set

The dump's surface with all 55 added points split into their edges, against `Recovered::patches` over the whole part
(`replay_all.py`, beside this record). A group is a set of triangles that replaces another set.

| | Dump | Part's saved boundary |
| -- | -- | -- |
| Groups that differ | 465 | 446 |
| With the same nodes, the same directed outline and the same winding on both sides | 465 | 446 |
| Largest distance of a group's node from the plane of its surface triangle (mm) | 2.18e-14 | 2.18e-14 |
| Flat faces of two surface triangles, no added point (the check's flat rule passes them) | 450 | 430 |
| Groups with an added point | 15 | 16 |

So no group moves the surface. The check passes all the others: putting back B or C alone makes it pass the whole
boundary.

## A trial of #3248's proposed fix

**A trial in the scratch patch, not a fix** (`PROBE_TRIAL=1`; without it the check is unchanged): a patch of one
triangle that holds added points is first compared as a whole (`tiles_patch`, the flat faces' rule), and left to the
undo of the splits when it does not tile.

| Input | Today | Trial |
| -- | -- | -- |
| The dump's and the part's saved boundaries, after recovery and after the wall swaps | refused | pass |
| The twelve-node input | refused | passes |
| `cargo test --release -p rumi-mesh-inhouse --lib` with the trial | | 122 pass, 0 fail |

So #3248's proposal covers this case, although some changed quads touch points on edges that two such patches share:
the chains of the two patches handle those. Not measured: the crate's integration tests, a whole run of the part, and
any input the trial should refuse and does not.

## Proposed fix row

- **Name:** the boundary check accepts any triangulation of a split surface triangle (#3694).
- **Scope:** in `check_boundary_within`, compare a one-triangle patch that holds added points with `tiles_patch` first,
  and undo the splits only when it does not tile (wall swaps across two patches stay on the undo). Faces the overlay
  bonded stay strict.
- **Core:** spec E4-09 says "A patch of one triangle (a curved face's) keeps the undo above", so the row carries a CR.
- **Files:** `crates/rumi-mesh-inhouse/src/lib.rs`, `agent_docs/specs/E4-09-frozen-volume-mesher.md`, and a repro in
  `fixtures/repro/` with its line in `tests/repro.rs`.
- **Smallest failing test:** the twelve-node input above, expected to pass; with it, a point moved off its edge and a
  flipped triangle, both still refused.
- **Done when:** the twelve-node test passes, and the part's boundary at 0.035 passes with both of #3693's nodes still
  present: the saved one (`~/.cache/rumi-3713/part/`, "Commands"), or one made again with the clone under "Commands" at
  9a27be87 and this folder's `probe.patch`, because `main` loses one of the two nodes once #3693 lands.
- **Relation to #3693:** its one-node prototype alone makes the part mesh (#3694), so "the part meshes" would not show
  this fix, and the check would still refuse the twelve nodes.
- **Order:** after #3571 (row AY), which edits the same `lib.rs`.
- **Left open:** #3303's own case, two wall swaps across different surface triangles.

## Runs

Code: 9a27be87's `crates/` (the branch changes none). Release build, MacMini1, each run under `nice`.

| Run | Result | CPU (user) | Wall | Peak memory |
| -- | -- | -- | -- | -- |
| Plain, part (plan's Ground truth) | `refused:boundary` | 1,086 s | 2,083 s | 5.4 GB |
| Plain, surface dump (Ground truth) | `refused:boundary`, same message | 476 s | 570 s | 4.4 GB |
| `dump` of the part | one surface, 25.5 MB | 27 s | 34 s | 0.3 GB |
| Probe, surface dump | check refuses after recovery and after swaps | 144 s | 293 s | 2.2 GB |
| Probe, part | the same, in both of its two attempts | 344 s | 760 s | 2.2 GB |

The two probe runs ran at once. The probe stops before the refinement. The check's message in the probe is the plain
runs' word for word: `boundary: the volume mesh's boundary triangles are not the surface mesh's split at recover's points`.
One check takes 0.5 to 2 s, so asking it before the refinement (#3226) would have refused the part after 344 s of CPU
time, not 1,086 s.

**The part is meshed twice:** with the thin-wall cap (235,718 surface nodes, the dump's count), and, that failing,
without it (236,739). The second is the one a user's error comes from. Both are refused at the same coordinates.

## Commands

```sh
git clone <this repo> "$TMPDIR/clone" && cd "$TMPDIR/clone"
git apply agent_docs/plans/3712-ctc02-boundary-refusal/probe.patch
nice cargo build --release -p rumi-mesh-score
PART=<main clone>/fixtures/fetched/nist/nist_ctc_02_asme1_ap203.stp
OUT=<a folder with dump/ and part/ in it>
target/release/rumi-mesh-score dump "$PART" 40.846664490506456 "$OUT/plain"
PROBE_DIR=$OUT/dump nice target/release/rumi-mesh-score one dump-at "$OUT/plain-0.txt" 40.846664490506456 alone
PROBE_DIR=$OUT/part nice target/release/rumi-mesh-score one step "$PART" 0.035 alone
PROBE_DIR=$OUT/dump nice cargo test --release -p rumi-mesh-inhouse probe_put_back -- --ignored --nocapture   # and part
python3 agent_docs/plans/3712-ctc02-boundary-refusal/replay_all.py "$OUT/dump"   # "The whole differing set"; and part
```

`probe_saved_boundaries` asks the check on the saved boundaries as they are. `PROBE_DIR` gets `surface.txt` (the
`dump` format), `nodes-{recovery,swaps}.txt` and `boundary-{recovery,swaps}.txt` of the last attempt.

The runs of this record are kept on MacMini1 in `~/.cache/rumi-3713/`: `plain-0.txt`, `dump/`, `part/` (with
`run.log` and `putback.log`), and `scripts/` (scripts behind A's areas and the neighbours' angles; their logs are in
`dump/`). Those scripts are not in the repository.

## Where the check gives up

`unsplit` takes the added points newest first (235,718 to 235,772 in the dump's run). The three newest have five
triangles and go through `unswap_at`, which succeeds. At point 235769, which has the four a split leaves, it gives up
at `off_segment`: the point is not on the edge 28688 - 235755 that the pairing would restore. (Part: point 236790,
edge 28444 - 236776.) All four triangles are `brep:368`:

| Live triangle | Corners (mm) |
| -- | -- |
| (235755, 235765, 235769) | 235755 (244.14093, 71.26052, -167.78193), 235765 (244.13793, 71.24150, -167.86778), 235769 (244.13781, 71.25267, -167.87172) |
| (235765, 28688, 235769) | 28688, a surface node (244.13075, 71.19599, -168.07319) |
| (235769, 235754, 235755) | 235754 (244.14089, 71.27742, -167.78375) |
| (235754, 235769, 28688) | merged by the undo of the newer point 235771 |

## The three quads

The three near the refused point (#3713). A does not contribute to the refusal: the twelve-node input leaves it out.

All 55 added points lie on an edge of the triangles as split so far (distance at most 1.42e-14 mm,
`replay_all.py`), none inside a face. Replaying those edge splits on the surface gives the "splits" column. All four
nodes of each quad lie within 2.2e-14 mm of the surface triangle's plane, and each triangle's neighbours are 0.08 to 1.01
degrees off it (from a script not in the repository), so each is a patch of its own.

| | A | B | C |
| -- | -- | -- | -- |
| Surface triangle, `brep:368` | (174854, 175439, 28688) | (175050, 28688, 175439) | (175050, 406, 28688) |
| Recovery's triangles | (235772, 174854, 235738), (235738, 235771, 235772) | (235754, 235769, 235771), (235771, 235738, 235754) | (235769, 235754, 235755), (235755, 235765, 235769) |
| The splits' triangles | (235738, 235771, 174854), (235771, 235772, 174854) | (235771, 235738, 235769), (235738, 235754, 235769) | (235755, 235765, 235754), (235765, 235769, 235754) |
| Recovery's signed areas (mm2) | 1.716364e-3, 1.026090e-3 | 8.929693e-4, 1.441671e-3 | 7.664869e-4, 5.174435e-4 |
| The splits' signed areas (mm2) | 1.591061e-3, 1.151393e-3 | 1.003504e-3, 1.331136e-3 | 7.433784e-4, 5.405520e-4 |
| Sum, both ways (mm2) | 2.742454083363e-3 | 2.334640493586e-3 | 1.283930358098e-3 |

B's and C's areas follow from the twelve nodes in `probe.patch`; A's are from a script not in the repository.

Coordinates of the other nodes (mm): 174854 (244.14090, 71.33852, -167.79169), 235738 (244.14092, 71.30697,
-167.78622), 235771 (244.13757, 71.27044, -167.88068), 235772 (244.13730, 71.28791, -167.89165).

In the part's run: 28688 is 28444; A's 235772, 174854, 235738, 235771 are 236793, 174291, 236759, 236792; B's and C's
235754, 235755, 235765, 235769 are 236775, 236776, 236786, 236790.

## The check with each change put back

`probe_put_back`, the same answers on the dump's and the part's boundaries, after recovery and after the swaps:

| Put back | none | A | B | C | AB | AC | BC | ABC |
| -- | -- | -- | -- | -- | -- | -- | -- | -- |
| Check | refuses | refuses | passes | passes | passes | passes | passes | passes |

## Commands for #3714

In the clone, with the patch applied as above:

```sh
nice cargo test --release -p rumi-mesh-inhouse --lib probe_two_quads_on -- --ignored --nocapture      # fails today
PROBE_TRIAL=1 nice cargo test --release -p rumi-mesh-inhouse --lib probe_two_quads_on -- --ignored    # passes
nice cargo test --release -p rumi-mesh-inhouse --lib probe_3248 -- --ignored                      # passes today
PROBE_DIR=$OUT/dump PROBE_TRIAL=1 cargo test --release -p rumi-mesh-inhouse --lib probe_saved -- --ignored --nocapture
```

The patch also prints every patch that step 6.3 re-triangulates (`PROBE step 6.3`, with `PROBE_DIR` set). Kept in
`~/.cache/rumi-3714/` on MacMini1: `dump/` (that run), `scripts/` (`whole.py`, `subset.py`, `picture.py`), the
replay logs, and `lib-exploration.rs` (the search and cut-down tests, not in the patch).
`point.png` was drawn by `picture.py`, which is not in the repository:
`uv run --with matplotlib python3 picture.py <this folder>/replay_all.py $OUT/dump point.png`.
