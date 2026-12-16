//! SCRATCH (#3332, never pushed): the angle loop's switches `RUMI_ANGLE_PATIENCE`, `RUMI_ANGLE_REQUEUE` and the log
//! `RUMI_ANGLE_LOG` live in `refine`, and `RUMI_STAGE_LOG` in mesh-inhouse; this file only marks the scratch commits as
//! touching a test (also `RUMI_STAGE_CHECK`).
// oracle: measurement none, the file asserts nothing
#[test]
fn scratch_angle() {}
