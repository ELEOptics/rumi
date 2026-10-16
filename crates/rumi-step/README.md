# rumi-step

STEP (AP214, AP242) B-rep reader into `rumi-brep` (spec `agent_docs/specs/E3-06-step-reader.md`). Own Part 21
reader, no STEP dependency (ADR-0028). Only the syntax layer exists so far; entity mapping, geometry and topology
land with the plan #834 items after it.

## Key types
- `part21::parse(bytes) -> Result<File, Error>` (`src/part21.rs`, the one module that knows the file syntax, so
  ADR-0028's choice changes one file): `File { header, instances }`, `Instance { id, parts }` (a complex instance has
  several `Part { name, params }`), `Param` (`Int`, `Real`, `Str`, `Enum`, `Ref`, `List`, `Typed`, `Null` for `$`,
  `Star` for `*`).
- Subset: one `HEADER` and one `DATA` section, `/* */` comments, string encodings apostrophe doubling, `\\`, `\X\`,
  `\X2\`...`\X0\`, `\S\`. An `ANCHOR` or `REFERENCE` section, a repeated instance number or anything else outside the
  grammar is `Error::Parse { offset, detail }`.
- Instance numbers are kept as written; references are not resolved here.

## Test
`cargo test -p rumi-step`. `tests/fixtures.rs` holds O3 (`planar_fixtures_match_the_oracle`, ignored until #846)
and reads the recorded `fixtures/step/<stem>.oracle.json`. Depends on `thiserror`; `serde` and `serde_json` are
dev-dependencies.
