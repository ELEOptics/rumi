# ADR-0098: the committed tier limits a part's instructions, not its seconds

Status: proposed
Date: 2026-12-26

ADR-0011 says an expected value of a test on `main` changes only with an ADR and the `tests-changed-approved` label. This is that ADR, for
the limit in `fixtures/step/nist/inhouse.baseline.json` (`cpu_s`, 120 since ADR-0090).

## Context

`crates/rumi-mesh-score/tests/committed.rs` meshes eight NIST parts in the gate, each in a process of its own, and stops a part after 120 s
of processor time. The gate fails when a part ends worse than the baseline records. ctc_03 rc, ftc_09 rd and ftc_11 rb finish in the
baseline, so the gate fails when one of them is stopped.

**A second of processor time is not a fixed amount of work.** It buys less on a busy Mac, and a different amount on each model. ctc_03 rc,
the slowest of the three, with the same mesher:

| Mac | Load | Processor time | Instructions in 120 s |
| -- | -- | -- | -- |
| MacBook Pro (M2 Max) | 0 to 3 | 117 to over 120 s | about 1,400 billion |
| The same | 6 to 9 | 138 s | about 1,200 billion |
| The same | 45 to 140 | 149 s | about 1,130 billion |
| Mac mini (M6), on the farm | 7 to 11 | 79 s | about 1,850 billion |

[#3487] made that part 76 % more work, so the gate can now fail on the MacBook Pro with nothing else running, whatever a branch changes. The
limit stopped a gate on 2026-12-23 ([#3423]), 2026-12-25 ([#3461]) and 2026-12-26.

### Is a count of instructions the same everywhere?

macOS counts the instructions each process executes, and another process can read the count while it runs. ftc_11 rb at `9d2631b0`, one
line changed at a time:

| What differs | Billion instructions | Against the first row |
| -- | -- | -- |
| MacBook Pro (M2 Max), Rust 1.100.1, the build `cargo test` makes | 641.8 and 642.3 |  |
| The same program file on a Mac mini (M6) | 637.4 and 637.6 | -0.7 % |
| Rust 1.99.1 | 643.7 | +0.3 % |
| Rust 1.94.1 | 664.4 | +3.5 % |
| Built without incremental compilation, as the farm builds | 566.3 | -11.8 % |
| The same, built and run on the Mac mini | 561.4 and 561.6 | -12.5 % |

The load changes it less than any of these: the tube of 5 mm took 20.59 to 20.62 billion in six runs at loads from 16 to 55, and ctc_03 rc
took 1,403 while the load rose from 10 to 70.

So the Mac and its load move the count by under 1 %, a compiler by a few percent, and the build's settings by 12 %. The mesher runs on one
thread and reads no clock, so waiting costs it no instructions. Stopping works too: three runs told to stop at 100 billion, at a load of 45
to 60, were stopped at 100.1 to 100.2.

**Some hosts do not count.** Apple's [notes on these counters][recount] exclude virtual machines, so GitHub's Macs should give no count (not
tried). Linux offers one (`perf_event_open`), but needs a hardware counter that virtual machines mostly hide: Docker's Linux on the MacBook
Pro has none.

### The eight parts

Billions of instructions with nothing to stop them:

| Part | MacBook Pro | The farm's build and Mac | Ends as | At 2,500 billion |
| -- | -- | -- | -- | -- |
| ftc_11 rb | 642 | 562 | pass | finishes |
| ftc_09 rd | 747 | 668 | pass | finishes |
| ctc_03 rc | 1,403 | 1,213 | under-bar | finishes |
| ctc_01 rd | 2,139 | 1,928 | pass | finishes |
| ctc_05 rd | 3,323 | 2,967 | under-bar | stopped |
| ftc_06 rd | 3,468 | 3,147 | under-bar | stopped |
| ftc_10 rb | over 5,300 | 5,695 | pass | stopped |
| ftc_07 rd | over 7,500 | over 8,000 | not known | stopped |

## Options

1. **Limit instructions, at 2,500 billion** (recommended). The same verdict on a busy and on an idle Mac, and the same limit on every Mac. It
   is midway between the last part that finishes and the first that is stopped, at least 14 % from either, so no part changes sides with the
   Mac, its load, a compiler or the build. ctc_03 rc has 1.78 times what it needs. It takes about 100 lines in `rumi-mesh-score`, one
   `unsafe` call and `libc` as a direct dependency. A host that does not count falls back to seconds.
2. **A higher limit in seconds**, 300: twice the slowest run above. One number changes. The verdict still depends on the Mac and its load,
   only from further away: 300 s buys about 2,800 billion instructions on a busy MacBook Pro, 3,500 on an idle one and 4,600 on the Mac mini,
   so ctc_05 rd and ftc_06 rd finish in some runs and are stopped in others. The last raise, from 90 to 120 s, held for three days.
3. **Take time out of the gate**: stop a part only after 1,200 s, so that a mesher that never ends is still caught. No Mac and no load
   brings a part that must finish near it. A mesher that becomes several times slower goes unnoticed, and the test takes about 20 minutes on
   the MacBook Pro where it takes 5 today.

Not offered: a limit of its own for each part (every change to the mesher would then need the label), cycles in place of instructions (the
Mac mini needs a quarter fewer for the same work), and a count of the mesher's own steps (it misses a loop that counts none).

## Decision

Proposed: option 1.

1. The baseline gains `"billion_instructions": 2500`. A part is stopped there, and one that ends past it before it could be stopped counts
   as over budget too.
2. `cpu_s` goes from 120 to 600. Where the host counts instructions, a part reaches their limit first, and the seconds only end a part whose
   scorer was itself stopped. Elsewhere they are the only limit, four times the slowest run above.
3. No outcome and no size in the baseline changes.

## Consequences

- **A red tier means the mesher changed.** Running it again gives the same counts, so the re-run by hand that "Keep sharing" (the user,
  2026-12-17) asked for is no longer needed on a Mac that counts.
- **A slowdown is caught later on the MacBook Pro, and at the same point everywhere.** ctc_03 rc fails the gate once it needs 78 % more
  instructions than today, 106 % more in the farm's build.
- **The gate takes longer.** Four parts run into the limit. At 2,500 billion each takes 210 to 265 s of processor time on the MacBook Pro
  in place of 120, and about 170 s on the Mac mini. With three parts at a time that is about three minutes more on the MacBook Pro and half
  a minute more on the farm.
- **The scoreboard gains a number.** Each entry keeps its count, so two runs on different Macs can be compared.
- **On Linux and on GitHub's Macs the verdict still rests on seconds.** Their gate also waits up to 600 s for each of the parts that never
  finish.

[#3423]: https://github.com/ELEOptics/rumi/issues/3423
[#3461]: https://github.com/ELEOptics/rumi/issues/3461
[#3487]: https://github.com/ELEOptics/rumi/pull/3487
[recount]: https://github.com/apple-oss-distributions/xnu/blob/main/doc/observability/recount.md
