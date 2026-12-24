//! Writes themes as a display gets them from the server, for the pictures that are drawn without one: each folder with its palettes, and
//! for each of those a `WireTheme`. The standard palette has no name.
//!
//! cargo run -p sidegrid-formats --example worn -- <theme folder>...
use serde_json::{Map, Value};
use sidegrid_formats::worn::{Files, palettes};

fn main() -> Result<(), String> {
    let folders = std::env::args().skip(1);
    let all: Result<Map<_, _>, String> = folders
        .map(|folder| palettes(&Files::Folder((&folder).into())).map(|all| (folder, all.into())))
        .collect();
    println!("{}", Value::from(all?));
    Ok(())
}
