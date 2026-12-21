#![forbid(unsafe_code)]
//! The `sidegrid` command.
use sidegrid_formats::{Helper, Setup, check_package};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: sidegrid check <folder> [--json] [--strict]";

/// What the command is started with when it is the helper that runs a plugin's script. Nobody types it.
const SCRIPT_HELPER: &str = "--script-helper";

fn main() -> ExitCode {
    // Before anything else: this is a different program then, one that does nothing but run a script, shut in.
    if std::env::args().nth(1).as_deref() == Some(SCRIPT_HELPER) {
        return sidegrid_scripts::serve();
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check") => check(&args[1..]),
        _ => cannot(USAGE),
    }
}

fn check(args: &[String]) -> ExitCode {
    let (mut folder, mut json, mut strict) = (None, false, false);
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--strict" => strict = true,
            flag if flag.starts_with("--") => {
                return cannot(&format!("no option called {flag}\n{USAGE}"));
            }
            _ if folder.is_none() => folder = Some(arg),
            _ => return cannot(&format!("one folder at a time\n{USAGE}")),
        }
    }
    let Some(folder) = folder else {
        return cannot(USAGE);
    };
    if !Path::new(folder).is_dir() {
        return cannot(&format!("{folder} is not a folder"));
    }
    let helper = match Helper::this_program(SCRIPT_HELPER) {
        Ok(helper) => helper,
        Err(why) => {
            return cannot(&format!(
                "cannot find the command itself to run scripts with: {why}"
            ));
        }
    };
    let root = Path::new(folder);
    let setup = Setup::new(helper).folder_named(root);
    let report = check_package(root, &setup);
    if json {
        match serde_json::to_string_pretty(&report) {
            Ok(text) => println!("{text}"),
            Err(why) => return cannot(&format!("cannot write the report: {why}")),
        }
    } else {
        print!("{}", report.to_text());
    }
    if report.errors() > 0 || (strict && report.warnings() > 0) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// The check could not run, which is not the same as a package that fails it.
fn cannot(why: &str) -> ExitCode {
    eprintln!("{why}");
    ExitCode::from(2)
}
