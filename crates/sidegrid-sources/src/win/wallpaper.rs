//! The wallpaper, as Windows' own settings read and set it.
use super::registry::number;
use super::system::processes;
use crate::wallpaper::{Fail, Found};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::UI::Shell::{
    DESKTOP_WALLPAPER_POSITION, DSS_SLIDESHOW, DesktopWallpaper, IDesktopWallpaper,
};
use windows::core::{HSTRING, PWSTR, Result, w};

/// A text that Windows made for us, and lets go of it.
fn taken(text: PWSTR) -> String {
    // SAFETY: Windows gave it with a zero at its end and it is ours, so it is read once and let go once.
    unsafe {
        let own = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.as_ptr().cast_const().cast()));
        own
    }
}

/// How long Windows has for one thing. What draws the desktop can hang.
const PATIENCE: Duration = Duration::from_secs(5);
/// One that hangs is still at it. Nothing more is asked until it is over: it would only wait behind that, and do its part after a later one.
static IS_BUSY: AtomicBool = AtomicBool::new(false);

/// Does this on a thread that is set up for it.
fn with<T: Send + 'static>(
    work: impl FnOnce(&IDesktopWallpaper) -> Result<T> + Send + 'static,
) -> std::result::Result<T, Fail> {
    if IS_BUSY.swap(true, Ordering::AcqRel) {
        return Err(Fail::Late);
    }
    let (says, hears) = mpsc::channel();
    std::thread::spawn(move || {
        struct Over;
        impl Drop for Over {
            fn drop(&mut self) {
                IS_BUSY.store(false, Ordering::Release);
            }
        }
        let over = Over;
        // SAFETY: COM is this thread's own and let go on it, after all that was made with it is gone.
        let done = unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .and_then(|()| {
                    let done = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
                        .and_then(|desktop: IDesktopWallpaper| work(&desktop));
                    CoUninitialize();
                    done
                })
        };
        // Before the answer: whoever hears it may ask again at once.
        drop(over);
        let _ = says.send(done);
    });
    match hears.recv_timeout(PATIENCE) {
        Ok(done) => done.map_err(|_| Fail::No),
        Err(RecvTimeoutError::Timeout) => Err(Fail::Late),
        Err(RecvTimeoutError::Disconnected) => Err(Fail::No),
    }
}

/// The monitors that are on. Windows also remembers others.
fn monitors(desktop: &IDesktopWallpaper) -> Result<Vec<HSTRING>> {
    let mut all = Vec::new();
    // SAFETY: only reads, and each text is let go.
    unsafe {
        for at in 0..desktop.GetMonitorDevicePathCount()? {
            let Ok(name) = desktop.GetMonitorDevicePathAt(at) else {
                continue;
            };
            let name = HSTRING::from(taken(name));
            let is_on = desktop.GetMonitorRECT(&name);
            if is_on.is_ok_and(|at| at.right > at.left) && !name.is_empty() {
                all.push(name);
            }
        }
    }
    Ok(all)
}

pub fn find() -> std::result::Result<Found, String> {
    let read = with(|desktop| {
        let mut found = Found::default();
        // SAFETY: only reads, and each text is let go.
        unsafe {
            for name in monitors(desktop)? {
                let picture = PathBuf::from(taken(desktop.GetWallpaper(&name)?));
                found.pictures.push((name.to_string_lossy(), picture));
            }
            found.position = desktop.GetPosition()?.0;
            found.is_slideshow = desktop.GetStatus()?.0 & DSS_SLIDESHOW.0 != 0;
        }
        Ok(found)
    });
    let mut found = read.map_err(|why| match why {
        Fail::Late => why.say().to_string(),
        Fail::No => "Windows didn't say which wallpaper is on.".to_string(),
    })?;
    // Nobody at Microsoft wrote down this one. Without it a slideshow and a plain color are still seen.
    let chosen = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers");
    found.kind = number(chosen, w!("BackgroundType"));
    let policy = w!(r"Software\Microsoft\Windows\CurrentVersion\Policies\ActiveDesktop");
    found.is_forbidden = number(policy, w!("NoChangingWallPaper")).is_some_and(|is| is != 0);
    let programs = processes().unwrap_or_default();
    found.programs = programs.into_iter().map(|one| one.image).collect();
    Ok(found)
}

pub fn put(pictures: &[(String, PathBuf)], position: Option<i32>) -> std::result::Result<(), Fail> {
    let pictures = pictures.to_vec();
    with(move |desktop| {
        // By the name of each: without one Windows gives it to all, also to those that nobody asked for.
        for name in monitors(desktop)? {
            let mut all = pictures.iter();
            if let Some((_, picture)) = all.find(|(own, _)| name.to_string_lossy() == *own) {
                // SAFETY: both texts are there until the call is back.
                unsafe { desktop.SetWallpaper(&name, &HSTRING::from(picture.as_os_str()))? };
            }
        }
        match position {
            // SAFETY: it only takes a number.
            Some(at) => unsafe { desktop.SetPosition(DESKTOP_WALLPAPER_POSITION(at)) },
            None => Ok(()),
        }
    })
}

/// Only looks, and says nothing of what it saw but how many: `cargo test -p sidegrid-sources windows_says -- --ignored --nocapture`.
#[test]
#[ignore = "it reads the desktop of whoever runs it"]
fn windows_says_which_wallpaper_is_on() {
    let found = find().expect("it says so");
    let files = found.pictures.iter().filter(|(_, file)| file.is_file());
    let (all, files) = (found.pictures.len(), files.count());
    let (kind, programs) = (found.kind, found.programs.len());
    println!("{all} monitors, {files} with a file, kind {kind:?}, {programs} programs");
    assert!(all > 0 && programs > 0);
}
