//! Looks at a package as Themely does when it is sent in: packs its folder, unpacks that again, and says what the catalog has of it.
//! The file is written to the place that is given. A package that is a file already is looked at as it is. For the made-up Themely in tools/themely.
//!
//! cargo run -p sidegrid-formats --example looked_at -- <package folder or file> <file>
use serde_json::{Value, json};
use sidegrid_formats::{CHECKS, Helper, Refused, Setup, packed, unpack_in};
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

/// What it is started with when it is the helper that runs a package's script.
const SCRIPT_HELPER: &str = "--script-helper";

fn look(folder: &Path, file: &Path) -> Result<Value, Box<dyn Error>> {
    let helper = Helper::this_program("the made-up Themely", SCRIPT_HELPER)?;
    let setup = Setup::new(helper.passing()).answers(false);
    let bytes = if folder.is_file() {
        std::fs::read(folder)?
    } else {
        packed(folder, &setup).map_err(|why| match why {
            Refused::Mistakes(report) => report.to_text(),
            Refused::Cannot(why) => why,
        })?
    };
    let beside = file.parent().ok_or("the file has no folder")?;
    let package = unpack_in(&bytes, beside).map_err(|why| why.to_text())?;
    let report = package.check(&[], &setup);
    let manifest = std::fs::read(package.path().join("sidegrid.json"))?;
    let manifest: Value = serde_json::from_slice(&manifest)?;
    std::fs::write(file, &bytes)?;
    let kinds = ["plugin", "widgets", "themes", "screens"];
    let kinds = kinds.map(|kind| package.path().join(kind).is_dir().then_some(kind));
    Ok(json!({
        "id": report.package, "manifest": manifest, "moves": report.moves, "may": report.access,
        "kinds": kinds.into_iter().flatten().collect::<Vec<_>>(), "folder": package.digest(), "checksVersion": CHECKS,
    }))
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (folder, file) = match args.as_slice() {
        [helper] if helper == SCRIPT_HELPER => return sidegrid_scripts::serve(),
        [folder, file] => (Path::new(folder), Path::new(file)),
        _ => {
            eprintln!("usage: looked_at <package folder or file> <file>");
            return ExitCode::from(2);
        }
    };
    match look(folder, file) {
        Ok(told) => {
            println!("{told}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
