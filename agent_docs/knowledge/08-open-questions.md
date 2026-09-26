# Open questions (mirror of PLAN.md §0, with discussion)

- OQ-1 aurora NURBS scope. If surfaces or second derivatives are missing, E3-01 grows by ~1 session; knot insertion is needed for trim splitting in healing (E3-10) and can be added in `sk-brep` if aurora lacks it.
- OQ-2 aurora surface types and metrics. Grid sag support determines whether E7-05 can apply residuals directly; if absent, Zernike only in v1 and grid sag via a new aurora surface type PR.
- OQ-3 aurora public/private. Determines whether `sk-optics-aurora` lives in this repo (feature-gated) or in the aurora repo.
- OQ-4 repo layout. Default monorepo; `aurora-nurbs` as git dep.
- OQ-5 codename. Placeholder `stopkit`, prefix `sk-`.
- OQ-6 team size. Plan assumes 1 human + up to 4 agent workers.
- OQ-7 coupling model. One-way. Two-way iteration (deformation changes thermal paths) is rare in lens assemblies and deferred.
- OQ-8 sample assembly. Built by human in Onshape; AP242 STEP with named faces if possible (face names become tags).
