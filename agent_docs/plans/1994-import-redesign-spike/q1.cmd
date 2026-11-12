RUMI_Q1_FILE="${1:-}" cargo test --release -p rumi-step --test corpus q1_print -- --nocapture --exact
