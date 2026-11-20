f="${1:-}"
case $f in "" | /*) ;; *) f=$CALLER_PWD/$f ;; esac
RUMI_Q2_FILE="$f" cargo test --release -p rumi-step --lib ad_probe::q2_print -- --nocapture --exact
