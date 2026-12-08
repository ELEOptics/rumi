# ADR-0061: The kinematic level: rigid parts on seats, clearances as unilateral gaps, margins in closed form

Status: accepted (2026-12-08, by the user)
Date: 2026-12-07

Roadmap row `kinematic` (R15; E6-11), from the user's interview of 2026-12-07 (`roadmap-history.md`, Row notes,
`### STOP for Phos`: "Fidelity, three levels on one load-case model: closed-form soak (phos-core alone), kinematic
mounts (row `kinematic`), finite elements"). Builds on ADR-0009 (units at boundaries), ADR-0014 (rumi knows no
optics), ADR-0020 (materials by value) and ADR-0060 (Phos calls rumi).

## Context

Between phos-core's closed-form soak and a finite-element run, Phos needs a level that answers in milliseconds,
without a mesh, the questions a mount is designed by: how far each element shifts and tilts on its seats when
the temperature changes and gravity turns, whether a preload is kept, whether a seat lifts, and how the stress
in glass and bond compares with an allowable. The parts at this level are rigid, the unknowns are six per part,
and the contacts are a handful of points; none of rumi's solver crates fits (they assemble sparse systems on a
mesh) and none is needed. The level has to be fixed before Phos builds its mount model on it, and it must not
pull a solver, or optics, into what Phos links for it.

## Decision

A new crate, `rumi-kinematic`, that depends on `rumi-core` only and writes its own small dense linear algebra.
It has two parts.

**Rigid parts on first-order contacts** (`assembly`). A part is a name, a datum, an expansion coefficient, a
mass and a centre of mass; it grows uniformly about its datum and moves as a rigid body (a small translation
and rotation vector). One part is the ground. A joint is a point and a normal from part `b` into part `a`; its
gap changes by `n · (u_a - u_b)`, with `u(p) = t + w x (p - datum) + alpha dT (p - datum)`, on the nominal
point and normal (sliding does not change a gap to first order). A contact keeps its gap shut; a clearance has
a nominal gap that may close and may not go negative under load. Ring seats (three contacts, flat or
spherical) and bores (facets round a circle) are builders over these two kinds; a 3-2-1 mount is six contacts.
A load case gives a reference temperature, one temperature per part, gravity and preloads. The solve:

1. scales rotations by the longest arm so that the contact equations `J x = -h` are of order one, and factors
   them by Gram-Schmidt on the rows with pivoting: the rank (against `tolerance::KINEMATIC_RANK`), the
   particular solution of least length, and a basis of the free motions. Dependent contacts that the
   particular solution does not satisfy are an over-constraint: an error that names them;
2. where the temperatures alone make a clearance negative, moves the free motions, along the steepest path,
   until the deepest negative gap is as shallow as possible. Depth zero: a wall has pushed the part aside. Depth above
   zero: an interference, reported with its depth; those clearances are held at that depth from then on;
3. projects the weights and preloads on the free motions. A motion with no force along it stays and is
   reported free. A driven motion moves until clearances close: the linear program "lower the load's potential
   subject to gaps not below zero", solved by gradient projection on an active set (close the next gap along
   the projected force; stop when closed gaps balance it, each pushing; release a gap that would pull). A
   driven motion that nothing stops is an error;
4. finds the reactions from equilibrium: unique for a determinate mount, the forces of least length (the even
   share) for redundant joints. If that share has a joint pull, the share of least length among those in which
   every shut joint pushes is given instead; a contact is reported in tension, and not released, only when no
   such share exists.

**Margins in closed form** (`margins`): pure functions with typed arguments and results, each documenting its
equation and source: Lamé's shrink fit of a disc in a ring (Timoshenko and Goodier; Roark), the contact stress
at a ring seat and the preload's change with temperature (Yoder, *Mounting Optics in Optical Instruments*, 2nd
ed., chapters 13 and 14; written from the published forms with no file held, for the user's check against the
book), a bond's average stress and its thermal shear between rigid adherends, and the margin of a stress
against an allowable.

It is a library. It writes no run directory and has no tool (`rumi` subcommand or MCP server) yet: ADR-0010's
provenance applies when a tool is added, and that tool, not this crate, would depend on `rumi-jobs`. The crate
names no optics type: its public names say part, seat, bore, surface.

## Alternatives

- A multibody dynamics crate (rapier, or a constraint solver from the robotics side): a new third-party
  dependency with its own types at the boundary, built for time stepping with friction and penalties; the
  question here is one static first-order solve of a few six-unknown bodies, which is a hundred lines of
  linear algebra and a small linear program.
- Rigid parts inside `rumi-structural`, as multi-point constraints on a mesh: the level would then need a mesh
  and a sparse solve, would link `rumi-fem` and faer into what Phos calls for a millisecond answer, and
  unilateral clearances would still need an iteration on top of the linear solve.
- A penalty contact model (a stiffness per contact, gaps closed by force): needs a stiffness nobody can
  justify for rigid parts, makes the answer depend on it, and blurs the two things the level has to say
  sharply: this seat is in tension, this clearance has closed.
- Releasing a contact that goes into tension (an active set over the contacts as well as the clearances): the
  part would be returned somewhere inside its clearances as if that were a design state. A lifted seat is the
  finding; the user's kill criterion reads it. The solve reports it and leaves the part seated.
- Testing each clearance at the unmoved free motions and dropping the negative ones (the first draft of step
  2): a barrel that grows about a datum off the axis moves its bore past a part that is free to follow, and
  that reads as an interference where the wall only pushes the part; and a part whose every bore facet was
  dropped slides without limit under any side load.

## Consequences

- Phos gets motions and margins per load case from one small crate with one dependency; nothing in it can
  drift toward optics or toward a solver without the crate's own test (`tests/boundary.rs`) failing.
- First order only: small motions on nominal geometry. A clearance that is not small beside the part, or a
  rotation large enough to move a contact point along its surface, is outside it.
- No friction. A part on a flat seat is free sideways until a bore stops it; a real one sticks until the load
  beats friction. The level gives the limit of travel, not the stick-slip history.
- A seat in tension is reported, not released; the motion returned with it is that of a part still seated.
- An interference is reported with its rigid-body depth and held; the stress of the fit is not solved here
  (`margins::shrink_fit` is the closed form for a disc in a ring). Reactions on held clearances are the
  loads' share only.
- Reactions of redundant contacts are a convention (least length, among the splits in which every joint pushes
  when the plain least-length split has one pull), since rigid parts have no elastic split. The tension flag is
  not a convention: it is set only when every split that balances the load has a joint pull.
- A bore is `N` facets: between two facets the part can travel `gap / cos(pi / N)`.
- The margins are textbook forms with their limits: plane stress and a solid disc for the shrink fit, Hertz's
  line contact for the seat, axial compliances only for the preload, rigid adherends (an upper bound) for the
  bond's thermal shear. Yoder's equations were written without the book at hand and are to be checked against
  it by the user.
- `rumi-core` gains `Force` (N), `Mass` (kg) and `Acceleration` (m/s²), and one tolerance, `KINEMATIC_RANK`.
- `rumi-core` gains `TemperatureChange` (K, a difference; `Temperature - Temperature` gives one), and
  `margins::shrink_fit`, `preload_at` and `bond_thermal_shear` take it, and `PreloadState::lost_at` is one, so an
  absolute temperature (`Temperature::from_celsius(-60.0)`, 213.15 K) no longer passes for a change (the user,
  2026-12-08).
- Revisit when a tool exposes the level (run directories, a request schema), when friction or a contact's
  release is needed for a real mount, or when a part's own compliance matters (flexures): that is the
  finite-element level's, or a compliant joint added here by its own ADR.
