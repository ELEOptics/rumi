# Plan #2351 item (#2377): step6's variants with boundary-piece splitting (split.deps: angle, pole, nodes, step6, split.patch).
#   run.sh <BASE> split <floor-deg> <variant> [hex barrel lens1 cooke1 ...]     (arguments as step6.cmd's)
# SZ_SPLIT=1: a triangle under the floor whose 3D circumcentre falls outside the face or in the diametral sphere of one of
# its boundary pieces asks for that piece to be split (at its arc-length midpoint on the edge's curve) instead of inserting
# the circumcentre; the face and the edge's other face are triangulated again; repeated until no face asks (round cap 60,
# SZ_SPLIT_ROUNDS; a piece with a chord under SZ_SPLIT_MIN, default 0.001 mm, is not split).
export SZ_SPLIT=1
exec bash "$FOLDER/step6.cmd" "$@"
