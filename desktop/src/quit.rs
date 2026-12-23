//! `--quit`: has the running app and its server stop, for the installer. It waits until both are gone.
use crate::{one::Only, running};
use sidegrid_server::folder::{self, Taken};
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);
const LOOK: Duration = Duration::from_millis(100);

/// Exits with 0 when nothing runs any more, and 1 when something does.
pub fn run(root: &Path) -> ExitCode {
    if !root.exists() || is_over(root) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Has the app on this folder and its server stop. Whether nothing runs there any more.
pub fn is_over(root: &Path) -> bool {
    let began = Instant::now();
    let mut asked = false;
    while began.elapsed() < PATIENCE {
        if Only::is_there(root) {
            // The app stops the server too.
            asked = asked || Only::ask_to_quit(root);
        } else if !matches!(folder::hold(root), Err(Taken::Running)) {
            return true;
        } else if let Some((process, run)) = running::server(root) {
            running::stop(&process, Some(&run));
        }
        std::thread::sleep(LOOK);
    }
    false
}
