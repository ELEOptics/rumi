//! Runs one of this crate's Python scripts so that it ends when this process does.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// Runs the script it is given as `python3 -I <script>` would, and ends the process when its standard input closes. The thread reads
/// with `os.read`, because one that waits in `sys.stdin` when the script is done makes Python abort.
const TIED: &str = "\
import os, runpy, sys, threading
def end_with_the_client():
    os.read(0, 1)
    os._exit(1)
threading.Thread(target=end_with_the_client, daemon=True).start()
del sys.argv[0]
runpy.run_path(sys.argv[0], run_name='__main__')
";

/// Runs `script` in `dir` with `python3 -I` and waits for it. The script's process ends when this one does, however that ends: the system
/// then closes the pipe to its standard input ([`TIED`]).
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
        let script = "import os, time\n\
                      open('pid.tmp', 'w').write(str(os.getpid()))\n\
                      os.rename('pid.tmp', 'pid')\n\
                      time.sleep(600)\n";
        std::fs::write(dir.join("long.py"), script).unwrap();
        let mut rumi = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "script::tests::a_script_ends_with_the_process_that_started_it",
            ])
            .env(IN, &dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let started = within_a_minute(|| dir.join("pid").exists());
        rumi.kill().unwrap();
        rumi.wait().unwrap();
        assert!(started, "the script never started");
        let pid = std::fs::read_to_string(dir.join("pid")).unwrap();
        let ended = within_a_minute(|| !runs(&pid));
        if !ended {
            let _ = Command::new("kill").arg(&pid).status();
        }
        assert!(ended, "process {pid} goes on");
    }

    /// Given a script that prints to both streams and exits with 3, and one that leaves by itself at once; when each runs; then the output, the
    /// error text and the exit status are the script's own, and it sees its own name and folder.
    /// oracle: property what a script does is the same as under `python3 -I <script>`
    #[test]
    fn a_script_s_output_and_status_are_its_own() {
        let dir = fresh_dir("own");
        let script = "import os, sys\n\
                      print(__name__, sys.argv, os.path.exists('own.py'), '' in sys.path)\n\
                      print('no', file=sys.stderr)\n\
                      sys.exit(3)\n";
        std::fs::write(dir.join("own.py"), script).unwrap();
        std::fs::write(dir.join("ok.py"), "print('done')\n").unwrap();
        let out = run_script(OsStr::new("python3"), "own.py", &dir).unwrap();
        assert_eq!(out.status.code(), Some(3));
        assert_eq!(out.stderr, b"no\n");
        assert_eq!(out.stdout, b"__main__ ['own.py'] True False\n");
        let out = run_script(OsStr::new("python3"), "ok.py", &dir).unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            (&out.stdout[..], &out.stderr[..]),
            (&b"done\n"[..], &b""[..])
        );
    }
}
