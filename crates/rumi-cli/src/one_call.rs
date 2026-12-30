//! `max_cpu_s`: a call in a process of its own, which the system stops at a limit of processor time (spec E8-01, Processor time).
//!
//! Nothing inside a process can stop a factorization or Gmsh, so the program starts itself again for the one call: [`run`] is the side that
//! starts it, [`one_call`] the side that is started. The request goes in and the answer comes out through pipes. The first pipe stays open
//! for as long as the starting side lives, and the started side ends when it closes.

use std::ffi::{OsStr, OsString};
use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use crate::tools::err;
use crate::{ToolError, ToolOutput};

/// The first argument of a program that is started for one call; the tool and the runs root follow.
const ONE_CALL: &str = "--one-call";

/// SIGXCPU, on Linux and macOS: what the system ends a process with at its limit of processor time.
const XCPU: i32 = 24;

/// Whether this program's `main` asked [`one_call`], so that it answers when it is started again.
static STARTS_AGAIN: AtomicBool = AtomicBool::new(false);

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
    let io = |e: std::io::Error| err("io", format!("max_cpu_s: the call's own process: {e}"));
    let begin = SystemTime::now();
    let mut child = Command::new("/bin/sh")
        // The soft limit alone: at the hard one Linux sends the signal that a lack of memory does.
        .args([
            "-c",
            "ulimit -S -t \"$1\" || exit 125; shift; exec \"$@\"",
            "sh",
        ])
        .arg(seconds.to_string())
        .arg(std::env::current_exe().map_err(io)?)
        .args([ONE_CALL, tool])
        .arg(runs_root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(io)?;
    let pid = child.id();
    let answer = ask(&mut child, request);
    let status = child.wait().map_err(io)?;
    if let Some(answer) = answer.filter(|_| status.success()) {
        return answer_of(&answer, seconds);
    }
    remove_unfinished(runs_root, pid, begin);
    if signal(status) == Some(XCPU) {
        return Err(over(seconds));
    }
    if status.code() == Some(125) {
        return Err(err(
            "io",
            format!("max_cpu_s: the system doesn't allow a limit of {seconds} s"),
        ));
    }
    Err(err(
        "internal",
        format!("the call's own process ended without an answer ({status})"),
    ))
}

/// Sends `request` and reads the answer, `None` when there is none. The pipe to the process stays open until then.
fn ask(child: &mut Child, request: &str) -> Option<Value> {
    let mut to = child.stdin.take()?;
    // A process that has ended already doesn't read; its status says why.
    let _ = write!(to, "{}\n{request}", request.len()).and_then(|()| to.flush());
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    drop(to);
    serde_json::from_str(text.lines().last()?).ok()
}

/// What the started side wrote ([`one_call`]).
fn answer_of(answer: &Value, seconds: u32) -> Result<ToolOutput, ToolError> {
    if let Some(run_id) = answer["run_id"].as_str() {
        return Ok(ToolOutput {
            run_id: run_id.to_string(),
            result: answer["result"].clone(),
        });
    }
    let text = |name: &str| answer[name].as_str().unwrap_or_default();
    let (kind, detail) = (text("kind"), text("detail"));
    // Gmsh ran into its own limit: the text of `rumi_mesh_gmsh::Error::GmshFailed` begins with its status, after the thermal tools' `gmsh: `.
    let gmsh = detail.strip_prefix("gmsh: ").unwrap_or(detail);
    if kind == "gmsh_failed" && gmsh.starts_with(&format!("gmsh failed (signal: {XCPU}")) {
        return Err(over(seconds));
    }
    let kind = KINDS.into_iter().find(|k| *k == kind);
    Err(err(kind.unwrap_or("internal"), detail))
}

/// Removes what the process `pid` left of the run it was writing, `<id>.tmp-<pid>-<n>` ([`rumi_jobs::Run::start`]). A folder from before
/// `begin` is another process's that had the same number.
fn remove_unfinished(runs_root: &Path, pid: u32, begin: SystemTime) {
    let mark = format!(".tmp-{pid}-");
    let Ok(entries) = std::fs::read_dir(runs_root) else {
        return;
    };
    for entry in entries.flatten() {
        let since = entry.metadata().and_then(|m| m.modified());
        // File times can be a little coarser than the clock.
        let ours = since.is_ok_and(|t| t + Duration::from_secs(2) >= begin);
        if ours && entry.file_name().to_string_lossy().contains(&mark) {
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
    let [flag, tool, runs_root] = args.as_slice() else {
        STARTS_AGAIN.store(true, Ordering::Relaxed);
        return None;
    };
    if flag != OsStr::new(ONE_CALL) {
        STARTS_AGAIN.store(true, Ordering::Relaxed);
        return None;
    }
    let Some(request) = request() else {
        eprintln!("error: usage: {ONE_CALL} is for rumi's own use");
        return Some(ExitCode::from(2));
    };
    let done = crate::call_here(&tool.to_string_lossy(), &request, Path::new(runs_root));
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
