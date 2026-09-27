# Quirks and gotchas (append-only; date + work item + one paragraph)

- 2026-09-24 (plan) — Rhino's public openNURBS lacks meshing/intersection; those functions
  exist only in Rhino's private build; do not expect `ON_Brep::CreateMesh` in the public source.
- 2026-09-24 (plan) — Gmsh has a stable C API (`gmshc.h`); FFI would be easy, but GPL makes
  linking impossible for us. Subprocess only.
- 2026-09-24 (plan) — truck-meshalgo already uses `spade` for parametric-space CDT; useful
  reading for E4-05.
- 2026-09-26 (#11) — The pip `gmsh` wheel's `bin/gmsh` is a Python launcher with shebang
  `#!/usr/bin/env python`, not a rewritten venv shebang. Called by path with the venv not on `PATH`, it runs
  the system Python and fails with `ModuleNotFoundError: No module named 'gmsh'`. Put the venv's `bin` on
  `PATH`. On Linux its `libgmsh.so` needs `libGLU`, `libGL`, `libXrender`, `libXcursor`, `libXfixes`,
  `libXext`, `libXft`, `libfontconfig`, `libXinerama`, `libX11`, `libgomp` (from `objdump -p`), even headless.
  `gmsh --version` prints the bare version on stdout.
- 2026-09-27 (#26) — faer 0.24.4 `matrix_free::conjugate_gradient` with `InitialGuessStatus::Zero` never
  writes b into its residual buffer: it returns `NonPositiveDefiniteOperator` or false convergence (true
  ‖Ax−b‖/‖b‖ = 1). Zero x and pass `MaybeNonZero`. `Diag` as `Precond` multiplies, so Jacobi is the
  inverse diagonal.
