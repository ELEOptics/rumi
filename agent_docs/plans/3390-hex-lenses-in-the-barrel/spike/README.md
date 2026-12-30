# Spike #3399: the tied triplet against the all-tet run and CalculiX

`spike3399.rs` is a measurement, not production code. The numbers are in the comment on #3399. It runs as a cargo
example of `rumi-mcp` (for its dev-dependencies `rumi-ccx` and `rumi-materials`). From the repo root, with Gmsh and
CalculiX 2.23 from `scripts/setup.sh`:

```sh
mkdir -p crates/rumi-mcp/examples && cp agent_docs/plans/3390-hex-lenses-in-the-barrel/spike/spike3399.rs crates/rumi-mcp/examples/
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PWD/tools/oracle-calculix/.conda/bin:$PATH"
cargo build --release -p rumi-mcp --example spike3399
B=target/release/examples/spike3399; D=target/spike3399; CCX=$PWD/tools/oracle-calculix/.conda/bin/ccx
for h in 2 1; do $B mesh $D $h; done                        # one Gmsh run per size, reused below
for h in 2 1; do for v in tied tet; do $B thermal $D $h $v; $B static $D $h $v; done; done
$B report $D                                                # A2 and A4
$B ccx-thermal $D 2 $CCX                                    # A3
$B ccx-static $D 2 tri6                                     # A5, with the rows `run_static` uses
$B ccx-static $D 2 tri3                                     # CalculiX with `Tri3` rows against rumi's `Tri6`
for v in tet tet-uniform tied-uniform; do $B static $D 2 $v; $B ccx-static $D 2 tri6 $v; done   # controls
rm -r crates/rumi-mcp/examples
```

(`static $D 2 tet` is already done by the loop; running it again is harmless.) CPU time is `user + sys` of
`/usr/bin/time -l` around each command.

## Causes of the CalculiX gaps

Temporary edits of `rumi-fem`, never committed (`git checkout crates/rumi-fem` afterwards), to make rumi integrate
as CalculiX does; then `thermal`/`static` into a fresh directory and the `ccx-*` steps again:

- wedge rule: in `crates/rumi-fem/src/wedge6.rs`, all three points of `RULE`'s `TRI` at `[1.0 / 3.0, 1.0 / 3.0]`
  (one in-plane point times two Gauss points, `C3D6`);
- hex thermal strain: in `crates/rumi-fem/src/elastic.rs`'s `cell_systems`, the hex's `dt` set to the mean of its
  eight nodal values, eight times.
