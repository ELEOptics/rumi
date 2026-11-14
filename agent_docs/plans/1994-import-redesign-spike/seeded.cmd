ORIG="$REPO/fixtures/step/nist/nist_ftc_11_asme1_rb.stp"
W=$(mktemp -d "${TMPDIR:-/tmp}/rumi-ad-seeded.XXXXXX")
python3 -I "$FOLDER/seed.py" make "$ORIG" "$W"
for d in surface flip; do
  f=$(ls "$W/$d/q2/"*.stp)
  RUMI_Q2_FACES=all "$FOLDER/run.sh" q1 "$f" >"$W/$d/q1.log" 2>&1
  RUMI_Q2_AREAS=faces RUMI_Q2_FACES=all "$FOLDER/run.sh" q2 "$f" >"$W/$d/q2.log" 2>&1
  RUMI_Q2_FACES=all "$FOLDER/run.sh" cases "$f" >"$W/$d/cases.log" 2>&1
  cargo run --release -p rumi-mesh-gmsh --example record_oracle -- "$W/$d/occt" >"$W/$d/occt.log" 2>&1
done
python3 -I "$FOLDER/seed.py" table "$ORIG" "$W"
echo "work dir: $W"
