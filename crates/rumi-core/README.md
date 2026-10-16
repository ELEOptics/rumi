# rumi-core

Units, tolerances and the error type every rumi crate shares (ADR-0009, `CONVENTIONS.md`).

## Key types
- `Error`: the error every crate's own error converts into. `Error::NotImplemented` marks a path with no
  implementation yet; never return a plausible fake instead. `Error::Failed { what, detail }` is an
  operation that ran and failed (Display `<what>: <detail>`); `std::io::Error` converts into it by `?` as `what: "io"`.
- `units`: newtypes over `f64` in internal units: `Length` (mm), `Temperature` (K), `Conductivity`
  (W/(m·K)), `HeatFlow` (W), `HeatTransferCoeff` (W/(m²·K)), `HeatGeneration` (W/m³), `BodyForce` (N/m³, one component), `Stress` (Pa), `Cte` (1/K), `Density` (kg/m³), `SpecificHeat` (J/(kg·K)), `Ratio` (dimensionless), `Param` (dimensionless, in the knot range), `Point3` and `Point2` (mm), and `Vector2` and `Vector3` (mm, or mm per `Param^k` for a k-th derivative). `new` and `value`
  work in the internal unit; conversions (`Length::from_m`, `Temperature::from_celsius`, ...) live here only.
- `tolerance`: `DistTol` (mm), `ParamTol` (a `Param` distance) and their constants, each with a justification. No epsilon lives anywhere else.

## Test
`cargo test -p rumi-core`
