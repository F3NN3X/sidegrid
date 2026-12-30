//! A second process that looks after the monitors while nobody has answered whether they are right. When the server ends without a word, or
//! hangs, this one has them go back.
use super::mark::{self, By};
use super::{AGAIN, screens};
use crate::folder;
use std::io::{self, Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub const FLAG: &str = "--guard-monitors";
/// Longer than any question can take.
const PATIENCE: Duration = Duration::from_secs(60);
/// The session can be locked meanwhile. After that it is up to the next start of Sidegrid.
const MOST: Duration = Duration::from_secs(3600);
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

/// The process itself. Once it is up to it, it tries until the monitors are as they were.
pub fn run() {
    let (says, hears) = mpsc::channel();
    std::thread::spawn(move || {
        let mut said = Vec::new();
        // It ends when the server is gone, however that came.
        let _ = io::stdin().read_to_end(&mut said);
        let _ = says.send(said);
    });
    let Ok(root) = folder::find() else { return };
    let until = Instant::now() + PATIENCE + MOST;
    let mark = loop {
        match mark::read(&root) {
            Ok(Some(mark)) => break mark,
            Ok(None) => return,
            Err(_) if Instant::now() > until => return,
            Err(_) => sleep(AGAIN),
        }
    };
    let (mut has_server, mut wait) = (true, PATIENCE);
    while Instant::now() < until {
        match hears.recv_timeout(wait) {
            Ok(said) if said == OVER => return,
            Ok(_) => has_server = false,
            // Its thread has said all it says.
            Err(RecvTimeoutError::Disconnected) => sleep(wait),
            Err(RecvTimeoutError::Timeout) => {}
        }
        wait = AGAIN;
        let by = By::Guard {
            mark: &mark,
            has_server,
        };
        if mark::follow(&root, &*screens(), by) {
            return;
        }
    }
}
