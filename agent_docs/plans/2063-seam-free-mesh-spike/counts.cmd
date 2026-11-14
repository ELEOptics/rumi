RUMI_AF_FILES="$*" cargo test --release -p rumi-mesh-surf --test af_probe -- --nocapture --exact counts_print
