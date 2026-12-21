#![forbid(unsafe_code)]
//! The `sidegrid` command.
use sidegrid_formats::{
    Helper, Kind, Known, Packed, Refused, Report, Setup, check_file, check_state, check_with,
    create, pack,
};
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "sidegrid: checks, packs and starts packages for Sidegrid.

  sidegrid check <folder|file.sidegrid> [--with <folder>...] [--json] [--strict]
      Says what is wrong with a package folder, or a packed file, or the state/ of a data folder.
      Exits 0 when there are no errors (with --strict: no warnings either), 1 when there are, 2 when it could not look.
      --with gives other packages a screen may name parts of.
  sidegrid pack <folder> [--out <file or folder>]
      Writes <id>-<version>.sidegrid. It refuses a package that has errors in it.
      The same files give the same bytes on every PC.
  sidegrid new <plugin|widget|theme|screen> <publisher.name>
      Makes a folder for a package that already passes the check, with a README and a guide for whoever writes it.
  sidegrid --help, sidegrid --version";

const USAGE: &str = "usage: sidegrid check <folder|file.sidegrid> [--with <folder>...] [--json] [--strict]\n       sidegrid pack <folder> [--out <file>]\n       sidegrid new <plugin|widget|theme|screen> <publisher.name>\n       sidegrid --help";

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
        Some("pack") => pack_command(&args[1..]),
        Some("new") => new(&args[1..]),
        Some("--help" | "-h" | "help") => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") => {
            println!("sidegrid {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => cannot(USAGE),
    }
}

/// How scripts are run: by this same program, started again.
fn setup() -> Result<Setup, ExitCode> {
    // The command leaves nothing of itself on the PC, so what a script is shut in goes when it is done.
    match Helper::this_program("sidegrid check", SCRIPT_HELPER) {
        Ok(helper) => Ok(Setup::new(helper.passing())),
        Err(why) => Err(cannot(&format!(
            "cannot find the command itself to run scripts with: {why}"
        ))),
    }
}

fn check(args: &[String]) -> ExitCode {
    let (mut target, mut json, mut strict) = (None, false, false);
    let mut with: Vec<&String> = Vec::new();
    let mut giving = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--strict" => strict = true,
            "--with" => giving = true,
            flag if flag.starts_with("--") => {
                return cannot(&format!("no option called {flag}\n{USAGE}"));
            }
            _ if giving => with.push(arg),
            _ if target.is_none() => target = Some(arg),
            _ => return cannot(&format!("one at a time\n{USAGE}")),
        }
    }
    let Some(target) = target else {
        return cannot(USAGE);
    };
    if giving && with.is_empty() {
        return cannot(&format!("--with needs a folder\n{USAGE}"));
    }
    let path = Path::new(target);
    if !path.exists() {
        return cannot(&format!("{target} is not there"));
    }
    let mut given = Vec::new();
    for other in with {
        if !Path::new(other).is_dir() {
            return cannot(&format!("{other} is not a folder"));
        }
        given.extend(Known::load(Path::new(other)));
    }
    let setup = match setup() {
        Ok(setup) => setup,
        Err(code) => return code,
    };
    let named = path
        .canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_default();
    let parts = ["plugin", "widgets", "themes", "screens", "sources"];
    if path.is_dir()
        && !path.join("sidegrid.json").exists()
        && !path.join("state").is_dir()
        && !matches!(named.as_str(), "builtin" | "mine")
        && !parts.iter().any(|p| path.join(p).is_dir())
    {
        return cannot(&format!(
            "{target} is not something to check: give a package folder (it has a sidegrid.json), a data folder (it has a state/ folder) or a .sidegrid file"
        ));
    }
    let report = if path.is_file() {
        check_file(path, &given, &setup)
    } else if path.join("state").is_dir() && !path.join("sidegrid.json").exists() {
        check_state(path)
    } else {
        check_with(path, &[], &given, &setup.folder_named(path))
    };
    show(&report, json, strict)
}

/// The report as text or JSON, and the exit code it comes to.
fn show(report: &Report, json: bool, strict: bool) -> ExitCode {
    if json {
        match serde_json::to_string_pretty(report) {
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

fn pack_command(args: &[String]) -> ExitCode {
    let (mut folder, mut out) = (None, None);
    let mut giving = false;
    for arg in args {
        match arg.as_str() {
            "--out" => giving = true,
            flag if flag.starts_with("--") => {
                return cannot(&format!("no option called {flag}\n{USAGE}"));
            }
            _ if giving => {
                out = Some(arg);
                giving = false;
            }
            _ if folder.is_none() => folder = Some(arg),
            _ => return cannot(&format!("one folder at a time\n{USAGE}")),
        }
    }
    let Some(folder) = folder else {
        return cannot(USAGE);
    };
    if giving {
        return cannot(&format!("--out needs a file or a folder\n{USAGE}"));
    }
    if !Path::new(folder).is_dir() {
        return cannot(&format!("{folder} is not a folder"));
    }
    let setup = match setup() {
        Ok(setup) => setup,
        Err(code) => return code,
    };
    match pack(Path::new(folder), out.map(Path::new), &setup) {
        Ok(Packed {
            file,
            files,
            bytes,
            left_out,
        }) => {
            for name in left_out {
                println!("left out: {name}");
            }
            println!(
                "Packed {files} files ({bytes} bytes unpacked) into {}",
                file.display()
            );
            ExitCode::SUCCESS
        }
        Err(Refused::Mistakes(report)) => {
            print!("{}", report.to_text());
            eprintln!("Nothing was packed: fix the errors first.");
            ExitCode::from(1)
        }
        Err(Refused::Cannot(why)) => cannot(&why),
    }
}

fn new(args: &[String]) -> ExitCode {
    let [kind, id] = args else {
        return cannot(&format!("new takes a kind and a name\n{USAGE}"));
    };
    let Some(kind) = Kind::named(kind) else {
        return cannot(&format!(
            "\"{kind}\" is not a kind of package: use plugin, widget, theme or screen"
        ));
    };
    match create(kind, id, Path::new(".")) {
        Ok(folder) => {
            println!(
                "Made {}. Check it with: sidegrid check {}",
                folder.display(),
                folder.display()
            );
            ExitCode::SUCCESS
        }
        Err(why) => cannot(&why),
    }
}

/// The command could not run, which is not the same as a package that fails the check.
fn cannot(why: &str) -> ExitCode {
    eprintln!("{why}");
    ExitCode::from(2)
}
