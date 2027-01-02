# What works and what doesn't

rumi is young and under heavy development. This page is meant to save you from finding its limits the hard way. It
describes the code as of December 2026. If something here turns out to be wrong, that is a bug worth reporting.

"Everywhere" means the Rust API, the `rumi` command and the MCP servers. "Rust only" means that the command and the
servers don't offer it yet. What rumi can't do ends in an error, never in a made-up answer.

- [Geometry](#geometry)
- [Meshing](#meshing)
- [Temperature](#temperature)
- [Displacement, stress and vibration](#displacement-stress-and-vibration)
- [Materials](#materials)
- [Size, speed and platforms](#size-speed-and-platforms)
- [Stability](#stability)

## Geometry

| Works | Where |
| -- | -- |
| Discs, lenses with spherical or flat faces, barrels with a stepped bore, spacers and retainers, from their dimensions | everywhere |
| Solids from STEP files (AP203, AP214, AP242): plane, cylinder, cone, sphere, fillet torus and B-spline faces | everywhere |
| Assemblies in STEP, one level deep | everywhere |
| Closing small gaps in a STEP file's solids | Rust only |

**How complete is the STEP reader?** NIST publishes 33 STEP files to test CAD software with. One holds no exact
geometry. rumi reads the other 32, and all of them agree with OpenCASCADE on faces, edges, volume, area and center of
mass (last full run: 5 December 2026).

**Missing:** assemblies inside assemblies, solids with internal voids, surfaces of revolution and extrusion, a complete
torus, writing STEP, cutting or joining solids, and native CAD formats.

## Meshing

| Works | Where |
| -- | -- |
| rumi's own mesher: tetrahedra, linear or quadratic, for one part or several bonded ones | everywhere |
| Gmsh, run as a separate program: the default for STEP files | everywhere |
| Lenses as hexahedra and wedges inside a barrel of tetrahedra, joined through pyramids or tied ([with limits](#lenses-as-hexahedra)) | everywhere |
| Joining any two meshes that don't match at their shared face | Rust only |
| Checking a mesh for broken topology and badly shaped elements | everywhere |

**How good is rumi's own mesher?** Good for parts made from dimensions and for simpler STEP files; not ready for
complicated ones. The target is that no element has an angle between two of its faces of less than 15 degrees. On the
33 NIST parts, with elements 1/20 of the part's diagonal (25 December 2026):

| Result | Parts |
| -- | -- |
| meets the target | 11 |
| makes a mesh, with some worse elements | 19 |
| makes no mesh | 3, one of which holds no exact geometry |

Most of the 19 also take between 2.5 minutes and an hour of processor time. The work behind these numbers, with a cause
for each part, is in [the mesher census](../agent_docs/knowledge/16-under-bar-census.md).

**Also know that:**

- Parts that touch are bonded, as if glued. Contact, where parts can separate or slide, doesn't exist yet.
- Where bonded parts meet at a shallow angle or leave a narrow gap, a coarse mesh can be refused. Try a smaller size, or
  make the parts fit.
- You choose one element size for the whole mesh. rumi's mesher makes elements smaller by itself where a wall is thin,
  and you can ask for a closer fit to the surface face by face, but not for smaller elements in one place.
- Gmsh is much faster, but it isn't a way around every problem. On the eight NIST parts in this repository, at the same
  element size, it made a sound mesh of five, each within 2 seconds, and all five have elements with an angle below 6
  degrees. `rumi inspect` shows the worst elements of any mesh.
- **A quadratic mesh from Gmsh can be a little flatter than the part.** Next to a small curved feature Gmsh can fold an
  element over, and such a mesh can't be solved. rumi repairs it by making the curved edges there straighter, and warns
  how many nodes moved, which faces they left and by about how much. Of the 42 parts in this repository that Gmsh can
  mesh, 15 needed that at one or more element sizes. No edge ends up flatter than in a linear mesh. Where such a face
  has to be exact, use rumi's own mesher or a smaller size.

### Lenses as hexahedra

In a mesh request, `hex_solids` meshes the lenses of a STEP file as hexahedra and wedges. Either you name each lens's
solid, and it shares nodes with the part around it through a layer of pyramids, or you give its dimensions, and it is
tied to the barrel. [The agent guide](agent-guide.md#hex-lenses) shows how. The limits:

- The mesh comes from Gmsh, from a STEP file, with quadratic order. rumi's own mesher refuses the field.
- A named lens must be two caps and a rim, and touch one other part, round that rim. On a joined mesh, no support can
  hold the middle of an element edge where the lens's layer of pyramids meets the tetrahedra; hold the edge's ends.
- For a tied lens you give its dimensions, and they must match its solid in the file. Only lenses with spherical or flat faces
  and flat seats work. The part they sit in must be named `barrel`, and each lens must touch it on one of its seats;
  a lens may touch no part but the barrel.
- A steady temperature takes no convection, heat flux or total power on a lens's face, no conductivity that depends
  on direction, and no thin joint between any two parts. You can hold a lens's face at a temperature.
- On a tied or joined mesh, a displacement takes no pressure on any face, no gravity (a body force works), no
  adhesive layer, no bolt preload, and no material whose stiffness or expansion depends on direction or whose expansion depends on temperature.
- Transient temperature, natural frequencies, random vibration and `rumi inspect` don't work on these meshes.

## Temperature

| Works | Where |
| -- | -- |
| Steady conduction: fixed temperatures, heat flux, total power, convection, heat generated uniformly or on a grid | everywhere |
| Conductivity that depends on direction | everywhere |
| Thin joints between parts, such as a glue line or a thermal pad | everywhere |
| Transient conduction: fixed temperatures, convection and uniform heat generation, all constant in time, with a constant time step | everywhere |

**Missing:** radiation, conductivity that changes with temperature, loads that change with time, and hexahedral meshes
other than [lenses](#lenses-as-hexahedra).

**Also know that** on a quadratic mesh, temperature is still solved with linear elements on the corner nodes. The error
shrinks with the square of the element size, which is enough for smooth fields; refine where the gradient is steep.

## Displacement, stress and vibration

| Works | Where |
| -- | -- |
| Linear static: thermal expansion, gravity, body force, pressure, and supports or prescribed displacements on faces and points | everywhere |
| Stiffness and expansion that depend on direction; expansion that depends on temperature | everywhere |
| Adhesive layers between parts, and bolt preload | everywhere |
| Stress in every element and at the nodes of each face and part, the peak tensile stress, the force on each support | everywhere |
| Natural frequencies and mode shapes, and the response to random vibration of the base, for materials that are the same in every direction | everywhere |
| Rigid parts on their seats: motion within clearances, and closed-form margins for seats, retainers and shrink fits | Rust only |

**Missing:** contact and friction, plasticity, creep, rubber-like materials, large displacements, buckling, shells and
beams, shock and other loads that change with time, and hexahedral meshes other than
[lenses](#lenses-as-hexahedra).

**Also know that:**

- **Linear elements are too stiff in bending**, by more than half on a thin mirror. Ask for `"order": "quadratic"` when
  you want a displacement or a stress. [Getting started](getting-started.md#4-see-it-go-wrong) shows the difference.
- Stress at a sharp inside corner or at a point support grows without limit as the mesh gets finer. That is true of
  every finite element program. Don't read a peak there as a real stress.
- Some closed-form mount margins come from secondary sources that quote Yoder's textbook, and nobody has compared them
  with the book yet. Each function names its sources.

## Materials

Eight materials have every property rumi uses: 6061-T6 aluminum, 304 stainless steel, Ti-6Al-4V, Invar 36, N-BK7 glass,
Corning 7980 fused silica, Boostec silicon carbide and I-220-H beryllium. Nine more lack a value, or give the expansion
only as a band around zero: five classes of ZERODUR, ULE, 416 stainless steel and two adhesives. Each value names its
source, the temperatures it holds for and an uncertainty.

The solvers take plain numbers, so you can use any material whose properties you have.

## Size, speed and platforms

Temperature and vibration solves factorize the whole system in memory, which is robust but grows quickly. So do static
and thermal-stress solves up to 300,000 free unknowns (three for each node, less those held). Above that, they run by
conjugate gradients, which need much less memory and time, and factorize only if those do not converge. Measured on an
Apple M2 Max with 64 GB, for quadratic elements, by factorizing:

| Mesh | Processor time, from dimensions to displacement | Peak memory |
| -- | -- | -- |
| 11,000 tetrahedra (the mirror) | 4 seconds | 0.5 GB |
| 23,000 tetrahedra (the lens barrel) | 16 seconds | 1.8 GB |
| 49,000 tetrahedra (the lens barrel with 1.5 mm elements) | 51 seconds | 4.5 GB |

A mesh of 108,000 needed about 10 GB when static solves of every size were factorized.

For large static solves, on a 16 GB Apple silicon Mac: the Cooke triplet with its lenses joined to the barrel (about
340,000 nodes) took 5 minutes of clock time, and the same assembly meshed in tetrahedra only (about 354,000 nodes) took
9 minutes, with other work on the Mac (load average rising from 4 to 18). A test that runs these and the coarser runs
took 17 minutes and at most 4.8 GB. With the direct solve, before the iterative one, the two large runs took about 27
and 37 minutes, and the test 10.7 GB.

rumi does not use a graphics card and has no parallel solve yet.

rumi is developed on macOS with Apple silicon, and GitHub runs every test on Linux (Ubuntu 24.04, x86-64) for each pull
request. The two can give slightly different meshes of the same part, so their results differ a little too. Windows has
never been tested, and at least one crate uses calls that only Unix has.

## Stability

rumi is on crates.io, but the Rust API, the request format and the result files can all still change. Until 1.0, a
release that breaks the API raises the middle number of the version. The planned work is in
[the roadmap](../agent_docs/roadmap.md), which is written for the agents that work from it.
