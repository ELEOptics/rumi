# #2439 profile spike: run on a `git archive` copy of the branch head (O2 unskipped), one copy per variant,
# with that variant's profile-<v>.patch applied (a: none). Usage: profile.cmd <copy-dir> <target-dir>
cd "$1" && export CARGO_TARGET_DIR="$2" GIT_CEILING_DIRECTORIES="$(dirname "$1")"
time cargo test --workspace --no-run
time cargo test -p rumi-mesh-tet --test surface_source curved
time cargo test -p rumi-mesh-surf --test fixtures
