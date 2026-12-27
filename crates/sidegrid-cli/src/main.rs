#![deny(unsafe_code)]
//! The `sidegrid` command.
mod picture;
mod preview;

use serde::Serialize;
use sidegrid_formats::{
    Example, Helper, Kind, Known, Level, Packed, Reading, Refused, Report, Setup, check_file,
    check_state, check_with, create, examples, pack, read_file,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "sidegrid: checks, packs and starts packages for Sidegrid.

  sidegrid check <folder|file.sidegrid> [--with <folder>...] [--values] [--json] [--strict]
      Says what is wrong with a package folder, or a packed file, or the state/ of a data folder.
      Exits 0 when there are no errors (with --strict: no warnings either), 1 when there are, 2 when it could not look.
      --with gives other packages a screen may name parts of. What it uses of one that isn't given is not checked, which is a warning.
      --values shows what the plugin gives for the answers in dev/: each value, and the first rows of a list. With --json all of them,
      under \"examples\".
  sidegrid check <file.sidegrid> --read [--json] [--strict]
      Reads a packed file and runs none of its scripts, which it says. With --json that is what Themely is told of a package: its id,
      title and version, what it needs, what lies in it and may move, what it may do, the number of its folder, and the findings.
  sidegrid picture <folder> [--with <folder>...] [--in <theme folder>]... [--only <name>] [--out <folder>] [--sweep]
      Draws every theme, every widget and every page of a screen with made-up values, one picture each, and lists what is wrong
      on them: no room, hard to read, not drawn, slow, stopped. It checks the folder first, and uses the Edge of this PC.
      With dev/answer.json the pictures called \"usual\" show what the plugin gives for it.
      --with gives other packages, so that a screen is drawn with their widgets and themes.
      The pictures go into a folder called pictures where you are, or dev/pictures when that is the package.
      While another command draws into that folder they go into one beside it, such as pictures-2.
      --only draws one theme, widget or screen.
      --in is a report on the widgets alone: each in Classic and in this theme, as often as you give one, with every preset, and
      one list of what is wrong, also as list.txt. It exits 0 when it could look, whatever it finds.
      --sweep takes no pictures: it measures every widget and preset, in Classic and each theme of --in, at a hundred sizes from
      its least to 1920 x 1080, and lists where a card has no room though a smaller one has, where something is cut, and where a
      larger card shows less. It exits 0 when it could look.
      Exits as check does: 0, 1 when something is wrong, 2 when it could not look.
  sidegrid preview <folder> [--with <folder>...] [--only <name>] [--port <number>]
      Shows the same in your browser while you write it: open the address it prints. It checks and draws again whenever a file is
      saved, and says there and here what is wrong, and why a script or an effect failed. Only this PC can open it. Ctrl+C ends it.
  sidegrid pack <folder> [--out <file or folder>]
      Writes <id>-<version>.sidegrid. It refuses a package that has errors in it.
      The same files give the same bytes on every PC.
  sidegrid new <plugin|widget|theme|screen> <publisher.name>
      Makes a folder for a package that already passes the check, with a README and a guide for whoever writes it.
  sidegrid --help, sidegrid --version";

const USAGE: &str = "usage: sidegrid check <folder|file.sidegrid> [--with <folder>...] [--values] [--json] [--strict]\n       sidegrid check <file.sidegrid> --read [--json] [--strict]\n       sidegrid picture <folder> [--with <folder>...] [--in <theme folder>]... [--only <name>] [--out <folder>] [--sweep]\n       sidegrid preview <folder> [--with <folder>...] [--only <name>] [--port <number>]\n       sidegrid pack <folder> [--out <file>]\n       sidegrid new <plugin|widget|theme|screen> <publisher.name>\n       sidegrid --help";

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
        Some("picture") => picture_command(&args[1..]),
        Some("preview") => preview_command(&args[1..]),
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
    let (mut target, mut json, mut strict, mut read) = (None, false, false, false);
    let mut values = false;
    let mut with: Vec<&String> = Vec::new();
    let mut giving = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--strict" => strict = true,
            "--read" => read = true,
            "--values" => values = true,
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
    if values && (read || !path.is_dir()) {
        return cannot(
            "--values takes the folder of a package with a plugin: the answers in dev/ are in no packed file",
        );
    }
    if read {
        if giving || !path.is_file() {
            return cannot("--read takes one packed file, and no --with: sidegrid pack makes one");
        }
        return match read_file(path) {
            Ok(reading) => show_reading(&reading, json, strict),
            Err(why) if json => {
                let _ = printed(Some(&why), String::new, false);
                ExitCode::from(2)
            }
            Err(why) => cannot(&why.could_not_look),
        };
    }
    let given = match given_by(&with) {
        Ok(given) => given,
        Err(code) => return code,
    };
    let setup = match setup() {
        Ok(setup) => setup,
        Err(code) => return code,
    };
    match report_of(target, &given, &setup) {
        Ok(report) if values => show_values(&report, &examples(path, &setup.helper), json, strict),
        Ok(report) => show(&report, json, strict),
        Err(code) => code,
    }
}

/// The packages in the folders after --with.
fn given_by(with: &[&String]) -> Result<Vec<Known>, ExitCode> {
    let mut given = Vec::new();
    for other in with {
        if !Path::new(other).is_dir() {
            return Err(cannot(&format!("{other} is not a folder")));
        }
        given.extend(Known::load(Path::new(other)));
    }
    Ok(given)
}

/// Everything wrong with what is at this place, or the exit code when it is nothing to look at.
fn report_of(target: &str, given: &[Known], setup: &Setup) -> Result<Report, ExitCode> {
    let path = Path::new(target);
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
        return Err(cannot(&format!(
            "{target} is not something to check: give a package folder (it has a sidegrid.json), a data folder (it has a state/ folder) or a .sidegrid file"
        )));
    }
    Ok(if path.is_file() {
        check_file(path, given, setup)
    } else if path.join("state").is_dir() && !path.join("sidegrid.json").exists() {
        check_state(path)
    } else {
        check_with(path, &[], given, &setup.clone().folder_named(path))
    })
}

/// The report as text or JSON, and the exit code it comes to.
fn show(report: &Report, json: bool, strict: bool) -> ExitCode {
    let is_wrong = report.errors() > 0 || (strict && report.warnings() > 0);
    printed(json.then_some(report), || report.to_text(), is_wrong)
}

/// The same with what the plugin gives for its saved answers.
fn show_values(report: &Report, examples: &[Example], json: bool, strict: bool) -> ExitCode {
    #[derive(Serialize)]
    struct Both<'a> {
        #[serde(flatten)]
        report: &'a Report,
        examples: &'a [Example],
    }
    let is_wrong = report.errors() > 0 || (strict && report.warnings() > 0);
    let text = || {
        let all: Vec<String> = examples.iter().map(Example::to_text).collect();
        let none = "There are no answers in dev/ that a plugin could be run on.\n";
        let all = if all.is_empty() {
            none.to_string()
        } else {
            all.join("\n")
        };
        format!("{all}\n{}", report.to_text())
    };
    printed(json.then_some(&Both { report, examples }), text, is_wrong)
}

fn show_reading(reading: &Reading, json: bool, strict: bool) -> ExitCode {
    let count = |level| reading.count(level);
    let is_wrong = count(Level::Error) > 0 || (strict && count(Level::Warning) > 0);
    printed(json.then_some(reading), || reading.to_text(), is_wrong)
}

/// As JSON when that is given, and else as text.
fn printed(json: Option<&impl Serialize>, text: impl Fn() -> String, is_wrong: bool) -> ExitCode {
    match json.map(serde_json::to_string_pretty) {
        Some(Ok(text)) => println!("{text}"),
        Some(Err(why)) => return cannot(&format!("cannot write the report: {why}")),
        None => print!("{}", text()),
    }
    if is_wrong {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn picture_command(args: &[String]) -> ExitCode {
    let (mut target, mut only, mut out) = (None, None, None);
    let (mut themes, mut with) = (Vec::new(), Vec::new());
    let (mut is_sweep, mut giving, mut needs_with) = (false, false, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let into = match arg.as_str() {
            "--sweep" => {
                is_sweep = true;
                continue;
            }
            "--with" => {
                (giving, needs_with) = (true, true);
                continue;
            }
            "--only" => &mut only,
            "--out" => &mut out,
            "--in" => {
                themes.push(None);
                themes.last_mut().expect("it was just put there")
            }
            flag if flag.starts_with("--") => {
                return cannot(&format!("no option called {flag}\n{USAGE}"));
            }
            _ if giving => {
                with.push(arg);
                continue;
            }
            _ if target.is_none() => {
                target = Some(arg);
                continue;
            }
            _ => return cannot(&format!("one at a time\n{USAGE}")),
        };
        giving = false;
        match rest.next().filter(|value| !value.starts_with("--")) {
            Some(value) => *into = Some(value),
            None => return cannot(&format!("{arg} needs a name\n{USAGE}")),
        }
    }
    let Some(target) = target else {
        return cannot(USAGE);
    };
    if is_sweep && out.is_some() {
        return cannot(&format!(
            "--sweep keeps no pictures and only prints its list: leave --out away\n{USAGE}"
        ));
    }
    let path = Path::new(target);
    if !path.is_dir() {
        return cannot(&format!("{target} is not a folder"));
    }
    if path.join("state").is_dir() && !path.join("sidegrid.json").exists() {
        return cannot(&format!(
            "{target} is a data folder: give the folder mine in it"
        ));
    }
    let setup = match setup() {
        Ok(setup) => setup,
        Err(code) => return code,
    };
    if needs_with && with.is_empty() {
        return cannot(&format!("--with needs a folder\n{USAGE}"));
    }
    let given = match given_by(&with) {
        Ok(given) => given,
        Err(code) => return code,
    };
    let checked = match report_of(target, &given, &setup) {
        Ok(report) => report,
        Err(code) => return code,
    };
    if checked.errors() > 0 {
        print!("{}", checked.to_text());
        eprintln!("Nothing was drawn: fix the errors first.");
        return ExitCode::from(1);
    }
    // In the package itself they go where the check and the pack don't look.
    let is_here = std::env::current_dir()
        .and_then(|here| Ok(here.canonicalize()? == path.canonicalize()?))
        .unwrap_or(false);
    let usual = if is_here { "dev/pictures" } else { "pictures" };
    let out = PathBuf::from(out.map_or(usual, String::as_str));
    let only = only.map(String::as_str);
    let themes: Vec<&Path> = themes.into_iter().flatten().map(Path::new).collect();
    let with: Vec<PathBuf> = with.into_iter().map(PathBuf::from).collect();
    let helper = &setup.helper;
    let beside = picture::Beside {
        with: &with,
        helper,
    };
    if is_sweep {
        return match picture::sweep(path, &checked.package, beside, only, &themes) {
            Ok(list) => {
                print!("{list}");
                ExitCode::SUCCESS
            }
            Err(why) => cannot(&why),
        };
    }
    if !themes.is_empty() {
        return match picture::report(path, &checked.package, beside, only, &themes, &out) {
            Ok((list, out)) => {
                print!("{list}");
                let folder = std::path::absolute(&out).unwrap_or(out);
                println!("The pictures and this list are in {}", folder.display());
                ExitCode::SUCCESS
            }
            Err(why) => cannot(&why),
        };
    }
    match picture::picture(path, &checked.package, beside, only, &out) {
        Ok((report, files, out)) => {
            let code = show(&report, false, false);
            let folder = std::path::absolute(&out).unwrap_or(out);
            println!("Pictures in {}:", folder.display());
            for file in files {
                println!("  {file}");
            }
            code
        }
        Err(why) => cannot(&why),
    }
}

fn preview_command(args: &[String]) -> ExitCode {
    let (mut target, mut only, mut port, mut with) = (None, None, 0, Vec::new());
    let mut giving = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--with" => giving = true,
            "--only" | "--port" => {
                giving = false;
                let Some(value) = rest.next().filter(|value| !value.starts_with("--")) else {
                    return cannot(&format!("{arg} needs a value\n{USAGE}"));
                };
                if arg == "--only" {
                    only = Some(value.as_str());
                } else if let Ok(number) = value.parse() {
                    port = number;
                } else {
                    return cannot(&format!("{value} is no port\n{USAGE}"));
                }
            }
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
    let root = Path::new(target);
    if !root.is_dir() || (root.join("state").is_dir() && !root.join("sidegrid.json").exists()) {
        return cannot(&format!("{target} is not the folder of a package"));
    }
    let setup = match setup() {
        Ok(setup) => setup,
        Err(code) => return code,
    };
    if let Err(code) = given_by(&with) {
        return code;
    }
    let folders: Vec<PathBuf> = with.iter().map(PathBuf::from).collect();
    let wanted = preview::Wanted {
        root,
        with: &folders,
        only,
        port,
        setup: &setup,
    };
    // Those beside it can be written at the same time.
    let check = || {
        let gone = |_| format!("{target} can't be read now");
        report_of(target, &given_by(&with).map_err(gone)?, &setup).map_err(gone)
    };
    match preview::preview(&wanted, &check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => cannot(&why),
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
