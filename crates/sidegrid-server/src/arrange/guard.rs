//! A second process that looks after the monitors while nobody has answered whether they are right. When the server ends without a word, or
//! hangs, this one has them go back.
use super::{mark, screens};
use crate::folder;
use std::io::{self, Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub const FLAG: &str = "--guard-monitors";
/// Longer than any question can take.
const PATIENCE: Duration = Duration::from_secs(60);
const OVER: &[u8] = b"over";

pub struct Guard(Child);

impl Guard {
    pub fn start() -> io::Result<Self> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .arg(FLAG)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        command.spawn().map(Self)
    }

    /// There is nothing to look after any more.
    pub fn over(mut self) {
        if let Some(mut to) = self.0.stdin.take() {
            let _ = to.write_all(OVER);
        }
    }
}

/// The process itself.
pub fn run() {
    let (says, hears) = mpsc::channel();
    std::thread::spawn(move || {
        let mut said = Vec::new();
        // It ends when the server is gone, however that came.
        let _ = io::stdin().read_to_end(&mut said);
        let _ = says.send(said);
    });
    let is_over = hears.recv_timeout(PATIENCE).is_ok_and(|said| said == OVER);
    if !is_over && let Ok(root) = folder::find() {
        mark::follow(&root, &*screens());
    }
}
