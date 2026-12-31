//! A call in a process of its own: one with `max_cpu_s`, which the system stops at that limit of processor time (spec E8-01, Processor time),
//! and every job of a server, which `cancel` stops (Job lifecycle).
//!
//! Nothing inside a process can stop a factorization or Gmsh, so the program starts itself again for the one call: [`run`] and [`job`] are the
//! side that starts it, [`one_call`] the side that is started. The request goes in and the answer comes out through pipes. The first pipe stays open
//! for as long as the starting side lives, and the started side ends when it closes. The two know each other by a tag, which also ends the
//! names of the unfinished run folders of the started side.

use std::ffi::{OsStr, OsString};
use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitCode, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rumi_jobs::Stopper;
use serde_json::{Value, json};

use crate::tools::err;
use crate::{ToolError, ToolOutput};

/// The first argument of a program that is started for one call; [`build`], the tag, the tool and the runs root follow.
const ONE_CALL: &str = "--one-call";

/// SIGXCPU, on Linux and macOS: what the system ends a process with at its limit of processor time.
const XCPU: i32 = 24;

/// Whether this program's `main` asked [`one_call`], so that it answers when it is started again.
static STARTS_AGAIN: AtomicBool = AtomicBool::new(false);

/// The program's file when it was started.
static FILE: OnceLock<Option<File>> = OnceLock::new();

/// What tells one program file from another: its place on the disk, its length and when it was written.
type File = (u64, u64, u64, SystemTime);

fn file() -> Option<File> {
    let of = std::fs::metadata(std::env::current_exe().ok()?).ok()?;
    #[cfg(unix)]
    let place = {
        use std::os::unix::fs::MetadataExt;
        (of.dev(), of.ino())
    };
    #[cfg(not(unix))]
    let place = (0, 0);
    Some((place.0, place.1, of.len(), of.modified().ok()?))
}

/// The exit code of a started program that is another [`build`] than the one that started it.
const OTHER_BUILD: u8 = 124;

/// The tools that take `max_cpu_s`.
const LIMITED: [&str; 5] = [
    "mesh",
    "thermal_steady",
    "thermal_transient",
    "structural_static",
    "modal",
];

/// The kinds a call can fail with (spec E8-01, Errors).
const KINDS: [&str; 15] = [
    "invalid_request",
    "step_not_found",
    "run_not_found",
    "gmsh_unavailable",
    "gmsh_failed",
    "invalid_mesh",
    "unknown_face",
    "unknown_region",
    "bad_mount",
    "solve_failed",
    "stale_run",
    "io",
    "not_implemented",
    "cpu_limit",
    "internal",
];

/// Which build of the program this is. A server's program file can be replaced while it runs, and the new one is no process for its calls.
fn build() -> &'static str {
    rumi_jobs::build().unwrap_or("unknown")
}

/// The request's `max_cpu_s` when it is one the tool takes. `None` also for a value out of range, which the tool's own parse refuses.
pub(crate) fn limit(tool: &str, request: &str) -> Option<u32> {
    if !LIMITED.contains(&tool) {
        return None;
    }
    let request: Value = serde_json::from_str(request).ok()?;
    let given = request.get("max_cpu_s")?.as_u64()?;
    u32::try_from(given).ok().filter(|s| *s > 0)
}

fn over(seconds: u32) -> ToolError {
    err(
        "cpu_limit",
        format!(
            "max_cpu_s: the call took more than the {seconds} s of processor time allowed; give a larger max_cpu_s or a smaller problem"
        ),
    )
}

/// Why a call in a process of its own gave no output.
enum Failure {
    /// The call failed, or its process did.
    Call(ToolError),
    /// The program's file is not the one that was started, so there was no process for the call.
    OtherFile,
}

/// Runs the call in a process of its own with at most `seconds` of processor time. A process it starts, as Gmsh, has as much again.
pub(crate) fn run(
    tool: &str,
    request: &str,
    runs_root: &Path,
    seconds: u32,
) -> Result<ToolOutput, ToolError> {
    if !STARTS_AGAIN.load(Ordering::Relaxed) {
        return Err(err(
            "invalid_request",
            "max_cpu_s: the call needs a process of its own, which only `rumi`, its MCP servers and a program that calls `rumi_mcp::one_call` first can start",
        ));
    }
    process(tool, request, runs_root, Some(seconds), None).map_err(|e| match e {
        Failure::Call(e) => e,
        Failure::OtherFile => err(
            "io",
            "max_cpu_s: the program's file was removed or replaced since it was started; start it again",
        ),
    })
}

/// Runs the call as the job of `stopper`, in a process of its own, which `cancel` ends. When there can't be one because the program's file was
/// removed or replaced, the call runs in this process, and nothing stops it; but one with `max_cpu_s` fails, as [`run`]'s does.
pub(crate) fn job(
    tool: &str,
    request: &str,
    runs_root: &Path,
    stopper: &Stopper,
) -> Result<ToolOutput, ToolError> {
    let limit = limit(tool, request);
    // Another program could do anything with the call. A file that changes after this look is told by its answer ([`OTHER_BUILD`]).
    let same = file().is_some_and(|now| FILE.get() == Some(&Some(now)));
    let done = if same || limit.is_some() {
        process(tool, request, runs_root, limit, Some(stopper))
    } else {
        Err(Failure::OtherFile)
    };
    match done {
        Ok(output) => Ok(output),
        Err(Failure::Call(e)) => Err(e),
        Err(Failure::OtherFile) if limit.is_some() => Err(err(
            "io",
            "max_cpu_s: the program's file was removed or replaced since the server was started; start it again",
        )),
        Err(Failure::OtherFile) if stopper.cannot_stop() => {
            crate::call_here(tool, request, runs_root)
        }
        Err(Failure::OtherFile) => Err(err("internal", "the job was cancelled")),
    }
}

fn process(
    tool: &str,
    request: &str,
    runs_root: &Path,
    seconds: Option<u32>,
    stopper: Option<&Stopper>,
) -> Result<ToolOutput, Failure> {
    let failed = |kind, detail: String| Failure::Call(err(kind, detail));
    let of = seconds.map_or("", |_| "max_cpu_s: ");
    let io = |e: std::io::Error| failed("io", format!("{of}the call's own process: {e}"));
    // The soft limit alone: at the hard one Linux sends the signal that a lack of memory does. No memory dump, which Linux may write.
    let script = r#"if [ -n "$1" ]; then ulimit -S -c 0; ulimit -S -t "$1" || exit 125; fi; shift; exec "$@""#;
    let tag = tag();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", script, "sh"])
        .arg(seconds.map_or(String::new(), |s| s.to_string()))
        .arg(std::env::current_exe().map_err(io)?)
        .args([ONE_CALL, build(), &tag, tool])
        .arg(runs_root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut child = rumi_jobs::spawn(&mut command).map_err(io)?;
    let pipes = child.stdin.take().zip(child.stdout.take());
    let child = Arc::new(Mutex::new(child));
    let held = |child: &Mutex<Child>,
                act: fn(&mut Child) -> std::io::Result<Option<ExitStatus>>| {
        act(&mut child.lock().unwrap_or_else(PoisonError::into_inner))
    };
    if let Some(stopper) = stopper {
        let child = Arc::clone(&child);
        // Gmsh ends with the process, because its input closes.
        stopper.on_cancel(move || {
            let _ = held(&child, |c| c.kill().map(|()| None));
        });
    }
    // Reading ends with the process, so nothing holds it meanwhile.
    let answer = pipes.and_then(|(to, from)| ask(to, from, request));
    let status = held(&child, |c| c.wait().map(Some))
        .map_err(io)?
        .unwrap_or_default();
    if let Some(answer) = answer.filter(|_| status.success()) {
        return answer_of(&answer, seconds).map_err(Failure::Call);
    }
    remove_unfinished(runs_root, &tag);
    match (seconds, status.code()) {
        (Some(seconds), _) if signal(status) == Some(XCPU) => Err(Failure::Call(over(seconds))),
        (Some(seconds), Some(125)) => Err(failed(
            "io",
            format!("max_cpu_s: the system doesn't allow a limit of {seconds} s"),
        )),
        // 126 and 127 are the shell's codes for a file that it can't run or find.
        (_, Some(code)) if [i32::from(OTHER_BUILD), 126, 127].contains(&code) => {
            Err(Failure::OtherFile)
        }
        _ => Err(failed(
            "internal",
            format!("the call's own process ended without an answer ({status})"),
        )),
    }
}

/// Sends `request` and reads the answer, `None` when there is none. The pipe to the process stays open until then.
fn ask(mut to: ChildStdin, mut from: ChildStdout, request: &str) -> Option<Value> {
    // A process that has ended already doesn't read; its status says why.
    let _ = write!(to, "{}\n{request}", request.len()).and_then(|()| to.flush());
    let mut text = String::new();
    from.read_to_string(&mut text).ok()?;
    drop(to);
    serde_json::from_str(text.lines().last()?).ok()
}

/// What the started side wrote ([`one_call`]).
fn answer_of(answer: &Value, seconds: Option<u32>) -> Result<ToolOutput, ToolError> {
    if let Some(run_id) = answer["run_id"].as_str() {
        return Ok(ToolOutput {
            run_id: run_id.to_string(),
            result: answer["result"].clone(),
        });
    }
    let text = |name: &str| answer[name].as_str().unwrap_or_default();
    let (kind, detail) = (text("kind"), text("detail"));
    // Gmsh, or the question for its version, ran into its own limit: the text of `rumi_mesh_gmsh::Error` begins with the status, after the
    // thermal tools' `gmsh: `.
    let gmsh = detail.strip_prefix("gmsh: ").unwrap_or(detail);
    let version = rumi_mesh_gmsh::GMSH_VERSION;
    let stopped = match kind {
        "gmsh_failed" => gmsh.starts_with(&format!("gmsh failed (signal: {XCPU}")),
        "gmsh_unavailable" => {
            gmsh.starts_with(&format!("gmsh {version} is not usable (signal: {XCPU}"))
        }
        _ => false,
    };
    if let Some(seconds) = seconds.filter(|_| stopped) {
        return Err(over(seconds));
    }
    let kind = KINDS.into_iter().find(|k| *k == kind);
    Err(err(kind.unwrap_or("internal"), detail))
}

/// A tag that no other call has, on this computer or another that writes to the same runs folder.
fn tag() -> String {
    use std::hash::{BuildHasher, RandomState};
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    // `RandomState` has keys of its own each time it is made.
    let hash = RandomState::new().hash_one(now.map_or(0, |d| d.as_nanos()));
    format!("{hash:016x}")
}

/// Removes the unfinished run folders of the process that was started with `tag` ([`rumi_jobs::tag_unfinished`]).
fn remove_unfinished(runs_root: &Path, tag: &str) {
    let here = runs_root.as_os_str().is_empty();
    let Ok(entries) = std::fs::read_dir(if here { Path::new(".") } else { runs_root }) else {
        return;
    };
    let mark = format!("-{tag}");
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().ends_with(&mark) {
            // Gmsh ends with the process and may write one more file meanwhile.
            for _ in 0..50 {
                if std::fs::remove_dir_all(entry.path()).is_ok() || !entry.path().exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

#[cfg(unix)]
fn signal(status: ExitStatus) -> Option<i32> {
    std::os::unix::process::ExitStatusExt::signal(&status)
}

#[cfg(not(unix))]
fn signal(_: ExitStatus) -> Option<i32> {
    None
}

/// Runs the one call this process was started for, if it was, and returns the exit code to end with. A program whose requests may have
/// `max_cpu_s` calls this first in its `main`; `rumi` and the servers do.
pub fn one_call() -> Option<ExitCode> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_none_or(|a| a != OsStr::new(ONE_CALL)) {
        STARTS_AGAIN.store(true, Ordering::Relaxed);
        FILE.get_or_init(file);
        return None;
    }
    let (tag, tool, runs_root) = match args.as_slice() {
        [_, from, tag, tool, runs_root] if from == OsStr::new(build()) => (tag, tool, runs_root),
        _ => return Some(ExitCode::from(OTHER_BUILD)),
    };
    rumi_jobs::tag_unfinished(&tag.to_string_lossy());
    let Some(request) = request() else {
        eprintln!("error: usage: {ONE_CALL} is for rumi's own use");
        return Some(ExitCode::from(2));
    };
    let done = caught(|| crate::call_here(&tool.to_string_lossy(), &request, Path::new(runs_root)));
    let answer = match done {
        Ok(out) => json!({"run_id": out.run_id, "result": out.result}),
        Err(e) => json!({"kind": e.kind, "detail": e.detail}),
    };
    let sent = writeln!(std::io::stdout(), "\n{answer}");
    Some(if sent.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// What `call` gives; a panic is `internal` with its message, as in a job that runs on a thread.
fn caught(call: impl FnOnce() -> Result<ToolOutput, ToolError>) -> Result<ToolOutput, ToolError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)).unwrap_or_else(|payload| {
        let text = (payload.downcast_ref::<String>().map(String::as_str))
            .or_else(|| payload.downcast_ref::<&str>().copied());
        Err(err("internal", text.unwrap_or("the call panicked")))
    })
}

/// The request from standard input: its length in bytes, a line's end, and it. From then on the process ends when that input closes.
fn request() -> Option<String> {
    let mut from = std::io::stdin().lock();
    let mut length = String::new();
    from.read_line(&mut length).ok()?;
    let mut bytes = vec![0; length.trim().parse().ok()?];
    from.read_exact(&mut bytes).ok()?;
    drop(from);
    std::thread::spawn(|| {
        let _ = std::io::stdin().lock().read(&mut [0]);
        std::process::exit(1);
    });
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given a call that panics, with a fixed text and with one made for the case; when it runs; then it fails as `internal` with that text.
    /// oracle: spec E8-01, Errors
    #[test]
    fn a_panic_is_an_internal_error() {
        let failed = |e: Result<ToolOutput, ToolError>| {
            let e = e.unwrap_err();
            (e.kind, e.detail)
        };
        let fixed = caught(|| panic!("fixed"));
        assert_eq!(failed(fixed), ("internal", "fixed".into()));
        let node = std::hint::black_box(2);
        let made = caught(|| panic!("node {node}"));
        assert_eq!(failed(made), ("internal", "node 2".into()));
    }
}
