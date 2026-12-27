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
time on the Mac mini, which is a little more. The first run started on a quiet Mac (load 2) and other work joined after four minutes (up to
29). The second saw loads from 4 to 50, and the Mac mini's from 4 to 120.

| Part | Must finish | MacBook Pro, quiet start | MacBook Pro, busy | Mac mini |
| -- | -- | -- | -- | -- |
| ftc_11 rb | yes | 68 | 63 | 37 |
| ftc_09 rd | yes | 84 | 77 | 45 |
| ctc_03 rc | yes | 135 | 142 | 69 |
| ctc_01 rd | no | 210 | 218 | 111 |
| ctc_05 rd | no | stopped | stopped | 172 |
| ftc_06 rd | no | stopped | stopped | 195 |
| ftc_10 rb | no | stopped | stopped | stopped |
| ftc_07 rd | no | stopped | stopped | stopped |

Each part ended the same way in both runs on the MacBook Pro: ftc_11, ftc_09 and ctc_01 pass, ctc_03 is under the 15 degree bar, and the
other four are over budget. At a load of 45 to 145 the three that must finish took 66, 82 and 147 s.

## Consequences

- **Load no longer fails the gate.** The three parts that must finish use at most half of the limit, on the busiest Mac measured.
- **Other parts can end either way, which fails no gate.** ctc_05 rd and ftc_06 rd are stopped on the MacBook Pro and finish on the farm.
  The baseline records both as over budget or worse.
- **A slowdown is caught later.** Before the gate fails, ctc_03 rc can take twice as long as today on a busy MacBook Pro, and nearly four
  times as long on the farm.
- **The gate takes longer.** Up to four parts run into the limit. On the MacBook Pro the test took 5.5 minutes with 120 s, and 14 and 15.5 in
  the two runs above. On the farm it took 5 minutes in that day's gates, and 9.4 above.
- **The test's memory hardly changes.** Three parts at a time held up to 5.5 GB with 120 s, and up to 6.0 GB with 300 s. ftc_10 rb now
  reaches 5.6 GB on its own before it is stopped, up from 0.9 GB.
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
