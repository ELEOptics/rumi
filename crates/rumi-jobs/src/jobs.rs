//! An in-process table of long calls keyed by [`JobId`] (ADR-0008).
//!
//! The run id exists only once the core call hashes its inputs, so a job is not a run directory: the
//! table lives in the server process and holds each job's state until the process ends.

use std::collections::{HashMap, VecDeque};
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::RunId;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// `job-<counter>-<16 hex>`: the suffix is a hash under random keys (`RandomState`, seeded per thread), so an id from an
/// earlier process does not name a job of this one.
fn new_id() -> String {
    use std::hash::BuildHasher;
    let n = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!(
        "job-{n}-{:016x}",
        std::collections::hash_map::RandomState::new().hash_one(n)
    )
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    match payload.downcast_ref::<&str>() {
        Some(s) => s.to_string(),
        None => payload
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_else(|| "job panicked".to_string()),
    }
}

/// A job's id, unique in the process.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct JobId(String);

impl JobId {
    /// The id as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The id for a string a client sent back; it names a job only if the table issued it.
    pub fn parse(s: &str) -> JobId {
        JobId(s.to_string())
    }
}

/// Why a job failed: a stable kind and free text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobFailure {
    /// Stable error kind.
    pub kind: String,
    /// Free text.
    pub detail: String,
}

/// Where a job stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobStatus {
    /// The closure has not returned; it may not have started yet ([`JobTable::waiting`]).
    Running,
    /// The closure returned this run.
    Done(RunId),
    /// The closure returned this failure.
    Failed(JobFailure),
    /// [`JobTable::cancel`] dropped the job.
    Cancelled,
}

/// Why [`JobTable::result`] has no run id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobError {
    /// The table never issued the id.
    NotFound,
    /// The job is still running.
    Running,
    /// The job failed.
    Failed(JobFailure),
    /// The job was cancelled.
    Cancelled,
}

type Work = Box<dyn FnOnce() -> Result<RunId, JobFailure> + Send>;

#[derive(Default)]
struct Jobs {
    status: HashMap<JobId, JobStatus>,
    /// The jobs that wait for a place, first come first.
    waiting: VecDeque<(JobId, Work)>,
    /// How many threads run a job, cancelled ones included until they end.
    threads: usize,
}

#[derive(Default)]
struct Shared {
    jobs: Mutex<Jobs>,
    changed: Condvar,
    /// The most jobs that run at once; `None` is no limit.
    most: Option<NonZeroUsize>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Jobs> {
        self.jobs.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs `work` as the job `id`, then those that wait, until none does.
    fn run(&self, mut id: JobId, mut work: Work) {
        loop {
            // A panic is the spec's `internal` kind; without this the job would stay running.
            let outcome = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
                Ok(Ok(run)) => JobStatus::Done(run),
                Ok(Err(failure)) => JobStatus::Failed(failure),
                Err(payload) => JobStatus::Failed(JobFailure {
                    kind: "internal".to_string(),
                    detail: panic_message(payload.as_ref()),
                }),
            };
            let mut jobs = self.lock();
            // A cancelled job keeps its status; the run its closure wrote stays on disk.
            if jobs.status.get(&id) == Some(&JobStatus::Running) {
                jobs.status.insert(id, outcome);
            }
            self.changed.notify_all();
            let Some(next) = jobs.waiting.pop_front() else {
                jobs.threads -= 1;
                return;
            };
            (id, work) = next;
        }
    }
}

/// The job table: cheap to clone, every clone shares the jobs.
#[derive(Clone, Default)]
pub struct JobTable {
    shared: Arc<Shared>,
}

impl JobTable {
    /// An empty table that runs every job at once.
    pub fn new() -> JobTable {
        JobTable::default()
    }

    /// An empty table that runs at most `most` jobs at once. A job over that waits ([`Self::waiting`]) and starts when one before it
    /// has ended, in the order of [`Self::submit`].
    pub fn at_most(most: NonZeroUsize) -> JobTable {
        JobTable {
            shared: Arc::new(Shared {
                most: Some(most),
                ..Shared::default()
            }),
        }
    }

    /// Runs `f` on another thread, at once or in its turn, and returns its id at once. `f` returns the run id or a failure.
    /// When the system has no thread left, the job fails as `internal`.
    pub fn submit<F>(&self, f: F) -> JobId
    where
        F: FnOnce() -> Result<RunId, JobFailure> + Send + 'static,
    {
        let id = JobId(new_id());
        let mut jobs = self.shared.lock();
        jobs.status.insert(id.clone(), JobStatus::Running);
        if self.shared.most.is_some_and(|m| jobs.threads >= m.get()) {
            jobs.waiting.push_back((id.clone(), Box::new(f)));
            return id;
        }
        jobs.threads += 1;
        drop(jobs);
        let (shared, job) = (Arc::clone(&self.shared), id.clone());
        let run = move || shared.run(job, Box::new(f));
        if let Err(e) = std::thread::Builder::new().spawn(run) {
            let mut jobs = self.shared.lock();
            jobs.threads -= 1;
            let failure = JobFailure {
                kind: "internal".to_string(),
                detail: format!("no thread for the job: {e}"),
            };
            jobs.status.insert(id.clone(), JobStatus::Failed(failure));
        }
        id
    }

    /// The job's status, `None` for an id the table never issued.
    pub fn status(&self, id: &JobId) -> Option<JobStatus> {
        self.shared.lock().status.get(id).cloned()
    }

    /// Whether the job is [`JobStatus::Running`] and has not started, because the table runs as many as it may ([`Self::at_most`]).
    pub fn waiting(&self, id: &JobId) -> bool {
        self.shared.lock().waiting.iter().any(|(w, _)| w == id)
    }

    /// The finished job's run id.
    pub fn result(&self, id: &JobId) -> Result<RunId, JobError> {
        match self.status(id) {
            None => Err(JobError::NotFound),
            Some(JobStatus::Running) => Err(JobError::Running),
            Some(JobStatus::Done(run)) => Ok(run),
            Some(JobStatus::Failed(failure)) => Err(JobError::Failed(failure)),
            Some(JobStatus::Cancelled) => Err(JobError::Cancelled),
        }
    }

    /// Drops a running job: its status becomes `Cancelled` and it gives no result. The thread is not
    /// interrupted, so a run directory it writes stays valid, and it counts for [`Self::at_most`] until it
    /// ends; a job that waits never starts. A final state (done, failed, cancelled) is left as it is.
    /// Returns the status after the call, `None` for an unknown id.
    pub fn cancel(&self, id: &JobId) -> Option<JobStatus> {
        let mut jobs = self.shared.lock();
        let status = jobs.status.get_mut(id)?;
        if *status == JobStatus::Running {
            *status = JobStatus::Cancelled;
        }
        let after = status.clone();
        jobs.waiting.retain(|(w, _)| w != id);
        self.shared.changed.notify_all();
        Some(after)
    }

    /// Blocks until the job is no longer running and returns its status. An unknown id is `Cancelled`.
    pub fn wait(&self, id: &JobId) -> JobStatus {
        let mut jobs = self.shared.lock();
        loop {
            match jobs.status.get(id) {
                Some(JobStatus::Running) => {
                    jobs = self
                        .shared
                        .changed
                        .wait(jobs)
                        .unwrap_or_else(|e| e.into_inner());
                }
                Some(status) => return status.clone(),
                None => return JobStatus::Cancelled,
            }
        }
    }
}
