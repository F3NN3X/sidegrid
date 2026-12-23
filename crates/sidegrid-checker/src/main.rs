#![forbid(unsafe_code)]
//! Reads a packed package and prints what it is, as `sidegrid check <file> --read --json` does. It is all this program can do, so that
//! it can stand on a server that takes in the packages of strangers: it runs nothing of them. It also builds on Linux.
use sidegrid_formats::{Level, read_file};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: sidegrid-checker <file.sidegrid>
Prints what the package is and what is wrong with it, as JSON. It runs none of its scripts.
Exits 0 when there are no errors, 1 when there are, 2 when it could not look: then the JSON has only couldNotLook, which says why.";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [file] = args.as_slice() else {
        return cannot(USAGE);
    };
    let (text, code) = match read_file(Path::new(file)) {
        Ok(reading) => {
            let code = u8::from(reading.count(Level::Error) > 0);
            (serde_json::to_string_pretty(&reading), code)
        }
        Err(why) => (serde_json::to_string_pretty(&why), 2),
    };
    match text {
        Ok(text) => println!("{text}"),
        Err(why) => return cannot(&format!("cannot write the report: {why}")),
    }
    ExitCode::from(code)
}

fn cannot(why: &str) -> ExitCode {
    eprintln!("{why}");
    ExitCode::from(2)
}
