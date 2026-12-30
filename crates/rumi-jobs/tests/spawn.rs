//! `spawn`: no process holds the pipe of another that was started at the same moment.
//! oracle: property a pipe closes when the one process it was made for ends

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Barrier, mpsc};
use std::time::Duration;

/// How many threads start a process at once.
const THREADS: usize = 16;

fn start(program: &str) -> Child {
    let mut command = Command::new(program);
    rumi_jobs::spawn(command.stdin(Stdio::piped()).stdout(Stdio::piped())).unwrap()
}

/// Given sixteen threads that each start a process at the same moment, over and over, half of them processes that end at once and half that
/// go on; when the output of the first half is read to its end; then that end comes while the others still run. (With `Command::spawn` on
/// macOS about one round in 1,700 fails, so to see that takes some thousand rounds.)
/// oracle: property the module's
#[test]
fn a_process_does_not_hold_the_pipe_of_another() {
    for round in 0..3000 {
        let together = Barrier::new(THREADS);
        let started: Vec<Child> = std::thread::scope(|s| {
            let threads: Vec<_> = (0..THREADS)
                .map(|k| {
                    let together = &together;
                    s.spawn(move || {
                        together.wait();
                        start(if k % 2 == 0 { "true" } else { "cat" })
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        let (short, long): (Vec<_>, Vec<_>) =
            (started.into_iter().enumerate()).partition(|(k, _)| k % 2 == 0);
        let (ended, end) = mpsc::channel();
        let count = short.len();
        for (_, mut child) in short {
            let ended = ended.clone();
            std::thread::spawn(move || {
                let mut from = child.stdout.take().unwrap();
                from.read_to_end(&mut Vec::new()).unwrap();
                child.wait().unwrap();
                let _ = ended.send(());
            });
        }
        let closed = (0..count)
            .filter(|_| end.recv_timeout(Duration::from_secs(20)).is_ok())
            .count();
        for (_, mut child) in long {
            child.kill().unwrap();
            child.wait().unwrap();
        }
        assert_eq!(closed, count, "round {round}: a pipe is still open");
    }
}
