# rumi-core

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

Units, tolerances and the error type every rumi crate shares (ADR-0009, `CONVENTIONS.md`).

## Key types
- `Error`: the error every crate's own error converts into. `Error::NotImplemented` marks a path with no
  implementation yet; never return a plausible fake instead. `Error::Failed { what, detail }` is an
  operation that ran and failed (Display `<what>: <detail>`); `std::io::Error` converts into it by `?` as `what: "io"`.
- `units`: newtypes over `f64` in internal units: `Length` (mm), `Temperature` (K), `TemperatureChange` (K, a difference, not an absolute temperature; `Temperature - Temperature` gives one; ADR-0061), `Time` (s; transient thermal, spec E5-06), `Conductivity`
  (W/(m·K)), `HeatFlow` (W), `HeatTransferCoeff` (W/(m²·K)), `HeatGeneration` (W/m³), `HeatFlux` (W/m², a flux on a face; row `loads-by-face`), `BodyForce` (N/m³, one component), `Force` (N), `Mass` (kg), `Acceleration` (m/s², one component), `Frequency` (Hz, cycles per second; row `modal`), `AccelerationPsd` ((m/s²)²/Hz, a one-sided power spectral density of one acceleration component; row `modal`), `Stress` (Pa), `Cte` (1/K), `Density` (kg/m³), `SpecificHeat` (J/(kg·K)), `Ratio` (dimensionless), `Angle` (rad), `Param` (dimensionless, in the knot range), `Point3` and `Point2` (mm), and `Vector2` and `Vector3` (mm, or mm per `Param^k` for a k-th derivative). `new` and `value`
  work in the internal unit; conversions (`Length::from_m`, `Temperature::from_celsius`, ...) live here only.
  Row `interface-layers` (ADR-0067) adds `StiffnessPerArea` (Pa/m: a traction per metre of jump, a bond
  layer's `k_n` and `k_s`).
- `tolerance`: `DistTol` (mm), `ParamTol` (a `Param` distance), their `new` constructors (for runtime values only: a user setting, a measured gap, a derived value) and their constants, each with a justification. No epsilon lives anywhere else. B-rep (ADR-0027): `BREP_DEFAULT` (1e-6 mm, programmatic geometry) and `BREP_FLOOR` (1e-9 mm, the least an entity may carry); `POLE_TIE` (1e-6 rad, how near a half turn the `u` change across a pole row counts as a tie); the ceiling is a builder setting defaulting to `IMPORT_BOOLEAN`, and a trim's `ParamTol` is derived, so neither is a constant here. Kinematic level (ADR-0061): `KINEMATIC_RANK` (1e-9, relative), the one floor of `rumi-kinematic`'s scaled systems. General materials (ADR-0065, row `materials-2`): `MATERIAL_TENSOR` (1e-9, relative to a tensor's largest entry), how far a stiffness, expansion or conductivity may be from symmetric and a material frame from orthonormal before `rumi-fem` refuses it. Modes (ADR-0066, row `modal`): `MODAL_SHIFT` (2⁻²⁶ of `tr(K)/tr(M)`, the shift of the eigen-solve), `MODAL_RIGID` (2⁻³⁹ of the same scale, under which a mode is a rigid-body mode at 0 Hz), `MODAL_RESIDUAL` (1e-6) and `MODAL_EIGENVALUE` (1e-9), the two stopping rules, `MODAL_INVERSE_RESIDUAL` (1e-5) and `MODAL_WAIT` (10, a count), when a mode that only its own scale lets pass is finished (ADR-0108), and `MODAL_MAX_ITERATIONS` (300, a count). Transient thermal (spec E5-06): `TRANSIENT_ALGEBRA_REL` and `TRANSIENT_SCALE_REL` (1e-10, relative, round-off of one implicit-Euler algebra) and `TRANSIENT_STEP_REL` (1e-9, relative, the output-time grid check). CalculiX decks (CR #3413): `PRETENSION_TILT` (1e-5 rad), how far a pretension section's normal may be tilted from its faces' own.

## Test
`cargo test -p rumi-core`
