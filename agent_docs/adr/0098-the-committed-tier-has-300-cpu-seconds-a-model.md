# ADR-0098: the committed tier gives each model 300 CPU seconds

Status: accepted (2026-12-26, the user's answer to "How should the gate catch a mesher that became too slow?": "Higher limit in seconds";
the `tests-changed-approved` label is for the one value below)
Date: 2026-12-26

ADR-0011 says an expected value of a test on `main` changes only with an ADR and the label. This is that ADR, for `cpu_s` in
`fixtures/step/nist/inhouse.baseline.json`. It replaces the value ADR-0090 set.

## Context

`crates/rumi-mesh-score/tests/committed.rs` meshes eight NIST parts in the gate, each in a process of its own, and stops a part after 120 s
of processor time. The gate fails when a part ends worse than the baseline records. ctc_03 rc, ftc_09 rd and ftc_11 rb finish in the
baseline, so the gate fails when one of them is stopped.

**A second of processor time is not a fixed amount of work.** It buys less on a busy Mac, and a different amount on each model. ctc_03 rc,
the slowest of the three, with the same mesher:

| Mac | Load | Processor time | Instructions in 120 s |
| -- | -- | -- | -- |
| MacBook Pro (M2 Max) | 0 to 3 | 117 to over 120 s | about 1,400 billion |
| The same | 3 to 5 | 133 s | about 1,260 billion |
| The same | 6 to 9 | 138 s | about 1,200 billion |
| The same | 45 to 145 | 147 and 149 s | about 1,130 billion |
| Mac mini (M6), on the farm | 7 to 11 | 79 s | about 1,850 billion |

[#3487] made that part 76 % more work, so the gate can fail on the MacBook Pro with nothing else running, whatever a branch changes. The
limit stopped a gate on 2026-12-23 ([#3423]), 2026-12-25 ([#3461]) and 2026-12-26.

## Decision

**`cpu_s` goes from 120 to 300**, twice the slowest run above. Nothing else in the baseline changes: no outcome, no size. The scorer's own
default stays 90 s (`Options::default`).

## The tier at 300 s

Seconds each part took in the gate's own test with the new limit, three parts at a time. They are processor time on the MacBook Pro, and wall
time on the Mac mini, which is a little more. The last run has the faster mesher of [#3497], which merged after the other three.

| Part | Must finish | MacBook Pro, quiet start | MacBook Pro, busy | Mac mini | MacBook Pro, busy, faster mesher |
| -- | -- | -- | -- | -- | -- |
| ftc_11 rb | yes | 68 | 63 | 37 | 48 |
| ftc_09 rd | yes | 84 | 77 | 45 | 60 |
| ctc_03 rc | yes | 135 | 142 | 69 | 100 |
| ctc_01 rd | no | 210 | 218 | 111 | 154 |
| ctc_05 rd | no | stopped | stopped | 172 | 244 |
| ftc_06 rd | no | stopped | stopped | 195 | 252 |
| ftc_10 rb | no | stopped | stopped | stopped | stopped |
| ftc_07 rd | no | stopped | stopped | stopped | stopped |

- **The loads:** the first run started at 2, and other work joined after four minutes (up to 29). The others saw 4 to 50, 4 to 120, and
  10 to 25.
- **The test passed in all four.** The three that must finish ended as the baseline says each time: ftc_11 and ftc_09 pass, ctc_03 is under
  the 15 degree bar. The quiet and the busy run of the same mesher agree on all eight parts. With the faster mesher, all eight end on the
  busy MacBook Pro as they did on the Mac mini.
- **[#3497] makes the same meshes with a quarter fewer instructions**: 1,066 billion for ctc_03 rc, down from 1,402. That part now needs
  100 to 105 s on a busy MacBook Pro, so the old 120 s would just hold again, until the next change that gives the mesher more to do. The
  limit stays at the 300 s the user picked.

## Consequences

- **Load no longer fails the gate.** The three parts that must finish used at most half of the limit, on the busiest Mac measured, and about
  a third with the faster mesher.
- **Other parts can end either way, which fails no gate.** ctc_05 rd and ftc_06 rd now finish on the MacBook Pro with a sixth of the limit
  to spare. ftc_10 rb took 406 s on the Mac mini without a limit, before [#3497], so it is near the limit there now. The baseline records
  all three as over budget or worse.
- **A slowdown is caught later.** Before the gate fails, ctc_03 rc can take nearly three times as long as now on a busy MacBook Pro, and more
  than that on the farm.
- **A mesher that never stops is still caught**, after 300 s in place of 120: ftc_07 rd was stopped in every run above. `tests/stall.rs`
  scores ftc_09 rd under the same limit and passes. The stall rule itself is proved without a clock, by `rumi-mesh-inhouse`'s
  `tests/stall_rule.rs`.
- **The gate takes longer.** On the MacBook Pro the test took 5.5 minutes with 120 s. With 300 s it took 14 and 15.5, and 12 with the faster
  mesher. On the farm it took 5 minutes in that day's gates, and 9.4 above.
- **The test needs a little more memory.** Three parts at a time held up to 5.5 GB with 120 s, and up to 6.3 GB with 300 s. ftc_10 rb now
  reaches 5.6 GB on its own before it is stopped, up from 0.9 GB.
- **GitHub's free Mac is not measured.** It runs this gate once the repository is public (M1, 3 CPUs, 7 GB), and the job is skipped until
  then. ctc_03 rc finishes in time there if a core does 3.6 billion instructions a second. The slowest rate above is 9.4 billion, on the
  busy M2 Max. The test's 6.3 GB is just under the 6.4 GB that `rumi-mcp`'s `r17_mirror` needs already.
- **"Keep sharing" stands** (the user, 2026-12-17): the farm's Macs stay shared, and a part that goes over its limit on a loaded one is
  re-run by hand. On the MacBook Pro a re-run settles it again.
- **Revisit** when ctc_03 rc passes 200 s on any Mac. A limit in instructions, below, is measured and can take over.

## Alternatives

- **Limit instructions in place of seconds**, at 2,500 billion. macOS counts the instructions each process executes, and another process can
  read the count while it runs, so the verdict would not depend on the load and hardly on the Mac. It takes about 100 lines in
  `rumi-mesh-score`, an `unsafe` call and `libc` as a direct dependency, and a virtual Mac and most Linux machines give no count, so they
  would keep a limit in seconds. ftc_11 rb at `9d2631b0`, each row against the first:

  | What differs | Billion instructions | Against the first row |
  | -- | -- | -- |
  | MacBook Pro (M2 Max), load 3 to 18, Rust 1.100.1, the build `cargo test` makes | 641.5 to 642.3 | |
  | The same program file on a Mac mini (M6) | 637.4 and 637.6 | -0.7 % |
  | Rust 1.99.1 | 643.7 | +0.3 % |
  | Rust 1.94.1 | 664.4 | +3.5 % |
  | Built without incremental compilation, as the farm builds | 566.3 | -11.8 % |
  | The same, built and run on the Mac mini | 561.4 and 561.6 | -12.5 % |

  ctc_03 rc took 1,402 billion at load 3 to 5, 1,403 while the load rose from 10 to 70, and 1,407 at 45 to 145.
- **Take time out of the gate**: stop a part only after 1,200 s, to catch a mesher that never ends. A mesher several times slower would go
  unnoticed, and the test would take about 20 minutes on the MacBook Pro.
- **A limit of its own for each part**: every change to the mesher would then need the label.

[#3423]: https://github.com/ELEOptics/rumi/issues/3423
[#3461]: https://github.com/ELEOptics/rumi/issues/3461
[#3487]: https://github.com/ELEOptics/rumi/pull/3487
[#3497]: https://github.com/ELEOptics/rumi/pull/3497
