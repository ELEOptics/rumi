# `run.sh cards`: run each deck of cards/ on the pinned ccx, each in its own new mktemp -d, and print one row per card.
# Decks come from cards/gen.py (committed beside them). Nothing is removed: a fresh directory per run needs no cleanup.
CCX="$REPO/tools/oracle-calculix/.conda/bin/ccx"
# value of column $2 of node $1 in the first results block of job.dat
dat() { awk -v n="$1" -v c="$2" '$1==n && NF>=2 {print $c; exit}' "$D/job.dat"; }
# z of node $1 in job.frd (the first coordinate block)
frdz() { awk -v n="$1" '$1=="-1" && $2==n {print $5; exit}' "$D/job.frd"; }
run_card() { # name, manual section, extractor function name (prints the detail)
  D=$(mktemp -d "$T/rumi-cards.XXXXXX")
  cp "$FOLDER/cards/$1.inp" "$D/job.inp"
  (cd "$D" && "$CCX" job >ccx.out 2>&1)
  local st=$? res
  if grep -q "Job finished" "$D/ccx.out"; then res="ran"; else res="REFUSED: $(grep -m1 '\*ERROR' "$D/ccx.out" | cut -c1-120)"; fi
  local ex=""
  grep -q "no tied MPC" "$D/ccx.out" && ex="ccx says: no tied MPC; "
  printf '%-19s | %-34s | %s (exit %s) | %s%s\n' "$1" "$2" "$res" "$st" "$ex" "$($3)"
}
d_eq_struct() { echo "ux node 11 - node 2 = $(awk -v a="$(dat 11 2)" -v b="$(dat 2 2)" 'BEGIN{printf "%.2e", a-b}'), ux node 12 = $(dat 12 2)"; }
d_eq_thermal() { echo "T node 11 - node 2 = $(awk -v a="$(dat 11 2)" -v b="$(dat 2 2)" 'BEGIN{printf "%.2e", a-b}'), T node 2 = $(dat 2 2)"; }
d_tie() { echo "slave node 101 z: deck $(awk '$1=="101"{print $4; exit}' <(sed -n '/^\*NODE/,/^\*ELEMENT/p' "$D/job.inp" | tr ',' ' ')), frd $(frdz 101); uz node 104 = $(dat 104 4)"; }
d_tie_ht() { echo "slave node 101 z: deck $(awk '$1=="101"{print $4; exit}' <(sed -n '/^\*NODE/,/^\*ELEMENT/p' "$D/job.inp" | tr ',' ' ')), frd $(frdz 101); T node 101 = $(dat 101 2) (fixed: node 4 = 10, node 104 = 0)"; }
d_pre() { echo "both ends fixed in z; uz node 5 (section) = $(dat 5 4), node 7 = $(dat 7 4); ref node 100 needs no twin nodes in the deck"; }

echo "ccx -v: $("$CCX" -v 2>&1 | grep -i version)"
echo
printf '%-19s | %-34s | %s\n' deck "manual section (2.23)" "binary | detail"
run_card eq_struct "7.56 *EQUATION p.504, dofs 1-3" d_eq_struct
run_card eq_thermal "7.56 *EQUATION p.504, dof 11" d_eq_thermal
run_card tie_c10_c10 "7.133 *TIE p.620, 7.129 *SURFACE" d_tie
run_card tie_c8_c10 "7.133 *TIE; brick z-max face S2" d_tie
run_card tie_c8_c10_s1 "7.129 brick face S1 (z-min), contrast" d_tie
run_card tie_ht_dc8_dc10 "7.133 *TIE in *HEAT TRANSFER" d_tie_ht
run_card tie_ht_dc10_dc10 "7.133 *TIE in *HEAT TRANSFER" d_tie_ht
run_card tie_gap_default "7.133 ADJUST default (gap 0.01)" d_tie
run_card tie_gap_adjust_no "7.133 ADJUST=NO (gap 0.01)" d_tie
run_card tie_ht_gap_default "7.133 ADJUST default, heat (gap 0.01)" d_tie_ht
run_card pretension "7.107 *PRE-TENSION SECTION p.577" d_pre
