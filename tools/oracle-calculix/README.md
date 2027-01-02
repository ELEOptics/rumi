# oracle-calculix

The pinned CalculiX that `rumi-ccx` spawns as a subprocess (ADR-0016; protocol
`agent_docs/oracles/calculix.md`). CalculiX is GPL: never linked, never read as source (ADR-0002); its
manual and binary only.

## Setup (once per Mac, then once per clone)

conda-forge ships a prebuilt `calculix` for osx-arm64; Homebrew has no formula (plan #472, user decision #474).
`scripts/setup.sh` runs these steps and checks the version (CR #1028). By hand:

```sh
brew install micromamba                                                             # once per Mac
micromamba create -p tools/oracle-calculix/.conda -c conda-forge calculix=2.23     # once per clone, from the repo root
tools/oracle-calculix/.conda/bin/ccx -v                                            # "This is Version 2.23"
```

The binary is `ccx`. No `PATH` export is needed: `rumi-ccx` runs `tools/oracle-calculix/.conda/bin/ccx`
(from the workspace root) when it exists, and `ccx` on `PATH` otherwise. `.conda/` is git-ignored.

A test that needs CalculiX fails, never skips, when neither binary reports version 2.23.

## Changing the pin
Edit the `calculix=` version above, `CCX_VERSION` in `scripts/setup.sh` and `CCX_VERSION` in
`crates/rumi-ccx/src/lib.rs` together; the crate
refuses any other version. Re-derive `XCHECK_T` and `XCHECK_U_REL` (`rumi-core::tolerance`) from the new
version's `*NODE PRINT` format.
