# Record: NIST ctc_02 ap203 at size 0.035 and the last check (#3713, #3694)

## Finding

- **Step:** surface recovery (`recover_split`). The check already refuses `Recovered::patches`. It gives the same
  refusal after the wall swaps, which change three other quads (`brep:9`, `brep:16`, `brep:368`, none at these points).
- **What differs:** inside three triangles of `brep:368`, each a flat patch of its own with points added on two of
  its edges, recovery reports another diagonal than the one the edge splits leave. Putting quad B's or quad C's
  diagonal back on the saved boundary makes the check pass.
- **Mesh or check:** on these three quads the two diagonals tile the same quad (same signed areas below), so the
  refusal is false as far as they show. Naming it for the fix row is #3714's.
- **Which issue:** the shape of #3248's second case (a one-triangle patch on an exact plane, split on two edges). No
  wall swap of the restoring step is involved, so not #3303's cause, though the check ends up where #3303's second
  case does (four triangles at the point, the wrong ones).
- The refused point is 0.41 mm from (244.15, 71.33, -167.47) mm. Node 406, a corner of the third triangle, is one of
  the two surface nodes 0.000086 mm apart there (#3693). Whether they matter to the cause: not measured.
- Which part of recovery makes the other diagonal: not measured. Reading the code, step 6.3 (a patch the store covers
  by another triangulation of its polygon is reported by that one) is the candidate.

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
```

`probe_saved_boundaries` asks the check on the saved boundaries as they are. `PROBE_DIR` gets `surface.txt` (the
`dump` format), `nodes-{recovery,swaps}.txt` and `boundary-{recovery,swaps}.txt` of the last attempt.

The runs of this record are kept on MacMini1 in `~/.cache/rumi-3713/`: `plain-0.txt`, `dump/`, `part/` (with
`run.log` and `putback.log`), and `scripts/` (the analysis scripts behind the replay, plane and area figures;
their logs are in `dump/`).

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

All 49 added points within 2 mm of point 235769 lie on an edge of the triangles as split so far (distance at most
1.5e-14 mm), none inside a face. Replaying those edge splits on the surface gives the "splits" column. All four nodes of
each quad lie within 2.2e-14 mm of the surface triangle's plane, and each triangle's neighbours are 0.08 to 1.01
degrees off it, so each is a patch of its own.

| | A | B | C |
| -- | -- | -- | -- |
| Surface triangle, `brep:368` | (174854, 175439, 28688) | (175050, 28688, 175439) | (175050, 406, 28688) |
| Recovery's triangles | (235772, 174854, 235738), (235738, 235771, 235772) | (235754, 235769, 235771), (235771, 235738, 235754) | (235769, 235754, 235755), (235755, 235765, 235769) |
| The splits' triangles | (235738, 235771, 174854), (235771, 235772, 174854) | (235771, 235738, 235769), (235738, 235754, 235769) | (235755, 235765, 235754), (235765, 235769, 235754) |
| Recovery's signed areas (mm2) | 1.716364e-3, 1.026090e-3 | 8.929693e-4, 1.441671e-3 | 7.664869e-4, 5.174435e-4 |
| The splits' signed areas (mm2) | 1.591061e-3, 1.151393e-3 | 1.003504e-3, 1.331136e-3 | 7.433784e-4, 5.405520e-4 |
| Sum, both ways (mm2) | 2.742454083363e-3 | 2.334640493586e-3 | 1.283930358098e-3 |

Coordinates of the other nodes (mm): 174854 (244.14090, 71.33852, -167.79169), 235738 (244.14092, 71.30697,
-167.78622), 235771 (244.13757, 71.27044, -167.88068), 235772 (244.13730, 71.28791, -167.89165).

In the part's run: 28688 is 28444; A's 235772, 174854, 235738, 235771 are 236793, 174291, 236759, 236792; B's and C's
235754, 235755, 235765, 235769 are 236775, 236776, 236786, 236790.

## The check with each change put back

`probe_put_back`, the same answers on the dump's and the part's boundaries, after recovery and after the swaps:

| Put back | none | A | B | C | AB | AC | BC | ABC |
| -- | -- | -- | -- | -- | -- | -- | -- | -- |
| Check | refuses | refuses | passes | passes | passes | passes | passes | passes |
