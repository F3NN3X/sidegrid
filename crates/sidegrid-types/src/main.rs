//! Makes the Rust types of every format, crates/sidegrid-formats/src/generated/types.rs, from rust.json beside it, which tools/formats.mjs
//! makes. As a macro this ran whenever that crate was compiled, and what it needs was built for every release.
//!   cargo run -p sidegrid-types             writes them
//!   cargo run -p sidegrid-types -- --check  writes nothing, and says whether they are up to date
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use typify::{TypeSpace, TypeSpaceSettings};

const NOTE: &str = "// Made from rust.json by crates/sidegrid-types. Generated, never edited.\n\n";

fn types(schema: &str) -> Result<String, Box<dyn Error>> {
    let mut space = TypeSpace::new(&TypeSpaceSettings::default());
    space.add_root_schema(serde_json::from_str(schema)?)?;
    let file = syn::parse2(space.to_stream()?)?;
    Ok(format!("{NOTE}{}", prettyplease::unparse(&file)))
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sidegrid-formats/src/generated");
    let made = types(&fs::read_to_string(folder.join("rust.json"))?)?;
    let file = folder.join("types.rs");
    if !std::env::args().any(|arg| arg == "--check") {
        fs::write(&file, made)?;
        return Ok(ExitCode::SUCCESS);
    }
    if fs::read_to_string(&file)?.replace("\r\n", "\n") == made {
        return Ok(ExitCode::SUCCESS);
    }
    eprintln!("types.rs is out of date. Fix: cargo run -p sidegrid-types");
    Ok(ExitCode::FAILURE)
}
