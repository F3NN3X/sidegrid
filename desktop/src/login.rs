//! Starts with Windows, once the user has chosen it: a line of this user's in the registry, where Windows' own list of such programs
//! shows it. The uninstaller takes it out.
use crate::HIDDEN;
use crate::registry::{self, Text};
use sidegrid_server::{log, store};
use std::path::Path;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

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
