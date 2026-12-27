//! What stands in the place of the touchscreens: files as `touchprobe record` of touch-kit writes them. Each is played once from its start
//! when it is opened, at its own pace, and then no finger is there any more. Another one that is put beside it later is played from then on:
//! so a test touches it only once somebody is there to touch it for.
use crate::{Found, NotOpen, Report, Reports, Touchscreens};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use touch_core::Recording;

const END: &str = ".jsonl";
/// What is played next, beside the one that is open. It is taken away when it begins.
const NEXT: &str = "next";
const USB: &str = "usb";

/// Without a folder there is none, and none can be opened.
pub(crate) struct Folder(pub Option<PathBuf>);

impl Folder {
    /// The port and the file of each. A port is looked up in this list and never made into a path.
    fn files(&self) -> Vec<(String, PathBuf)> {
        let folder = self.0.as_ref().and_then(|folder| folder.read_dir().ok());
        let files = folder.into_iter().flatten().flatten();
        let one = |file: std::fs::DirEntry| {
            let name = file.file_name().into_string().ok()?;
            Some((name.strip_suffix(END)?.to_string(), file.path()))
        };
        files.filter_map(one).collect()
    }
}

impl Touchscreens for Folder {
    fn all(&self) -> Result<Vec<Found>, String> {
        let one = |(port, file): (String, PathBuf)| Found {
            port,
            title: Some("A recording".into()),
            // It says so itself in a file beside it, where a test has more than one kind.
            usb: std::fs::read_to_string(file.with_extension(USB))
                .unwrap_or_else(|_| "0000:0000".into()),
            driver: Some("WinUSB".into()),
            is_ready: true,
            is_part: false,
        };
        Ok(self.files().into_iter().map(one).collect())
    }

    fn open(&self, port: &str) -> Result<Box<dyn Reports>, NotOpen> {
        if self.0.is_none() {
            let say = "This is a debug build, which reads no touchscreen.";
            return Err(NotOpen::Wrong(say.into()));
        }
        let mut files = self.files().into_iter();
        let (_, file) = files
            .find(|(name, _)| name == port)
            .ok_or(NotOpen::Missing)?;
        let recording = Recording::load(&file).map_err(|e| NotOpen::Wrong(e.to_string()))?;
        Ok(Box::new(Played {
            file,
            recording,
            next: 0,
            began: Instant::now(),
        }))
    }
}

struct Played {
    file: PathBuf,
    recording: Recording,
    next: usize,
    began: Instant,
}

impl Played {
    /// Goes on with what was put beside it.
    fn go_on(&mut self) {
        let next = self.file.with_extension(NEXT);
        if self.next < self.recording.reports.len() || !next.exists() {
            return;
        }
        let Ok(recording) = Recording::load(&next) else {
            return;
        };
        if std::fs::remove_file(&next).is_ok() {
            let from = self.began.elapsed().as_millis() as u64;
            let reports = recording.reports.into_iter();
            self.next = 0;
            self.recording.reports = reports.map(|(at, bytes)| (from + at, bytes)).collect();
        }
    }
}

impl Reports for Played {
    fn descriptor(&self) -> &[u8] {
        &self.recording.descriptor
    }

    fn began(&self) -> Instant {
        self.began
    }

    fn next(&mut self, wait: Duration) -> Result<Option<Report>, NotOpen> {
        if !self.file.exists() {
            return Err(NotOpen::Missing);
        }
        self.go_on();
        let next = self.recording.reports.get(self.next);
        let left =
            next.map(|(at, _)| Duration::from_millis(*at).saturating_sub(self.began.elapsed()));
        let is_due = left.is_some_and(|left| left <= wait);
        std::thread::sleep(left.unwrap_or(wait).min(wait));
        if !is_due {
            return Ok(None);
        }
        self.next += 1;
        // Also when this PC is too busy to play it in time, it was then.
        Ok(next.map(|(at, bytes)| Report {
            at: self.began + Duration::from_millis(*at),
            bytes: bytes.clone(),
        }))
    }
}
