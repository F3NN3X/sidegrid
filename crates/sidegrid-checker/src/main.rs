#![forbid(unsafe_code)]
//! Reads a packed package and prints what it is, as `sidegrid check <file> --read --json` does. It is all this program can do, so that
//! it can stand on a server that takes in the packages of strangers: it runs nothing of them. It also builds on Linux.
use sidegrid_formats::{Level, read_file};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: sidegrid-checker <file.sidegrid>
Prints what the package is and what is wrong with it, as JSON. It runs none of its scripts.
Exits 0 when there are no errors, 1 when there are, 2 when it could not look.";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [file] = args.as_slice() else {
        return cannot(USAGE);
    };
    let file = Path::new(file);
    if !file.is_file() {
        return cannot(&format!("{} is not a file\n{USAGE}", file.display()));
    }
    let reading = read_file(file);
    match serde_json::to_string_pretty(&reading) {
        Ok(text) => println!("{text}"),
        Err(why) => return cannot(&format!("cannot write the report: {why}")),
    }
    ExitCode::from(u8::from(reading.count(Level::Error) > 0))
}

fn cannot(why: &str) -> ExitCode {
    eprintln!("{why}");
    ExitCode::from(2)
}
