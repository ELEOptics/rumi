# rumi-kinematic

The kinematic level (ADR-0061; roadmap R15, E6-11): rigid parts on seats, bores and retainers, given by
value. It answers, without a mesh, how each part moves under temperature and gravity within its
clearances, which seat lifts, and which clearance closes or interferes. It depends on `rumi-core` only,
links no solver crate, and names no part by what it is for (a part is a part, a surface a seat surface;
ADR-0014). It is a library: no run directory and no tool yet.

## Key types

`assembly` (the module documentation gives the model and the algorithm):

- `Assembly { parts, ground, joints }`. A `Part { name, datum, alpha, mass, centre_of_mass }` grows
  uniformly about its datum by `alpha (T - T_ref)` and moves as a rigid body; the ground grows and does
  not move. A `Joint { name, a, b, at, normal, kind }` is a point with a normal from `b`'s material into
  `a`'s: `JointKind::Contact` keeps its gap shut (bilateral in the solve), `JointKind::Clearance { gap }`
  may close and does not go negative under load.
- Builders: `ring_seat(name, a, b, circle, surface)` gives three contacts 120 degrees apart on a
  `Circle { centre, axis, radius }`, on a `SeatSurface::Flat` (normals along the axis) or a
  `SeatSurface::Sphere { centre, convex }` (normals along the sphere's radius); `bore(name, a, b, circle,
  gap, facets)` gives `facets` clearances round the circle with radial normals. A 3-2-1 mount is six
  contacts the caller writes.
- `LoadCase { reference, temperatures, gravity, preloads }`: one temperature per part, gravity as
  `[Acceleration; 3]`, and `Preload { name, a, b, at, direction, force }` (equal and opposite on the two
  parts).
- `solve(&assembly, &load) -> Result<Solution, Error>`. `Solution` holds each part's `Motion`
  (`translation: [Length; 3]` at the datum, `rotation: [Angle; 3]`), `displacement(part, at)` (growth
  plus rigid motion of any point), the `free_motions` left (one twist per part), the `reactions`
  (`Reaction { joint, force, in_tension }`), the `closed` clearances and the `interferences`
  (`Interference { joint, depth }`).
- What it refuses (`Error::Failed`, `what: "kinematic"`): contacts that cannot all stay closed (named), a
  load that drives a part no clearance stops ("is free to move under the load"), bad input (named).
- What it reports and does not resolve: a contact in tension (`in_tension`; the part is still solved as
  seated), and a clearance the temperatures make negative (an interference, held at its depth; its stress
  is `margins::shrink_fit`'s).
- Limits: first order (small motions on nominal geometry), no friction, rigid parts; reactions of
  redundant contacts are the even share (least length), not the elastic one.

## Test

`cargo test -p rumi-kinematic`. Every tolerance is in `tests/tolerances.rs`; the solve's one floor is
`rumi_core::tolerance::KINEMATIC_RANK`.

- `tests/spacer_growth.rs` (closed-form): a part on a spacer on a barrel's seat rises by the sum of
  `alpha L dT` below it; each seat carries the preload and the weight above it.
- `tests/rolling.rs` (closed-form): a part on a spherical seat under lateral gravity rolls about the
  seated surface's centre of curvature by `c / l` until its rim meets the bore; the spin stays free.
- `tests/mount_321.rs` (property): six 3-2-1 layouts leave no free motion; any five contacts leave one.
- `tests/seat_tension.rs` (property): a seat carries `P - W` and is reported in tension when `W > P`.
- `tests/limits.rs`: an interference's depth, a part pushed aside by a wall, and the refusals.
- `tests/boundary.rs` (spec): `[dependencies]` is `rumi-core` only and no public name is an optics word.
- `src/linalg.rs` unit tests: the dense routines on systems solved by hand.
