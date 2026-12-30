// Source of sheet.step: a 360 x 360 x 0.3 mm sheet at the origin (graded-surface, the thin-wall cap). Regenerate: fixtures/README.md.
SetFactory("OpenCASCADE");
Box(1) = {0, 0, 0, 360, 360, 0.3};
