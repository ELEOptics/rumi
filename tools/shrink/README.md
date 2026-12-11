# shrink

Shrinks a STEP file on which the in-house mesher fails to a smaller one that fails the same way (row AZ, E4-12),
for `fixtures/repro/`. The reducer is shrinkray (MIT, run as a separate process), pinned in `shrink.sh` and run
through `uvx`, so nothing is installed system-wide. Its dependencies resolve as of its release day (`uvx --exclude-newer`), because a
newer `tree-sitter-language-pack` (2.x) breaks it. The user chose it on 2026-12-09 ("shrinkray (Recommended)", to
the director, on PR #3115).

```sh
tools/shrink/shrink.sh <source.step> <size_mm> <kind> "<detail words>" <out.stp>
```

`same-failure.sh` is the interestingness test: it meshes the candidate with `rumi-mesh-score one step-at` at the
fixed size, under a CPU budget (`SHRINK_CPU_S`, 120 s by default), and exits 0 only when the outcome is the same
kind (`refused:mesh-tet`) and the detail, digits removed, contains the same words. Another error, a pass, a crash
or the budget is not interesting, so the reducer cannot drift to another bug. `SHRINK_JOBS` (default 2) is how
many candidates run at once.

A repro is committed as three files in `fixtures/repro/`: `<name>.stp`, the shrunk STEP file; `<name>.txt`, the surface
of its failing solid in the directory's dump format (`rumi-mesh-score dump <name>.stp <size_mm> <prefix>` writes one per
solid; the failing one is the one `rumi-mesh-score one dump-at <file> <size_mm> alone` refuses with the same kind); and
`<name>.repro.json` (`source`, `size_mm`, `solid`, `kind`, `detail`). `crates/rumi-mesh-score/tests/repro.rs` checks
that the dump alone fails that way in a fresh process and that the STEP file is smaller than its source; that the dump
is the STEP file's surface is recorded (its sha1 and command in `fixtures/README.md`), not checked in the gate. The dump reruns only the tet stage, so the gate does not pay for the surface
mesher on every repro.
