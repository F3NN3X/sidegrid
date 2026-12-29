//! Starts with Windows, once the user has chosen it: a line of this user's in the registry, where Windows' own list of such programs
//! shows it. The uninstaller takes it out.
use crate::HIDDEN;
use crate::registry::{self, Text};
use sidegrid_server::{log, store};
use std::path::Path;
use tauri::AppHandle;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Where Windows keeps what the user switched off in its own list of such programs. It is only read: that choice is theirs.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// Whether this program is off there. An odd first byte says so. Windows writes nothing before somebody chose.
fn is_off(key: &str, name: &str) -> bool {
    let kept = registry::read_bytes(key, name).ok().flatten();
    kept.is_some_and(|kept| kept.first().is_some_and(|first| first & 1 == 1))
}

/// Whether Windows doesn't start it, whatever the settings say.
#[tauri::command(async)]
pub fn login_is_off(app: AppHandle) -> bool {
    is_off(APPROVED, &app.package_info().name)
}

#[test]
fn windows_own_switch_is_read_and_never_changed() {
    const TRY: &str = r"Software\Sidegrid login test";
    let reg = |given: &[&str]| {
        let done = std::process::Command::new("reg").args(given).output();
        assert!(done.expect("reg").status.success());
    };
    let key = format!(r"HKCU\{TRY}");
    assert!(!is_off(TRY, "sidegrid"), "nothing is there");
    for (bytes, off) in [
        ("020000000000000000000000", false),
        ("0300000012A3B4C5D6E7DB01", true),
        ("060000000000000000000000", false),
        ("070000000000000000000000", true),
    ] {
        let given = ["add", &key, "/v", "sidegrid", "/t", "REG_BINARY", "/d"];
        reg(&[&given[..], &[bytes, "/f"]].concat());
        assert_eq!(is_off(TRY, "sidegrid"), off, "{bytes}");
        assert!(!is_off(TRY, "another"));
    }
    reg(&["delete", &key, "/f"]);
}

/// Whether a line there starts this program, wherever that is.
fn starts(line: &[u16], program: &str) -> bool {
    let line = String::from_utf16_lossy(line).to_lowercase();
    let end = format!("\\{}.exe", program.to_lowercase());
    let own = line.trim_start().trim_start_matches('"');
    own.split('"').next().is_some_and(|own| own.ends_with(&end))
}

/// Windows doesn't start this other one any more. What isn't its own line stays.
pub fn forget(name: &str, program: &str) {
    let is_its = |line: &Text| starts(&line.units, program);
    let line = registry::read(KEY, name).ok().flatten();
    if line.is_some_and(|line| is_its(&line))
        && let Err(e) = registry::write(KEY, name, None)
    {
        log::say(&format!("Windows still starts {name}: {e}"));
    }
}

#[test]
fn only_its_own_line_is_the_previews() {
    let is_its = |line: &str| {
        let line: Vec<u16> = line.encode_utf16().collect();
        starts(&line, "sidegrid-preview")
    };
    assert!(is_its(
        r#""C:\Local\Sidegrid Preview\sidegrid-preview.exe" --hidden"#
    ));
    for other in [
        r#""C:\Local\Sidegrid\sidegrid.exe" --hidden"#,
        r#""C:\mine.exe" "C:\Local\sidegrid-preview.exe""#,
        r#""C:\mine-sidegrid-preview.exe""#,
        "",
    ] {
        assert!(!is_its(other), "{other}");
    }
}

/// The line that InfoPanel Studio 1.4 wrote for a program at this place, which is this one now: it left out the quotes.
fn is_from_1(line: &[u16], program: &Path) -> bool {
    let its = format!("{} {HIDDEN}", program.display());
    String::from_utf16_lossy(line).to_lowercase() == its.to_lowercase()
}

/// Whether Windows started InfoPanel Studio 1.4, in whose place this one came.
pub fn was_with_1(name: &str) -> bool {
    let line = registry::read(KEY, name).ok().flatten();
    let program = std::env::current_exe();
    line.is_some_and(|line| program.is_ok_and(|own| is_from_1(&line.units, &own)))
}

#[test]
fn the_line_of_1_is_told_from_our_own() {
    let program = Path::new(r"C:\Local\Sidegrid\sidegrid.exe");
    let is_its = |line: &str| is_from_1(&Text::plain(line).units, program);
    assert!(is_its(r"c:\local\Sidegrid\sidegrid.exe --hidden"));
    for other in [
        r#""C:\Local\Sidegrid\sidegrid.exe" --hidden"#,
        r"C:\Other\sidegrid.exe --hidden",
        "",
    ] {
        assert!(!is_its(other), "{other}");
    }
}

/// Makes Windows do what the settings say. `name` is the program's.
pub fn follow(root: &Path, name: &str) {
    // On a folder of its own it is a try, and Windows would start it on the real one.
    if std::env::var_os("SIDEGRID_DATA_DIR").is_some() {
        return;
    }
    // While the file can't be read or used, what was chosen last stays.
    let Some(settings) = store::written(root) else {
        return;
    };
    let chosen = settings.start.and_then(|start| start.login) == Some(true);
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let line = Text::plain(&format!("\"{}\" {HIDDEN}", program.display()));
    let line = chosen.then_some(line);
    // What isn't text there is as good as another line.
    if registry::read(KEY, name).ok() != Some(line.clone())
        && let Err(e) = registry::write(KEY, name, line.as_ref())
    {
        log::say(&format!(
            "Windows doesn't let the start with Windows be changed: {e}"
        ));
    }
}
