# How rumi is checked

A simulation that is wrong looks just like one that is right. This page says what rumi's results are compared with and
how closely they have to agree, so that you can decide how far to trust them. Each row names the test that makes the
comparison. Open it to see the case and the source of the expected answer.

"Must agree to" is the limit at which the test fails. It isn't the error we measured, which is usually smaller. The
reasoning behind each limit is written next to its value, in the `tolerances.rs` beside the test or in
[`rumi-core`](../crates/rumi-core/src/tolerance.rs).

- [Exact solutions: temperature](#exact-solutions-temperature)
- [Exact solutions: displacement and stress](#exact-solutions-displacement-and-stress)
- [Exact solutions: vibration](#exact-solutions-vibration)
- [Convergence](#convergence)
- [Another program on the same mesh](#another-program-on-the-same-mesh)
- [Geometry](#geometry)
- [What keeps the tests honest](#what-keeps-the-tests-honest)
- [What this doesn't tell you](#what-this-doesnt-tell-you)
- [Run it yourself](#run-it-yourself)

## Exact solutions: temperature

| Case | Compared with | Must agree to | Test |
| -- | -- | -- | -- |
| Bar between two fixed temperatures | a straight line | 0.000001 K | [`o1_bar_steady`](../crates/rumi-thermal/tests/o1_bar_steady.rs) |
| Two bonded materials between two temperatures | the composite wall (Incropera) | 0.0001 K | [`two_slab`](../crates/rumi-thermal/tests/two_slab.rs) |
| The same with a thin joint between them | the wall with contact resistance (Incropera) | 0.000001 K | [`joints`](../crates/rumi-thermal/tests/joints.rs) |
| The same, conductivity that depends on direction | the composite wall (Incropera; Carslaw and Jaeger) | 0.0001 K | [`conductivity_tensor`](../crates/rumi-thermal/tests/conductivity_tensor.rs) |
| Bar that generates heat | a parabola | 1% | [`o2_rod_generation`](../crates/rumi-thermal/tests/o2_rod_generation.rs) |
| Bar that absorbs light, less and less with depth | the integrated heat equation | 2.5% | [`source_field`](../crates/rumi-thermal/tests/source_field.rs) |
| Disc that generates heat, its rim held at one temperature | the radial solution (Incropera and DeWitt) | 1% | [`curved_faces`](../crates/rumi-thermal/tests/curved_faces.rs) |
| Sphere that generates heat, cooled by air | the radial solution (Incropera and DeWitt) | 2% | [`sphere_convection`](../crates/rumi-thermal/tests/sphere_convection.rs) |
| Bar warming up over time | the series solution (Carslaw and Jaeger) | 0.01 K | [`transient`](../crates/rumi-thermal/tests/transient.rs) |

The heat that goes in also has to come out: the tests of loads and supports check that balance.

## Exact solutions: displacement and stress

| Case | Compared with | Must agree to | Test |
| -- | -- | -- | -- |
| Bar that expands freely | *α ΔT x* | 0.00000001 mm | [`o2_free_expansion`](../crates/rumi-structural/tests/o2_free_expansion.rs) |
| Two bonded parts of one material on a three-point mount | the same, and no stress | 0.00000001 mm | [`kinematic_mount`](../crates/rumi-structural/tests/kinematic_mount.rs) |
| Bar held at both ends and heated | stress *−E α ΔT* | 0.0001% | [`constrained_bar`](../crates/rumi-structural/tests/constrained_bar.rs) |
| Two bonded materials, heated, held at the sides | exact for each material | 0.0001% in stress | [`bimaterial_stress`](../crates/rumi-structural/tests/bimaterial_stress.rs) |
| Column under its own weight | a parabola | 0.25% | [`o4_gravity_column`](../crates/rumi-structural/tests/o4_gravity_column.rs) |
| Cantilever beam | Timoshenko beam theory | 2% | [`cantilever`](../crates/rumi-structural/tests/cantilever.rs) |
| Round mirror sagging under its own weight | plate theory with shear (Timoshenko and Woinowsky-Krieger) | 1% | [`mirror_under_load`](../crates/rumi-structural/tests/mirror_under_load.rs) |
| Free mirror, warmer at the back | a spherical bow (Boley and Weiner) | 0.1% | [`mirror_under_load`](../crates/rumi-structural/tests/mirror_under_load.rs) |
| Round window under pressure | plate theory (Roark) | 1% in sag, 3% in stress | [`window_pressure`](../crates/rumi-structural/tests/window_pressure.rs) |
| Disc squeezed across its diameter | elasticity theory (Timoshenko and Goodier) | 3% in stress | [`disc_compression`](../crates/rumi-structural/tests/disc_compression.rs) |
| Bolt preload in a bar | *F/A* and *−F L/(E A)* | rounding error | [`pretension`](../crates/rumi-structural/tests/pretension.rs) |
| Bonded rubber disc | Gent and Lindley's formula | 10% | [`bond`](../crates/rumi-fem/tests/bond.rs) |

Where a limit is tiny, the elements can represent the exact answer, so only rounding error is left. Where it is a
percent or more, either the mesh or the theory itself is approximate, and the test's file works out how much of each to
expect.

## Exact solutions: vibration

| Case | Compared with | Must agree to | Test |
| -- | -- | -- | -- |
| Free bar, along its length | *n/(2L) √(E/ρ)*, and six motions at zero frequency | 0.1% | [`modes`](../crates/rumi-fem/tests/modes.rs) |
| Cantilever, first and second bending frequency | beam theory (Blevins) | 0.5% and 2% | [`modes`](../crates/rumi-fem/tests/modes.rs) |
| One oscillator shaken at random | Miles' equation | 0.0001% | [`base_shake`](../crates/rumi-fem/tests/base_shake.rs) |

## Convergence

A correct finite element code doesn't just come close; its error also shrinks at a rate that theory predicts. rumi is
tested for that on three or four meshes, with solutions made up for the purpose.

| Solver | The error has to shrink with element size to the power of | Tests |
| -- | -- | -- |
| Temperature, and displacement with linear tetrahedra | at least 1.8 (theory: 2); at least 0.9 for gradients (theory: 1) | [`mms_thermal`](../crates/rumi-fem/tests/mms_thermal.rs), [`mms_elastic`](../crates/rumi-fem/tests/mms_elastic.rs) |
| The same with hexahedra and wedges | the same | [`hex_thermal`](../crates/rumi-fem/tests/hex_thermal.rs), [`hex_elastic`](../crates/rumi-fem/tests/hex_elastic.rs) |
| Transient temperature | the error halves when the time step does | [`transient`](../crates/rumi-thermal/tests/transient.rs) |

Quadratic tetrahedra have no such test yet. They are checked against the exact solutions above and against CalculiX.

## Another program on the same mesh

[CalculiX](https://www.calculix.de) is an established open-source finite element program. rumi and CalculiX 2.23 solve
the same mesh with the same loads. Since both should then make the same discretization error, the answers have to agree
almost to rounding error.

| Case | Must agree to | Test |
| -- | -- | -- |
| Bar and three-lens assembly | 0.001 K; 0.001% in displacement | [`cross_check`](../crates/rumi-ccx/tests/cross_check.rs) |
| Mirror on three pads, under its weight and a temperature difference | 0.001% in displacement | [`mirror`](../crates/rumi-ccx/tests/mirror.rs) |
| Materials whose properties depend on direction | 0.001 K; 0.001% in displacement | [`anisotropic`](../crates/rumi-ccx/tests/anisotropic.rs) |
| Hexahedra and wedges | 0.001% in displacement | [`hex_cross_check`](../crates/rumi-ccx/tests/hex_cross_check.rs) |
| Natural frequencies | 0.001% with the same mass rule | [`modal`](../crates/rumi-ccx/tests/modal.rs) |
| Transient temperature | 0.05 K | [`cross_check`](../crates/rumi-ccx/tests/cross_check.rs) |
| Two meshes tied at a face; bolt preload | 0.001% in displacement | [`tie`](../crates/rumi-ccx/tests/tie.rs), [`pretension`](../crates/rumi-ccx/tests/pretension.rs) |

## Geometry

| What | Compared with | Must agree to | Test |
| -- | -- | -- | -- |
| Parts read from STEP: volume, area, center of mass (faces and edges are counted) | OpenCASCADE | 1 part in 10¹⁰; 1% for parts with freeform faces or fitted edges | [`fixtures`](../crates/rumi-step/tests/fixtures.rs), [`corpus`](../crates/rumi-step/tests/corpus.rs) |
| The same for parts drawn in Onshape | Onshape's mass properties | the same | [`fixtures`](../crates/rumi-step/tests/fixtures.rs) |
| Parts from dimensions: volume and the area of each face | formulas | 1 part in 10⁹ | [`closed_form`](../crates/rumi-parts/tests/closed_form.rs) |
| NURBS curves and surfaces | another Rust library (truck), formulas, *The NURBS Book* | 1 part in 10⁹ | [`oracle`](../crates/rumi-nurbs/tests/oracle.rs) |
| Geometric decisions, such as which side of a plane a point is on | exact rational arithmetic | always the same answer | [`insphere_props`](../crates/rumi-predicates/tests/insphere_props.rs) |

In a debug build, which is what `cargo run` and `cargo test` make, rumi also checks its own solids and meshes as it
goes: that they are closed, that nothing is inside out, and that faces and elements match up.

## What keeps the tests honest

- **The expected answer comes from somewhere else.** Every test file names its source on a line that starts with
  `oracle:`, and the rule is that rumi's own output doesn't count as one.
- **Tolerances are explained.** Each is a named constant with a comment that works out why it has that size. Most of
  those for [displacement and stress](../crates/rumi-structural/tests/tolerances.rs) were set before the first run, so
  they couldn't be fitted to the result.
- **Tests can't be loosened quietly.** [`scripts/check-immutable.sh`](../scripts/check-immutable.sh) fails when a change
  removes a test, an assertion or a tolerance. Doing that takes a written decision and a person's approval.
- **Skipped tests say why.** A handful are switched off, and each names the issue it waits for. A test that needs Gmsh
  or CalculiX fails when the program is missing, rather than being skipped.

## What this doesn't tell you

- **Nothing has been compared with a laboratory measurement.** The comparisons show that rumi solves its equations
  correctly. Whether those equations describe your hardware is a separate question, and often the bigger one: contact,
  glue and real material properties are rarely as simple as the model.
- **The exact cases are simple shapes.** For a real assembly, the only independent check so far is CalculiX on the
  same mesh. That tests the solver, but not the mesh or the choice of loads and supports.
- **AI wrote most of the tests, as well as the code.** People approve what the main tests are compared with, but nobody
  has worked through every formula by hand. If you know this field, checking one of these rows is among the most useful
  things you could do. [CONTRIBUTING.md](../CONTRIBUTING.md) says how to report what you find.

## Run it yourself

These crates need only Rust. Their tests cover the geometry, the exact predicates, the volume mesher and the material
data, and compare the STEP reader with answers recorded from OpenCASCADE:

```bash
cargo test -p rumi-core -p rumi-predicates -p rumi-nurbs -p rumi-brep -p rumi-step -p rumi-parts -p rumi-mesh -p rumi-mesh-tet -p rumi-mesh-axi -p rumi-validate -p rumi-kinematic -p rumi-materials -p rumi-jobs
```

The rest also needs Gmsh and CalculiX. On a Mac with [Homebrew](https://brew.sh), this installs both inside the clone,
and turns on the repository's git hooks:

```bash
scripts/setup.sh
```

```bash
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
```

```bash
cargo test --workspace
```

To see one comparison with its numbers, run its test alone, for example the sagging mirror:

```bash
cargo test -p rumi-structural --test mirror_under_load -- --nocapture
```
