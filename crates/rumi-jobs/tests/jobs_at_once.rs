//! `JobTable::at_most`: how many jobs run at once.
//! oracle: property never more jobs run than the table allows, and those that wait start in the order they came

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

use rumi_jobs::{JobError, JobFailure, JobId, JobStatus, JobTable, RunId};

fn at_most(n: usize) -> JobTable {
    JobTable::at_most(NonZeroUsize::new(n).unwrap())
}

fn failure() -> JobFailure {
    JobFailure {
        kind: "x".into(),
        detail: "y".into(),
    }
}

fn run_id(name: &str) -> RunId {
    serde_json::from_value(serde_json::json!(name)).unwrap()
}

/// A job that sends its `name` when it starts and ends once it is told to.
fn held(
    table: &JobTable,
    name: &'static str,
    started: &mpsc::Sender<&'static str>,
) -> (JobId, mpsc::Sender<()>) {
    let (go, wait) = mpsc::channel::<()>();
    let started = started.clone();
    let id = table.submit(move || {
        started.send(name).unwrap();
        wait.recv().unwrap();
        Ok(run_id(name))
    });
    (id, go)
}

/// Given a table for one job at a time; when four are submitted, and the third is cancelled while it waits; then each submit returns at once,
/// those that wait are `running` and `waiting`, and they start one after the other in their order, the cancelled one never.
/// oracle: property the module's
#[test]
fn a_job_over_the_limit_waits_its_turn() {
    let table = at_most(1);
    let (started, starts) = mpsc::channel();
    let (a, go_a) = held(&table, "a", &started);
    let (b, go_b) = held(&table, "b", &started);
    let (c, _go_c) = held(&table, "c", &started);
    let (d, go_d) = held(&table, "d", &started);
    assert_eq!(starts.recv(), Ok("a"));
    assert!(!table.waiting(&a));
    for id in [&b, &c, &d] {
        assert_eq!(table.status(id), Some(JobStatus::Running));
        assert!(table.waiting(id));
        assert_eq!(table.result(id), Err(JobError::Running));
    }

    assert_eq!(table.cancel(&c), Some(JobStatus::Cancelled));
    assert!(!table.waiting(&c));
    assert_eq!(table.wait(&c), JobStatus::Cancelled);

    go_a.send(()).unwrap();
    assert_eq!(starts.recv(), Ok("b"));
    assert_eq!(table.wait(&a), JobStatus::Done(run_id("a")));
    assert!(!table.waiting(&b) && table.waiting(&d));
    go_b.send(()).unwrap();
    assert_eq!(starts.recv(), Ok("d"), "the cancelled job never starts");
    go_d.send(()).unwrap();
    assert_eq!(table.wait(&d), JobStatus::Done(run_id("d")));
    assert!(starts.try_recv().is_err());
}

/// Given a table for one job at a time; when the job that runs is cancelled; then the next waits until its thread has ended, because nothing
/// interrupts it.
/// oracle: property the module's
#[test]
fn a_cancelled_job_keeps_its_place_until_it_ends() {
    let table = at_most(1);
    let (started, starts) = mpsc::channel();
    let (a, go_a) = held(&table, "a", &started);
    let (b, go_b) = held(&table, "b", &started);
    assert_eq!(starts.recv(), Ok("a"));
    assert_eq!(table.cancel(&a), Some(JobStatus::Cancelled));
    assert!(table.waiting(&b));
    go_a.send(()).unwrap();
    assert_eq!(starts.recv(), Ok("b"));
    assert_eq!(table.status(&a), Some(JobStatus::Cancelled));
    go_b.send(()).unwrap();
    assert_eq!(table.wait(&b), JobStatus::Done(run_id("b")));
}

/// Given a table for three jobs at once; when twenty are submitted from four threads, some that fail and some that panic; then all of them
/// end and never more than three run at once.
/// oracle: property the module's
#[test]
fn never_more_run_than_allowed() {
    let table = at_most(3);
    let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let ids: Vec<JobId> = std::thread::scope(|s| {
        let submitters: Vec<_> = (0..4)
            .map(|_| {
                s.spawn(|| {
                    let one = |k: usize| {
                        let (now, most) = (Arc::clone(&now), Arc::clone(&most));
                        table.submit(move || {
                            most.fetch_max(
                                now.fetch_add(1, Ordering::SeqCst) + 1,
                                Ordering::SeqCst,
                            );
                            std::thread::sleep(std::time::Duration::from_millis(5));
                            now.fetch_sub(1, Ordering::SeqCst);
                            match k % 3 {
                                0 => Ok(run_id("r")),
                                1 => Err(failure()),
                                _ => panic!("on purpose"),
                            }
                        })
                    };
                    (0..5).map(one).collect::<Vec<JobId>>()
                })
            })
            .collect();
        (submitters.into_iter())
            .flat_map(|t| t.join().unwrap())
            .collect()
    });
    assert_eq!(ids.len(), 20);
    for id in &ids {
        assert_ne!(table.wait(id), JobStatus::Running);
        assert!(!table.waiting(id));
    }
    assert_eq!(now.load(Ordering::SeqCst), 0);
    let most = most.load(Ordering::SeqCst);
    assert!((1..=3).contains(&most), "{most} at once");
}

/// Given a table with no limit; when ten jobs are submitted that all wait for the last one; then all of them run at once and none waits.
/// oracle: property the table of `JobTable::new` has no limit
#[test]
fn without_a_limit_every_job_starts_at_once() {
    let table = JobTable::new();
    let all = Arc::new(std::sync::Barrier::new(10));
    let ids: Vec<JobId> = (0..10)
        .map(|_| {
            let all = Arc::clone(&all);
            table.submit(move || {
                all.wait();
                Err(failure())
            })
        })
        .collect();
    for id in &ids {
        assert!(!table.waiting(id));
        assert_eq!(table.wait(id), JobStatus::Failed(failure()));
    }
}
