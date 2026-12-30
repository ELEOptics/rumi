//! E8-02 (#580) O2 acceptance: the bar's thermal-structural session over the stdio servers.
//! oracle: property the run ids over MCP equal the ones `call` gives in process (ADR-0010 content hash)

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// A server process and the JSON-RPC lines it speaks.
struct Server {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    next: u64,
}

/// How long a server may stay silent before the test gives up and `Drop` kills the child.
const SILENCE: Duration = Duration::from_secs(120);

/// Forwards each line of `stdout` to a channel, so a read can time out.
fn forward_lines(stdout: ChildStdout) -> Receiver<String> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    rx
}

impl Server {
    fn start(exe: &str, runs: &PathBuf) -> Server {
        let mut child = Command::new(exe)
            .arg("--runs")
            .arg(runs)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("server starts");
        let stdin = child.stdin.take().unwrap();
        let lines = forward_lines(child.stdout.take().unwrap());
        let mut s = Server {
            child,
            stdin,
            lines,
            next: 1,
        };
        s.request(
            "initialize",
            json!({"protocolVersion": "2025-03-26", "capabilities": {},
                   "clientInfo": {"name": "bar_over_mcp", "version": "0"}}),
        );
        s.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        s
    }

    fn send(&mut self, msg: &Value) {
        writeln!(self.stdin, "{msg}").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let line = match self.lines.recv_timeout(SILENCE) {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) => panic!("server silent for {SILENCE:?}"),
                Err(RecvTimeoutError::Disconnected) => panic!("server closed"),
            };
            let msg: Value = serde_json::from_str(&line).unwrap();
            if msg["id"] == id {
                assert!(msg.get("error").is_none(), "{msg}");
                return msg["result"].clone();
            }
        }
    }

    /// A tool call's result object (the first text content, parsed).
    fn call(&mut self, tool: &str, args: Value) -> Value {
        let r = self.request("tools/call", json!({"name": tool, "arguments": args}));
        assert_ne!(r["isError"], true, "{r}");
        serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    /// Polls `status` until the job leaves `running`; panics once it has polled for `SILENCE`, so a job
    /// stuck in `running` fails the gate instead of hanging it.
    fn settled(&mut self, job_id: &Value, every: Duration) -> Value {
        let start = Instant::now();
        loop {
            let status = self.call("status", json!({"job_id": job_id}));
            if status["state"] != "running" {
                return status;
            }
            assert!(
                start.elapsed() < SILENCE,
                "job still running after {SILENCE:?}: {status}"
            );
            std::thread::sleep(every);
        }
    }

    fn tool_names(&mut self) -> Vec<String> {
        let r = self.request("tools/list", json!({}));
        r["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

/// Given the three stdio servers on one runs root; when a client meshes `bar.step`, solves it thermally
/// (one end at 300 K, one at 400 K) and structurally, the thermal call through `submit`, `status` and
/// `result`; then each run id is the one the in-process `call` gives, and every server lists the job tools.
#[test]
fn bar_over_mcp() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bar_over_mcp");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let mesh_req = json!({"step_path": step, "size_mm": 5.0, "order": "linear"});
    let thermal_req = json!({
        "mesh": mesh_req,
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 100.0, "t_k": 400.0}
        ],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });

    let mut mesh = Server::start(env!("CARGO_BIN_EXE_rumi-mcp-mesh"), &runs);
    let mut thermal = Server::start(env!("CARGO_BIN_EXE_rumi-mcp-thermal"), &runs);
    let mut structural = Server::start(env!("CARGO_BIN_EXE_rumi-mcp-structural"), &runs);
    for (server, tool) in [
        (&mut mesh, "mesh"),
        (&mut thermal, "thermal_steady"),
        (&mut structural, "structural_static"),
    ] {
        let names = server.tool_names();
        for want in [tool, "submit", "status", "result", "cancel"] {
            assert!(names.iter().any(|n| n == want), "{want} in {names:?}");
        }
    }

    let direct_mesh = rumi_mcp::call("mesh", &mesh_req.to_string(), &runs).expect("direct mesh");
    assert_eq!(mesh.call("mesh", mesh_req)["run_id"], direct_mesh.run_id);

    let job = thermal.call(
        "submit",
        json!({"tool": "thermal_steady", "request": thermal_req}),
    );
    let job_id = job["job_id"].clone();
    let status = thermal.settled(&job_id, Duration::from_millis(100));
    assert_eq!(status["state"], "done", "job ended: {status}");
    let thermal_run = thermal.call("result", json!({"job_id": job_id}))["run_id"].clone();
    let direct_thermal =
        rumi_mcp::call("thermal_steady", &thermal_req.to_string(), &runs).expect("direct thermal");
    assert_eq!(thermal_run, direct_thermal.run_id);

    let structural_req = json!({
        "thermal_run_id": thermal_run, "t_ref_k": 293.15,
        "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}},
        "rollers": [
            {"axis": "z", "at_mm": 0.0, "fix": "z"},
            {"axis": "x", "at_mm": 0.0, "fix": "x"},
            {"axis": "y", "at_mm": 0.0, "fix": "y"}
        ],
        "mounts": [{"at_mm": [10.0, 0.0, 0.0], "u_mm": [0.0, null, null]}]
    });
    let direct = rumi_mcp::call("structural_static", &structural_req.to_string(), &runs)
        .expect("direct structural");
    assert_eq!(
        structural.call("structural_static", structural_req)["run_id"],
        direct.run_id
    );
}

/// Given each of the three stdio servers; when a client lists tools; then every listed tool has an
/// `inputSchema` whose `type` is `"object"`.
/// oracle: spec O2 "tools/list gives every tool an input schema" and E8-01 (MCP tools/list)
#[test]
fn tools_list_gives_input_schemas() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tools_list_gives_input_schemas");
    let _ = std::fs::remove_dir_all(&runs);
    for exe in [
        env!("CARGO_BIN_EXE_rumi-mcp-mesh"),
        env!("CARGO_BIN_EXE_rumi-mcp-thermal"),
        env!("CARGO_BIN_EXE_rumi-mcp-structural"),
    ] {
        let mut server = Server::start(exe, &runs);
        let listed = server.request("tools/list", json!({}));
        let tools = listed["tools"].as_array().unwrap();
        assert!(!tools.is_empty(), "{exe} lists no tools");
        for tool in tools {
            assert_eq!(
                tool["inputSchema"]["type"], "object",
                "{exe}: {} has no object inputSchema: {tool}",
                tool["name"]
            );
        }
    }
}

/// Given `rumi-mcp-thermal`; when a client calls `mesh` directly, a tool that server lacks; then the
/// result is an error of kind `invalid_request`, as `rumi_mcp::call` gives.
/// oracle: spec E8-01 (Error kinds table)
#[test]
fn direct_unknown_tool_is_invalid_request() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("direct_unknown_tool");
    let _ = std::fs::remove_dir_all(&runs);
    let mut thermal = Server::start(env!("CARGO_BIN_EXE_rumi-mcp-thermal"), &runs);
    let body = thermal.call_err("mesh", json!({}));
    assert_eq!(body["kind"], "invalid_request", "{body}");
}

impl Server {
    /// A tool call that must be an error: its body (`kind`, `detail`).
    fn call_err(&mut self, tool: &str, args: Value) -> Value {
        let r = self.request("tools/call", json!({"name": tool, "arguments": args}));
        assert_eq!(r["isError"], true, "{r}");
        match r.get("structuredContent") {
            Some(s) => s.clone(),
            None => serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap(),
        }
    }
}

/// Given `rumi-mcp-mesh`; when a client asks for the `result` of an unknown job, of a job whose `mesh`
/// request names a missing `step_path`, of a just-submitted job still running, and of a cancelled job;
/// then the error kinds are `unknown_job`, `step_not_found`, `job_not_done` and `job_cancelled`.
/// oracle: spec E8-01 (Error kinds and job lifecycle)
#[test]
fn job_errors_over_mcp() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("job_errors_over_mcp");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let mut mesh = Server::start(env!("CARGO_BIN_EXE_rumi-mcp-mesh"), &runs);

    let unknown = mesh.call_err("result", json!({"job_id": "no-such-job"}));
    assert_eq!(unknown["kind"], "unknown_job", "{unknown}");

    let missing = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("no-such.step");
    let bad = mesh.call(
        "submit",
        json!({"tool": "mesh", "request": {"step_path": missing, "size_mm": 5.0, "order": "linear"}}),
    );
    let failed = mesh.settled(&bad["job_id"], Duration::from_millis(50));
    assert_eq!(failed["state"], "failed", "{failed}");
    let err = mesh.call_err("result", json!({"job_id": bad["job_id"]}));
    assert_eq!(err["kind"], "step_not_found", "{err}");

    let slow = mesh.call(
        "submit",
        json!({"tool": "mesh", "request": {"step_path": step, "size_mm": 5.0, "order": "linear"}}),
    );
    let running = mesh.call_err("result", json!({"job_id": slow["job_id"]}));
    assert_eq!(running["kind"], "job_not_done", "{running}");
    let cancelled = mesh.call("cancel", json!({"job_id": slow["job_id"]}));
    assert_eq!(cancelled["state"], "cancelled", "{cancelled}");
    let err = mesh.call_err("result", json!({"job_id": slow["job_id"]}));
    assert_eq!(err["kind"], "job_cancelled", "{err}");
}

/// Given `rumi-mcp-mesh`; when a client `submit`s a tool this server does not have; then the error kind is
/// `unknown_tool` and the guide's `## Errors` table has a row for that kind.
/// oracle: spec E8-01:38 (Error kinds)
#[test]
fn guide_lists_unknown_tool() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("guide_lists_unknown_tool");
    let _ = std::fs::remove_dir_all(&runs);
    let mut mesh = Server::start(env!("CARGO_BIN_EXE_rumi-mcp-mesh"), &runs);
    let body = mesh.call_err("submit", json!({"tool": "no_such_tool", "request": {}}));
    let kind = body["kind"].as_str().unwrap();
    assert_eq!(kind, "unknown_tool", "{body}");

    let guide = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/agent-guide.md"),
    )
    .expect("docs/agent-guide.md");
    let errors = guide
        .split("\n## Errors")
        .nth(1)
        .expect("an Errors section");
    let errors = errors.split("\n## ").next().unwrap();
    let row = format!("| `{kind}` |");
    assert!(
        errors.lines().any(|l| l.starts_with(&row)),
        "guide lacks {kind}"
    );
}

/// Given `rumi-mcp-thermal`; when a client calls a tool it does not have directly with `tools/call`;
/// then the error kind is `invalid_request`, and the guide's `invalid_request` row names a direct call.
/// oracle: spec E8-01:94 (an unknown `tool` is `invalid_request`)
#[test]
fn guide_direct_unknown_tool() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("guide_direct_unknown_tool");
    let _ = std::fs::remove_dir_all(&runs);
    let mut thermal = Server::start(env!("CARGO_BIN_EXE_rumi-mcp-thermal"), &runs);
    let body = thermal.call_err("no_such_tool", json!({}));
    let kind = body["kind"].as_str().unwrap();
    assert_eq!(kind, "invalid_request", "{body}");

    let guide = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/agent-guide.md"),
    )
    .expect("docs/agent-guide.md");
    let errors = guide
        .split("\n## Errors")
        .nth(1)
        .expect("an Errors section");
    let errors = errors.split("\n## ").next().unwrap();
    let row = format!("| `{kind}` |");
    let line = errors
        .lines()
        .find(|l| l.starts_with(&row))
        .expect("guide lacks invalid_request");
    assert!(
        line.contains("direct"),
        "row does not name a direct call: {line}"
    );
}

/// Given `rumi-mcp-thermal`; when a client lists its tools; then `thermal_transient` is among them beside
/// `thermal_steady`.
/// oracle: spec E8-01 Disciplines table (row `thermal-transient`)
#[test]
fn the_thermal_server_lists_thermal_transient() {
    let runs =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("the_thermal_server_lists_transient");
    let _ = std::fs::remove_dir_all(&runs);
    let mut thermal = Server::start(env!("CARGO_BIN_EXE_rumi-mcp-thermal"), &runs);
    let names = thermal.tool_names();
    assert!(
        names.iter().any(|n| n == "thermal_transient"),
        "thermal_transient in {names:?}"
    );
}
