//! `--max-jobs` of the MCP servers: how many jobs from `submit` run at once (spec E8-01, Job lifecycle).
//! oracle: spec E8-01, Job lifecycle

use std::io::{BufRead, BufReader, Lines, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

struct Server {
    child: Child,
    lines: Lines<BufReader<ChildStdout>>,
    next: u64,
}

impl Server {
    fn start(dir: &Path, args: &[&str]) -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rumi-mcp-mesh"))
            .arg("--runs")
            .arg(dir.join("runs"))
            .args(args)
            .env("PATH", format!("{}:/usr/bin:/bin", dir.display()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut server = Server {
            child,
            lines,
            next: 1,
        };
        server.request(
            "initialize",
            json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "jobs", "version": "0"}}),
        );
        server.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        server
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{message}").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let line = self.lines.next().expect("the server answers").unwrap();
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == id {
                return message["result"].clone();
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let result = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    fn submit(&mut self, request: &Value) -> Value {
        let job = self.call("submit", json!({"tool": "mesh", "request": request}));
        job["job_id"].clone()
    }

    fn status(&mut self, job: &Value) -> Value {
        self.call("status", json!({"job_id": job}))
    }

    /// The job's status once `done` holds for it; the limit of a minute only ends a test that fails.
    fn until(&mut self, job: &Value, done: impl Fn(&Value) -> bool) -> Value {
        let start = Instant::now();
        loop {
            let status = self.status(job);
            if done(&status) {
                return status;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "still {status}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A folder with a `python3` that fails once the file `go` is there, and not before (or after a minute, when a test failed and nobody writes
/// it).
fn held(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("jobs_at_once")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let python = dir.join("python3");
    let go = dir.join("go");
    std::fs::write(
        &python,
        format!(
            "#!/bin/sh\ni=0\nwhile [ ! -e '{}' ] && [ $i -lt 3000 ]; do sleep 0.02; i=$((i+1)); done\nexit 1\n",
            go.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
    dir
}

fn bar(size_mm: f64) -> Value {
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    json!({"step_path": step, "size_mm": size_mm, "order": "linear"})
}

/// Given a server with `--max-jobs 1`; when three jobs are submitted while the first can't end; then the others are `running` with
/// `waiting: true`, their `result` is `job_not_done`, one that is cancelled is `cancelled`, and the last one runs once the first has ended.
/// oracle: spec E8-01, Job lifecycle
#[test]
fn a_job_over_max_jobs_waits() {
    let dir = held("one");
    let mut server = Server::start(&dir, &["--max-jobs", "1"]);
    let [first, second, third] = [5.0, 6.0, 7.0].map(|size| server.submit(&bar(size)));
    assert_eq!(
        server.status(&first),
        json!({"job_id": first, "state": "running"})
    );
    for job in [&second, &third] {
        let waits = json!({"job_id": job, "state": "running", "waiting": true});
        assert_eq!(server.status(job), waits);
        let result = server.call("result", json!({"job_id": job}));
        assert_eq!(result["kind"], "job_not_done", "{result}");
    }
    let cancelled = json!({"job_id": second, "state": "cancelled"});
    assert_eq!(server.call("cancel", json!({"job_id": second})), cancelled);
    assert_eq!(server.status(&second), cancelled);

    std::fs::write(dir.join("go"), "").unwrap();
    for job in [&first, &third] {
        let end = server.until(job, |s| s["state"] != "running");
        assert_eq!(end["state"], "failed", "{end}");
        assert!(end.get("waiting").is_none(), "{end}");
    }
    assert_eq!(server.status(&second), cancelled);
}

/// Given a server without `--max-jobs`; when two jobs are submitted that can't end; then neither waits.
/// oracle: spec E8-01, Job lifecycle: no limit by default
#[test]
fn without_max_jobs_no_job_waits() {
    let dir = held("none");
    let mut server = Server::start(&dir, &[]);
    let jobs = [5.0, 6.0].map(|size| server.submit(&bar(size)));
    for job in &jobs {
        assert_eq!(
            server.status(job),
            json!({"job_id": job, "state": "running"})
        );
    }
    std::fs::write(dir.join("go"), "").unwrap();
    for job in &jobs {
        server.until(job, |s| s["state"] == "failed");
    }
}

/// Given a server and a mesh that takes over a minute, with a `max_cpu_s` of 1; when it is submitted as a job and called directly; then both
/// fail as `cpu_limit`, and the server still answers.
/// oracle: spec E8-01, Processor time
#[test]
fn a_server_outlives_a_call_over_its_processor_time() {
    let dir = held("cpu");
    let mut server = Server::start(&dir, &[]);
    let slow = json!({"mesher": "inhouse", "order": "linear", "size_mm": 0.4, "max_cpu_s": 1,
        "parts": [{"kind": "disc", "name": "d", "radius_mm": 50.0, "thickness_mm": 5.0}]});
    let job = server.submit(&slow);
    let end = server.until(&job, |s| s["state"] != "running");
    assert_eq!(end["state"], "failed", "{end}");
    assert_eq!(end["error"]["kind"], "cpu_limit", "{end}");
    let direct = server.call("mesh", slow);
    assert_eq!(direct["kind"], "cpu_limit", "{direct}");
    assert_eq!(server.status(&job), end);
}

/// Given `--max-jobs` with no number, 0, a negative number, a fraction or a word; when the server starts; then it ends with exit code 2 and
/// a text that names the argument.
/// oracle: spec E8-01, CLI invocation
#[test]
fn max_jobs_out_of_range_is_refused() {
    for args in [
        &["--max-jobs"][..],
        &["--max-jobs", "0"],
        &["--max-jobs", "-1"],
        &["--max-jobs", "1.5"],
        &["--max-jobs", "all"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_rumi-mcp-mesh"))
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let text = String::from_utf8(out.stderr).unwrap();
        assert_eq!(
            text, "error: usage: --max-jobs needs a whole number, at least 1\n",
            "{args:?}"
        );
    }
}
