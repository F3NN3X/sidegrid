//! `sidegrid-server`. The desktop app starts it; by hand it runs until Ctrl+C.
use sidegrid_server::log;
use sidegrid_server::serve::{self, By, Failed};
use std::ffi::OsString;
use std::process::ExitCode;

const USAGE: &str = "usage: sidegrid-server [--app <pid> [program]]
  SIDEGRID_DATA_DIR  the data folder
  SIDEGRID_PORT      the port, 0 for one that is free
  SIDEGRID_SOURCES   the only sources to read, such as clock,sensor-api
exits with 2 when it cannot run, 3 when one already runs on the folder, 4 when the port is taken";

/// The app that started it, as the arguments say. None when they are not right.
fn started_by(args: &[OsString]) -> Option<Option<By>> {
    match args {
        [] => Some(None),
        [flag, pid, program @ ..] if flag == "--app" && program.len() <= 1 => Some(Some(By {
            pid: pid.to_str()?.parse().ok()?,
            program: program.first().map(Into::into),
        })),
        _ => None,
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(by) = started_by(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(serve::CANNOT);
    };
    match serve::run(by) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failed(code, why)) => {
            log::say(&why);
            ExitCode::from(code)
        }
    }
}
