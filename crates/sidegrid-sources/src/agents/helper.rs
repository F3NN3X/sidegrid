//! A program that is started to be asked something, line by line, and that ends for sure: it is told so by the end of its input, it has a
//! moment for that, and then Windows ends it with all it started. Windows does that too when Sidegrid itself is gone.
#![allow(unsafe_code)]
// The calls of a job object. Its handle is made here, nobody else has it, and every result is checked.
use serde_json::Value;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// No line that is for us is ever longer.
const LARGEST: u64 = 1024 * 1024;
/// So many lines wait at most. Nobody asks for more than two answers.
const WAITING: usize = 256;
/// How long it has to end by itself. It may be writing down a sign-in that it has just renewed.
const ENDS: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_millis(50);

/// All that is in it ends when this is let go of.
struct Together(OwnedHandle);

impl Together {
    fn new() -> io::Result<Self> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: see above. The numbers outlive the call.
        unsafe {
            let job = CreateJobObjectW(None, None)?;
            let job = OwnedHandle::from_raw_handle(job.0);
            SetInformationJobObject(
                HANDLE(job.as_raw_handle()),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )?;
            Ok(Self(job))
        }
    }

    fn take(&self, child: &Child) -> io::Result<()> {
        // SAFETY: both are open during the call.
        unsafe {
            AssignProcessToJobObject(
                HANDLE(self.0.as_raw_handle()),
                HANDLE(child.as_raw_handle()),
            )
        }?;
        Ok(())
    }
}

pub struct Helper {
    /// None once it is told to end.
    running: Option<(Child, Together)>,
    input: Option<ChildStdin>,
    lines: mpsc::Receiver<Vec<u8>>,
}

impl Helper {
    /// Without a window, and in its own folder: what is in the folder where Sidegrid runs is none of its business. It waits for the disk, so
    /// it is never called from a task.
    pub fn start(program: &Path, args: &[&str]) -> io::Result<Self> {
        let together = Together::new()?;
        let mut child = Command::new(program)
            .args(args)
            .current_dir(program.parent().unwrap_or(program))
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        if let Err(why) = together.take(&child) {
            let _ = child.kill();
            return Err(why);
        }
        let (input, output) = (child.stdin.take(), child.stdout.take());
        let (send, lines) = mpsc::channel(WAITING);
        std::thread::spawn(move || {
            let mut output = BufReader::new(output?);
            loop {
                let mut line = Vec::new();
                let read = output
                    .by_ref()
                    .take(LARGEST)
                    .read_until(b'\n', &mut line)
                    .ok()?;
                // One that doesn't end is none of ours, and what comes after it can't be told apart.
                if read == 0 || !line.ends_with(b"\n") || send.blocking_send(line).is_err() {
                    return Some(());
                }
            }
        });
        Ok(Self {
            running: Some((child, together)),
            input,
            lines,
        })
    }

    /// A line for it. One that has ended already doesn't answer, and that says it.
    pub fn say(&mut self, what: &Value) {
        if let Some(input) = &mut self.input {
            let _ = input.write_all(format!("{what}\n").as_bytes());
        }
    }

    /// Its next line. None when there will be no more.
    pub async fn hear(&mut self) -> Option<Vec<u8>> {
        self.lines.recv().await
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        // The end of its input.
        self.input = None;
        self.lines.close();
        if let Some((mut child, together)) = self.running.take() {
            std::thread::spawn(move || {
                let began = Instant::now();
                while matches!(child.try_wait(), Ok(None)) && began.elapsed() < ENDS {
                    std::thread::sleep(LOOK);
                }
                drop(together);
            });
        }
    }
}
