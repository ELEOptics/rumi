f="${1:?usage: run.sh census <dir or file>}"
case $f in /*) ;; *) f=$CALLER_PWD/$f ;; esac
RUMI_CENSUS_PATH="$f" cargo test --release -p rumi-step --lib ad_probe::census_print -- --nocapture --exact
