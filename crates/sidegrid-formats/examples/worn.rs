//! Writes themes as a display gets them from the server, for the pictures that are drawn without one: each folder with its palettes, and
//! for each of those a `WireTheme`. The standard palette has no name.
//!
//! cargo run -p sidegrid-formats --example worn -- <theme folder>...
use serde_json::{Map, Value, json};
use sidegrid_formats::worn::{Files, Held, worn};
use std::path::Path;

/// The theme with this palette, or why no page can wear it.
fn whole(folder: &str, palette: Option<&str>) -> Result<Value, String> {
    let files = Files::Folder(Path::new(folder).to_path_buf());
    let held = Held::read(&files).ok_or_else(|| format!("{folder} has no theme.json"))?;
    let all = worn(held, palette, &Map::new())?;
    Ok(json!({
        "version": "1", "theme": all.theme, "options": all.options, "drawings": all.drawings, "icons": all.icons,
        "effects": all.effects, "fonts": all.fonts, "images": all.images, "left": all.left,
    }))
}

fn palettes(folder: &str) -> Result<Value, String> {
    let first = whole(folder, None)?;
    let named = first["theme"]["palettes"].as_array().into_iter().flatten();
    let named: Vec<&str> = named.filter_map(|p| p["id"].as_str()).collect();
    let mut all = Map::new();
    for name in named {
        all.insert(name.to_string(), whole(folder, Some(name))?);
    }
    all.insert(String::new(), first);
    Ok(all.into())
}

fn main() -> Result<(), String> {
    let folders = std::env::args().skip(1);
    let all: Result<Map<_, _>, String> = folders
        .map(|folder| palettes(&folder).map(|all| (folder, all)))
        .collect();
    println!("{}", Value::from(all?));
    Ok(())
}
