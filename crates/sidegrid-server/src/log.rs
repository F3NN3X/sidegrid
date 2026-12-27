//! What the server and the app write down: a line per event in `logs/server.log` and `logs/app.log`, and to whoever started them.
use crate::clock;
use crate::store::disk;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

/// A file is put away at this size, and the last ones are kept.
const LARGEST: u64 = 2 * 1024 * 1024;
const FILES: u32 = 5;

struct Log {
    root: PathBuf,
    program: String,
    file: Option<File>,
    size: u64,
}

static LOG: OnceLock<Mutex<Log>> = OnceLock::new();
/// The user wants more written down, for finding a fault.
static MORE: AtomicBool = AtomicBool::new(false);
/// So much of the end of a file is read, and so many lines of that are told.
const READ: usize = 512 * 1024;
const LINES: usize = 1000;

/// Lines go to the data folder from here on, in the file of this program. Without it they only go to whoever started it.
pub fn open(root: &Path, program: &str) {
    let mut log = Log {
        root: root.to_path_buf(),
        program: program.to_string(),
        file: None,
        size: 0,
    };
    log.open();
    let _ = LOG.set(Mutex::new(log));
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map(ToString::to_string);
        let place = place.unwrap_or_default();
        // A text that was made for it can have a value in it that is nobody else's business.
        let what = info.payload().downcast_ref::<&str>().unwrap_or(&"");
        say(&format!("this went wrong at {place}: {what}"));
    }));
}

impl Log {
    /// The name of the one being written, or of one that was put away: 1 is the newest.
    fn path(&self, number: u32) -> PathBuf {
        let number = if number == 0 {
            String::new()
        } else {
            format!(".{number}")
        };
        let name = format!("{}{number}.log", self.program);
        self.root.join("logs").join(name)
    }

    fn open(&mut self) {
        let path = self.path(0);
        if disk::has_link(&self.root, &path) {
            return;
        }
        let _ = fs::create_dir_all(self.root.join("logs"));
        self.file = OpenOptions::new().create(true).append(true).open(path).ok();
        let size = self.file.as_ref().and_then(|f| f.metadata().ok());
        self.size = size.map_or(0, |m| m.len());
    }

    fn write(&mut self, line: &str) {
        if self.size > LARGEST {
            self.file = None;
            for number in (0..FILES - 1).rev() {
                let (from, to) = (self.path(number), self.path(number + 1));
                if !disk::has_link(&self.root, &from) && !disk::has_link(&self.root, &to) {
                    let _ = fs::rename(from, to);
                }
            }
            self.open();
        }
        if let Some(file) = &mut self.file {
            let _ = file.write_all(line.as_bytes());
            self.size += line.len() as u64;
        }
    }
}

/// Never fails: the app that reads the lines can be gone, and the disk full.
pub fn say(text: &str) {
    let _ = writeln!(std::io::stderr(), "{text}");
    if let Some(log) = LOG.get() {
        let line = format!("{} {text}\n", clock::iso_here(clock::now()));
        log.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .write(&line);
    }
}

/// Whether `more` writes anything from here on.
pub fn say_more(on: bool) {
    if MORE.swap(on, Ordering::Relaxed) != on {
        say(if on {
            "more is written down from here on"
        } else {
            "no more than usual is written down"
        });
    }
}

/// Only written when the user wants more. The text is only made then.
pub fn more(text: impl FnOnce() -> String) {
    if MORE.load(Ordering::Relaxed) {
        say(&text());
    }
}

/// The last lines of what a program wrote, the oldest first. None when there is no such file.
pub fn last(root: &Path, program: &str) -> io::Result<Option<Vec<String>>> {
    let file = root.join("logs").join(format!("{program}.log"));
    let Some(bytes) = disk::read(root, &file)? else {
        return Ok(None);
    };
    let from = bytes.len().saturating_sub(READ);
    let text = String::from_utf8_lossy(&bytes[from..]);
    // The first can be cut in two.
    let lines: Vec<&str> = text.lines().skip(usize::from(from > 0)).collect();
    let last = lines.len().saturating_sub(LINES);
    Ok(Some(
        lines[last..].iter().map(ToString::to_string).collect(),
    ))
}
