//! `max_cpu_s`: the most processor time of a call (spec E8-01, Processor time).
//! oracle: spec E8-01, Processor time

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cpu_limit")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `rumi <tool> -` with `request` on its standard input and `bin` first on its `PATH`.
fn start(tool: &str, request: &Value, runs: &Path, bin: Option<&Path>) -> Child {
    let path = std::env::var("PATH").unwrap();
    let path = bin.map_or(path.clone(), |b| format!("{}:{path}", b.display()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .args([tool, "-", "--runs"])
        .arg(runs)
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = child.stdin.take().unwrap();
    to.write_all(request.to_string().as_bytes()).unwrap();
    child
}

fn rumi(tool: &str, request: &Value, runs: &Path) -> Output {
    start(tool, request, runs, None).wait_with_output().unwrap()
}

/// The run id that `rumi` prints.
fn made(tool: &str, request: &Value, runs: &Path) -> String {
    let out = rumi(tool, request, runs);
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{tool} {request}: {error}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// The last line of a refusal.
fn refused(out: &Output) -> String {
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let error = String::from_utf8_lossy(&out.stderr);
    error.lines().last().unwrap().to_string()
}

fn with(request: &Value, name: &str, value: Value) -> Value {
    let mut request = request.clone();
    request[name] = value;
    request
}

fn bar(mesher: &str) -> Value {
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    json!({"step_path": step, "size_mm": 10.0, "order": "linear", "mesher": mesher})
}

/// A disc whose mesh takes over a minute of processor time.
fn slow() -> Value {
    json!({"mesher": "inhouse", "order": "linear", "size_mm": 0.4,
           "parts": [{"kind": "disc", "name": "d", "radius_mm": 50.0, "thickness_mm": 5.0}]})
}

fn files(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).map_or(vec![], |d| d.flatten().collect());
    (entries.iter())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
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

/// Given every tool that takes `max_cpu_s`, first with a limit it doesn't reach and then without; when `rumi` runs them; then the second call
/// finds the run of the first, whose files don't name the limit.
/// oracle: spec E8-01, Processor time: not part of the run id
#[test]
fn a_limit_not_reached_changes_nothing() {
    let dir = fresh("not_reached");
    let both = |tool: &str, request: &Value| {
        let limited = made(tool, &with(request, "max_cpu_s", json!(1000)), &dir);
        let count = files(&dir).len();
        assert_eq!(made(tool, request, &dir), limited, "{tool}");
        assert_eq!(files(&dir).len(), count, "{tool} made a run of its own");
        for file in files(&dir.join(&limited)) {
            let bytes = std::fs::read(dir.join(&limited).join(&file)).unwrap_or_default();
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.contains("max_cpu_s"), "{tool} {file}");
        }
        limited
    };
    let mesh = both("mesh", &bar("inhouse"));
    both("mesh", &bar("gmsh"));
    let ends = json!([{"axis": "z", "at_mm": 0.0, "t_k": 300.0}, {"axis": "z", "at_mm": 100.0, "t_k": 310.0}]);
    let info: Value =
        serde_json::from_str(&call_mesh(&bar("inhouse"), &dir)).expect("the mesh result");
    let region = info["regions"][0].as_str().unwrap().to_string();
    let thermal =
        json!({"mesh": bar("inhouse"), "fixed": ends, "conductivity_w_per_m_k": {&region: 1.0}});
    let steady = both("thermal_steady", &thermal);
    let mut transient = thermal.clone();
    for (name, value) in [
        ("t0_k", json!(300.0)),
        ("dt_s", json!(1.0)),
        ("output_times_s", json!([1.0])),
        ("density_kg_per_m3", json!({&region: 1000.0})),
        ("specific_heat_j_per_kg_k", json!({&region: 1000.0})),
    ] {
        transient[name] = value;
    }
    both("thermal_transient", &transient);
    let rollers = json!([{"axis": "z", "at_mm": 0.0, "fix": "z"}, {"axis": "z", "at_mm": 0.0, "fix": "x"}, {"axis": "z", "at_mm": 0.0, "fix": "y"}]);
    both(
        "structural_static",
        &json!({"thermal_run_id": steady, "t_ref_k": 293.15, "rollers": rollers,
                "materials": {&region: {"e_pa": 7e10, "nu": 0.3, "alpha_per_k": 2e-5}}}),
    );
    both(
        "modal",
        &json!({"mesh_run_id": mesh, "modes": 2, "rollers": rollers,
                "materials": {&region: {"e_pa": 7e10, "nu": 0.3}}, "density_kg_per_m3": {&region: 2700.0}}),
    );
}

fn call_mesh(request: &Value, runs: &Path) -> String {
    let out = rumi_mcp::call("mesh", &request.to_string(), runs).unwrap();
    out.result.to_string()
}

/// Given a mesh that takes over a minute, and a limit of 1 s; when `rumi` makes it, alone or for a thermal run; then the call ends as
/// `cpu_limit` with the setting's name and value, and leaves nothing in the runs folder.
/// oracle: spec E8-01, Processor time
#[test]
fn a_limit_reached_stops_the_call() {
    let dir = fresh("reached");
    let thermal = json!({"mesh": slow(), "fixed": [], "conductivity_w_per_m_k": {"d": 1.0}});
    for (tool, request) in [("mesh", slow()), ("thermal_steady", thermal)] {
        let out = rumi(tool, &with(&request, "max_cpu_s", json!(1)), &dir);
        assert_eq!(
            refused(&out),
            "error: cpu_limit: max_cpu_s: the call took more than the 1 s of processor time allowed; give a larger max_cpu_s or a smaller problem",
        );
        assert!(out.stdout.is_empty());
        assert_eq!(files(&dir), Vec::<String>::new(), "{tool}");
    }
}

/// Given a `python3` that computes without end where Gmsh would mesh, and one that does so when it is asked for Gmsh's version; when a mesh,
/// or a thermal run on one, has a limit of 1 s; then the call ends as `cpu_limit` too, and the folder of another's unfinished run stays.
/// oracle: spec E8-01, Processor time: Gmsh has the limit too
#[test]
fn a_limit_reached_in_gmsh_stops_the_call() {
    let dir = fresh("gmsh");
    let real = Command::new("sh")
        .args(["-c", "command -v python3"])
        .output();
    let real = String::from_utf8(real.unwrap().stdout).unwrap();
    let thermal =
        json!({"mesh": bar("gmsh"), "fixed": [], "conductivity_w_per_m_k": {"gmsh:1": 1.0}});
    for (without_end, pattern) in [("mesh", "*mesh.py"), ("version", "*__version__*")] {
        let bin = dir.join(without_end);
        std::fs::create_dir(&bin).unwrap();
        let python = bin.join("python3");
        let text = format!(
            "#!/bin/sh\ncase \"$*\" in\n  {pattern}) while :; do :; done;;\n  *) exec '{}' \"$@\";;\nesac\n",
            real.trim()
        );
        std::fs::write(&python, text).unwrap();
        std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
        for (tool, request) in [("mesh", &bar("gmsh")), ("thermal_steady", &thermal)] {
            let runs = bin.join(tool);
            std::fs::create_dir_all(runs.join("other.tmp-1-0")).unwrap();
            let child = start(
                tool,
                &with(request, "max_cpu_s", json!(1)),
                &runs,
                Some(&bin),
            );
            let text = refused(&child.wait_with_output().unwrap());
            assert!(text.starts_with("error: cpu_limit: max_cpu_s: "), "{text}");
            assert_eq!(files(&runs), ["other.tmp-1-0"], "{tool}");
        }
    }
}

/// The process that `rumi` started for its call, and whether it began to compute in `runs`: then the run's folder is there.
fn own_process(rumi: &Child, runs: &Path) -> (String, bool) {
    let children = || {
        let out = Command::new("pgrep")
            .args(["-P", &rumi.id().to_string()])
            .output();
        let text = String::from_utf8(out.unwrap().stdout).unwrap();
        text.lines().map(str::to_string).collect::<Vec<_>>()
    };
    assert!(within_a_minute(|| !children().is_empty()), "no process");
    let child = children().remove(0);
    (child, within_a_minute(|| !files(runs).is_empty()))
}

/// Given a call with a limit it doesn't reach; when its process is killed, as for a lack of memory, or crashes, or is told to end; then the
/// call is `internal` with that signal's number, never `cpu_limit`, and leaves no folder.
/// oracle: spec E8-01, Processor time and Errors: `cpu_limit` is the limit's alone
#[test]
fn another_end_is_not_the_limit() {
    // Not SEGV: Rust catches the first one to look for a full stack, and only a fault of the process's own comes again.
    for (name, number) in [("KILL", 9), ("ILL", 4), ("ABRT", 6), ("TERM", 15)] {
        let dir = fresh(&format!("ended_{name}"));
        let rumi = start("mesh", &with(&slow(), "max_cpu_s", json!(600)), &dir, None);
        let (child, computes) = own_process(&rumi, &dir);
        let sent = Command::new("kill")
            .args([&format!("-{name}"), &child])
            .status();
        let text = refused(&rumi.wait_with_output().unwrap());
        assert!(computes && sent.unwrap().success(), "{name}");
        let start = format!(
            "error: internal: the call's own process ended without an answer (signal: {number}"
        );
        assert!(text.starts_with(&start), "{text}");
        assert_eq!(files(&dir), Vec::<String>::new(), "{name}");
    }
}

/// Given a `python3` that is killed or crashes where Gmsh would mesh, or fails with the limit's number as its exit code; when a mesh, or a
/// thermal run on one, has a limit; then the call is `gmsh_failed`, as without a limit.
/// oracle: spec E8-01, Processor time and Errors: `cpu_limit` is the limit's alone
#[test]
fn another_end_of_gmsh_is_not_the_limit() {
    let dir = fresh("gmsh_ended");
    let real = Command::new("sh")
        .args(["-c", "command -v python3"])
        .output();
    let real = String::from_utf8(real.unwrap().stdout).unwrap();
    let thermal =
        json!({"mesh": bar("gmsh"), "fixed": [], "conductivity_w_per_m_k": {"gmsh:1": 1.0}});
    for (name, end) in [
        ("killed", "kill -KILL $$"),
        ("crashed", "kill -SEGV $$"),
        ("code", "echo 'gmsh failed (signal: 24' >&2; exit 24"),
        ("shell", "exit 152"),
    ] {
        let bin = dir.join(name);
        std::fs::create_dir(&bin).unwrap();
        let python = bin.join("python3");
        let text = format!(
            "#!/bin/sh\ncase \"$*\" in\n  *mesh.py) {end};;\n  *) exec '{}' \"$@\";;\nesac\n",
            real.trim()
        );
        std::fs::write(&python, text).unwrap();
        std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
        for (tool, request) in [("mesh", &bar("gmsh")), ("thermal_steady", &thermal)] {
            let runs = bin.join(tool);
            let limited = with(request, "max_cpu_s", json!(600));
            let ended = |request: &Value| {
                let child = start(tool, request, &runs, Some(&bin));
                String::from_utf8(child.wait_with_output().unwrap().stderr).unwrap()
            };
            let text = ended(&limited);
            assert!(text.starts_with("error: gmsh_failed: "), "{name}: {text}");
            assert_eq!(text, ended(request), "{name}");
        }
    }
}

/// Given a call with a limit; when the `rumi` that started it is killed, by the signal that it can't answer; then the call's own process ends
/// too.
/// oracle: property the call ends with the program it was asked of
#[test]
fn the_call_ends_with_the_program_that_started_it() {
    let dir = fresh("killed");
    let mut rumi = start("mesh", &with(&slow(), "max_cpu_s", json!(600)), &dir, None);
    let (child, computes) = own_process(&rumi, &dir);
    rumi.kill().unwrap();
    rumi.wait().unwrap();
    let ended = within_a_minute(|| !runs(&child));
    if !ended {
        let _ = Command::new("kill").arg(&child).status();
    }
    assert!(computes, "the call never began");
    assert!(ended, "process {child} goes on");
}

/// Given a `max_cpu_s` that is 0, negative, a fraction, too large or a text, one in the `mesh` of a thermal request, and one for `inspect`;
/// when `rumi` gets them; then each is `invalid_request` and says what it is about.
/// oracle: spec E8-01, Request fields
#[test]
fn a_bad_limit_is_an_invalid_request() {
    let dir = fresh("bad");
    for value in [json!(0), json!(-1), json!(1.5), json!(4_294_967_296_u64)] {
        let text = refused(&rumi(
            "mesh",
            &with(&bar("inhouse"), "max_cpu_s", value.clone()),
            &dir,
        ));
        let start = format!(
            "error: invalid_request: max_cpu_s: {value} must be a whole number from 1 to 4294967295"
        );
        assert!(text.starts_with(&start), "{text}");
    }
    let text = refused(&rumi(
        "mesh",
        &with(&bar("inhouse"), "max_cpu_s", json!("1")),
        &dir,
    ));
    assert!(text.starts_with("error: invalid_request: "), "{text}");
    let nested = with(&bar("inhouse"), "max_cpu_s", json!(5));
    let thermal = json!({"mesh": nested, "fixed": [], "conductivity_w_per_m_k": {"a": 1.0}});
    let text = refused(&rumi("thermal_steady", &thermal, &dir));
    assert_eq!(
        text,
        "error: invalid_request: mesh.max_cpu_s: give max_cpu_s beside mesh, not in it: it is for the whole call"
    );
    let text = refused(&rumi(
        "inspect",
        &json!({"mesh_run_id": "a", "max_cpu_s": 5}),
        &dir,
    ));
    assert!(text.contains("unknown field `max_cpu_s`"), "{text}");
    assert_eq!(files(&dir), Vec::<String>::new());
}

/// Given this test's own program, whose `main` doesn't call `one_call`; when it calls a tool with `max_cpu_s`; then the call is
/// `invalid_request`, and nothing is started or made.
/// oracle: spec E8-01, Processor time
#[test]
fn a_program_that_can_not_start_itself_again_is_told_so() {
    let dir = fresh("library");
    let request = with(&bar("inhouse"), "max_cpu_s", json!(5)).to_string();
    let e = rumi_mcp::call("mesh", &request, &dir).unwrap_err();
    assert_eq!(e.kind, "invalid_request");
    assert!(e.detail.contains("rumi_mcp::one_call"), "{}", e.detail);
    assert_eq!(files(&dir), Vec::<String>::new());
}
