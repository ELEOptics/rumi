# `run.sh tie`: the tied two-block bar (plan #3052, O2). blocks.py writes the two box STEPs into a fresh directory;
# ar_probe's `tie_table` meshes them, solves with the prototype and CalculiX (*EQUATION and *TIE) and prints the table.
B=$(mktemp -d "$T/rumi-tie-blocks.XXXXXX")
python3 -I "$FOLDER/blocks.py" "$B" || exit 1
PATH="$REPO/tools/oracle-calculix/.conda/bin:$PATH" TIE_BLOCKS="$B" cargo test --release -p rumi-ccx --test ar_probe tie_table -- --exact --nocapture
