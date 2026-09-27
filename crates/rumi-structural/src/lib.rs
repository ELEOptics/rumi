//! Linear static thermo-elasticity: a thermal run's temperatures in, nodal displacements on tagged faces
//! out, as a provenance run whose upstream is the thermal run. Never depends on `rumi-thermal`.

use std::path::Path;

use rumi_core::{Cte, Error, Ratio, Stress, Temperature};
pub use rumi_jobs::RunId;
pub use rumi_mesh::{Axis, FacePlane};

/// Solves `K u = f_th` for the thermal strain `alpha (T - t_ref)`, with `T` read from `thermal_run` under
/// `runs_root` and its mesh from the thermal run's upstream mesh run. Each `(plane, axis)` of `rollers` fixes
/// the `axis` component of u to zero on the faces in `plane`. Writes `nodal.json` and `fields.json` in a
/// run under `runs_root` whose upstream is `thermal_run`.
///
/// Not implemented yet (#16): returns `Error::NotImplemented`.
pub fn run_static(
    thermal_run: &RunId,
    t_ref: Temperature,
    e: Stress,
    nu: Ratio,
    alpha: Cte,
    rollers: &[(FacePlane, Axis)],
    runs_root: &Path,
) -> Result<RunId, Error> {
    let _ = (thermal_run, t_ref, e, nu, alpha, rollers, runs_root);
    Err(Error::NotImplemented {
        what: "rumi_structural::run_static",
    })
}
