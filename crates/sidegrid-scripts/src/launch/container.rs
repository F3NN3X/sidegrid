//! The AppContainers the helpers run in, on Windows: one for each package, made for this user at its first start, closed so that
//! no helper can keep anything in it, and removed with the package or the app.
#![allow(unsafe_code)]
// Every text handed over ends in a nul and outlives its call, every result is checked, and what the system allocates is copied
// and freed on every way out.

use super::rights::{Rules, Sid, read_wide, user};
use super::windows::{own, wide};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io;
use std::marker::PhantomData;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, WAIT_ABANDONED,
    WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{SE_FILE_OBJECT, SE_REGISTRY_KEY};
use windows_sys::Win32::Security::FreeSid;
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile,
    DeriveAppContainerSidFromAppContainerName, GetAppContainerFolderPath,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_ENUMERATE_SUB_KEYS, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW,
};
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

/// What the name of every AppContainer of ours begins with. A build for tests has another, and so has every debug build, so that
/// removing theirs leaves the app's alone.
const PREFIX: &str = if cfg!(feature = "probe") {
    "sidegrid.scripts.test."
} else if cfg!(feature = "trial") {
    "sidegrid.scripts.trial."
} else if cfg!(debug_assertions) {
    "sidegrid.scripts.test."
} else {
    "sidegrid.scripts."
};
/// The letters of the hash after it: 160 bits, and with the longer prefix still under the 64 letters Windows takes.
const HASH: usize = 40;

/// Milliseconds to wait for another program that is busy with the same AppContainer. After that the start fails, and says so.
const BUSY: u32 = 10_000;

/// Where Windows keeps what an AppContainer writes in the registry, by its name.
const STORAGE: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppContainer\Storage";
/// Where it keeps which AppContainer is which, by its SID.
const MAPPINGS: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppContainer\Mappings";

/// The name Windows knows a package's AppContainer by. A package chooses its id, so what is made from it is a hash that no other
/// id can be made to match, and never the id itself.
fn moniker(name: &str) -> String {
    let hash = Sha256::digest(name.as_bytes());
    let letters: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{PREFIX}{}", &letters[..HASH])
}

fn is_ours(moniker: &str) -> bool {
    begins_with(PREFIX, moniker)
}

/// Whether it is one of the build that has this prefix. The app's is the beginning of the others, but a hash has no dot in it.
fn begins_with(prefix: &str, moniker: &str) -> bool {
    moniker
        .strip_prefix(prefix)
        .is_some_and(|rest| rest.len() == HASH && rest.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn checked(result: i32) -> io::Result<()> {
    if result >= 0 {
        return Ok(());
    }
    // An HRESULT made from a system error has that error in its low half.
    Err(match result as u32 {
        code if code >> 16 == 0x8007 => io::Error::from_raw_os_error((code & 0xffff) as i32),
        code => io::Error::other(format!("error {code:08x}")),
    })
}

/// Only one thread of one program at a time makes, closes, starts in or removes an AppContainer. Windows makes and removes one in
/// steps, and two at once can leave its folder open to nobody but the container, which no later start and no removal gets past.
struct Alone {
    mutex: OwnedHandle,
    /// The thread that took the mutex has to give it back, so this must not go to another.
    _here: PhantomData<*const ()>,
}

impl Alone {
    fn with(moniker: &str, wait: u32) -> io::Result<Self> {
        let name = wide(moniker);
        // SAFETY: the name ends in a nul and outlives the call; the handle is checked and owned from here.
        let mutex = unsafe { own(CreateMutexW(null(), 0, name.as_ptr()))? };
        // SAFETY: the handle is open.
        match unsafe { WaitForSingleObject(mutex.as_raw_handle(), wait) } {
            // Abandoned: the program that had it ended. It is this one's now.
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self {
                mutex,
                _here: PhantomData,
            }),
            _ => Err(io::Error::other(
                "another program keeps its AppContainer busy",
            )),
        }
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        // SAFETY: this thread has the mutex, because the guard cannot have gone to another.
        unsafe { ReleaseMutex(self.mutex.as_raw_handle()) };
    }
}

/// A package's AppContainer. While this is held nobody removes it, so hold it until the process has been made; after that it
/// may go, and what runs in it does not notice.
pub struct Container {
    pub sid: Sid,
    _alone: Alone,
}

/// The AppContainer for this name, made when this user has none yet. Windows starts nothing in one that was never made.
pub fn container(name: &str) -> io::Result<Container> {
    let moniker = moniker(name);
    let alone = Alone::with(&moniker, BUSY)?;
    let name = wide(&moniker);
    let title = wide("Sidegrid plugin scripts");
    let about = wide("Keeps the scripts of a Sidegrid plugin away from your files and network.");
    let mut sid = null_mut();
    // SAFETY: the texts end in a nul and outlive the calls. Whichever call made the SID, it is copied and freed once.
    let sid = unsafe {
        let made = checked(CreateAppContainerProfile(
            name.as_ptr(),
            title.as_ptr(),
            about.as_ptr(),
            null(),
            0,
            &mut sid,
        ));
        match made {
            Err(e) if e.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) => {
                checked(DeriveAppContainerSidFromAppContainerName(
                    name.as_ptr(),
                    &mut sid,
                ))?;
            }
            other => other?,
        }
        let copy = Sid::copy(sid);
        FreeSid(sid);
        copy
    };
    close_storage(&moniker, &sid)?;
    Ok(Container { sid, _alone: alone })
}

/// The keys Windows lets it write to. Each `Children` has rules of its own, which those on the key above it do not reach.
fn its_keys(moniker: &str, sid: &str) -> [String; 3] {
    [
        format!(r"{STORAGE}\{moniker}"),
        format!(r"{STORAGE}\{moniker}\Children"),
        format!(r"{MAPPINGS}\{sid}\Children"),
    ]
}

/// The folder and the keys of a name's AppContainer, for a test to look at. It is made when it is not there.
#[cfg(feature = "probe")]
pub fn kept_for(name: &str) -> io::Result<(std::path::PathBuf, [String; 3])> {
    let moniker = moniker(name);
    let sid = container(name)?.sid.text()?;
    let local = std::env::var_os("LOCALAPPDATA").unwrap_or_default();
    let folder = Path::new(&local).join("Packages").join(&moniker).join("AC");
    Ok((folder, its_keys(&moniker, &sid)))
}

/// Windows gives an AppContainer a folder and keys it may write to, the same ones for every helper in it. Closed, a helper that a
/// script has taken over can keep nothing there for the next one. At every start, in case the last one was cut off.
fn close_storage(moniker: &str, container: &Sid) -> io::Result<()> {
    let user = user()?.text()?;
    let sid = container.text()?;
    let mut path = null_mut();
    // SAFETY: the text ends in a nul; what the call makes ends in one too, is read to there, and is freed once.
    let folder = unsafe {
        checked(GetAppContainerFolderPath(wide(&sid).as_ptr(), &mut path))?;
        let folder = read_wide(path);
        CoTaskMemFree(path.cast());
        folder
    };
    Rules::of(&format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{user})"))?
        .put_on(&folder, SE_FILE_OBJECT)?;
    let rules = Rules::of(&format!("D:P(A;OICI;KA;;;SY)(A;OICI;KA;;;{user})"))?;
    for key in its_keys(moniker, &sid) {
        rules.put_on(&format!(r"CURRENT_USER\{key}"), SE_REGISTRY_KEY)?;
    }
    Ok(())
}

/// Removes the AppContainer this user has for a package's helpers, with the folder and the keys Windows keeps for it. For when the
/// package is removed; the next start of a helper makes it again. It is no error when there is none.
pub fn remove_container(name: &str) -> io::Result<()> {
    remove(&moniker(name))
}

fn remove(moniker: &str) -> io::Result<()> {
    let _alone = Alone::with(moniker, BUSY)?;
    let name = wide(moniker);
    // SAFETY: the name ends in a nul and outlives the call.
    checked(unsafe { DeleteAppContainerProfile(name.as_ptr()) })
}

/// Removes every AppContainer this user has for helpers, for when the app is uninstalled. One that cannot be removed does not keep
/// the others: the first error is given back at the end.
pub fn remove_all_containers() -> io::Result<()> {
    remove_each(is_ours)
}

/// The same with only these to be found, for a test: another run of it on this PC may be using its own.
#[cfg(feature = "probe")]
pub fn remove_all_of(names: &[&str]) -> io::Result<()> {
    let own: Vec<String> = names.iter().map(|name| moniker(name)).collect();
    remove_each(|found| is_ours(found) && own.iter().any(|name| name == found))
}

fn remove_each(is_one: impl Fn(&str) -> bool) -> io::Result<()> {
    let mut found = with_a_key()?;
    // One whose making or removing was cut off may have only its folder left.
    if let Some(local) = std::env::var_os("LOCALAPPDATA")
        && let Ok(folders) = std::fs::read_dir(Path::new(&local).join("Packages"))
    {
        found.extend(
            folders
                .flatten()
                .filter_map(|f| f.file_name().into_string().ok()),
        );
    }
    let mut result = Ok(());
    for moniker in found.iter().filter(|name| is_one(name)) {
        result = result.and(remove(moniker));
    }
    result
}

/// The names of all this user's AppContainers that have a key, also those of other programs.
fn with_a_key() -> io::Result<BTreeSet<String>> {
    let path = wide(STORAGE);
    let mut found = BTreeSet::new();
    let mut key = null_mut();
    // SAFETY: the path ends in a nul and outlives the call; the key is closed once, below.
    match unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            KEY_ENUMERATE_SUB_KEYS,
            &mut key,
        )
    } {
        ERROR_SUCCESS => {}
        // No program has ever made one.
        ERROR_FILE_NOT_FOUND => return Ok(found),
        error => return Err(io::Error::from_raw_os_error(error as i32)),
    }
    let mut result = Ok(());
    for index in 0.. {
        // No key's name is longer than 255 letters.
        let mut name = [0u16; 256];
        let mut length = name.len() as u32;
        // SAFETY: the key is open, and `length` says how much room `name` has.
        let error = unsafe {
            RegEnumKeyExW(
                key,
                index,
                name.as_mut_ptr(),
                &mut length,
                null(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        match error {
            ERROR_SUCCESS => {
                found.insert(String::from_utf16_lossy(&name[..length as usize]));
            }
            ERROR_NO_MORE_ITEMS => break,
            error => {
                result = Err(io::Error::from_raw_os_error(error as i32));
                break;
            }
        }
    }
    // SAFETY: opened above, closed once.
    unsafe { RegCloseKey(key) };
    result.map(|()| found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lock that someone else keeps is an error that says so.
    #[test]
    fn a_busy_container_is_an_error() {
        let moniker = moniker(&format!("busy {}", std::process::id()));
        let here = Alone::with(&moniker, 0).expect("nobody has it");
        std::thread::scope(|threads| {
            let there = threads.spawn(|| Alone::with(&moniker, 10).map(drop));
            let why = there.join().expect("it ends").expect_err("it is busy");
            assert!(why.to_string().contains("busy"), "{why}");
        });
        drop(here);
        assert!(Alone::with(&moniker, 0).is_ok());
    }

    #[test]
    fn every_name_has_its_own_and_only_ours_are_ours() {
        let one = moniker("someone.one");
        assert_ne!(one, moniker("someone.two"));
        assert!(one.len() <= 64, "Windows takes no longer one: {one}");
        assert!(is_ours(&one));
        for other in [
            "sidegrid.scripts",
            "sidegrid.scripts.test",
            PREFIX,
            "microsoft.photos",
        ] {
            assert!(!is_ours(other), "{other}");
        }
        // Neither the app nor a build for tests takes the other's for its own.
        let all = ["", "test.", "trial."].map(|kind| format!("sidegrid.scripts.{kind}"));
        assert!(PREFIX != all[0] && all.iter().any(|prefix| prefix == PREFIX));
        for prefix in &all {
            let name = format!("{prefix}{}", &one[PREFIX.len()..]);
            assert!(name.len() <= 64, "Windows takes no longer one: {name}");
            for other in &all {
                assert_eq!(begins_with(other, &name), other == prefix, "{other} {name}");
            }
        }
    }
}
