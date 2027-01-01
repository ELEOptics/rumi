# `run.sh mpc`: #3057's hand checks on the patched scratch copy (mpc.patch, applied by run.sh), then the crates' own tests.
# `--skip tie_table --skip pretension_table`: those probes need TIE_BLOCKS and PRETENSION_BAR (see `run.sh tie`, `run.sh pretension`). The pinned ccx goes first on PATH: the scratch has no tools/.
export PATH="$REPO/tools/oracle-calculix/.conda/bin:$PATH"
set -e
cargo test -p rumi-ccx --test ar_probe -- --skip tie_table --skip pretension_table --nocapture
cargo test -p rumi-fem
cargo test -p rumi-ccx --lib
