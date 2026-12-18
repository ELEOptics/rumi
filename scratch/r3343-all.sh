#!/bin/bash
# SCRATCH (#3343, never for review): one farm gate for both measures: the suite (its status is the job's), then the
# corpus and stc_08's graded run (printed).
bash scratch/r3343-suite.sh
rc=$?
bash scratch/r3343-corpus.sh
exit $rc
