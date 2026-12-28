//! The first start of the real Sidegrid: everything the preview has comes over, once (`sidegrid_server::came`), before anything of this
//! app's own is there. After that Windows and the terminal start this one. The preview, its folder and all of InfoPanel Studio stay as they
//! are.
mod ask;

use crate::fault::{Fault, Kind};
use crate::one::Only;
use crate::{HIDDEN, installed, login, quit, running, terminal};
use ask::Then;
use serde_json::json;
use sidegrid_build::{IS_REAL, PREVIEW, THIS};
use sidegrid_server::came::Came;
use sidegrid_server::came::copy::{self, Step, Why};
use sidegrid_server::folder::{self, Taken};
use sidegrid_server::listen::{self, Spot};
use sidegrid_server::log;
use sidegrid_server::store::{self, Store, disk};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

const STILL_OPEN: &str = "Sidegrid Preview is still open, or saves something. Close it from its icon by the clock, and then try again.";

/// Only the real one that the installer put here, on its own folder: one that somebody built never comes near what is on this PC.
fn is_at_home() -> bool {
    IS_REAL
        && std::env::var_os("SIDEGRID_DATA_DIR").is_none()
        && installed::folder(THIS.name).is_some()
}

/// What there is to bring, when nothing is here yet.
fn before(root: &Path) -> Option<PathBuf> {
    let from = folder::of(&PREVIEW, &folder::local().filter(|_| is_at_home())?);
    (disk::is_missing(root) && copy::is_there(&from)).then_some(from)
}

/// Brings everything of the preview's here when this is the first start. For the only app on this folder, before it writes anything there.
/// Whether the app goes on.
pub fn first(root: &Path) -> bool {
    let Some(from) = before(root) else {
        return true;
    };
    let was_open = Only::is_there(&from);
    let goes_on = loop {
        let Err(why) = bring(&from, root) else {
            return true;
        };
        match ask::failed(&why, was_open) {
            Then::Again => {}
            Then::Without => break true,
            Then::Close => break false,
        }
    };
    if was_open {
        open_again();
    }
    goes_on
}

/// The preview was closed for the copy, and there is none: its displays go on. It stays in the tray.
fn open_again() {
    let program = format!("{}.exe", PREVIEW.program);
    let program = installed::listed(PREVIEW.name).map(|folder| folder.join(program));
    let opened = program.map(|program| Command::new(program).arg(HIDDEN).spawn());
    if let Some(Err(e)) = opened {
        log::say(&format!("{} doesn't open again: {e}", PREVIEW.name));
    }
}

fn bring(from: &Path, root: &Path) -> Result<(), String> {
    let head = "Bringing over what you made in Sidegrid Preview";
    let text = "Your screens, settings and backups are copied. Sidegrid Preview keeps its own.";
    ask::while_busy(head, text, |shown| {
        if !quit::is_over(from) {
            return Err(STILL_OPEN.to_string());
        }
        // Nobody starts it meanwhile, neither the app nor its server.
        let _app = Only::claim(from, false).map_err(|_| STILL_OPEN)?;
        let _server = folder::hold(from).map_err(|taken| match taken {
            Taken::Running => STILL_OPEN.to_string(),
            Taken::Cannot(why) => format!("{why}."),
        })?;
        let hears = &mut |step| {
            shown.is_at(percent(step));
            if shown.is_ended() {
                return Err(ErrorKind::Interrupted.into());
            }
            Ok(())
        };
        copy::come(from, root, PREVIEW.port, free, hears).map_err(|why| words(&why))
    })
}

/// Reading it again is faster than writing it.
fn percent(step: Step) -> u64 {
    let of = |had: u64, all: u64, room: u64| had * room / all.max(1);
    match step {
        Step::Copied(had, all) => of(had, all, 80),
        Step::Read(had, all) => 80 + of(had, all, 20),
        Step::Whole | Step::There => 100,
    }
}

fn words(why: &Why) -> String {
    match why {
        Why::Ended => "You stopped it.".to_string(),
        Why::Full(None) => "The disk is full.".to_string(),
        Why::Full(Some(less)) => {
            let less = less.div_ceil(1024 * 1024);
            format!("The disk is too full: it needs {less} MB more.")
        }
        Why::Cannot(file, e) if disk::passing(e) => format!(
            "Another program holds {}, or doesn't let it be read.",
            file.display()
        ),
        Why::Cannot(file, e) => format!("{} can't be copied: {e}.", file.display()),
        Why::Differs(file) => format!("{} isn't the same in the copy.", file.display()),
        Why::CutOff => format!(
            "{} was cut off while it saved something or put a backup back. Open it once, so that it can go on with that, and then try again.",
            PREVIEW.name
        ),
    }
}

/// What this user can still write on the disk of a folder.
#[allow(unsafe_code)]
fn free(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let name: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: the name ends with a zero, and the number is written before the call comes back.
    let known = unsafe {
        GetDiskFreeSpaceExW(
            name.as_ptr(),
            &raw mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (known != 0).then_some(free)
}

/// Windows starts this one from now on, and the terminal knows its command, as they did with the preview. What was cut off is done at the
/// next start. The preview's own start with Windows is taken out at every start: it writes that again whenever somebody opens it.
pub fn settle(root: &Path) {
    let Some(came) = Came::read(root).filter(|_| is_at_home()) else {
        return;
    };
    login::forget(PREVIEW.name, PREVIEW.program);
    if came.settled {
        return;
    }
    log::say(&format!("everything came from {}", came.from.display()));
    if let Err(e) = terminal::instead_of(installed::listed(PREVIEW.name)) {
        log::say(&format!(
            "PATH still has the command of {}: {e}",
            PREVIEW.name
        ));
        return;
    }
    let settled = Came {
        settled: true,
        ..came
    };
    if let Err(e) = settled.write(root) {
        log::say(&format!("that it is done can't be written down: {e}"));
    }
}

/// At the first start: where Windows started InfoPanel Studio 1.4, it starts this one, which came in its place. Before the server does what
/// the settings say, which takes the line out.
pub fn starts_as_1(root: &Path) {
    if !is_at_home() || !login::was_with_1(THIS.name) {
        return;
    }
    let chosen = Store::open(root, env!("CARGO_PKG_VERSION")).change_settings(&|settings| {
        let Some(settings) = settings.as_object_mut() else {
            return;
        };
        let start = settings.entry("start").or_insert_with(|| json!({}));
        if let Some(start) = start.as_object_mut() {
            start.insert("login".into(), true.into());
        }
    });
    if chosen.is_err() {
        log::say("the start with Windows that InfoPanel Studio 1.4 had can't be kept");
    }
}

/// The server has no port. When it is the preview that has it, that is what is said, and what to do.
pub fn about_port(root: &Path, fault: Fault) -> Fault {
    if fault.kind != Kind::Port {
        return fault;
    }
    let Some(came) = Came::read(root) else {
        return fault;
    };
    let (settings, _) = store::settings(root, Duration::ZERO);
    let port = Spot::of(settings.network.as_ref(), listen::PORT).port;
    if running::has_port(&came.from, port) {
        is_the_previews(port)
    } else {
        fault
    }
}

fn is_the_previews(port: u16) -> Fault {
    let name = PREVIEW.name;
    let say = format!(
        "{name} is open and has port {port}. Close it from its icon by the clock, and Sidegrid goes on by itself. What you had there was copied at the first start, so you can also uninstall it: leave its box for the application data empty."
    );
    Fault::new(Kind::Port, say)
}

#[test]
fn a_build_for_tests_never_looks_for_the_preview() {
    assert!(!is_at_home() && before(Path::new(r"C:\made up")).is_none());
}
