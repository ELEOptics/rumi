//! Row AZ (roadmap R11, E4-11): the scoreboard's regression check fails on a seeded regression and on nothing better.
//!
//! oracle: property R11's order of outcomes (a pass, then a mesh under R6's bar, then failed checks, then over budget,
//! then a refusal, then a crash; ADR-0084, the user's "a refusal is worse than a timeout", 2026-12-17): a model regresses when its outcome is later in that order than its baseline's, or
//! when it is missing; a changed refusal kind and any better outcome are reported, never failed.

use std::time::Duration;

use rumi_core::units::Length;
use rumi_mesh_score::{Baseline, Entry, Outcome, Regression, regressions};

fn entry(model: &str, outcome: Outcome) -> Entry {
    Entry {
        model: model.to_string(),
        size: Length::new(1.0),
        outcome,
        detail: String::new(),
        elapsed: Duration::from_secs(1),
        quality: None,
        reference: None,
    }
}

fn baseline(models: &[(&str, Outcome)]) -> Baseline {
    let json = serde_json::json!({
        "per_diagonal": 0.05,
        "cpu_s": 90,
        "models": models.iter().map(|(m, o)| (m.to_string(), serde_json::Value::String(o.kind()))).collect::<serde_json::Map<_, _>>(),
    });
    Baseline::from_json(&json.to_string()).expect("a baseline")
}

/// Given each outcome; when written as its kind and read back; then it is the same outcome.
#[test]
fn every_outcome_reads_back_from_its_kind() {
    let all = [
        Outcome::Pass,
        Outcome::UnderBar,
        Outcome::Checks(vec!["conformity".into(), "watertightness".into()]),
        Outcome::Refused("mesh-surf/face".into()),
        Outcome::OverBudget,
        Outcome::Crashed("exit 101".into()),
    ];
    for o in all {
        assert_eq!(Outcome::parse(&o.kind()), Some(o.clone()), "{}", o.kind());
    }
    assert_eq!(Outcome::parse("no such kind"), None);
}

/// Given a baseline where a model passes (seeded); when the model is now refused, crashes, or goes missing; then each
/// is a regression naming the model and both outcomes.
#[test]
fn a_seeded_regression_is_found() {
    let base = baseline(&[
        ("a", Outcome::Pass),
        ("b", Outcome::Refused("mesh-surf/face".into())),
        ("c", Outcome::UnderBar),
    ]);
    let now = [
        entry("a", Outcome::Refused("mesh-surf/gap".into())),
        entry("b", Outcome::Crashed("exit 101".into())),
    ];
    let found = regressions(&base, &now);
    assert_eq!(
        found,
        vec![
            Regression {
                model: "a".into(),
                was: Outcome::Pass,
                now: Some(Outcome::Refused("mesh-surf/gap".into())),
            },
            Regression {
                model: "b".into(),
                was: Outcome::Refused("mesh-surf/face".into()),
                now: Some(Outcome::Crashed("exit 101".into())),
            },
            Regression {
                model: "c".into(),
                was: Outcome::UnderBar,
                now: None
            },
        ]
    );
}

/// Given a model over budget in the baseline; when it is now refused; then that is a regression (a timeout became a
/// refusal, ADR-0084); and when a refused model now runs over budget, or is refused with another kind, or passes, or is
/// a model the baseline lacks, nothing is.
#[test]
fn only_a_later_outcome_regresses() {
    let base = baseline(&[
        ("slow", Outcome::OverBudget),
        ("hang", Outcome::Refused("mesh-surf/face".into())),
        ("other", Outcome::Refused("mesh-surf/face".into())),
        ("better", Outcome::Checks(vec!["conformity".into()])),
    ]);
    let now = [
        entry("slow", Outcome::Refused("mesh-tet".into())),
        entry("hang", Outcome::OverBudget),
        entry(
            "other",
            Outcome::Refused("not-implemented/rumi_mesh_surf::mesh".into()),
        ),
        entry("better", Outcome::Pass),
        entry("new", Outcome::Crashed("signal 11".into())),
    ];
    let found: Vec<String> = regressions(&base, &now)
        .into_iter()
        .map(|r| r.model)
        .collect();
    assert_eq!(found, vec!["slow".to_string()]);
}

/// Given baselines that are not one: bad JSON, a model with an unknown kind, no budget; when read; then each is refused.
#[test]
fn a_malformed_baseline_is_refused() {
    for bad in [
        "not json",
        r#"{"per_diagonal": 0.05, "cpu_s": 90, "models": {"a": "nearly passed"}}"#,
        r#"{"per_diagonal": 0.05, "models": {}}"#,
        r#"{"per_diagonal": -1, "cpu_s": 90, "models": {}}"#,
    ] {
        assert!(Baseline::from_json(bad).is_err(), "{bad}");
    }
}

/// Given an entry with a mesh's quality and Gmsh's (angles and times that are not round numbers); when written as JSON
/// and read back; then it is the same entry, to the bit.
#[test]
fn an_entry_reads_back_from_its_json() {
    use rumi_core::Ratio;
    use rumi_core::units::Angle;
    use rumi_mesh_score::{Quality, Reference};
    let quality = Quality {
        nodes: 2733,
        tets: 9811,
        min_dihedral: Angle::new(0.1_f64.to_radians() * 3.0),
        max_aspect: Some(Ratio::new(1099.2 / 7.0)),
    };
    let mut e = entry("m", Outcome::UnderBar);
    e.size = Length::new(46.5026880943457);
    e.elapsed = Duration::from_nanos(225_471_589_667);
    e.quality = Some(quality);
    e.reference = Some(Reference {
        outcome: Outcome::Refused("gmsh/GmshFailed".into()),
        quality: Some(Quality {
            max_aspect: None,
            ..quality
        }),
        elapsed: Duration::from_nanos(3_712_345_678),
    });
    assert_eq!(Entry::from_json(&e.to_json()).expect("an entry"), e);
}
