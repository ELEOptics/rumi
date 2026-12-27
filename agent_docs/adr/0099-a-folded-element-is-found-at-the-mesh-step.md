# ADR-0099: a folded Tet10 element is found at the mesh step

Status: proposed (built in the pull request that adds this file, as the task of 2026-12-26 asked; merging it accepts it); amended by ADR-0100
(2026-12-26: the mesh step repairs a folded mesh, so the refusal and the warning below are left for a run made before that)
Date: 2026-12-26

## Context

A quadratic (Tet10) mesh has a node in the middle of each edge. Gmsh puts the ones on the boundary on the true surface and does not look
at the element this bends. Near a small curved feature the bend can turn part of the element inside out: it is folded, and its Jacobian
determinant (det J) is zero or negative there. A solver that evaluates the element at such a point can't use it.

Solvers read an element only at certain points, and not all at the same ones. So one mesh can be good for a displacement and useless for a
frequency. rumi makes 122 quadratic meshes of 42 parts in `fixtures/` with Gmsh, at up to three sizes a part. 38 have a folded element:

| Folded for | Points read | Meshes |
| -- | -- | -- |
| a displacement (`structural_static`) | the 9 of the stiffness and load rules | 26 |
| a frequency (`modal`) | those and the 14 of the mass matrix's rule | 30 |
| a displacement or the stress at the nodes (`export` `stress`, `regions`) | the 9 and the 10 nodes | 38 |

ADR-0097 counted 25 and 38 of 122. It left out the points of the load rule, where one more is folded.

Until now nothing said so at the mesh step (ADR-0097). `structural_static` and `modal` failed after the mesh and the thermal run, with advice
for another problem ("fix a temperature or add a convective face"). The stress export failed as `internal`.

## Decision

**The mesh step looks.** `rumi_validate::folded` evaluates det J of every Tet10 at the points a given solve reads, and says how many
elements are folded, which is the first, where it is and on which faces.

| The mesh is folded | What happens |
| -- | -- |
| for a displacement | It is refused as `invalid_mesh`. The text says what to ask for instead: the in-house mesher, a smaller size, or linear elements |
| only for a frequency or the stress at the nodes | It is made, with a warning that says which of the two it can't give. Asked for that, `structural_static` or `modal` refuses it as `invalid_mesh` before it solves, and names the export that works |

The check is in `rumi_mesh_gmsh::open_mesh`, so a run that an older rumi made is judged too. A mesh folded for a displacement is refused even
when only a temperature is wanted: `linear` gives the same temperature on the same nodes, because conduction is solved on the corners only
(ADR-0024; `triplet.step` and `boss.step` agree to the last digit).

`inspect` judges a mesh in the same way. It refuses one that is folded for a displacement, also from a run made before this check, and its
report carries the warning about the other kind.

The solver keeps its own refusal, as a type of its own, `rumi_fem::Error::Folded`. Its text says the element is folded and to mesh finer.

## Consequences

- The refusal comes at the first step and its advice helps. It is not always cheap to follow: 10 of the 42 parts still have a fold at the
  finest size tried. The in-house mesher made 15 of the 38 folded meshes within 45 s each, with 31 times Gmsh's elements (median); it
  refused 11, and the other 12 took longer. ADR-0100 repairs such a mesh instead.
- Nothing that solved a displacement before is refused. The build before this one failed on all 26. On the 12 meshes that are folded only
  for the other two, both builds give the same displacement, byte for byte.
- The check computes det J step for step as the solver does, because rounding can decide. On a hole's wall Gmsh can make a thin element
  whose two opposite edges have their middle at one point. Its det J is zero at the centroid, and only rounding gives it a sign. Eight
  elements of `nist_ftc_09` at 56 mm are like that. The solver takes them, so the check must too.
- No run id changes: `mesh.py` and the parameters stay as they are. No existing test changes.
- When a solve in `rumi-fem` reads an element at a new point, the check must read it too. Two tests there run the solver's own element
  code and the check on 60,000 random elements and on 4,000 like those of `nist_ftc_09`, and fail when they disagree. A new kind of solve
  must be added to both.
- The check, for all three solves, took 0.09 s on 83,448 elements, where validating the same mesh took 0.21 s.

## Considered

- **Refusing every fold.** Simpler to say, but it takes away the displacement on those 12 meshes.
- **Failing only at the export, with a better text.** The user learns it after the solve, and `modal` has no export to fail at.
- **Asking that det J be positive everywhere in the element**, which its Bernstein coefficients can prove. It finds the same 38 meshes here.
  A fold between the points stops no solve, so refusing it would refuse meshes that work.
- **The same warning for the in-house mesher.** It refuses a mesh folded for a displacement itself (ADR-0064), and none of the 15 meshes above
  is folded anywhere. Should one be, `mesh` says nothing, but `inspect` does, and `modal` or the export refuses it before it solves.
