mkdir -p "$T/rumi-fb-gmsh"
for i in hex barrel lens1 cooke1; do
  python "$FOLDER/surf.py" $i "$T/rumi-fb-gmsh/$i.msh" || exit 1
done
