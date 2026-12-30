# Plan #2351 item (#2380): `split`'s variants with the flip pass held to the chord (chord.deps: split's patches, chord.patch).
#   run.sh <BASE> chord <floor-deg> <variant> [hex barrel lens1 cooke1 ...]     (arguments as split.cmd's)
# SZ_FLIPCHORD=1 (the `fc` flag below): an intrinsic Delaunay flip is made only when both new triangles' 3D centroids are within
# the chord of the surface (`closest_point`), on plain and chart faces alike. Variant flag `fc` is stripped before split.cmd.
v=${2:?variant}
if [[ "$v" == *fc* ]]; then export SZ_FLIPCHORD=1; v=$(echo "$v" | sed 's/+fc//; s/fc+//; s/^fc$//'); fi
exec bash "$FOLDER/split.cmd" "$1" "$v" "${@:3}"
