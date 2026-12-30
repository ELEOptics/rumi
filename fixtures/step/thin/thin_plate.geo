// Source of thin_plate.step: a 120 x 120 x 2 mm plate at the origin (graded-surface, the thin-wall cap). Regenerate: fixtures/README.md.
SetFactory("OpenCASCADE");
Box(1) = {0, 0, 0, 120, 120, 2};
