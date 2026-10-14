//! E2-04 long-call job table: `submit`, `status`, `result`, `cancel` (ADR-0008).
//! oracle: property each state is reached in order: running, then done, failed or cancelled

use std::path::Path;
use std::sync::mpsc;

use rumi_jobs::{JobError, JobFailure, JobStatus, JobTable, Run};

fn fail(kind: &str, detail: &str) -> JobFailure {
    JobFailure {
        kind: kind.into(),
        detail: detail.into(),
    }
}

/// Given a job blocked on a channel; when it is released; then `status` is `running` and `result` is
/// `Running`, then `done` with the run id. A failing job reports its error kind. A cancelled job reports
/// `cancelled`, gives no result, and the run directory its closure wrote stays valid.
#[test]
fn job_lifecycle() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("job_lifecycle");
    let _ = std::fs::remove_dir_all(&root);
    let table = JobTable::new();

    // running, then done.
    let (go, wait) = mpsc::channel::<()>();
    let r = root.clone();
    let id = table.submit(move || {
        wait.recv().unwrap();
        Ok(Run::create(&r, "t", "1", &[("a", b"1")], &[]).unwrap().id)
    });
    assert_eq!(table.status(&id), Some(JobStatus::Running));
    assert_eq!(table.result(&id), Err(JobError::Running));
    go.send(()).unwrap();
    let done = table.wait(&id);
    let JobStatus::Done(run) = done else {
        panic!("expected done, got {done:?}");
    };
    assert_eq!(table.result(&id), Ok(run.clone()));
    // cancel on a final state changes nothing and returns that state.
    assert_eq!(table.cancel(&id), Some(JobStatus::Done(run.clone())));
    assert_eq!(table.result(&id), Ok(run.clone()));
    // an id is a counter and a random suffix: `job-<n>-<16 hex>`.
    let parts: Vec<&str> = id.as_str().split('-').collect();
    assert_eq!(parts.len(), 3, "{id:?}");
    assert!(parts[1].parse::<u64>().is_ok(), "{id:?}");
    assert!(
        parts[2].len() == 16 && parts[2].bytes().all(|b| b.is_ascii_hexdigit()),
        "{id:?}"
    );
    assert_eq!(Run::open(&root, &run).unwrap().id, run);

    // failed.
    let id = table.submit(|| Err(fail("solve_failed", "singular")));
    assert_eq!(
        table.wait(&id),
        JobStatus::Failed(fail("solve_failed", "singular"))
    );
    assert_eq!(
        table.result(&id),
        Err(JobError::Failed(fail("solve_failed", "singular")))
    );

    // cancelled while running: the closure still writes its run, which stays valid.
    let (go, wait) = mpsc::channel::<()>();
    let (wrote, written) = mpsc::channel();
    let r = root.clone();
    let id = table.submit(move || {
        wait.recv().unwrap();
        let run = Run::create(&r, "t", "1", &[("b", b"2")], &[]).unwrap();
        wrote.send(run.id.clone()).unwrap();
        Ok(run.id)
    });
    assert_eq!(table.cancel(&id), Some(JobStatus::Cancelled));
    assert_eq!(table.status(&id), Some(JobStatus::Cancelled));
    go.send(()).unwrap();
    let kept = written.recv().unwrap();
    assert_eq!(table.status(&id), Some(JobStatus::Cancelled));
    assert_eq!(table.result(&id), Err(JobError::Cancelled));
    assert_eq!(Run::open(&root, &kept).unwrap().id, kept);

    // an id the table never issued.
    let other = JobTable::new().submit(|| Err(fail("x", "y")));
    assert_eq!(table.status(&other), None);
    assert_eq!(table.result(&other), Err(JobError::NotFound));
    assert_eq!(table.cancel(&other), None);
}

/// Given two jobs submitted in one process; then their ids differ and each is `job-<n>-<16 lowercase hex>`.
#[test]
fn job_ids_are_distinct_and_well_formed() {
    let table = JobTable::new();
    let a = table.submit(|| Err(fail("x", "a")));
    let b = table.submit(|| Err(fail("x", "b")));
    assert_ne!(a, b);
    for id in [&a, &b] {
        let parts: Vec<&str> = id.as_str().split('-').collect();
        assert_eq!(parts.len(), 3, "{id:?}");
        assert_eq!(parts[0], "job", "{id:?}");
        assert!(parts[1].parse::<u64>().is_ok(), "{id:?}");
        assert!(
            parts[2].len() == 16
                && parts[2]
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
            "{id:?}"
        );
    }
}
