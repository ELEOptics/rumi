# rumi-kinematic

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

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
  `SeatSurface::Sphere { centre, convex }` (normals along the sphere's radius); `ring_seat_toward(.., first)` puts the first contact
  in the direction `first` (only its part normal to the axis counts), so a caller can see how much a result depends on where three contacts stand for a whole ring; `bore(name, a, b, circle,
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
- What it reports and does not resolve: a contact in tension (`in_tension`, set only when no split of the
  reactions with every joint pushing balances the load; the part is still solved as seated), and a clearance the temperatures make negative (an interference, held at its depth; its stress
  is `margins::shrink_fit`'s).
- Limits: first order (small motions on nominal geometry), no friction, rigid parts; reactions of
  redundant contacts are the even share (least length; the least among the all-pushing splits when the plain one
  has a pull), not the elastic one. A part held between a seat and a retainer that grow differently is two
  contacts that cannot both stay closed (refused as over-constrained): give the retainer as a `Preload`.

`margins` (pure functions; each documents its equation and source; lengths in mm, areas in mm², stresses
in Pa, forces in N, SI inside). Every `change` is a `rumi_core::TemperatureChange` in K, never a
`Temperature`, so an absolute temperature does not compile where a change is meant (the module's
`compile_fail` example); `Temperature - Temperature` gives one:

- `shrink_fit(Disc, Ring, change) -> ShrinkFit`: Lamé's fit of a solid disc in a ring after a temperature
  change (Timoshenko and Goodier; Roark): the interference or the clearance left, the contact pressure,
  the disc's stress and the ring's hoop stress at its bore.
- `seat_contact_stress(SeatContact) -> SeatStress`: Yoder's contact stress at a ring seat (ch. 13; Hertz's
  line contact) for a `SeatEdge::Sharp` (`SHARP_CORNER_RADIUS`, 0.05 mm), `Toroid { radius }` or `Tangent`
  edge on a convex or concave surface, and the tensile stress beside it.
- `preload_rate(&[ClampedElement], Wall) -> PreloadRate` and `preload_rate_single(..)`: Yoder's `K3`
  (ch. 14), by compliances and in the single-element form; `preload_at(P0, rate, change) -> PreloadState`
  says whether the preload is kept and at what temperature change it is lost.
- `bond_stress(area, normal, shear) -> BondStress` (average stress) and `bond_thermal_shear(BondLayer,
  alpha_a, alpha_b, change) -> Stress` (the rigid-adherend upper bound; no shear-lag reduction).
- `margin(allowable, stress) -> Ratio`: `allowable / stress - 1`; a stress not above zero is an error.

Yoder's equations are written from their published form with no copy of the book held and cited by chapter:
check them against the book (the rustdoc of each function lists the equation). Each rustdoc names the secondary
sources read, each quoting the originals: Wallace (2021) Eqs. 8–8d for the single-element `K3` and the stressed
areas (`ClampedElement::area`), Champagne (2010) for the general `K3`, Burge (2011) for the 0.002 in corner and
the tensile coefficient (with his line-load FE ratio, about half of it), Milby's synopsis (Delgado and Hallinan
1975) for the 0.798 form, Shigley for Hertz's line contact and Lamé's fit. `bond_thermal_shear` is the
rigid-adherend limit, checked against no source.

## Test

`cargo test -p rumi-kinematic`. Every tolerance is in `tests/tolerances.rs`; the solve's one floor is
`rumi_core::tolerance::KINEMATIC_RANK`.

- `tests/spacer_growth.rs` (closed-form): a part on a spacer on a barrel's seat rises by the sum of
  `alpha L dT` below it; each seat carries the preload and the weight above it.
- `tests/rolling.rs` (closed-form): a part on a spherical seat under lateral gravity rolls about the
  seated surface's centre of curvature by `c / l` until its rim meets the bore; the spin stays free.
- `tests/mount_321.rs` (property): six 3-2-1 layouts leave no free motion; any five contacts leave one.
- `tests/seat_tension.rs` (property): a seat carries `P - W` and is reported in tension when `W > P`.
- `tests/redundant_reactions.rs` (closed-form): redundant joints (a seat and a retainer, four pads, two bores
  that close together) raise no tension flag when a split with every joint pushing balances the load.
- `tests/limits.rs`: an interference's depth, a part pushed aside by a wall, and the refusals.
- `tests/margins.rs` (closed-form): the shrink fit against Lamé's displacements, the seat stress against
  Hertz's line contact written in SI, `K3` and the bond stresses by hand arithmetic, the margin.
- `tests/boundary.rs` (spec): `[dependencies]` is `rumi-core` only and no public name is an optics word.
- `src/linalg.rs` unit tests: the dense routines on systems solved by hand.
