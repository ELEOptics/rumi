//! `cancel` of a running job: its process ends, and Gmsh with it (spec E8-01, Job lifecycle).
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
    /// The server `program` with its runs in `dir` and `dir` first on its `PATH`.
    fn start(program: &Path, dir: &Path, args: &[&str]) -> Server {
        let path = std::env::var("PATH").unwrap();
        let mut child = Command::new(program)
            .arg("--runs")
            .arg(dir.join("runs"))
            .args(args)
            .env("PATH", format!("{}:{path}", dir.display()))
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
            json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "cancel", "version": "0"}}),
        );
        server.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        server
    }

    fn mesh(dir: &Path, args: &[&str]) -> Server {
        Server::start(Path::new(env!("CARGO_BIN_EXE_rumi-mcp-mesh")), dir, args)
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

    fn submit(&mut self, tool: &str, request: &Value) -> Value {
        self.call("submit", json!({"tool": tool, "request": request}))["job_id"].clone()
    }

    fn of(&mut self, tool: &str, job: &Value) -> Value {
        self.call(tool, json!({"job_id": job}))
    }

    /// The job's status once it is no longer `running`.
    fn end(&mut self, job: &Value) -> Value {
        let start = Instant::now();
        loop {
            let status = self.of("status", job);
            if status["state"] != "running" {
                return status;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "still {status}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The processes that the server started and that run.
    fn processes(&self) -> Vec<String> {
        let out = Command::new("pgrep")
            .args(["-P", &self.child.id().to_string()])
            .output();
        let text = String::from_utf8(out.unwrap().stdout).unwrap();
        (text.lines().map(str::to_string))
            .filter(|p| runs(p))
            .collect()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cancel")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Whether the process runs: `ps` knows it, and not as one that has ended and waits to be collected.
fn runs(pid: &str) -> bool {
    let out = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
    let stat = String::from_utf8(out.unwrap().stdout).unwrap();
    !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

/// Waits up to a minute for `done`; the limit only ends a test that fails.
fn within_a_minute(done: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(60) {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn files(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).map_or(vec![], |d| d.flatten().collect());
    (entries.iter())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

fn bar(mesher: &str, size_mm: f64) -> Value {
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    json!({"step_path": step, "size_mm": size_mm, "order": "linear", "mesher": mesher})
}

/// A disc whose mesh takes over a minute.
fn slow() -> Value {
    json!({"mesher": "inhouse", "order": "linear", "size_mm": 0.4,
           "parts": [{"kind": "disc", "name": "d", "radius_mm": 50.0, "thickness_mm": 5.0}]})
}

fn program(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Given a server with `--max-jobs 1`, a job that computes for over a minute and one that waits; when the first is cancelled; then the answer
/// has nothing more than its state, its process ends, its unfinished run folder is gone, and the other job runs to its end.
#[test]
fn cancel_ends_the_job_s_process() {
    let dir = fresh("process");
    let mut server = Server::mesh(&dir, &["--max-jobs", "1"]);
    let job = server.submit("mesh", &slow());
    let next = server.submit("mesh", &bar("inhouse", 10.0));
    assert!(
        within_a_minute(|| !files(&dir.join("runs")).is_empty()),
        "it never began"
    );
    let process = server.processes();
    assert_eq!(process.len(), 1, "{process:?}");
    let cancelled = json!({"job_id": job, "state": "cancelled"});
    assert_eq!(server.of("cancel", &job), cancelled);
    assert!(within_a_minute(|| !runs(&process[0])), "it goes on");
    let end = server.end(&next);
    assert_eq!(end["state"], "done", "{end}");
    assert_eq!(files(&dir.join("runs")), [end["run_id"].as_str().unwrap()]);
    assert_eq!(server.of("status", &job), cancelled);
    assert_eq!(server.of("cancel", &job), cancelled);
    assert_eq!(server.of("result", &job)["kind"], "job_cancelled");
}

/// Given a job whose mesh Gmsh makes for over a minute; when it is cancelled; then Gmsh ends too.
#[test]
fn cancel_ends_gmsh_too() {
    let dir = fresh("gmsh");
    let real = Command::new("sh")
        .args(["-c", "command -v python3"])
        .output();
    let real = String::from_utf8(real.unwrap().stdout).unwrap();
    let pid = dir.join("pid");
    // Written under another name first, so that the file is never seen without the number.
    let text = format!(
        "#!/bin/sh\ncase \"$*\" in *mesh.py) echo $$ > '{0}.new'; mv '{0}.new' '{0}';; esac\nexec '{1}' \"$@\"\n",
        pid.display(),
        real.trim()
    );
    program(&dir.join("python3"), &text);
    let mut server = Server::mesh(&dir, &[]);
    let job = server.submit("mesh", &bar("gmsh", 0.2));
    assert!(within_a_minute(|| pid.exists()), "Gmsh never began");
    let gmsh = std::fs::read_to_string(&pid).unwrap().trim().to_string();
    assert!(runs(&gmsh));
    assert_eq!(server.of("cancel", &job)["state"], "cancelled");
    assert!(within_a_minute(|| !runs(&gmsh)), "Gmsh goes on");
    assert!(
        within_a_minute(|| files(&dir.join("runs")).is_empty()),
        "{:?}",
        files(&dir.join("runs"))
    );
}

/// Given a thermal job that has made its mesh and then computes for over a minute; when it is cancelled; then the mesh's run stays, alone, and
/// is reused.
#[test]
fn a_finished_mesh_stays() {
    let dir = fresh("finished");
    let thermal = Path::new(env!("CARGO_BIN_EXE_rumi-mcp-thermal"));
    let mut server = Server::start(thermal, &dir, &[]);
    let mesh = bar("inhouse", 5.0);
    let request = json!({
        "mesh": mesh, "conductivity_w_per_m_k": {"gmsh:1": 1.0},
        "fixed": [{"axis": "z", "at_mm": 0.0, "t_k": 300.0}, {"axis": "z", "at_mm": 100.0, "t_k": 310.0}],
        "density_kg_per_m3": {"gmsh:1": 1000.0}, "specific_heat_j_per_kg_k": {"gmsh:1": 1000.0},
        "t0_k": 300.0, "dt_s": 1.0, "output_times_s": [10_000_000.0]
    });
    let region = {
        let made = rumi_mcp::call("mesh", &mesh.to_string(), &dir.join("other")).unwrap();
        made.result["regions"][0].as_str().unwrap().to_string()
    };
    let request: Value =
        serde_json::from_str(&request.to_string().replace("gmsh:1", &region)).unwrap();
    let job = server.submit("thermal_transient", &request);
    let runs_dir = dir.join("runs");
    // The mesh's run, and the unfinished one of the thermal solve.
    assert!(
        within_a_minute(|| files(&runs_dir).len() == 2),
        "{:?}, {}",
        files(&runs_dir),
        server.of("status", &job)
    );
    assert_eq!(server.of("cancel", &job)["state"], "cancelled");
    assert!(within_a_minute(|| files(&runs_dir).len() == 1));
    let again = rumi_mcp::call("mesh", &mesh.to_string(), &runs_dir).unwrap();
    assert_eq!(again.result["hit"], true);
    assert_eq!(files(&runs_dir), [again.run_id]);
}

/// Given a job whose process is killed, as for a lack of memory; when its status is asked; then it is `failed` as `internal`, and the server and
/// its other job go on.
#[test]
fn a_job_that_crashes_leaves_the_server() {
    let dir = fresh("crash");
    let mut server = Server::mesh(&dir, &[]);
    let job = server.submit("mesh", &slow());
    assert!(within_a_minute(|| !files(&dir.join("runs")).is_empty()));
    let process = server.processes();
    assert_eq!(process.len(), 1, "{process:?}");
    let other = server.submit("mesh", &bar("inhouse", 10.0));
    let killed = Command::new("kill").args(["-KILL", &process[0]]).status();
    assert!(killed.unwrap().success());
    let end = server.end(&job);
    assert_eq!(end["state"], "failed", "{end}");
    assert_eq!(end["error"]["kind"], "internal", "{end}");
    assert_eq!(server.end(&other)["state"], "done");
}

/// Given a server whose program file is removed, or replaced by another program, while it runs; when a job is submitted; then it runs as
/// ever; and when one is cancelled while it computes, the answer says that it runs on.
#[test]
fn without_its_program_file_a_job_runs_on() {
    for name in ["removed", "replaced", "another", "not_a_program"] {
        let dir = fresh(name);
        let file = dir.join("server");
        std::fs::copy(env!("CARGO_BIN_EXE_rumi-mcp-mesh"), &file).unwrap();
        let go = dir.join("go");
        // Stands for Gmsh, and holds the job until the file `go` is there.
        program(
            &dir.join("python3"),
            &format!(
                "#!/bin/sh\ntouch '{0}/began'\ni=0\nwhile [ ! -e '{1}' ] && [ $i -lt 3000 ]; do sleep 0.02; i=$((i+1)); done\nexit 1\n",
                dir.display(),
                go.display()
            ),
        );
        let mut server = Server::start(&file, &dir, &["--max-jobs", "1"]);
        std::fs::remove_file(&file).unwrap();
        match name {
            // What another build of rumi answers.
            "replaced" => program(&file, "#!/bin/sh\nexit 124\n"),
            "another" => program(&file, "#!/bin/sh\nexit 1\n"),
            "not_a_program" => std::fs::write(&file, "text").unwrap(),
            _ => {}
        }
        let job = server.submit("mesh", &bar("inhouse", 10.0));
        let end = server.end(&job);
        assert_eq!(end["state"], "done", "{name}: {end}");

        let job = server.submit("mesh", &bar("gmsh", 10.0));
        assert!(within_a_minute(|| dir.join("began").exists()), "{name}");
        let next = server.submit("mesh", &bar("inhouse", 9.0));
        let runs_on = json!({"job_id": job, "state": "cancelled", "runs_on": true});
        assert_eq!(server.of("cancel", &job), runs_on, "{name}");
        let waits = json!({"job_id": next, "state": "running", "waiting": true});
        assert_eq!(server.of("status", &next), waits, "{name}");
        std::fs::write(&go, "").unwrap();
        assert_eq!(server.end(&next)["state"], "done", "{name}");
    }
}
