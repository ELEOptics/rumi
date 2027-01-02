# Plan #2351 item (#2376): `nodes`' variants with step 6's 3D-angle rule (the reworked spec's step 6), on step6.deps
# (angle.patch, pole.patch, nodes.patch, step6.patch).
#   run.sh <BASE> step6 <floor-deg> <variant> [hex barrel lens1 cooke1 ...]
# floor-deg: the rule's floor in degrees (11.54, 20, 30), `SZ_S6ANG`; `off` runs no rule (the limit-off reading's rerun).
# variant: nodes.cmd's flags (`equal+loop+flip+a1.5+noang`). SZ_OWN=1 reads step 6's own chord test on the final triangles.
# A circumcentre (3D, from the triangle's lifted corners) is inverted by `Surface::invert` from the uv centroid, or
# projected into the chart on a chart face; inserted when it lands in a kept triangle; step 6 stops when no triangle is
# bad, every bad one was skipped, or a round leaves the angle-bad count no lower.
floor=${1:?floor in degrees, or off}
shift
if [ "$floor" != off ]; then export SZ_S6ANG=$floor; fi
export SZ_OWN=1
exec bash "$FOLDER/nodes.cmd" "$@"
