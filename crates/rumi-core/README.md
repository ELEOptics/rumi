# rumi-core

Units, tolerances and the error type every rumi crate shares (ADR-0009, `CONVENTIONS.md`).

## Key types
- `Error`: the error every crate's own error converts into. `Error::NotImplemented` marks a path with no
  implementation yet; never return a plausible fake instead. `Error::Failed { what, detail }` is an
  operation that ran and failed (Display `<what>: <detail>`); `std::io::Error` converts into it by `?` as `what: "io"`.
- `units`: newtypes over `f64` in internal units: `Length` (mm), `Temperature` (K), `Conductivity`
  (W/(m·K)), `HeatFlow` (W), `HeatTransferCoeff` (W/(m²·K)), `HeatGeneration` (W/m³), `BodyForce` (N/m³, one component), `Stress` (Pa), `Cte` (1/K), `Density` (kg/m³), `SpecificHeat` (J/(kg·K)), `Ratio` (dimensionless), and `Point3` (mm). `new` and `value`
  work in the internal unit; conversions (`Length::from_m`, `Temperature::from_celsius`, ...) live here only.
- `tolerance`: `DistTol` (mm) and its constants, each with a justification. No epsilon lives anywhere else.

## Test
`cargo test -p rumi-core`
