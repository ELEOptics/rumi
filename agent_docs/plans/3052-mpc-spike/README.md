# Plan #3052 probe folder

Scratch probes of the MPC spike (plan `../3052-mpc-spike.md`). Nothing here is built into the workspace.

- `run.sh <name> [args]`: plan #2319's harness, pinned to `BASE` (`1860c35`). Exports `BASE` with `git archive` into `$TMPDIR`, copies this
  folder's `*.rs` into the scratch `crates/rumi-ccx/tests/`, applies `<name>.deps` (or `<name>.patch`), runs `<name>.cmd` with `bash`
  in the scratch root. The header prints `ccx -v`. `ccx` is called as `$REPO/tools/oracle-calculix/.conda/bin/ccx`.
- `run.sh cards` (`cards.cmd`): runs each deck of `cards/` on the pinned `ccx`, each in its own new `mktemp -d` under `$TMPDIR`
  (nothing is removed, so no wildcard `rm`), and prints one row per card: manual section, ran or its `*ERROR` line, and a detail.
- `run.sh tie` (`tie.cmd`, `tie.deps`): `blocks.py` writes the two box STEPs into a new `mktemp -d` under `$TMPDIR`; `ar_probe.rs`'s
  `tie_table` meshes them (`TIE_BLOCKS` names that directory, which `tie.cmd` sets), solves with the prototype and with CalculiX
  (`*EQUATION` with the prototype's rows, and `*TIE`), and prints O2's table: per size, the Tet10 and Tet4 rows with unprojected
  slave nodes, then the change of the end-face mean `u_x` under the 5 -> 2.5 mm halving. `tie.cmd` puts the pinned `ccx` first on
  `PATH` (`tools/oracle-calculix/.conda/bin`), because the scratch export has no `tools/`.
- `run.sh mpc` (`mpc.cmd`; `run.sh` applies `mpc.patch` by default): re-runs #3057's hand checks on the patched scratch copy:
  `cargo test -p rumi-ccx --test ar_probe -- --skip tie_table --nocapture`, then `cargo test -p rumi-fem` and
  `cargo test -p rumi-ccx --lib`. `mpc.cmd` puts the pinned `ccx` first on `PATH`.
- `cards/gen.py`: writes the decks (`python3 -I cards/gen.py cards`); the generated `cards/*.inp` are committed.

Manual: CalculiX 2.23 `ccx_2.23.pdf`, read as documentation only (ADR-0002): `*EQUATION` 7.56 (p. 504), `*TIE` 7.133 (p. 620),
`*PRE-TENSION SECTION` 7.107 (p. 577), `*SURFACE` 7.129 (p. 611), `C3D8I` 6.2.3 (p. 97).
