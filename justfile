# fill at E0-01
gate:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    cargo doc --workspace --no-deps
    cargo deny check licenses
    ./scripts/predicate-lint.sh
    ./scripts/ignore-diff.sh
oracle:
    ./scripts/run-oracle.sh
corpus:
    ./scripts/run-corpus.sh
