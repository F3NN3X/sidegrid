//! `sidegrid-server`. The desktop app starts it; by hand it runs until Ctrl+C.
use sidegrid_server::arrange::guard;
use sidegrid_server::serve::{self, By, Failed};
use sidegrid_server::{agents, folder, log};
use std::ffi::OsString;
use std::process::ExitCode;

const USAGE: &str = "usage: sidegrid-server [--app <pid> [program]]
       sidegrid-server --forget-agents
          takes what Sidegrid wrote out of the settings of the coding agents, before it is taken off this PC
       sidegrid-server --forget-scripts
          removes what Windows keeps for the scripts of packages, before it is taken off this PC
       sidegrid-server --forget-data
          deletes everything Sidegrid keeps on this PC: screens, settings and backups. Nothing of InfoPanel Studio
  SIDEGRID_DATA_DIR  the data folder
  SIDEGRID_PORT      the port, 0 for one that is free
  SIDEGRID_SOURCES   the only sources to read, such as clock,sensor-api. Themely is asked only with themely among them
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

fn forget_agents() -> ExitCode {
    let not_done = match folder::find() {
        Ok(root) => agents::forget(&root),
        Err(why) => vec![why],
    };
    not_done.iter().for_each(|why| eprintln!("{why}"));
    if not_done.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(serve::CANNOT)
    }
}

/// For good: the user ticked the box in the uninstaller.
fn forget_data() -> ExitCode {
    let done = match folder::local() {
        Some(local) => folder::forget(&sidegrid_build::THIS, &local),
        None => Err("nobody says where the app data is".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(serve::CANNOT)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args == ["--forget-agents"] {
        return forget_agents();
    }
    if args == ["--forget-data"] {
        return forget_data();
    }
    if args == ["--forget-scripts"] {
        return match sidegrid_scripts::remove_all_containers() {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("{why}");
                ExitCode::from(serve::CANNOT)
            }
        };
    }
    // Started by a server while it asks whether the monitors are right.
    if args == [guard::FLAG] {
        guard::run();
        return ExitCode::SUCCESS;
    }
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
