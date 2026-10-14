//! An in-process table of long calls keyed by [`JobId`] (ADR-0008).
//!
//! The run id exists only once the core call hashes its inputs, so a job is not a run directory: the
//! table lives in the server process and holds each job's state until the process ends.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::RunId;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// `job-<counter>-<16 hex>`: the suffix hashes per-process random keys, the clock and the counter, so an id from an
/// earlier process does not name a job of this one.
fn new_id() -> String {
    use sha2::Digest;
    let n = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut h = sha2::Sha256::new();
    // RandomState's keys are random per process, which stands in for the process id.
    use std::hash::BuildHasher;
    let keys = std::collections::hash_map::RandomState::new();
    h.update(keys.hash_one(n).to_le_bytes());
    h.update(nanos.to_le_bytes());
    h.update(n.to_le_bytes());
    let suffix: String = h
        .finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("job-{n}-{suffix}")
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
    /// The closure has not returned.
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

#[derive(Default)]
struct Shared {
    jobs: Mutex<HashMap<JobId, JobStatus>>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, HashMap<JobId, JobStatus>> {
        self.jobs.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The job table: cheap to clone, every clone shares the jobs.
#[derive(Clone, Default)]
pub struct JobTable {
    shared: Arc<Shared>,
}

impl JobTable {
    /// An empty table.
    pub fn new() -> JobTable {
        JobTable::default()
    }

    /// Runs `f` on a new thread and returns its id. `f` returns the run id or a failure.
    pub fn submit<F>(&self, f: F) -> JobId
    where
        F: FnOnce() -> Result<RunId, JobFailure> + Send + 'static,
    {
        let id = JobId(new_id());
        self.shared.lock().insert(id.clone(), JobStatus::Running);
        let shared = Arc::clone(&self.shared);
        let job = id.clone();
        std::thread::spawn(move || {
            // A panic is the spec's `internal` kind; without this the job would stay running.
            let outcome = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
                Ok(Ok(run)) => JobStatus::Done(run),
                Ok(Err(failure)) => JobStatus::Failed(failure),
                Err(payload) => JobStatus::Failed(JobFailure {
                    kind: "internal".to_string(),
                    detail: panic_message(payload.as_ref()),
                }),
            };
            let mut jobs = shared.lock();
            // A cancelled job keeps its status; the run its closure wrote stays on disk.
            if jobs.get(&job) == Some(&JobStatus::Running) {
                jobs.insert(job, outcome);
            }
            shared.changed.notify_all();
        });
        id
    }

    /// The job's status, `None` for an id the table never issued.
    pub fn status(&self, id: &JobId) -> Option<JobStatus> {
        self.shared.lock().get(id).cloned()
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
    /// interrupted, so a run directory it writes stays valid. A final state (done, failed, cancelled)
    /// is left as it is. Returns the status after the call, `None` for an unknown id.
    pub fn cancel(&self, id: &JobId) -> Option<JobStatus> {
        let mut jobs = self.shared.lock();
        let status = jobs.get_mut(id)?;
        if *status == JobStatus::Running {
            *status = JobStatus::Cancelled;
        }
        let after = status.clone();
        self.shared.changed.notify_all();
        Some(after)
    }

    /// Blocks until the job is no longer running and returns its status. An unknown id is `Cancelled`.
    pub fn wait(&self, id: &JobId) -> JobStatus {
        let mut jobs = self.shared.lock();
        loop {
            match jobs.get(id) {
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
