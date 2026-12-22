//! Starts with Windows, once the user has chosen it: a line of this user's in the registry, where Windows' own list of such programs
//! shows it. The uninstaller takes it out.
use crate::HIDDEN;
use crate::registry::{self, Text};
use sidegrid_server::{log, store};
use std::path::Path;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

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
