//! Starting processes from several threads at once.

use std::io;
use std::process::{Child, Command};
use std::sync::Mutex;

/// `command.spawn()`, one at a time in this process.
///
/// Where a system makes a pipe first and marks it as not to be inherited after, as macOS does, a process started between the two gets the
/// pipe of another. It then holds that pipe open for as long as it lives, and who waits for the pipe's end waits for the wrong process.
pub fn spawn(command: &mut Command) -> io::Result<Child> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _held = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    command.spawn()
}
