f="${1:-}"
case $f in "" | /*) ;; *) f=$CALLER_PWD/$f ;; esac
RUMI_Q1_FILE="$f" cargo test --release -p rumi-step --test corpus q1_print -- --nocapture --exact
