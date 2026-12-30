//! Runs one of this crate's Python scripts so that it ends when this process does.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// Does what `python3 -I <script>` does with the script it is given, and ends the process when its standard input closes. The thread reads
/// with `os.read`, because one that waits in `sys.stdin` when the script is done makes Python abort. `shown` leaves the lines of this
/// launcher out of a traceback.
const TIED: &str = "\
import os, sys, threading
def end_with_the_client():
    os.read(0, 1)
    os._exit(1)
def shown(kind, error, trace):
    while trace and trace.tb_frame.f_code.co_filename != path:
        trace = trace.tb_next
    sys.__excepthook__(kind, error.with_traceback(trace), trace)
threading.Thread(target=end_with_the_client, daemon=True).start()
del sys.argv[0]
path = os.path.abspath(sys.argv[0])
sys.excepthook = shown
with open(path, 'rb') as f:
    text = f.read()
exec(compile(text, path, 'exec'), {'__name__': '__main__', '__file__': path})
";

/// Runs `script` in `dir` with `python3 -I` and waits for it. The script's process ends when this one does, however that ends: the system
/// then closes the pipe to its standard input ([`TIED`]).
///
/// Of scripts started at once, one can inherit another's pipe where a system makes a pipe first and marks it as not to be inherited after:
/// only if it was started between the two, so before the script that the pipe is for. So no scripts can hold each other's pipes in a ring,
/// and all of them end, at worst one after the other.
pub(crate) fn run_script(python: &OsStr, script: &str, dir: &Path) -> std::io::Result<Output> {
    let mut child = Command::new(python)
        .args(["-I", "-c", TIED, script])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Held until the script is done: `wait_with_output` would close it at once.
    let _held = child.stdin.take();
    child.wait_with_output()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    /// Set in the process that stands for rumi: the folder with the script to run.
    const IN: &str = "RUMI_TEST_SCRIPT_DIR";

    fn fresh_dir(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/rumi-mesh-gmsh-script")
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

    /// Puts `long.py`, which runs for ten minutes, in each of `dirs`; runs the test `name` in a process of its own, which starts them all;
    /// kills that process, by the signal that it can't answer; and wants every script's process to end.
    fn ends_with_its_parent(name: &str, dir: &Path, dirs: &[PathBuf]) {
        let script = "import os, time\n\
                      open('pid.tmp', 'w').write(str(os.getpid()))\n\
                      os.rename('pid.tmp', 'pid')\n\
                      time.sleep(600)\n";
        for d in dirs {
            std::fs::write(d.join("long.py"), script).unwrap();
        }
        let mut rumi = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env(IN, dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let started = within_a_minute(|| dirs.iter().all(|d| d.join("pid").exists()));
        rumi.kill().unwrap();
        rumi.wait().unwrap();
        let pids: Vec<String> = (dirs.iter())
            .filter_map(|d| std::fs::read_to_string(d.join("pid")).ok())
            .collect();
        within_a_minute(|| !pids.iter().any(|p| runs(p)));
        let left: Vec<&String> = pids.iter().filter(|p| runs(p)).collect();
        for pid in &left {
            let _ = Command::new("kill").arg(pid).status();
        }
        assert!(started, "a script never started");
        assert!(left.is_empty(), "processes {left:?} go on");
    }

    /// Given a script that would run for ten minutes; when the process that started it is killed, by the signal that it can't answer;
    /// then the script's process ends too.
    /// oracle: property #3535: the script ends when rumi does, however rumi ends
    #[test]
    fn a_script_ends_with_the_process_that_started_it() {
        if let Some(dir) = std::env::var_os(IN) {
            let _ = run_script(OsStr::new("python3"), "long.py", Path::new(&dir));
            return;
        }
        let dir = fresh_dir("killed");
        ends_with_its_parent(
            "script::tests::a_script_ends_with_the_process_that_started_it",
            &dir,
            std::slice::from_ref(&dir),
        );
    }

    /// Given eight scripts that would run for ten minutes, started at once from as many threads; when the process that started them is
    /// killed; then all of them end. A script that got the pipe of another one would keep it open.
    /// oracle: property #3535: each script ends when rumi does
    #[test]
    fn scripts_started_at_once_all_end() {
        const N: usize = 8;
        if let Some(dir) = std::env::var_os(IN) {
            let start = std::sync::Barrier::new(N);
            std::thread::scope(|s| {
                for k in 0..N {
                    let (start, dir) = (&start, Path::new(&dir).join(k.to_string()));
                    s.spawn(move || {
                        start.wait();
                        let _ = run_script(OsStr::new("python3"), "long.py", &dir);
                    });
                }
            });
            return;
        }
        let dir = fresh_dir("at-once");
        let dirs: Vec<PathBuf> = (0..N).map(|k| dir.join(k.to_string())).collect();
        for d in &dirs {
            std::fs::create_dir_all(d).unwrap();
        }
        ends_with_its_parent(
            "script::tests::scripts_started_at_once_all_end",
            &dir,
            &dirs,
        );
    }

    /// Given scripts that end in each way a script can; when each runs through `run_script` and as `python3 -I <script>`; then the exit
    /// status, the output and the error text, a traceback included, are the same.
    /// oracle: reference `python3 -I <script>` itself
    #[test]
    fn a_script_s_output_and_status_are_its_own() {
        let dir = fresh_dir("own");
        let scripts = [
            (
                "fine",
                "import os, sys\nprint(__name__, __file__, sys.argv, sys.path)\n",
            ),
            (
                "status",
                "import sys\nprint('no', file=sys.stderr)\nsys.exit(3)\n",
            ),
            ("text", "import sys\nsys.exit('a reason')\n"),
            (
                "raises",
                "def f():\n    return 1 / 0\n\nprint('first')\nf()\n",
            ),
            (
                "chained",
                "def f():\n    return 1 / 0\ntry:\n    f()\nexcept ZeroDivisionError as e:\n    raise OSError('then') from e\n",
            ),
            ("in_a_library", "import json\njson.loads('{')\n"),
            ("no_syntax", "print('x'\n"),
            ("killed", "import os\nos.kill(os.getpid(), 9)\n"),
        ];
        for (name, text) in scripts {
            let file = format!("{name}.py");
            std::fs::write(dir.join(&file), text).unwrap();
            let got = run_script(OsStr::new("python3"), &file, &dir).unwrap();
            let want = Command::new("python3")
                .args(["-I", &file])
                .current_dir(&dir)
                .output()
                .unwrap();
            assert_eq!(got.status, want.status, "{name}");
            let texts = |o: &Output| {
                [&o.stdout, &o.stderr].map(|s| String::from_utf8_lossy(s).into_owned())
            };
            assert_eq!(texts(&got), texts(&want), "{name}");
        }
    }
}
