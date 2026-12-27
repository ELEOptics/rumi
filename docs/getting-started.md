# Getting started

This page takes you from a fresh clone to your own analysis. Each step is something you can run, and the output shown
is what it prints. Steps 1 to 6 need [Rust](https://rustup.rs) and nothing else.

1. [A mirror with an exact answer](#1-a-mirror-with-an-exact-answer)
2. [How the program is put together](#2-how-the-program-is-put-together)
3. [The same analysis from the command line](#3-the-same-analysis-from-the-command-line)
4. [See it go wrong](#4-see-it-go-wrong)
5. [An assembly: lenses in a barrel](#5-an-assembly-lenses-in-a-barrel)
6. [Your own STEP file](#6-your-own-step-file)
7. [Drive it from an AI agent](#7-drive-it-from-an-ai-agent)
8. [Use it from your own Rust project](#8-use-it-from-your-own-rust-project)

## 1. A mirror with an exact answer

```bash
git clone https://github.com/ELEOptics/rumi.git
```

```bash
cd rumi && cargo run -p rumi-structural --example heated_mirror
```

The first build compiles everything and takes a few minutes. Then:

```text
mesh         19043 nodes, 11444 tetrahedra
center bow   260.0002 nm computed
             260.0000 nm exact
worst error  0.0002 nm over the 665 nodes of the front face
results      runs/bef4bf493dbd1edd773219d0309ed4752a9527ab748e2c221f4981f199ee7502
```

The part is a disc of fused silica, 200 mm across and 10 mm thick, with its back 1 K warmer than its front. The back
grows more than the front, so the disc bends into a shallow bowl. Nothing holds it back, so it carries no stress, and
its shape is known exactly: measured from the rim, a point of the front face at radius *r* moves by

> *α ΔT (a² − r²) / (2h)*

where *α* is the material's expansion (0.52 × 10⁻⁶ per K), *ΔT* the temperature difference, *a* the radius and *h* the
thickness. At the center that is 260 nm, about half a wavelength of green light. The program compares every node of the
front face with this formula.

## 2. How the program is put together

[`heated_mirror.rs`](../crates/rumi-structural/examples/heated_mirror.rs) is commented from top to bottom. It has five
steps, and every rumi analysis has the same ones:

| Step | Call | Gives |
| -- | -- | -- |
| Describe the part | `PartSpec::Disc(Disc { name, radius, thickness, .. })` | a solid whose faces have names: `mirror:front`, `mirror:back` |
| Choose the material | `rumi_materials::lookup("Corning 7980", temperature)` | properties with their source, or an error outside the temperatures they hold for |
| Mesh | `mesh_parts_run(&[mirror], size, Order::Quadratic, runs)` | tetrahedra, with the face names kept |
| Solve for temperature | `run_steady_on_mesh(..)` | a temperature at every node |
| Solve for displacement | `run_static(&thermal_run, ..)` | the displacement at every node, and the stress |

Two habits of the library show up here:

- **Units are types.** `Length::new(100.0)` is in millimeters and `Temperature::new(293.15)` in kelvins. Swap two
  arguments and the program doesn't compile. [CONVENTIONS.md](../CONVENTIONS.md) has the full list.
- **Every step is a run.** Each one writes its inputs and results to a directory of its own under `runs/`, named by a
  hash of its inputs. Ask for the same thing twice and the second call returns the first result.

A run directory holds plain files. For the mirror's displacement:

| File | Holds |
| -- | -- |
| `export.json` | the displacement at each node of each named face: usually the file you want |
| `nodal.json` | the same at every node of the mesh |
| `stress.json` | the stress in every element |
| `result.vtk` | the mesh with temperature and displacement, for ParaView and other viewers |
| `manifest.json` | what made this run: the version and commit of rumi, a hash of every input and output, and the runs it is built on |

## 3. The same analysis from the command line

The `rumi` command runs the same steps from JSON files, so you can use rumi without writing Rust.

```bash
cargo build -p rumi-cli
```

```bash
export PATH="$PWD/target/debug:$PATH"
```

[`thermal.json`](examples/heated-mirror/thermal.json) describes the part, the mesh and the two temperatures. The
command prints the name of the run it made:

```bash
THERMAL=$(rumi thermal_steady docs/examples/heated-mirror/thermal.json) && echo $THERMAL
```

```text
1f46b3362a1bc1f2520317573777b436644ccbac8d0a352af84c5114182cc0dd
```

[`structural.json`](examples/heated-mirror/structural.json) builds on that run, so it needs its name:

```bash
MIRROR=$(sed "s/THERMAL_RUN_ID/$THERMAL/" docs/examples/heated-mirror/structural.json | rumi structural_static -) && echo $MIRROR
```

```text
bef4bf493dbd1edd773219d0309ed4752a9527ab748e2c221f4981f199ee7502
```

This is the name the Rust program printed in step 1, because the inputs are the same. If you ran that first, rumi
finds its run and returns at once.

You don't have to take rumi's word for the result. This checks it with a few lines of Python that share no code with
it:

```bash
python3 - runs/$MIRROR/export.json <<'EOF'
import json, sys
face = json.load(open(sys.argv[1]))["faces"]["mirror:front"]
worst = 0.0
for (x, y, z), (ux, uy, uz) in zip(face["xyz_mm"], face["u_mm"]):
    exact = 0.52e-6 * 1.0 * (100.0**2 - x**2 - y**2) / (2 * 10.0)
    worst = max(worst, abs(uz - exact))
print(f"worst error {worst * 1e6:.4f} nm")
EOF
```

```text
worst error 0.0002 nm
```

`rumi tools` lists every tool with its request format, and the [agent guide](agent-guide.md) explains each field. The
field names carry their units, and an unknown field or a missing material is an error, never a guess.

## 4. See it go wrong

A finite element result is only as good as its mesh. In `thermal.json`, change `"order": "quadratic"` to `"linear"`
and run step 3 again, and rumi is wrong by more than half. This is the worst error for a few meshes of the same mirror,
whose center moves by 260 nm:

| `order` | `size_mm` | Worst error |
| -- | -- | -- |
| `quadratic` | 20 | 0.0015 nm |
| `quadratic` | 10 | 0.0002 nm |
| `linear` | 10 | 166 nm |
| `linear` | 5 | 60 nm |
| `linear` | 2.5 | 20 nm |

Linear tetrahedra are too stiff in bending. That is a property of the element, known from every textbook, and the error
does shrink as the mesh gets finer. But **rumi doesn't warn you about it**. So:

- ask for `"order": "quadratic"` whenever you want a displacement or a stress;
- solve twice, with a finer mesh the second time. What doesn't change much between the two, you can start to trust.

## 5. An assembly: lenses in a barrel

```bash
cargo run -p rumi-structural --example lens_barrel
```

Three glass lenses sit in an aluminum barrel and absorb 0.5, 0.3 and 0.2 W of sunlight. The outside of the barrel stays
at room temperature, and its front end is bolted down.

```text
mesh      34376 nodes, 22627 tetrahedra in 4 parts
heat      1.0000 W into the lenses, 1.0000 W out through the barrel

              warmer than the barrel     center moves
surface       center         edge        along the axis
lens1:front    18.09 K       4.97 K        0.609 um
lens1:back     14.94 K       2.88 K        1.185 um
lens2:front    17.12 K       6.57 K       -0.068 um
lens2:back     10.97 K       2.82 K        0.302 um
lens3:front     7.96 K       2.58 K        0.033 um
lens3:back      6.15 K       1.65 K        0.251 um

drew runs/lens-barrel.svg
```

No formula gives the exact answer for this shape. Two things can be checked instead. The heat balances: what goes into
the lenses comes out through the barrel. And a finer mesh (1.5 mm instead of 2 mm) gives nearly the same answer: the
temperatures at the centers rise by 1 to 5%, and the movements change by 7 to 23 nm. So read this table as good to a
few percent, and use a finer mesh if you need better.

[`lens_barrel/main.rs`](../crates/rumi-structural/examples/lens_barrel/main.rs) is a good starting point for an
assembly of your own. It shows how to place parts, give each its material, put loads on named faces and read the
results back.

## 6. Your own STEP file

`ring.step` is a small ring. Put your own file in its place once this works:

```bash
RING=$(echo '{"step_path": "fixtures/step/ring.step", "size_mm": 2.0, "order": "linear", "mesher": "inhouse"}' | rumi mesh -) && echo $RING
```

Look at the mesh before you use it:

```bash
echo "{\"mesh_run_id\": \"$RING\", \"worst\": 3}" | rumi inspect -
```

```text
ran index, orientation, conformity, watertightness, manifoldness, euler; no violation
worst 3 of 2169 tets (aspect ratio, dihedral range in degrees):
tet 2056: aspect 0.1519, dihedral 25.87 to 148.04
```

`no violation` means that the mesh is sound: it is closed, and no element overlaps another or is inside out. The angles
say how well shaped the worst elements are: above 15 degrees is good, and near 0 is trouble.

To put loads on the ring you need the names of its faces. rumi numbers them, and lists them when you ask for one that
doesn't exist:

```bash
echo '{"mesh": {"step_path": "fixtures/step/ring.step", "size_mm": 2.0, "order": "linear", "mesher": "inhouse"}, "fixed": [], "fixed_faces": [{"face": "?", "t_k": 300.0}], "conductivity_w_per_m_k": {"ring": 167.0}}' | rumi thermal_steady -
```

```text
error: unknown_face: face selection: fixed temperature on ?, which no boundary face has; known: brep:0, brep:1, brep:2, brep:3
```

You can also give faces names of your own: see `faces` in the [agent guide](agent-guide.md#tools).

**If your file doesn't mesh.** rumi's own mesher (`"mesher": "inhouse"`) handles simpler parts well, but it refuses
some STEP files and is slow on others: [status](status.md#meshing) says where it stands. Gmsh is faster and handles some
of those files, though with worse elements, and with quadratic ones a mesh can be a little flatter than the part at a
small curve (rumi says where). rumi runs it as a separate program, so it has to be installed once:

```bash
python3 -m venv tools/oracle-gmsh/.venv && tools/oracle-gmsh/.venv/bin/pip install -r tools/oracle-gmsh/requirements.txt
```

```bash
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
```

Then leave `mesher` out, since Gmsh is the default for STEP files.

## 7. Drive it from an AI agent

rumi has three servers that speak the [Model Context Protocol](https://modelcontextprotocol.io), one each for meshing,
thermal and structural work. They offer the same tools as the command line.

```bash
cargo build -p rumi-mcp
```

Most clients take a configuration like this. Give all three the same `--runs` directory, because each one reads what
the others wrote:

```json
{
  "mcpServers": {
    "rumi-mesh": {"command": "/path/to/rumi/target/debug/rumi-mcp-mesh", "args": ["--runs", "/path/to/runs"]},
    "rumi-thermal": {"command": "/path/to/rumi/target/debug/rumi-mcp-thermal", "args": ["--runs", "/path/to/runs"]},
    "rumi-structural": {"command": "/path/to/rumi/target/debug/rumi-mcp-structural", "args": ["--runs", "/path/to/runs"]}
  }
}
```

Give the agent the [agent guide](agent-guide.md) as well. It says in which order to call the tools, what to check after
each one and how to fix each error. Ask the agent to check its result against a formula or a finer mesh, as you would
yourself.

## 8. Use it from your own Rust project

rumi isn't on crates.io yet, so depend on it by git. The API still changes, so pin a commit. With these dependencies,
[`heated_mirror.rs`](../crates/rumi-structural/examples/heated_mirror.rs) runs unchanged as the `main.rs` of a project of
your own:

```toml
[dependencies]
rumi-core = { git = "https://github.com/ELEOptics/rumi.git", rev = "<commit>" }
rumi-materials = { git = "https://github.com/ELEOptics/rumi.git", rev = "<commit>" }
rumi-mesh = { git = "https://github.com/ELEOptics/rumi.git", rev = "<commit>" }
rumi-mesh-inhouse = { git = "https://github.com/ELEOptics/rumi.git", rev = "<commit>" }
rumi-parts = { git = "https://github.com/ELEOptics/rumi.git", rev = "<commit>" }
rumi-structural = { git = "https://github.com/ELEOptics/rumi.git", rev = "<commit>" }
rumi-thermal = { git = "https://github.com/ELEOptics/rumi.git", rev = "<commit>" }
serde_json = "1"

[profile.dev]
opt-level = 2
```

Keep the last two lines: without optimization, meshing and solving are far slower.

The [layer diagram](../README.md#layer-diagram) says what each crate does, each crate has a `README.md` of its own, and
this builds the full API documentation:

```bash
cargo doc --workspace --no-deps --open
```

## Where next

- [How rumi is checked](verification.md): every comparison, how close it has to be, and how to run it.
- [What works and what doesn't](status.md): check here before you rely on something.
- [CONTRIBUTING.md](../CONTRIBUTING.md): if you found something wrong or missing, or want to help.
