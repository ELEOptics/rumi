# rumi-fea

Thermal and structural finite element analysis in Rust. Give [rumi](https://github.com/ELEOptics/rumi) a part's
dimensions or a STEP file, its materials, loads and supports. It builds the mesh, solves for the temperature, then for the
displacement and stress, and writes the result at every node of every named face.

This is the crate to depend on. It has no code of its own: each module is one of rumi's crates (`parts`, `materials`,
`mesh_inhouse`, `thermal`, `structural` and so on), re-exported. For the command line, install `rumi-cli`.

The API still changes between versions, and
[what works and what doesn't](https://github.com/ELEOptics/rumi/blob/main/docs/status.md) is worth reading first.
[Getting started](https://github.com/ELEOptics/rumi/blob/main/docs/getting-started.md) explains the first example.

## Examples

- `examples/heated_mirror.rs`: a free mirror, 1 K warmer at the back, from its dimensions to its bow, compared with the
  exact answer.
- `examples/lens_barrel/`: three lenses in a barrel that absorb sunlight, with the heat balance, the motion of each
  surface and a drawing of the section (`docs/images/lens-barrel.svg`).

Run one with `cargo run -p rumi-fea --example heated_mirror`. Both need only Rust.

## Test

`cargo test -p rumi-fea`: `tests/front.rs` runs a whole analysis through this crate alone, against its closed form.
