//! What `cancel` does to a job that can be stopped, and what it says of one that can't (spec E8-01, Job lifecycle).
//! oracle: spec E8-01, Job lifecycle

use std::num::NonZeroUsize;
use std::sync::mpsc;

use rumi_jobs::{JobFailure, JobStatus, JobTable, RunId};

fn run_id(name: &str) -> RunId {
    serde_json::from_value(serde_json::json!(name)).unwrap()
}

fn stopped() -> Result<RunId, JobFailure> {
    Err(JobFailure {
        kind: "internal".into(),
        detail: "stopped".into(),
    })
}

/// Given a table for one job at a time with a job that can be stopped, and one that waits; when the first is cancelled; then what stops it is
/// called once, it is `Cancelled` and doesn't run on, and the next starts.
/// oracle: spec E8-01, Job lifecycle
#[test]
fn cancel_stops_a_job_that_can_be_stopped() {
    let table = JobTable::at_most(NonZeroUsize::MIN);
    let (end, ended) = mpsc::channel::<()>();
    let (started, starts) = mpsc::channel();
    let first = table.submit_stoppable(move |stopper| {
        assert!(stopper.on_cancel(move || end.send(()).unwrap()));
        started.send(()).unwrap();
        ended.recv().unwrap();
        // The sender went with the one call.
        assert!(ended.recv().is_err());
        stopped()
    });
    starts.recv().unwrap();
    let next = table.submit(|| Ok(run_id("next")));
    assert!(table.waiting(&next));
    assert_eq!(table.cancel(&first), Some(JobStatus::Cancelled));
    assert!(!table.runs_on(&first));
    assert_eq!(table.wait(&next), JobStatus::Done(run_id("next")));
    assert_eq!(table.cancel(&first), Some(JobStatus::Cancelled));
}

/// Given a job that is cancelled before it says what stops it; when it does; then that is called at once, and the job is told.
/// oracle: property a cancel is never lost
#[test]
fn a_cancel_that_comes_first_is_not_lost() {
    let table = JobTable::new();
    let (go, wait) = mpsc::channel::<()>();
    let (told, tells) = mpsc::channel();
    let job = table.submit_stoppable(move |stopper| {
        wait.recv().unwrap();
        let said = told.clone();
        let goes_on = stopper.on_cancel(move || said.send("stop").unwrap());
        assert!(!goes_on && !stopper.cannot_stop());
        told.send("told").unwrap();
        stopped()
    });
    assert_eq!(table.cancel(&job), Some(JobStatus::Cancelled));
    assert!(!table.runs_on(&job));
    go.send(()).unwrap();
    assert_eq!([tells.recv(), tells.recv()], [Ok("stop"), Ok("told")]);
    assert_eq!(table.status(&job), Some(JobStatus::Cancelled));
}

/// Given a plain job, and one that says that it can no longer be stopped; when they are cancelled while they run; then they run on until they
/// end; and a job that waits, one that is done and an id of no job don't.
/// oracle: spec E8-01, Job lifecycle
#[test]
fn a_job_that_can_not_be_stopped_runs_on() {
    let two = NonZeroUsize::new(2).unwrap();
    let table = JobTable::at_most(two);
    let (started, starts) = mpsc::channel();
    let (go_plain, plain_goes) = mpsc::channel::<()>();
    let (go_other, other_goes) = mpsc::channel::<()>();
    let from = started.clone();
    let plain = table.submit(move || {
        from.send(()).unwrap();
        plain_goes.recv().unwrap();
        Ok(run_id("plain"))
    });
    let other = table.submit_stoppable(move |stopper| {
        assert!(stopper.on_cancel(|| panic!("it can't be stopped any more")));
        assert!(stopper.cannot_stop());
        started.send(()).unwrap();
        other_goes.recv().unwrap();
        Ok(run_id("other"))
    });
    for _ in 0..2 {
        starts.recv().unwrap();
    }
    let waits = table.submit(|| Ok(run_id("waits")));
    let last = table.submit(|| Ok(run_id("last")));
    for job in [&plain, &other] {
        assert!(!table.runs_on(job), "not cancelled yet");
        assert_eq!(table.cancel(job), Some(JobStatus::Cancelled));
        assert!(table.runs_on(job));
    }
    assert_eq!(table.cancel(&waits), Some(JobStatus::Cancelled));
    assert!(!table.runs_on(&waits));
    go_plain.send(()).unwrap();
    // The last job takes the plain one's place, so that one has ended.
    assert_eq!(table.wait(&last), JobStatus::Done(run_id("last")));
    assert!(!table.runs_on(&plain) && !table.runs_on(&last));
    assert!(table.runs_on(&other));
    go_other.send(()).unwrap();
    assert!(!table.runs_on(&rumi_jobs::JobId::parse("job-0")));
}
