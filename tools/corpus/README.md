# tools/corpus

Fetches the NIST MBE PMI STEP corpus named in `fixtures/corpus.toml` (ADR-0034). `python3` 3.11 or later (`tomllib`), standard library only.

- `fetch.py`: downloads each source, checks its size and sha256 and the sha256 of every listed file, then writes
  the files flat into `fixtures/fetched/<name>/` (gitignored). It records no oracles. Options: `--manifest <toml>`,
  `--dest <dir>`; any other argument is refused.
- `test_fetch.py`: its tests (`python3 -I -m unittest discover -s tools/corpus -p 'test_fetch.py'`).

Score the fetched tier by hand (needs the network once, and Gmsh on `PATH`, see `tools/oracle-gmsh/README.md`):

```sh
python3 tools/corpus/fetch.py
cargo run -p rumi-mesh-gmsh --example record_oracle -- fixtures/fetched/nist
RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test -p rumi-step --test corpus -- --nocapture
```

Run it from the repo root with `RUMI_CORPUS` absolute: `cargo test` runs the test from `crates/rumi-step`, so a
relative path fails.

Under `RUMI_CORPUS` the run ends `FAILED`: `scoreboard_is_the_committed_tier` fails there, because it asserts the
committed tier's file list. `committed_tier_scores` fails only when a fetched file is mismatched. The printed
scoreboard is the measurement.

`RUMI_CORPUS` unset scores the committed tier, `fixtures/step/nist`. The tiers and policy are in
`agent_docs/testing/README.md` ("Corpus policy").
