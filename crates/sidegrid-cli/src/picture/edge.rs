//! Draws one page in the PC's own Edge: headless, with a profile that is only there for this, and without a network. Edge takes the picture by
//! itself once the page is loaded, and what the page has to say comes over its console. Nothing is steered from outside: many PCs forbid that.
use super::shut::{Together, is_stopped};
use serde_json::Value;
use sidegrid_formats::percent_decode;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use std::{env, fs, io, thread};

/// A page that says nothing for so long never comes to an end. Most take one to four seconds in all, and one on a slow or busy PC many times
/// that: so it counts from the last thing it said.
const LONGEST: Duration = Duration::from_secs(25);
/// The same for what Edge does by itself, before the page and after it: the page can't say that this goes on.
const OF_EDGE: Duration = Duration::from_secs(60);
/// Nor one that goes on saying something for so long, when its picture is wanted.
const IN_ALL: Duration = Duration::from_secs(300);
/// How long a file of a scratch folder may be held by something else.
const HELD: Duration = Duration::from_secs(15);
/// How often it is looked whether somebody pressed Ctrl+C.
const LOOK: Duration = Duration::from_millis(100);

const FLAGS: [&str; 15] = [
    "--headless=new",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-extensions",
    "--disable-component-extensions-with-background-pages",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-sync",
    "--disable-breakpad",
    "--mute-audio",
    "--hide-scrollbars",
    "--force-device-scale-factor=1",
    "--force-color-profile=srgb",
    // The page's own rules let it ask nobody. This is for Edge itself.
    "--host-resolver-rules=MAP * ~NOTFOUND",
    "--enable-logging=stderr",
];

/// Where Edge is. None on a PC without it.
pub fn find() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|folder| PathBuf::from(folder).join(r"Microsoft\Edge\Application\msedge.exe"))
        .find(|program| program.is_file())
}

/// What came of a page.
pub enum Drawn {
    /// Its picture is there, and this is what it said.
    Done(Value),
    /// It took too long and was ended while it did this.
    Hung(String),
    /// There is no picture, and why.
    Failed(String),
    /// Somebody pressed Ctrl+C.
    Stopped,
}

/// A folder that goes with this.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> io::Result<Self> {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        loop {
            let made = MADE.fetch_add(1, Ordering::Relaxed);
            let name = format!("sidegrid-picture-{}-{made}", std::process::id());
            let path = env::temp_dir().join(name);
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                // One that was ended in the middle left it, and Windows gives the number of a process again.
                Err(why) if why.kind() == io::ErrorKind::AlreadyExists => {}
                Err(why) => return Err(why),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // Something that looks at new files, such as a virus scanner, can hold one long after its process is gone.
        let since = Instant::now();
        let why = loop {
            match fs::remove_dir_all(&self.0) {
                Err(why) if self.0.exists() => {
                    if since.elapsed() > HELD {
                        break why;
                    }
                }
                _ => return,
            }
            thread::sleep(Duration::from_millis(20));
        };
        let folder = self.0.display();
        eprintln!("This folder could not be removed: {folder} ({why})");
    }
}

/// Ends the browser before its folder goes, on every way out.
struct Running(Together);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.end();
    }
}

/// What the page says in a line of the browser's log: the kind, and what.
fn said(line: &str) -> Option<(&str, String)> {
    let (_, rest) = line.split_once(":CONSOLE:")?;
    let (kind, rest) = rest.split_once("] \"picture-")?.1.split_once(' ')?;
    let (what, _) = rest.split_once('"')?;
    Some((kind, percent_decode(what)))
}

/// Until the page says what it does.
const START: &str = "the start of Edge";

fn address(file: &Path) -> String {
    let path = file.to_string_lossy().replace('\\', "/");
    let clean = path
        .replace('%', "%25")
        .replace('#', "%23")
        .replace('?', "%3F");
    format!("file:///{clean}")
}

/// What Edge is to draw.
pub struct Page<'a> {
    pub text: &'a str,
    pub size: (u32, u32),
    /// It has effects, which are to be seen. On any other nothing moves, so that it is the same picture each time.
    pub moves: bool,
    /// Where its picture goes. None: only what it says is wanted.
    pub to: Option<&'a Path>,
}

/// Draws this page, and writes its picture.
pub fn draw(edge: &Path, page: &Page) -> Drawn {
    match try_draw(edge, page) {
        Ok(drawn) => drawn,
        Err(why) => Drawn::Failed(why.to_string()),
    }
}

fn try_draw(edge: &Path, page: &Page) -> io::Result<Drawn> {
    let (width, height) = page.size;
    let scratch = Scratch::new()?;
    let (file, picture) = (scratch.0.join("page.html"), scratch.0.join("picture.png"));
    fs::write(&file, page.text)?;
    let running = Running(Together::new()?);
    let mut command = Command::new(edge);
    command
        .args(FLAGS)
        .arg(if page.moves {
            "--force-prefers-no-reduced-motion"
        } else {
            "--force-prefers-reduced-motion"
        })
        .arg(format!(
            "--user-data-dir={}",
            scratch.0.join("profile").display()
        ))
        .arg(format!("--window-size={width},{height}"))
        .arg(format!("--screenshot={}", picture.display()))
        .arg(address(&file))
        // On a new PC it leaves folders of its own there, which go with ours then.
        .env("TEMP", &scratch.0)
        .env("TMP", &scratch.0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    // What it starts before this ends with the command, and what it starts later with the picture.
    if let Err(why) = running.0.take_child(&child) {
        let _ = child.kill();
        return Err(why);
    }
    let (send, lines) = channel();
    let log = child.stderr.take();
    thread::spawn(move || {
        for line in BufReader::new(log?).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line);
            if let Some((kind, what)) = said(&line) {
                send.send((kind == "said", what)).ok()?;
            }
        }
        Some(())
    });
    let began = Instant::now();
    let mut since = began;
    let (mut now, mut told) = (START.to_string(), None::<Value>);
    let mut has_ended = false;
    loop {
        match lines.recv_timeout(LOOK) {
            Ok((true, what)) => {
                told = serde_json::from_str(&what).ok();
                since = Instant::now();
            }
            Ok((false, what)) => {
                now = what;
                since = Instant::now();
            }
            // Nobody holds the other end any more: all of it is read.
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) if has_ended => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if is_stopped() {
            return Ok(Drawn::Stopped);
        }
        let is_edge = now == START || told.is_some();
        let longest = if is_edge { OF_EDGE } else { LONGEST };
        if since.elapsed() > longest || (page.to.is_some() && began.elapsed() > IN_ALL) {
            // The page never said a word, so it isn't the package's fault.
            if now == START {
                return Ok(Drawn::Failed("Edge never came to the page".to_string()));
            }
            return Ok(Drawn::Hung(now));
        }
        has_ended = child.try_wait()?.is_some();
    }
    let _ = child.wait();
    drop(running);
    let Some(told) = told else {
        return Ok(Drawn::Failed(format!("Edge ended at {now}")));
    };
    if let Some(why) = told["failed"].as_str() {
        return Ok(Drawn::Failed(why.to_string()));
    }
    let Some(to) = page.to else {
        return Ok(Drawn::Done(told));
    };
    if !picture.is_file() {
        return Ok(Drawn::Failed("Edge took no picture".to_string()));
    }
    // It can be on another drive.
    fs::copy(&picture, to)?;
    Ok(Drawn::Done(told))
}
