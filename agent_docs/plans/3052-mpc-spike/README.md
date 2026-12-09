# Plan #3052 probe folder

Scratch probes of the MPC spike (plan `../3052-mpc-spike.md`). Nothing here is built into the workspace.

- `run.sh <name> [args]`: plan #2319's harness, pinned to `BASE` (`1860c35`). Exports `BASE` with `git archive` into `$TMPDIR`, copies this
  folder's `*.rs` into the scratch `crates/rumi-ccx/tests/`, applies `<name>.deps` (or `<name>.patch`), runs `<name>.cmd` with `bash`
  in the scratch root. The header prints `ccx -v`. `ccx` is called as `$REPO/tools/oracle-calculix/.conda/bin/ccx`.
- `run.sh cards` (`cards.cmd`): runs each deck of `cards/` on the pinned `ccx`, each in its own new `mktemp -d` under `$TMPDIR`
  (nothing is removed, so no wildcard `rm`), and prints one row per card: manual section, ran or its `*ERROR` line, and a detail.
- `cards/gen.py`: writes the decks (`python3 -I cards/gen.py cards`); the generated `cards/*.inp` are committed.

Manual: CalculiX 2.23 `ccx_2.23.pdf`, read as documentation only (ADR-0002): `*EQUATION` 7.56 (p. 504), `*TIE` 7.133 (p. 620),
`*PRE-TENSION SECTION` 7.107 (p. 577), `*SURFACE` 7.129 (p. 611), `C3D8I` 6.2.3 (p. 97).
